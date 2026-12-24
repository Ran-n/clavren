// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:53.640368
//+ Revised: 	2026/11/22 00:10:53.640368
// -----------------------------------------------------------------------------

//! Asking git about the repository: its state and the committed files, never the work tree's.

use std::path::Path;
use std::process::Command;

/// What a git command printed, or why it failed.
pub fn bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|error| format!("could not start git: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!("`git {}` failed: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim()))
    }
}

/// What a git command printed, as trimmed text.
pub fn text(root: &Path, args: &[&str]) -> Result<String, String> {
    Ok(String::from_utf8_lossy(&bytes(root, args)?).trim().to_string())
}

/// The paths with uncommitted changes, untracked files included.
pub fn dirty(root: &Path) -> Result<Vec<String>, String> {
    Ok(text(root, &["status", "--porcelain"])?.lines().map(|line| line.get(3..).unwrap_or(line).to_string()).collect())
}

/// The commit a tag points at, or `None` when there is no such tag.
pub fn tag_commit(root: &Path, tag: &str) -> Option<String> {
    text(root, &["rev-parse", "--verify", "--quiet", &format!("{tag}^{{commit}}")]).ok()
}

/// The committed files under `paths`, as `HEAD` has them.
pub fn committed_files(root: &Path, paths: &[&str]) -> Result<Vec<String>, String> {
    let mut args = vec!["ls-tree", "-r", "-z", "--name-only", "HEAD", "--"];
    args.extend(paths);
    let listing = bytes(root, &args)?;
    Ok(listing
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect())
}

/// A committed file's bytes, as `HEAD` has them.
pub fn committed(root: &Path, path: &str) -> Result<Vec<u8>, String> {
    bytes(root, &["show", &format!("HEAD:{path}")])
}

/// `HEAD`'s commit date, in seconds since the epoch.
pub fn commit_date(root: &Path) -> Result<u64, String> {
    let date = text(root, &["log", "-1", "--format=%ct", "HEAD"])?;
    date.parse().map_err(|_| format!("git gave {date:?} as the commit date"))
}
