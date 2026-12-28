/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.434564
+ Revised: 	2026/12/28 15:17:10.434564
*/

//! The CSRF tokens and token hashes of sessions.

use super::*;
use crate::crypto::master_key::MasterKey;

fn keys(byte: u8) -> KeyRing {
    KeyRing::new(MasterKey::from_bytes([byte; 32]))
}

#[test]
fn the_csrf_token_matches_its_own_session_only() {
    let keys = keys(1);
    let token = csrf_token(&keys, "session-a");
    assert!(csrf_matches(&keys, "session-a", &token));
    assert!(!csrf_matches(&keys, "session-b", &token));
    assert!(!csrf_matches(&self::keys(2), "session-a", &token), "another master key");
}

#[test]
fn garbled_csrf_tokens_never_match() {
    let keys = keys(1);
    for provided in ["", "not base64!", "AAAA", &"A".repeat(43)] {
        assert!(!csrf_matches(&keys, "session-a", provided), "{provided:?}");
    }
}

#[test]
fn token_hashes_differ_per_token() {
    assert_ne!(token_hash("a"), token_hash("b"));
    assert_eq!(token_hash("a"), *blake3::hash(b"a").as_bytes());
}
