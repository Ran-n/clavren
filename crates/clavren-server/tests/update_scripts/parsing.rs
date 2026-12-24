// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:51.773947
//+ Revised: 	2026/11/22 00:10:51.773947
// -----------------------------------------------------------------------------

//! `release_parse` in `deploy/clavren-release-verify.sh` reads real answers from each forge,
//! saved under `tests/golden/releases/` (`gh api repos/Ran-n/clavren/releases/latest`, and
//! GitLab's `releases/permalink/latest` fetched with `curl -L`).

use std::process::Command;

use crate::{deploy_dir, needs_tools};

/// The tab-separated release line the library makes from a saved answer.
fn parse(forge: &str, file: &str) -> Vec<String> {
    // like the scripts, the answers can be elsewhere when the binary runs on another machine
    let golden = std::env::var_os("CLAVREN_TEST_GOLDEN_DIR")
        .map_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/releases"), Into::into)
        .join(file);
    let script =
        format!("source '{}'; release_parse {forge} \"$1\"", deploy_dir().join("clavren-release-verify.sh").display());
    let output = Command::new("bash").arg("-c").arg(script).arg("parse").arg(golden).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().trim_end().split('\t').map(str::to_string).collect()
}

#[test]
fn github_s_answer_gives_the_version_page_and_files() {
    needs_tools!();
    let line = parse("github", "github-latest.json");
    assert_eq!(line[0], "0.7.0");
    assert_eq!(line[1], "https://github.com/Ran-n/clavren/releases/tag/v0.7.0");
    assert!(
        line[3].starts_with("https://github.com/") && line[3].ends_with("/clavren-0.7.0-aarch64-linux.tar.gz"),
        "{line:?}"
    );
    assert!(line[4].ends_with(".tar.gz.b3"), "{line:?}");
    assert_eq!(line[5], "-", "0.7.0 was released before signatures");
}

#[test]
fn gitlab_s_answer_gives_the_version_page_and_files() {
    needs_tools!();
    let line = parse("gitlab", "gitlab-latest.json");
    assert_eq!(line[0], "0.7.0");
    assert_eq!(line[1], "https://gitlab.com/Ran-n/clavren/-/releases/v0.7.0");
    assert!(
        line[3].starts_with("https://gitlab.com/") && line[3].ends_with("clavren-0.7.0-aarch64-linux.tar.gz"),
        "{line:?}"
    );
    assert_eq!(line[5], "-");
}
