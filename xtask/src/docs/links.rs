// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:53.204048
//+ Revised: 	2026/11/22 00:10:53.204048
// -----------------------------------------------------------------------------

//! Every relative link, image and anchor in the Markdown files resolves.

use std::path::{Component, Path, PathBuf};

use crate::docs::slug::{anchors, outside_code};

/// One link that leads nowhere: the file it is in, its line, and why.
#[derive(Debug, PartialEq, Eq)]
pub struct Broken {
    pub file: PathBuf,
    pub line: usize,
    pub target: String,
    pub reason: String,
}

/// The targets in one line of Markdown: `[text](target)`, `![alt](target)`, and the `src`,
/// `srcset` and `href` of inline HTML. Inline code is skipped.
pub fn targets(line: &str) -> Vec<String> {
    let text = without_inline_code(line);
    let mut found = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("](") {
        let after = &rest[start + 2..];
        let end = after.find(')').unwrap_or(after.len());
        found.push(after[..end].split_whitespace().next().unwrap_or("").trim_matches(['<', '>']).to_string());
        rest = &after[end..];
    }
    for attribute in ["src=\"", "srcset=\"", "href=\""] {
        let mut rest = text.as_str();
        while let Some(start) = rest.find(attribute) {
            let after = &rest[start + attribute.len()..];
            let end = after.find('"').unwrap_or(after.len());
            found.push(after[..end].to_string());
            rest = &after[end..];
        }
    }
    found.retain(|target| !target.is_empty());
    found
}

fn without_inline_code(line: &str) -> String {
    line.split('`').enumerate().filter(|(index, _)| index % 2 == 0).map(|(_, part)| part).collect::<Vec<_>>().join("")
}

fn is_external(target: &str) -> bool {
    ["http://", "https://", "mailto:", "data:"].iter().any(|scheme| target.starts_with(scheme))
}

/// The broken links of one file, given a way to read the others (by path) for their anchors.
pub fn check(file: &Path, text: &str, read: &dyn Fn(&Path) -> Option<String>) -> Vec<Broken> {
    let mut broken = Vec::new();
    for (index, line) in outside_code(text) {
        for target in targets(line).into_iter().filter(|target| !is_external(target)) {
            if let Some(reason) = problem(file, text, &target, read) {
                broken.push(Broken { file: file.to_path_buf(), line: index + 1, target, reason });
            }
        }
    }
    broken
}

fn problem(file: &Path, text: &str, target: &str, read: &dyn Fn(&Path) -> Option<String>) -> Option<String> {
    let (path, anchor) = target.split_once('#').map_or((target, None), |(path, anchor)| (path, Some(anchor)));
    let linked = if path.is_empty() {
        file.to_path_buf()
    } else {
        normalise(&file.parent().unwrap_or(Path::new("")).join(path))
    };
    let content = if path.is_empty() { Some(text.to_string()) } else { read(&linked) };
    let Some(content) = content else { return Some(format!("{} doesn't exist", linked.display())) };
    let anchor = anchor.filter(|anchor| !anchor.is_empty() && linked.extension().is_some_and(|ext| ext == "md"))?;
    if anchors(&content).iter().any(|known| known == anchor) {
        None
    } else {
        Some(format!("{} has no heading #{anchor}", linked.display()))
    }
}

/// `a/b/../c` → `a/c`, without touching the disk.
fn normalise(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}
