// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:53.918567
//+ Revised: 	2026/11/22 00:10:53.918567
// -----------------------------------------------------------------------------

//! The bundle: one top folder, fixed modes and owner, LF scripts and the commit's date on every
//! member, so two builds of one commit differ only in their binaries.

use std::io::{self, Write};

use flate2::Compression;
use flate2::write::GzEncoder;

/// One file of the bundle, at its path inside the top folder.
pub struct Member {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// 755 for the binaries and the deploy scripts, 644 for everything else.
pub fn mode_of(path: &str) -> u32 {
    let script = path.starts_with("deploy/") && path.ends_with(".sh");
    if path.starts_with("bin/") || script { 0o755 } else { 0o644 }
}

/// Whether a file runs on the Pi as text that needs LF endings: shell scripts, systemd units and
/// the example configuration.
pub fn needs_lf(path: &str) -> bool {
    [".sh", ".service", ".timer", ".path"].iter().any(|end| path.ends_with(end))
        || (path.starts_with("deploy/") && path.ends_with(".example"))
}

/// The bytes with every CRLF made LF.
pub fn to_lf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (at, byte) in bytes.iter().enumerate() {
        let carriage_return_of_crlf = *byte == b'\r' && bytes.get(at + 1) == Some(&b'\n');
        if !carriage_return_of_crlf {
            out.push(*byte);
        }
    }
    out
}

/// Writes the gzip-compressed tar of `members` under `top/`, sorted by path, with `date` (seconds
/// since the epoch) on every entry and owner and group 0.
pub fn write(out: impl Write, top: &str, mut members: Vec<Member>, date: u64) -> io::Result<()> {
    members.sort_by(|a, b| a.path.cmp(&b.path));
    let mut tar = tar::Builder::new(GzEncoder::new(out, Compression::best()));
    append(&mut tar, &format!("{top}/"), &[], 0o755, date)?;
    let mut folders: Vec<String> = Vec::new();
    for member in &members {
        for folder in parents(&member.path) {
            if !folders.contains(&folder) {
                append(&mut tar, &format!("{top}/{folder}"), &[], 0o755, date)?;
                folders.push(folder);
            }
        }
        let bytes = if needs_lf(&member.path) { to_lf(&member.bytes) } else { member.bytes.clone() };
        append(&mut tar, &format!("{top}/{}", member.path), &bytes, mode_of(&member.path), date)?;
    }
    tar.into_inner()?.finish()?.flush()
}

/// `a/b/c.txt` → `a/`, `a/b/`.
fn parents(path: &str) -> Vec<String> {
    let parts: Vec<&str> = path.split('/').collect();
    (1..parts.len()).map(|count| format!("{}/", parts[..count].join("/"))).collect()
}

/// A folder when the path ends in `/`, a regular file otherwise.
fn append<W: Write>(tar: &mut tar::Builder<W>, path: &str, bytes: &[u8], mode: u32, date: u64) -> io::Result<()> {
    let mut header = tar::Header::new_gnu();
    let kind = if path.ends_with('/') { tar::EntryType::Directory } else { tar::EntryType::Regular };
    header.set_entry_type(kind);
    header.set_size(bytes.len() as u64);
    header.set_mode(mode);
    header.set_uid(0);
    header.set_gid(0);
    header.set_mtime(date);
    header.set_cksum();
    tar.append_data(&mut header, path, bytes)
}
