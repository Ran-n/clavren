// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.606722
//+ Revised: 	2026/11/22 00:10:52.606722
// -----------------------------------------------------------------------------

//! Checking a release as a server does: what is accepted, and each way a release is refused.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod common;

use clavren_sign::hashes;
use clavren_sign::minisign::{Signature, SignatureError, statement};
use clavren_sign::release::{self, ReleaseError};
use common::*;

#[test]
fn a_signed_release_verifies_and_names_its_key() {
    let (_folder, path) = signed_release(1, b"bundle");
    let trusted = [public(1)];
    assert_eq!(release::verify(&path, VERSION, &trusted).unwrap(), &public(1));
}

#[test]
fn either_trusted_key_is_enough_and_a_stranger_is_not() {
    let (_folder, path) = signed_release(2, b"bundle");
    assert!(release::verify(&path, VERSION, &[public(1), public(2)]).is_ok());
    assert_eq!(signature_error(release::verify(&path, VERSION, &[public(1), public(3)])), SignatureError::NotSigned);
}

#[test]
fn another_version_is_refused_before_the_bytes_are_read() {
    let (_folder, path) = signed_release(1, b"bundle");
    let error = signature_error(release::verify(&path, "0.8.1", &[public(1)]));
    assert!(matches!(error, SignatureError::OtherRelease { .. }), "{error:?}");
}

#[test]
fn another_asset_name_is_refused() {
    let (folder, path) = signed_release(1, b"bundle");
    let renamed = folder.path().join("clavren-0.8.0-x86_64-linux.tar.gz");
    std::fs::rename(&path, &renamed).unwrap();
    std::fs::rename(path.with_file_name(format!("{NAME}.minisig")), renamed.with_extension("gz.minisig")).unwrap();
    std::fs::write(renamed.with_extension("gz.b3"), release::checksum_line(&renamed).unwrap()).unwrap();
    let error = signature_error(release::verify(&renamed, VERSION, &[public(1)]));
    assert!(matches!(error, SignatureError::OtherRelease { .. }), "{error:?}");
}

#[test]
fn another_hash_in_the_checksum_file_is_refused() {
    let (_folder, path) = signed_release(1, b"bundle");
    std::fs::write(path.with_file_name(format!("{NAME}.b3")), format!("{}  {NAME}\n", "ab".repeat(32))).unwrap();
    let error = signature_error(release::verify(&path, VERSION, &[public(1)]));
    assert!(matches!(error, SignatureError::OtherRelease { .. }), "{error:?}");
}

#[test]
fn other_bytes_under_the_signed_checksum_are_refused() {
    let (_folder, path) = signed_release(1, b"bundle");
    std::fs::write(&path, b"tampered").unwrap();
    assert!(matches!(release::verify(&path, VERSION, &[public(1)]), Err(ReleaseError::ChecksumMismatch { .. })));
}

#[test]
fn a_right_comment_over_a_signature_of_other_bytes_is_refused_after_hashing() {
    let (_folder, path) = signed_release(1, b"bundle");
    let other = hashes::of_reader(&b"other"[..]).unwrap();
    let real = hashes::of_file(&path).unwrap();
    let forged = Signature::create(&key(1), &other.blake2b, &statement(VERSION, NAME, &real.blake3)).unwrap();
    std::fs::write(path.with_file_name(format!("{NAME}.minisig")), forged.to_text()).unwrap();
    assert_eq!(signature_error(release::verify(&path, VERSION, &[public(1)])), SignatureError::OtherFile);
}

#[test]
fn signing_refuses_a_file_of_another_version() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("clavren-0.7.0-aarch64-linux.tar.gz");
    std::fs::write(&path, b"old").unwrap();
    assert!(matches!(release::sign(&key(1), &path, VERSION), Err(ReleaseError::OtherVersion { .. })));
}

#[test]
fn hash_case_in_the_checksum_file_doesnt_matter() {
    let (_folder, path) = signed_release(1, b"bundle");
    let b3 = path.with_file_name(format!("{NAME}.b3"));
    std::fs::write(&b3, std::fs::read_to_string(&b3).unwrap().to_uppercase()).unwrap();
    assert!(release::verify(&path, VERSION, &[public(1)]).is_ok());
}
