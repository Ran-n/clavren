// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:54.580075
//+ Revised: 	2026/11/22 00:10:54.580075
// -----------------------------------------------------------------------------

//! The Markdown checks: links and anchors resolve, the changelog keeps its format, and both hold
//! for the repository itself.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::docs::changelog::problems;
use xtask::docs::links::check;
use xtask::docs::slug::{anchors, slug};

fn files(pairs: &[(&str, &str)]) -> HashMap<PathBuf, String> {
    pairs.iter().map(|(path, text)| (PathBuf::from(path), (*text).to_string())).collect()
}

fn broken_in(all: &HashMap<PathBuf, String>, file: &str) -> Vec<(usize, String)> {
    let text = &all[Path::new(file)];
    check(Path::new(file), text, &|path| all.get(path).cloned())
        .into_iter()
        .map(|link| (link.line, link.target))
        .collect()
}

#[test]
fn headings_become_the_anchors_the_forges_make() {
    assert_eq!(slug("Why Clavren?"), "why-clavren");
    assert_eq!(slug("Run `cargo xtask release` once"), "run-cargo-xtask-release-once");
    assert_eq!(slug("A [linked](x.md) heading"), "a-linked-heading");
    assert_eq!(slug("Licence applications (2026)"), "licence-applications-2026");
    assert_eq!(anchors("# Notes\n## Notes\n## Notes\n<a id=\"here\"></a>"), ["notes", "notes-1", "notes-2", "here"]);
}

#[test]
fn links_to_files_and_anchors_that_exist_pass() {
    let all = files(&[
        (
            "README.md",
            "# Clavren\n\nSee [the guide](docs/guide.md#set-up), [below](#clavren) and ![logo](docs/img/logo.png).\n<img src=\"docs/img/logo.png\">\n[site](https://example.com)",
        ),
        ("docs/guide.md", "# Guide\n\n## Set up\n\n[back](../README.md)"),
        ("docs/img/logo.png", ""),
    ]);
    assert_eq!(broken_in(&all, "README.md"), []);
    assert_eq!(broken_in(&all, "docs/guide.md"), []);
}

#[test]
fn a_planted_broken_link_fails_with_its_line() {
    let all = files(&[
        ("README.md", "# Clavren\n\nok\n[gone](docs/missing.md) and [no anchor](#nowhere)\n"),
        ("docs/x.md", ""),
    ]);
    assert_eq!(broken_in(&all, "README.md"), [(4, "docs/missing.md".to_string()), (4, "#nowhere".to_string())]);
}

#[test]
fn links_in_code_are_not_links() {
    let all = files(&[("README.md", "# A\n\n```md\n[gone](missing.md)\n```\n\nRun `[x](missing.md)` literally.\n")]);
    assert_eq!(broken_in(&all, "README.md"), []);
}

const GOOD: &str = "# Changelog\n\nSentence. Another.\n\n## [Unreleased]\n\n- Added one thing. With two sentences\n\n## [1.2.3] — 2027-01-01\n\n### Fixed\n\n- Fixed it\n";

#[test]
fn a_changelog_in_the_standard_form_passes() {
    assert_eq!(problems(GOOD), []);
}

#[test]
fn a_bullet_ending_in_a_full_stop_and_a_hyphen_heading_each_fail_with_their_line() {
    let bad = GOOD.replace("- Fixed it", "- Fixed it.").replace("] — 2027", "] - 2027");
    let found = problems(&bad);
    assert_eq!(found.iter().map(|(line, _)| *line).collect::<Vec<_>>(), [9, 13]);
    assert!(found[0].1.contains("## [x.y.z] — YYYY-MM-DD"));
    assert!(found[1].1.contains("full stop"));
}

fn task(name: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xtask")).arg(name).output().unwrap()
}

#[test]
fn the_repository_s_changelog_keeps_its_format() {
    let output = task("check-changelog");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
}
