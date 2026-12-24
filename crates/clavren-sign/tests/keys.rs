// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.919171
//+ Revised: 	2026/11/22 00:10:52.919171
// -----------------------------------------------------------------------------

//! Release keys: making one, reading one back, and the two built into this checkout.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

use clavren_sign::keys;
use clavren_sign::secret;

#[test]
fn keygen_round_trips_and_never_overwrites() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("release.key");
    let made = secret::generate(&file).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(secret::public_of(&secret::parse(&format!("  {text}\n\n"), "test").unwrap()), made);
    assert!(matches!(secret::generate(&file), Err(secret::SecretError::Exists(_))));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn a_secret_that_isnt_hex_is_refused() {
    assert!(matches!(secret::parse("not a key", "test"), Err(secret::SecretError::NotHex(_))));
}

#[test]
fn the_built_in_keys_are_valid_and_distinct() {
    let keys = keys::built_in().unwrap();
    assert_eq!(keys.len(), 2);
    assert_ne!(keys[0], keys[1]);
    assert_ne!(keys[0].id(), keys[1].id());
}

/// The keys are written in three places: the signer, the update scripts and the README.
#[test]
fn the_scripts_and_the_readme_publish_the_built_in_keys() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let built_in: Vec<String> = keys::built_in().unwrap().iter().map(keys::PublicKey::to_minisign).collect();
    let script = std::fs::read_to_string(root.join("deploy/clavren-release-verify.sh")).unwrap();
    let listed: Vec<String> = script
        .split("readonly CLAVREN_RELEASE_KEYS=(")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .unwrap()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    assert_eq!(listed, built_in, "deploy/clavren-release-verify.sh");
    let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
    let block = readme.split("signing key first, then the backup").nth(1).unwrap();
    let published: Vec<String> =
        block.lines().filter(|line| line.starts_with("RW")).take(2).map(str::to_string).collect();
    assert_eq!(published, built_in, "README.md");
}
