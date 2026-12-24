// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:53.099102
//+ Revised: 	2026/11/22 00:10:53.099102
// -----------------------------------------------------------------------------

//! The changelog's format: bullets without a final full stop, and released versions headed
//! `## [x.y.z] — YYYY-MM-DD` (an em dash).

/// Each line that breaks the format: its number and what is wrong.
pub fn problems(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let bullet = line.trim_start().starts_with("- ");
        if bullet && line.trim_end().ends_with('.') {
            found.push((number, "a bullet ends with a full stop".to_string()));
        }
        if let Some(rest) = line.strip_prefix("## [")
            && !rest.starts_with("Unreleased]")
            && !is_dated_heading(rest)
        {
            found.push((number, "a version heading must read `## [x.y.z] — YYYY-MM-DD`".to_string()));
        }
    }
    found
}

/// `x.y.z] — YYYY-MM-DD`.
fn is_dated_heading(rest: &str) -> bool {
    let Some((version, date)) = rest.split_once("] — ") else { return false };
    let numbers: Vec<&str> = version.split('.').collect();
    let version_ok =
        numbers.len() == 3 && numbers.iter().all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let date_ok = date.len() == 10
        && date.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() });
    version_ok && date_ok
}
