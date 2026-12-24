// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:54.386332
//+ Revised: 	2026/11/22 00:10:54.386332
// -----------------------------------------------------------------------------

//! The check that the remap worked: no trace of the build machine's home folder or account name
//! may be left in a binary.

use crate::release::build::slash_forms;

/// The offsets where `bytes` names the home folder (in either slash form) or has the account name
/// as a path component; both compared without regard to ASCII case, as Windows paths are.
pub fn find_home_paths(bytes: &[u8], home: &str, user: &str) -> Vec<usize> {
    let mut needles: Vec<Vec<u8>> = slash_forms(home).into_iter().map(String::into_bytes).collect();
    for (before, after) in [('/', '/'), ('\\', '\\'), ('/', '\\'), ('\\', '/')] {
        needles.push(format!("{before}{user}{after}").into_bytes());
    }
    let mut found: Vec<usize> =
        needles.iter().filter(|needle| needle.len() > 2).flat_map(|needle| positions(bytes, needle)).collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn positions<'a>(haystack: &'a [u8], needle: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    haystack
        .windows(needle.len())
        .enumerate()
        .filter(|(_, window)| window.eq_ignore_ascii_case(needle))
        .map(|(at, _)| at)
}
