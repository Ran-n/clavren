// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:50.543888
//+ Revised: 	2026/11/22 00:10:50.543888
// -----------------------------------------------------------------------------

//! Architecture: no Rust source file under any crate's `src` is over 220 lines, so the size rule
//! (files about 200 lines) holds across the whole workspace, not just the server.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

use std::fs;
use std::path::{Path, PathBuf};

/// The most lines a source file may have.
const MAX_LINES: usize = 220;

/// The workspace's `crates` folder, found from this crate's manifest folder.
fn crates_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the server crate sits in crates/").to_path_buf()
}

/// Every `.rs` file under `folder`, at any depth.
fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a readable source folder") {
        let path = entry.expect("a readable directory entry").path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// The `src` folder of every crate under `crates`.
fn crate_sources(crates: &Path) -> Vec<PathBuf> {
    let mut sources: Vec<PathBuf> = fs::read_dir(crates)
        .expect("the crates folder")
        .map(|entry| entry.expect("a crate folder").path().join("src"))
        .filter(|src| src.is_dir())
        .collect();
    sources.sort();
    sources
}

#[test]
fn no_source_file_in_any_crate_is_over_220_lines() {
    let crates = crates_folder();
    let mut files = Vec::new();
    for src in crate_sources(&crates) {
        rust_files(&src, &mut files);
    }
    assert!(!files.is_empty(), "no source files found under {}", crates.display());
    let too_long: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let lines = fs::read_to_string(file).expect("a readable source file").lines().count();
            (lines > MAX_LINES).then(|| format!("{} has {lines} lines", file.display()))
        })
        .collect();
    assert!(too_long.is_empty(), "files over {MAX_LINES} lines:\n{}", too_long.join("\n"));
}
