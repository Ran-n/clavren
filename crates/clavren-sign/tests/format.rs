// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.823692
//+ Revised: 	2026/11/22 00:10:52.823692
// -----------------------------------------------------------------------------

//! The signature file's format: malformed files are named, nothing outside the signed parts
//! matters, and an independent minisign implementation reads what `clavren-sign` writes.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod common;

use clavren_sign::hashes;
use clavren_sign::minisign::{Signature, SignatureError, statement};
use common::*;
use proptest::prelude::*;

#[test]
fn parts_of_two_genuine_signatures_cant_be_mixed() {
    let (_first, first) = signed_release(1, b"one");
    let (_second, second) = signed_release(1, b"two");
    let one: Vec<String> = signature_text(&first).lines().map(str::to_string).collect();
    let two: Vec<String> = signature_text(&second).lines().map(str::to_string).collect();
    let mixed = format!("{}\n{}\n{}\n{}\n", one[0], one[1], two[2], two[3]);
    let parsed = Signature::parse(&mixed).unwrap();
    assert_eq!(parsed.check_statement(&[public(1)], &parsed.trusted_comment.clone()), Err(SignatureError::NotSigned));
}

#[test]
fn a_trusted_comment_with_a_line_break_is_refused() {
    let hash = [0u8; 64];
    assert_eq!(Signature::create(&key(1), &hash, "one\ntwo"), Err(SignatureError::LineBreak));
    assert_eq!(Signature::create(&key(1), &hash, "one\rtwo"), Err(SignatureError::LineBreak));
}

#[test]
fn crlf_line_ends_and_the_untrusted_comment_change_nothing() {
    let (_folder, path) = signed_release(1, b"bundle");
    let text = signature_text(&path).replace("signature from clavren-sign", "anything at all").replace('\n', "\r\n");
    let parsed = Signature::parse(&text).unwrap();
    assert!(parsed.check_statement(&[public(1)], &parsed.trusted_comment.clone()).is_ok());
}

#[test]
fn a_changed_key_id_is_refused() {
    let (_folder, path) = signed_release(1, b"bundle");
    let mut parsed = Signature::parse(&signature_text(&path)).unwrap();
    parsed.key_id[0] ^= 1;
    assert_eq!(parsed.check_statement(&[public(1)], &parsed.trusted_comment.clone()), Err(SignatureError::NotSigned));
}

#[test]
fn malformed_signature_files_are_named() {
    let (_folder, path) = signed_release(1, b"bundle");
    let good = signature_text(&path);
    let lines: Vec<&str> = good.lines().collect();
    let legacy = {
        use base64::Engine;
        let mut bytes = base64::engine::general_purpose::STANDARD.decode(lines[1]).unwrap();
        bytes[1] = b'd';
        base64::engine::general_purpose::STANDARD.encode(bytes)
    };
    let cases = [
        String::new(),
        format!("{}\n", lines[0]),
        format!("{}\n{}\n", lines[0], lines[1]),
        format!("{}\n{}\n{}\n", lines[0], lines[1], lines[2]),
        format!("comment\n{}\n{}\n{}\n", lines[1], lines[2], lines[3]),
        format!("{}\n!!!\n{}\n{}\n", lines[0], lines[2], lines[3]),
        format!("{}\n{}\nno prefix\n{}\n", lines[0], lines[1], lines[3]),
        format!("{}\nRUQ=\n{}\n{}\n", lines[0], lines[2], lines[3]),
        format!("{}\n{}\n{}\nAAAA\n", lines[0], lines[1], lines[2]),
        format!("{}\n{legacy}\n{}\n{}\n", lines[0], lines[2], lines[3]),
    ];
    for case in cases {
        assert!(matches!(Signature::parse(&case), Err(SignatureError::Unreadable(_))), "{case:?}");
    }
}

/// An independent implementation reads what the tool writes, so anyone can check a download
/// with `minisign -Vm <file> -P <key>`.
#[test]
fn minisign_itself_accepts_the_signature() {
    let (_folder, path) = signed_release(4, b"bundle contents");
    let key = minisign_verify::PublicKey::from_base64(&public(4).to_minisign()).unwrap();
    let signature = minisign_verify::Signature::decode(&signature_text(&path)).unwrap();
    key.verify(&std::fs::read(&path).unwrap(), &signature, false).unwrap();
    assert_eq!(signature.trusted_comment(), statement(VERSION, NAME, &hashes::of_file(&path).unwrap().blake3));
}

proptest! {
    /// Changing any character of either signature line, or of the comment, fails the check.
    #[test]
    fn changing_any_part_fails(line in prop::sample::select(vec![1usize, 2, 3]), at in 0usize..200, by in 1u8..=255) {
        let (_folder, path) = signed_release(1, b"bundle");
        let text = signature_text(&path);
        let mut lines: Vec<Vec<u8>> = text.lines().map(|line| line.as_bytes().to_vec()).collect();
        let target = &mut lines[line];
        let start = if line == 2 { "trusted comment: ".len() } else { 0 };
        let index = start + at % (target.len() - start);
        target[index] = target[index].wrapping_add(by);
        let changed = String::from_utf8_lossy(&lines.join(&b'\n')).to_string();
        let expected = statement(VERSION, NAME, &hashes::of_file(&path).unwrap().blake3);
        let accepted = Signature::parse(&changed).ok().is_some_and(|parsed| {
            parsed.check_statement(&[public(1)], &expected).is_ok_and(|key| {
                parsed.check_file(key, &hashes::of_file(&path).unwrap().blake2b).is_ok()
            })
        });
        prop_assert!(!accepted);
    }
}
