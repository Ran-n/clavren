// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:54.487902
//+ Revised: 	2026/11/22 00:10:54.487902
// -----------------------------------------------------------------------------

//! `cargo xtask release` and `cargo xtask release-notes <version>`: gathers what the release steps
//! in `xtask::release` need from git, the machine and the build, and runs them in order.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use clavren_sign::{asset, keys, release as signing, secret};
use xtask::release::archive::{self, Member};
use xtask::release::build::{self, BINARIES, TARGET, TARGET_FOLDER};
use xtask::release::{notes, preflight, scan};

use crate::{dashboard, git, process};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What goes in the bundle beside the binaries, taken from the commit.
const BUNDLED: [&str; 5] = ["deploy", "docs", "LICENSE", "README.md", "CHANGELOG.md"];

/// Builds, checks and packs the release into `target/dist/`, and signs it when
/// `CLAVREN_RELEASE_KEY` names the key (`-` reads it from standard input).
pub fn release(root: &Path) -> Result<(), String> {
    let refusals = preflight::refusals(&found(root)?);
    if !refusals.is_empty() {
        return Err(format!("not releasing:\n  - {}", refusals.join("\n  - ")));
    }
    dashboard::build(&root.join("web/admin"))?;
    let home = home()?;
    cross_build(root, &home)?;
    for binary in BINARIES {
        check_clean(&binary_path(root, binary), &home)?;
    }
    let bundle = pack(root)?;
    sign_if_keyed(&bundle)?;
    tracing::info!(target: "xtask::release", "the release is in {}", bundle.parent().unwrap_or(root).display());
    Ok(())
}

/// Prints a version's section of the changelog, the release's notes.
pub fn print_notes(root: &Path, version: Option<&str>) -> Result<(), String> {
    let version = version.ok_or("usage: cargo xtask release-notes <version>")?;
    let changelog = read_text(&root.join("CHANGELOG.md"))?;
    let section = notes::changelog_section(&changelog, version)
        .ok_or_else(|| format!("CHANGELOG.md has no section for {version}"))?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "{section}").map_err(|error| format!("could not write the notes: {error}"))
}

fn found(root: &Path) -> Result<preflight::Found, String> {
    Ok(preflight::Found {
        dirty: git::dirty(root)?,
        workspace_version: VERSION.to_string(),
        dashboard_version: preflight::package_version(&read_text(&root.join("web/admin/package.json"))?),
        changelog_version: notes::top_version(&read_text(&root.join("CHANGELOG.md"))?).map(str::to_string),
        head: git::text(root, &["rev-parse", "HEAD"])?,
        tag_commit: git::tag_commit(root, &format!("v{VERSION}")),
        zigbuild: runs(Command::new(process::cargo()).args(["zigbuild", "--version"])),
        zig: zig_found(),
    })
}

/// cargo-zigbuild's own order: `CARGO_ZIGBUILD_ZIG_PATH`, then `zig`, then Python's `ziglang`.
fn zig_found() -> bool {
    std::env::var_os("CARGO_ZIGBUILD_ZIG_PATH").is_some_and(|path| Path::new(&path).is_file())
        || runs(Command::new("zig").arg("version"))
        || runs(Command::new("python").args(["-m", "ziglang", "version"]))
}

fn runs(command: &mut Command) -> bool {
    command.stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|status| status.success())
}

/// The build machine's home folder and account name, both of which must stay out of the binaries.
struct Home {
    folder: String,
    user: String,
}

fn home() -> Result<Home, String> {
    let folder = std::env::home_dir().ok_or("the home folder isn't known")?.to_string_lossy().into_owned();
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .map_err(|_| "the account name isn't known (USERNAME / USER)")?;
    Ok(Home { folder, user })
}

fn cross_build(root: &Path, home: &Home) -> Result<(), String> {
    let repo = git::text(root, &["rev-parse", "--show-toplevel"])?;
    let mut command = Command::new(process::cargo());
    command.current_dir(root).args(["zigbuild", "--release", "--target", TARGET, "-p", "clavren-server"]);
    for binary in BINARIES {
        command.args(["--bin", binary]);
    }
    command
        .env("CARGO_ENCODED_RUSTFLAGS", build::encoded(&build::remap_flags(&home.folder, &repo)))
        .env_remove("RUSTFLAGS");
    tracing::info!(target: "xtask::release", "cross-building for {TARGET}");
    process::run(command, "cargo zigbuild --release")
}

fn binary_path(root: &Path, binary: &str) -> PathBuf {
    root.join("target").join(TARGET_FOLDER).join("release").join(binary)
}

fn check_clean(path: &Path, home: &Home) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let found = scan::find_home_paths(&bytes, &home.folder, &home.user);
    match found.first() {
        None => Ok(()),
        Some(first) => Err(format!(
            "{} still names the home folder or the account {} time(s), first at byte {first}: the remap missed a folder",
            path.display(),
            found.len()
        )),
    }
}

/// Writes the bundle and its `.b3` into `target/dist/`, and returns the bundle's path.
fn pack(root: &Path) -> Result<PathBuf, String> {
    let mut members = Vec::new();
    for binary in BINARIES {
        let path = binary_path(root, binary);
        let bytes = std::fs::read(&path).map_err(|error| format!("could not read {}: {error}", path.display()))?;
        members.push(Member { path: format!("bin/{binary}"), bytes });
    }
    for path in git::committed_files(root, &BUNDLED)? {
        members.push(Member { bytes: git::committed(root, &path)?, path });
    }
    let dist = root.join("target/dist");
    std::fs::create_dir_all(&dist).map_err(|error| format!("could not create {}: {error}", dist.display()))?;
    let name = asset::bundle_name(VERSION);
    let bundle = dist.join(&name);
    let top = name.trim_end_matches(".tar.gz");
    let file =
        std::fs::File::create(&bundle).map_err(|error| format!("could not create {}: {error}", bundle.display()))?;
    archive::write(std::io::BufWriter::new(file), top, members, git::commit_date(root)?)
        .map_err(|error| format!("could not write {}: {error}", bundle.display()))?;
    let checksum = bundle.with_file_name(asset::checksum_name(&name));
    let line = signing::checksum_line(&bundle).map_err(|error| error.to_string())?;
    std::fs::write(&checksum, line).map_err(|error| format!("could not write {}: {error}", checksum.display()))?;
    tracing::info!(target: "xtask::release", "packed {name} and its checksum");
    Ok(bundle)
}

fn sign_if_keyed(bundle: &Path) -> Result<(), String> {
    let Ok(from) = std::env::var("CLAVREN_RELEASE_KEY") else {
        tracing::warn!(
            target: "xtask::release",
            "CLAVREN_RELEASE_KEY isn't set, so the bundle is unsigned: sign it as docs/development.md § Building a release says"
        );
        return Ok(());
    };
    let key = secret::read(&from).map_err(|error| error.to_string())?;
    signing::sign(&key, bundle, VERSION).map_err(|error| error.to_string())?;
    let trusted = keys::built_in().map_err(|error| error.to_string())?;
    let signer = signing::verify(bundle, VERSION, &trusted).map_err(|error| error.to_string())?;
    tracing::info!(target: "xtask::release", "signed and verified with the release key {}", signer.to_minisign());
    Ok(())
}

fn read_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("could not read {}: {error}", path.display()))
}
