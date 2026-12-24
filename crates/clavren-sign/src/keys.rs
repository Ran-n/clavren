// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.081150
//+ Revised: 	2026/11/22 00:10:52.081150
// -----------------------------------------------------------------------------

//! Release public keys: the two every installed Clavren trusts, and the minisign form they are
//! published in.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::VerifyingKey;

use crate::hex;

/// The release public keys, hex. The first signs every release; the second is a backup whose
/// secret is kept apart and used only to replace a lost or stolen first key. The same two are in
/// `deploy/clavren-release-verify.sh` and the README (tests compare them).
pub const RELEASE_KEYS: [&str; 2] = [
    "cefdf2f12ce77a1d4f8af4b7c3d2b4b89ecc9de56e19459a6dbbdd1bc6b668b7",
    "8fe89da12f15dbc2c23969d4aa215584d97f23be6b3c7457bd78407fdf24b8f8",
];

/// minisign's algorithm tag for a public key and a prehashed signature.
pub const KEY_TAG: &[u8; 2] = b"Ed";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KeyError {
    #[error("the key is not 64 hex characters")]
    NotHex,
    #[error("the key is not in minisign's form (base64 of \"Ed\", an 8-byte key ID and the 32-byte key)")]
    NotMinisign,
    #[error("the key's ID doesn't match the key")]
    WrongId,
    #[error("the bytes are not an Ed25519 public key")]
    NotEd25519,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey {
    key: VerifyingKey,
}

impl PublicKey {
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, KeyError> {
        // a weak (small-order) key would let anyone forge signatures for it
        match VerifyingKey::from_bytes(bytes) {
            Ok(key) if !key.is_weak() => Ok(Self { key }),
            _ => Err(KeyError::NotEd25519),
        }
    }

    pub fn from_verifying_key(key: VerifyingKey) -> Self {
        Self { key }
    }

    pub fn from_hex(text: &str) -> Result<Self, KeyError> {
        Self::from_bytes(&hex::decode::<32>(text.trim()).ok_or(KeyError::NotHex)?)
    }

    /// minisign's form: base64 of `Ed` + key ID + key, 56 characters starting `RW`.
    pub fn from_minisign(text: &str) -> Result<Self, KeyError> {
        let bytes = STANDARD.decode(text.trim()).map_err(|_| KeyError::NotMinisign)?;
        if bytes.len() != 42 || &bytes[..2] != KEY_TAG {
            return Err(KeyError::NotMinisign);
        }
        let mut raw = [0u8; 32];
        raw.copy_from_slice(&bytes[10..]);
        let key = Self::from_bytes(&raw)?;
        if bytes[2..10] != key.id() {
            return Err(KeyError::WrongId);
        }
        Ok(key)
    }

    pub fn verifying_key(&self) -> &VerifyingKey {
        &self.key
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.key.as_bytes())
    }

    pub fn to_minisign(&self) -> String {
        let mut bytes = Vec::with_capacity(42);
        bytes.extend_from_slice(KEY_TAG);
        bytes.extend_from_slice(&self.id());
        bytes.extend_from_slice(self.key.as_bytes());
        STANDARD.encode(bytes)
    }

    /// The first 8 bytes of the key's BLAKE3 hash: always the same for a key, so nothing stores
    /// it. It proves nothing (anyone can copy it); only the signatures do.
    pub fn id(&self) -> [u8; 8] {
        let mut id = [0u8; 8];
        id.copy_from_slice(&blake3::hash(self.key.as_bytes()).as_bytes()[..8]);
        id
    }
}

/// The keys built into this checkout, signing key first.
pub fn built_in() -> Result<Vec<PublicKey>, KeyError> {
    RELEASE_KEYS.iter().map(|key| PublicKey::from_hex(key)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PublicKey {
        let secret = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]);
        PublicKey::from_bytes(secret.verifying_key().as_bytes()).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn the_minisign_form_round_trips() {
        let key = sample();
        let text = key.to_minisign();
        assert_eq!(text.len(), 56);
        assert!(text.starts_with("RW"));
        assert_eq!(PublicKey::from_minisign(&text), Ok(key.clone()));
        assert_eq!(PublicKey::from_hex(&key.to_hex()), Ok(key));
    }

    #[test]
    fn malformed_keys_are_named() {
        let key = sample();
        let mut bytes = STANDARD.decode(key.to_minisign()).unwrap_or_default();
        bytes[3] ^= 1;
        assert_eq!(PublicKey::from_minisign(&STANDARD.encode(&bytes)), Err(KeyError::WrongId));
        assert_eq!(PublicKey::from_minisign("RWQ"), Err(KeyError::NotMinisign));
        assert_eq!(PublicKey::from_minisign(""), Err(KeyError::NotMinisign));
        assert_eq!(PublicKey::from_minisign(&STANDARD.encode([0u8; 42])), Err(KeyError::NotMinisign));
        assert_eq!(PublicKey::from_hex("abc"), Err(KeyError::NotHex));
    }
}
