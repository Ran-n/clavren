/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.607742
+ Revised: 	2026/12/28 15:17:10.607742
*/

//! Which keys pair, and that their signatures verify and no others do. The keys in
//! `tests/device_keys` were made with OpenSSL, for these tests only.

use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair, RSA_PKCS1_SHA256, RsaKeyPair};

use super::*;

const ES256: &[u8] = include_bytes!("../../../tests/device_keys/es256.spki");
const RS256: &[u8] = include_bytes!("../../../tests/device_keys/rs256.spki");
const RS256_PRIVATE: &[u8] = include_bytes!("../../../tests/device_keys/rs256-test-key.pk8");

/// A new P-256 key and its public half as a device sends it.
fn p256() -> (EcdsaKeyPair, Vec<u8>) {
    let random = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random).unwrap();
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &random).unwrap();
    let spki = [P256_HEAD, pair.public_key().as_ref()].concat();
    (pair, spki)
}

fn changed(bytes: &[u8], at: usize) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes[at] ^= 1;
    bytes
}

#[test]
fn the_two_kinds_of_key_are_read_as_openssl_writes_them() {
    assert_eq!(DeviceKey::parse(ES256).unwrap().algorithm(), Algorithm::Es256);
    let rsa = DeviceKey::parse(RS256).unwrap();
    assert_eq!((rsa.algorithm(), rsa.as_spki()), (Algorithm::Rs256, RS256));
}

#[test]
fn any_other_key_is_refused() {
    for (what, spki) in [
        ("RSA 1024", &include_bytes!("../../../tests/device_keys/rsa-1024.spki")[..]),
        ("RSA 2047", include_bytes!("../../../tests/device_keys/rsa-2047.spki")),
        ("RSA 3072", include_bytes!("../../../tests/device_keys/rsa-3072.spki")),
        ("exponent 3", include_bytes!("../../../tests/device_keys/rsa-exponent-3.spki")),
        ("P-384", include_bytes!("../../../tests/device_keys/p384.spki")),
        ("secp256k1", include_bytes!("../../../tests/device_keys/secp256k1.spki")),
        ("a compressed point", include_bytes!("../../../tests/device_keys/p256-compressed.spki")),
        ("Ed25519", include_bytes!("../../../tests/device_keys/ed25519.spki")),
        ("a private key", RS256_PRIVATE),
        ("nothing", &[]),
    ] {
        assert_eq!(DeviceKey::parse(spki), None, "{what}");
    }
}

#[test]
fn a_damaged_key_is_refused() {
    assert_eq!(DeviceKey::parse(&changed(ES256, ES256.len() - 1)), None, "a point off the curve");
    let mut infinity = P256_HEAD.to_vec();
    infinity.extend([4; 1]);
    infinity.extend([0; 64]);
    assert_eq!(DeviceKey::parse(&infinity), None, "x and y zero");
    for spki in [ES256, RS256] {
        assert_eq!(DeviceKey::parse(&spki[..spki.len() - 1]), None, "cut short");
        assert_eq!(DeviceKey::parse(&[spki, &[0]].concat()), None, "a byte more");
        for at in 0..24 {
            assert_eq!(DeviceKey::parse(&changed(spki, at)), None, "byte {at} of the head changed");
        }
    }
    let modulus_end = RS256.len() - RSA_EXPONENT.len() - 1;
    assert_eq!(DeviceKey::parse(&changed(RS256, modulus_end)), None, "an even modulus");
}

#[test]
fn an_es256_signature_verifies_for_its_key_and_message_only() {
    let (pair, spki) = p256();
    let key = DeviceKey::parse(&spki).unwrap();
    let signature = pair.sign(&SystemRandom::new(), b"message").unwrap();
    assert!(key.verifies(b"message", signature.as_ref()));
    assert!(!key.verifies(b"another", signature.as_ref()));
    assert!(!key.verifies(b"message", &changed(signature.as_ref(), 20)));
    assert!(!key.verifies(b"message", &[]));
    assert!(!DeviceKey::parse(&p256().1).unwrap().verifies(b"message", signature.as_ref()), "another device");
    assert!(!DeviceKey::parse(RS256).unwrap().verifies(b"message", signature.as_ref()), "another kind");
}

#[test]
fn an_rs256_signature_verifies_for_its_key_and_message_only() {
    let pair = RsaKeyPair::from_pkcs8(RS256_PRIVATE).unwrap();
    let mut signature = vec![0; pair.public().modulus_len()];
    pair.sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), b"message", &mut signature).unwrap();
    let key = DeviceKey::parse(RS256).unwrap();
    assert!(key.verifies(b"message", &signature));
    assert!(!key.verifies(b"another", &signature));
    assert!(!key.verifies(b"message", &changed(&signature, 100)));
    assert!(!DeviceKey::parse(ES256).unwrap().verifies(b"message", &signature), "another kind");
}
