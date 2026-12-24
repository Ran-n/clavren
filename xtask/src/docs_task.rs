// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:53.526208
//+ Revised: 	2026/11/22 00:10:53.526208
// -----------------------------------------------------------------------------

//! `cargo xtask check-links` and `cargo xtask check-changelog`: the Markdown checks of
//! `xtask::docs`, over the repository's files, failing with every problem found.

use std::path::{Path, PathBuf};

use xtask::docs::{changelog, links};

/// Every Markdown file at the top of the repository and in `docs/`.
fn markdown_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for folder in [root.to_path_buf(), root.join("docs")] {
        let entries =
            std::fs::read_dir(&folder).map_err(|error| format!("could not list {}: {error}", folder.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "md") {
                files.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
            }
        }
    }
    files.sort();
    Ok(files)
}

/// A linked file's text: empty for a folder or a file that isn't text (an image), `None` when
/// there is nothing there.
fn read_linked(root: &Path, path: &Path) -> Option<String> {
    let full = root.join(path);
    if full.is_dir() {
        return Some(String::new());
    }
    std::fs::read(full).ok().map(|bytes| String::from_utf8(bytes).unwrap_or_default())
}

pub fn check_links(root: &Path) -> Result<(), String> {
    let mut broken = Vec::new();
    let files = markdown_files(root)?;
    for file in &files {
        let text = read_linked(root, file).unwrap_or_default();
        broken.extend(links::check(file, &text, &|path| read_linked(root, path)));
    }
    if broken.is_empty() {
        tracing::info!(target: "xtask::docs", "every link in {} Markdown files resolves", files.len());
        return Ok(());
    }
    let lines: Vec<String> = broken
        .iter()
        .map(|link| format!("{}:{}: {} ({})", link.file.display(), link.line, link.target, link.reason))
        .collect();
    Err(format!("{} broken links:\n  {}", broken.len(), lines.join("\n  ")))
}

pub fn check_changelog(root: &Path) -> Result<(), String> {
    let path = root.join("CHANGELOG.md");
    let text = std::fs::read_to_string(&path).map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let problems = changelog::problems(&text);
    if problems.is_empty() {
        tracing::info!(target: "xtask::docs", "CHANGELOG.md keeps its format");
        return Ok(());
    }
    let lines: Vec<String> = problems.iter().map(|(line, problem)| format!("CHANGELOG.md:{line}: {problem}")).collect();
    Err(format!("{} changelog lines break the format:\n  {}", problems.len(), lines.join("\n  ")))
}
