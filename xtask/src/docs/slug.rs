// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:53.371644
//+ Revised: 	2026/11/22 00:10:53.371644
// -----------------------------------------------------------------------------

//! Headings as GitHub, GitLab and Codeberg turn them into anchors.

/// The anchor of one heading text: lower case, markup and punctuation dropped (letters, digits,
/// `-` and `_` kept), spaces made `-`.
pub fn slug(heading: &str) -> String {
    let plain = strip_markup(heading);
    plain
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// Link text instead of `[text](target)`, without backquotes, emphasis or inline HTML tags.
fn strip_markup(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(['[', '<']) {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        if let Some(stripped) = tail.strip_prefix('<') {
            rest = stripped.find('>').map_or(stripped, |end| &stripped[end + 1..]);
        } else if let Some((label, after)) = link_label(tail) {
            out.push_str(label);
            rest = after;
        } else {
            out.push('[');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out.replace(['`', '*'], "")
}

/// `[label](…)` → the label and what follows the link.
fn link_label(text: &str) -> Option<(&str, &str)> {
    let close = text.find("](")?;
    let end = text[close..].find(')')? + close;
    Some((&text[1..close], &text[end + 1..]))
}

/// The anchors of every heading in a document, numbered `-1`, `-2` … when a heading repeats, plus
/// explicit `<a id="…">` / `<a name="…">` targets.
pub fn anchors(markdown: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (_, line) in outside_code(markdown) {
        if let Some(heading) = heading_text(line) {
            let base = slug(heading);
            let repeats = found.iter().filter(|anchor| **anchor == base || is_numbered(anchor, &base)).count();
            found.push(if repeats == 0 { base } else { format!("{base}-{repeats}") });
        }
        found.extend(explicit_anchors(line));
    }
    found
}

fn is_numbered(anchor: &str, base: &str) -> bool {
    anchor
        .strip_prefix(base)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn heading_text(line: &str) -> Option<&str> {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    line[hashes..].strip_prefix(' ').map(|text| text.trim_end_matches('#').trim())
}

fn explicit_anchors(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    for attribute in ["<a id=\"", "<a name=\""] {
        let mut rest = line;
        while let Some(start) = rest.find(attribute) {
            let after = &rest[start + attribute.len()..];
            if let Some(end) = after.find('"') {
                found.push(after[..end].to_string());
            }
            rest = after;
        }
    }
    found
}

/// The lines that aren't inside a fenced code block, with their index in the file.
pub fn outside_code(markdown: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut fenced = false;
    markdown.lines().enumerate().filter(move |(_, line)| {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            return false;
        }
        !fenced
    })
}
