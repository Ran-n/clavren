// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.718164
//+ Revised: 	2026/11/22 00:10:52.718164
// -----------------------------------------------------------------------------

//! What the signing tests share: fixed keys and a signed release in a temporary folder.

#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)] // a test that fails should panic

use std::path::{Path, PathBuf};

use clavren_sign::keys::PublicKey;
use clavren_sign::minisign::SignatureError;
use clavren_sign::release::{self, ReleaseError};
use clavren_sign::secret;
use ed25519_dalek::SigningKey;
use tempfile::TempDir;

pub const VERSION: &str = "0.8.0";
pub const NAME: &str = "clavren-0.8.0-aarch64-linux.tar.gz";

pub fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

pub fn public(seed: u8) -> PublicKey {
    secret::public_of(&key(seed))
}

/// A bundle with its `.b3`, signed by `seed`'s key, in a new folder.
pub fn signed_release(seed: u8, contents: &[u8]) -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(NAME);
    std::fs::write(&path, contents).unwrap();
    std::fs::write(path.with_file_name(format!("{NAME}.b3")), release::checksum_line(&path).unwrap()).unwrap();
    release::sign(&key(seed), &path, VERSION).unwrap();
    (folder, path)
}

pub fn signature_text(path: &Path) -> String {
    std::fs::read_to_string(path.with_file_name(format!("{NAME}.minisig"))).unwrap()
}

pub fn signature_error(result: Result<&PublicKey, ReleaseError>) -> SignatureError {
    match result {
        Err(ReleaseError::Signature { source, .. }) => source,
        other => panic!("expected a signature error, got {other:?}"),
    }
}
