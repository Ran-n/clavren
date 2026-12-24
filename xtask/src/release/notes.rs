// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:54.196635
//+ Revised: 	2026/11/22 00:10:54.196635
// -----------------------------------------------------------------------------

//! A release's notes: its section of `CHANGELOG.md`.

/// The text under `## [<version>]`, up to the next `## ` heading, without the heading and the
/// blank lines around it. `None` when the changelog has no such section.
pub fn changelog_section(text: &str, version: &str) -> Option<String> {
    let heading = format!("## [{version}]");
    let mut lines = text.lines().skip_while(|line| !line.starts_with(&heading));
    lines.next()?;
    let body: Vec<&str> = lines.take_while(|line| !line.starts_with("## ")).collect();
    Some(body.join("\n").trim().to_string())
}

/// The newest released version in the changelog: the first `## [x.y.z]` heading that isn't
/// `## [Unreleased]`.
pub fn top_version(text: &str) -> Option<&str> {
    text.lines()
        .filter_map(|line| line.strip_prefix("## [")?.split(']').next())
        .find(|version| !version.eq_ignore_ascii_case("unreleased"))
}
