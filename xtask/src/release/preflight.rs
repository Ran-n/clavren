// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:54.287083
//+ Revised: 	2026/11/22 00:10:54.287083
// -----------------------------------------------------------------------------

//! What must hold before a release is built: a clean tree, one version everywhere, the tag on
//! `HEAD`, and the cross toolchain present.

/// What the task found in the repository and on the machine.
pub struct Found {
    pub dirty: Vec<String>,
    pub workspace_version: String,
    pub dashboard_version: Option<String>,
    pub changelog_version: Option<String>,
    pub head: String,
    pub tag_commit: Option<String>,
    pub zigbuild: bool,
    pub zig: bool,
}

/// Every reason not to build, in the order they are worth fixing; empty when the release may go.
pub fn refusals(found: &Found) -> Vec<String> {
    let mut reasons = Vec::new();
    if !found.dirty.is_empty() {
        reasons.push(format!("the work tree has uncommitted changes: {}", found.dirty.join(", ")));
    }
    reasons.extend(version_refusals(found));
    if !found.zigbuild {
        reasons.push("cargo-zigbuild isn't installed: cargo install cargo-zigbuild --locked".to_string());
    }
    if !found.zig {
        reasons.push(
            "zig isn't found: python -m pip install --user ziglang, then set CARGO_ZIGBUILD_ZIG_PATH to <site-packages>/ziglang/zig.exe"
                .to_string(),
        );
    }
    reasons
}

fn version_refusals(found: &Found) -> Vec<String> {
    let version = &found.workspace_version;
    let mut reasons = Vec::new();
    if found.dashboard_version.as_deref() != Some(version) {
        reasons.push(format!(
            "web/admin/package.json says {}, the workspace {version}",
            shown(found.dashboard_version.as_deref())
        ));
    }
    if found.changelog_version.as_deref() != Some(version) {
        reasons.push(format!(
            "the top CHANGELOG.md version is {}, the workspace {version}",
            shown(found.changelog_version.as_deref())
        ));
    }
    match &found.tag_commit {
        None => reasons.push(format!("there is no tag v{version}: tag the release commit first")),
        Some(commit) if *commit != found.head => {
            reasons.push(format!("the tag v{version} points at {commit}, not at HEAD ({})", found.head));
        }
        Some(_) => {}
    }
    reasons
}

fn shown(version: Option<&str>) -> &str {
    version.unwrap_or("nothing")
}

/// The top-level `"version"` of a `package.json` (the first one in the file).
pub fn package_version(json: &str) -> Option<String> {
    let after = json.split("\"version\"").nth(1)?;
    after.split('"').nth(1).map(str::to_string)
}
