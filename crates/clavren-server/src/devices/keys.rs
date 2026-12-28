/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.578790
+ Revised: 	2026/12/28 15:17:10.578790
*/

//! The public half of a device's key: checked strictly when pairing, and what verifies the device's
//! signatures from then on. Two kinds are taken, `es256` (what Android's Keystore makes) and `rs256`
//! (what Windows Hello makes).
//!
//! A key arrives as DER SubjectPublicKeyInfo. DER has one spelling for each value, so for these two
//! kinds everything but the key's own numbers is fixed: comparing with that spelling is the whole
//! parser, and nothing else gets through (another curve or size, a compressed point, extra bytes).

use ring::agreement;
use ring::rand::SystemRandom;
use ring::signature::{self, UnparsedPublicKey, VerificationAlgorithm};
use serde::Deserialize;

/// SEQUENCE { SEQUENCE { id-ecPublicKey, prime256v1 }, BIT STRING …: an uncompressed point follows.
const P256_HEAD: &[u8] = &[
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce,
    0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];
/// `04`, x and y.
const P256_POINT: usize = 65;

/// SEQUENCE { SEQUENCE { rsaEncryption, NULL }, BIT STRING …: an RSAPublicKey follows.
const RSA_HEAD: &[u8] = &[
    0x30, 0x82, 0x01, 0x22, 0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05, 0x00,
    0x03, 0x82, 0x01, 0x0f, 0x00,
];
/// The RSAPublicKey's own start: SEQUENCE { INTEGER of 257 bytes, the first a zero sign byte.
const RSA_MODULUS_HEAD: &[u8] = &[0x30, 0x82, 0x01, 0x0a, 0x02, 0x82, 0x01, 0x01, 0x00];
const RSA_MODULUS: usize = 256;
/// INTEGER 65537, the only exponent Windows Hello (and nearly everyone else) uses.
const RSA_EXPONENT: &[u8] = &[0x02, 0x03, 0x01, 0x00, 0x01];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Algorithm {
    /// ECDSA on P-256 with SHA-256, the signature in DER.
    Es256,
    /// RSA 2048 with SHA-256, PKCS#1 v1.5.
    Rs256,
}

/// A public key of one of the two kinds, in DER SubjectPublicKeyInfo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceKey {
    algorithm: Algorithm,
    spki: Vec<u8>,
}

impl DeviceKey {
    /// `None` when `spki` is not exactly one of the two kinds of key.
    pub fn parse(spki: &[u8]) -> Option<Self> {
        let algorithm = if spki.strip_prefix(P256_HEAD).is_some_and(is_p256_point) {
            Algorithm::Es256
        } else if spki.strip_prefix(RSA_HEAD).is_some_and(is_rsa_2048_key) {
            Algorithm::Rs256
        } else {
            return None;
        };
        Some(Self { algorithm, spki: spki.to_vec() })
    }

    /// The kind of key it is; the key itself says, so it isn't stored apart.
    pub fn algorithm(&self) -> Algorithm {
        self.algorithm
    }

    pub fn as_spki(&self) -> &[u8] {
        &self.spki
    }

    /// Whether `signature` is this key's, over `message`.
    pub fn verifies(&self, message: &[u8], signature: &[u8]) -> bool {
        let (algorithm, head): (&'static dyn VerificationAlgorithm, _) = match self.algorithm {
            Algorithm::Es256 => (&signature::ECDSA_P256_SHA256_ASN1, P256_HEAD),
            Algorithm::Rs256 => (&signature::RSA_PKCS1_2048_8192_SHA256, RSA_HEAD),
        };
        UnparsedPublicKey::new(algorithm, &self.spki[head.len()..]).verify(message, signature).is_ok()
    }
}

/// An uncompressed point that is on the curve. ring checks that only as it uses a point, so this
/// has it agree on a secret with a throwaway key, and drops the secret.
fn is_p256_point(point: &[u8]) -> bool {
    if point.len() != P256_POINT {
        return false;
    }
    agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &SystemRandom::new())
        .and_then(|throwaway| {
            let point = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, point);
            agreement::agree_ephemeral(throwaway, &point, |_secret| ())
        })
        .is_ok()
}

/// A modulus of exactly 2048 bits, odd as any product of two large primes, and the usual exponent.
fn is_rsa_2048_key(key: &[u8]) -> bool {
    let modulus = key.strip_prefix(RSA_MODULUS_HEAD).and_then(|rest| rest.strip_suffix(RSA_EXPONENT));
    modulus.is_some_and(|modulus| {
        modulus.len() == RSA_MODULUS
            && modulus.first().is_some_and(|first| first & 0x80 != 0)
            && modulus.last().is_some_and(|last| last & 1 == 1)
    })
}

#[cfg(test)]
mod tests;
