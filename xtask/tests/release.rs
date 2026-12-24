// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:54.669878
//+ Revised: 	2026/11/22 00:10:54.669878
// -----------------------------------------------------------------------------

//! The release's pure steps: the bundle's name against the update scripts, the remap flags, the
//! home-folder scan, the archive's layout, the checksum line, the preflight refusals and the notes.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

use std::io::Read;
use std::path::Path;

use flate2::read::GzDecoder;
use xtask::release::archive::{self, Member};
use xtask::release::build::{encoded, remap_flags};
use xtask::release::notes::{changelog_section, top_version};
use xtask::release::preflight::{Found, package_version, refusals};
use xtask::release::scan::find_home_paths;

fn repository() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

#[test]
fn the_bundle_name_is_the_one_the_update_scripts_look_for() {
    let library = std::fs::read_to_string(repository().join("deploy/clavren-release-verify.sh")).unwrap();
    assert!(library.contains("release_bundle_name() { printf 'clavren-%s-%s.tar.gz' \"$1\" \"$RELEASE_TARGET\"; }"));
    let target_line = format!("readonly RELEASE_TARGET={}", clavren_sign::asset::TARGET);
    assert!(library.lines().any(|line| line.trim() == target_line), "{target_line} not in the library");
    assert_eq!(clavren_sign::asset::bundle_name("1.2.3"), "clavren-1.2.3-aarch64-linux.tar.gz");
}

#[test]
fn the_remap_covers_the_three_folders_in_both_slash_forms() {
    let flags = remap_flags(r"C:\Users\ana", "D:/work/clavren");
    for expected in [
        r"--remap-path-prefix=C:\Users\ana\.cargo=/cargo",
        "--remap-path-prefix=C:/Users/ana/.cargo=/cargo",
        r"--remap-path-prefix=C:\Users\ana\.rustup=/rustup",
        "--remap-path-prefix=C:/Users/ana/.rustup=/rustup",
        r"--remap-path-prefix=D:\work\clavren=/clavren",
        "--remap-path-prefix=D:/work/clavren=/clavren",
    ] {
        assert!(flags.contains(&expected.to_string()), "{expected} missing from {flags:?}");
    }
    assert_eq!(flags.len(), 6);
    assert_eq!(encoded(&flags).split('\u{1f}').count(), 6, "one flag per encoded entry");
}

#[test]
fn the_scan_finds_a_planted_home_path_and_passes_a_clean_binary() {
    let home = r"C:\Users\ana";
    let clean = b"\x7fELF /cargo/registry/src/serde-1.0/lib.rs /clavren/crates/x.rs banana".to_vec();
    assert!(find_home_paths(&clean, home, "ana").is_empty(), "'banana' is no path component");
    let mut planted = clean.clone();
    planted.extend_from_slice(br"c:\users\ANA\.cargo\registry");
    assert_eq!(
        find_home_paths(&planted, home, "ana"),
        [clean.len(), clean.len() + 8],
        "the folder and the account, case-blind"
    );
    let mut component = clean.clone();
    component.extend_from_slice(b"D:/data/ana/sw");
    assert_eq!(find_home_paths(&component, home, "ana"), [clean.len() + 7]);
}

fn unpack(bytes: &[u8]) -> Vec<(String, u32, u64, u64, Vec<u8>)> {
    let mut archive = tar::Archive::new(GzDecoder::new(bytes));
    let mut members = Vec::new();
    for entry in archive.entries().unwrap() {
        let mut entry = entry.unwrap();
        let header = entry.header().clone();
        let mut content = Vec::new();
        entry.read_to_end(&mut content).unwrap();
        let path = entry.path().unwrap().to_string_lossy().into_owned();
        members.push((path, header.mode().unwrap(), header.uid().unwrap(), header.mtime().unwrap(), content));
    }
    members
}

fn sample_members() -> Vec<Member> {
    vec![
        Member { path: "deploy/install.sh".into(), bytes: b"#!/bin/sh\r\necho hi\r\n".to_vec() },
        Member { path: "bin/clavren".into(), bytes: b"\x7fELF\r\n".to_vec() },
        Member { path: "docs/spec.md".into(), bytes: b"# Spec\r\n".to_vec() },
        Member { path: "deploy/clavren.env.example".into(), bytes: b"A=1\r\n".to_vec() },
    ]
}

#[test]
fn the_archive_has_one_top_folder_owner_zero_the_modes_and_lf_scripts() {
    let mut bytes = Vec::new();
    archive::write(&mut bytes, "clavren-1.2.3-aarch64-linux", sample_members(), 1_800_000_000).unwrap();
    let members = unpack(&bytes);
    assert!(members.iter().all(|(path, ..)| path.starts_with("clavren-1.2.3-aarch64-linux/")), "{members:?}");
    assert!(members.iter().all(|(_, _, uid, mtime, _)| *uid == 0 && *mtime == 1_800_000_000));
    let find = |name: &str| members.iter().find(|(path, ..)| path.ends_with(name)).unwrap();
    assert_eq!((find("bin/clavren").1, &find("bin/clavren").4[..]), (0o755, &b"\x7fELF\r\n"[..]), "binaries untouched");
    assert_eq!((find("install.sh").1, &find("install.sh").4[..]), (0o755, &b"#!/bin/sh\necho hi\n"[..]));
    assert_eq!((find("spec.md").1, &find("spec.md").4[..]), (0o644, &b"# Spec\r\n"[..]), "docs untouched");
    assert_eq!(&find("clavren.env.example").4[..], b"A=1\n");
}

#[test]
fn two_archives_of_the_same_members_are_identical() {
    let mut first = Vec::new();
    let mut second = Vec::new();
    archive::write(&mut first, "top", sample_members(), 7).unwrap();
    let mut reversed = sample_members();
    reversed.reverse();
    archive::write(&mut second, "top", reversed, 7).unwrap();
    assert_eq!(first, second);
}

#[test]
fn the_checksum_line_names_the_bare_file() {
    let folder = tempfile::tempdir().unwrap();
    let bundle = folder.path().join("clavren-1.2.3-aarch64-linux.tar.gz");
    std::fs::write(&bundle, b"bundle").unwrap();
    let line = clavren_sign::release::checksum_line(&bundle).unwrap();
    assert_eq!(line, format!("{}  clavren-1.2.3-aarch64-linux.tar.gz\n", blake3::hash(b"bundle").to_hex()));
}

/// A change to a ready repository that should be refused.
type Break = fn(&mut Found);

fn ready() -> Found {
    Found {
        dirty: Vec::new(),
        workspace_version: "1.2.3".into(),
        dashboard_version: Some("1.2.3".into()),
        changelog_version: Some("1.2.3".into()),
        head: "abc".into(),
        tag_commit: Some("abc".into()),
        zigbuild: true,
        zig: true,
    }
}

#[test]
fn a_ready_repository_has_no_refusal() {
    assert!(refusals(&ready()).is_empty());
}

#[test]
fn each_preflight_problem_is_refused_with_its_reason() {
    let cases: [(Break, &str); 7] = [
        (|f| f.dirty = vec!["src/x.rs".into()], "uncommitted changes: src/x.rs"),
        (|f| f.dashboard_version = Some("1.2.2".into()), "web/admin/package.json says 1.2.2, the workspace 1.2.3"),
        (|f| f.changelog_version = None, "the top CHANGELOG.md version is nothing"),
        (|f| f.tag_commit = None, "there is no tag v1.2.3"),
        (|f| f.tag_commit = Some("def".into()), "the tag v1.2.3 points at def, not at HEAD (abc)"),
        (|f| f.zigbuild = false, "cargo install cargo-zigbuild --locked"),
        (|f| f.zig = false, "CARGO_ZIGBUILD_ZIG_PATH"),
    ];
    for (break_it, reason) in cases {
        let mut found = ready();
        break_it(&mut found);
        let refused = refusals(&found);
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].contains(reason), "{} lacks {reason}", refused[0]);
    }
}

#[test]
fn the_package_version_is_read_from_package_json() {
    let json = std::fs::read_to_string(repository().join("web/admin/package.json")).unwrap();
    assert_eq!(package_version(&json).as_deref(), Some(env!("CARGO_PKG_VERSION")));
    assert_eq!(package_version("{}"), None);
}

const CHANGELOG: &str = "# Changelog\n\n## [Unreleased]\n\n- next\n\n## [1.2.3] — 2027-01-01\n\n### Added\n\n- one\n\n## [1.2.2] — 2026-12-01\n\n- old\n";

#[test]
fn the_notes_are_exactly_one_version_s_section() {
    assert_eq!(changelog_section(CHANGELOG, "1.2.3").as_deref(), Some("### Added\n\n- one"));
    assert_eq!(changelog_section(CHANGELOG, "1.2.2").as_deref(), Some("- old"));
    assert_eq!(changelog_section(CHANGELOG, "9.9.9"), None);
    assert_eq!(changelog_section(CHANGELOG, "1.2").as_deref(), None, "a prefix of a version is no version");
}

#[test]
fn the_top_version_skips_unreleased() {
    assert_eq!(top_version(CHANGELOG), Some("1.2.3"));
}

#[test]
fn release_notes_prints_the_section_of_this_version() {
    let output =
        std::process::Command::new(env!("CARGO_BIN_EXE_xtask")).args(["release-notes", "0.7.0"]).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    assert!(!output.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("## [0.6.0]"));
}
