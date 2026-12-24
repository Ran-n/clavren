// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.315051
//+ Revised: 	2026/11/22 00:10:52.315051
// -----------------------------------------------------------------------------

//! A signature file in minisign's prehashed format, whose trusted comment is the release
//! statement:
//!
//! ```text
//! untrusted comment: signature from clavren-sign
//! <base64 of "ED" + key ID + Ed25519 signature over the file's BLAKE2b-512 hash>
//! trusted comment: clavren-release-v2 version:<version> file:<asset> blake3:<hash>
//! <base64 of the Ed25519 signature over the first signature's 64 bytes + the trusted comment>
//! ```
//!
//! Signing the version and name as well as the hash means a genuine older bundle can't be served
//! as the offered one. Only the prehashed mode (`ED`) is written or read.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature as Ed25519, Signer, SigningKey};

use crate::keys::PublicKey;

pub const UNTRUSTED_COMMENT: &str = "untrusted comment: signature from clavren-sign";
const TRUSTED_PREFIX: &str = "trusted comment: ";
const UNTRUSTED_PREFIX: &str = "untrusted comment:";
/// minisign's tag for a signature over the file's BLAKE2b-512 hash.
const PREHASHED: &[u8; 2] = b"ED";
const LEGACY: &[u8; 2] = b"Ed";

/// What a release's signature vouches for, one line.
pub fn statement(version: &str, asset: &str, blake3_hex: &str) -> String {
    format!("clavren-release-v2 version:{version} file:{asset} blake3:{}", blake3_hex.to_ascii_lowercase())
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SignatureError {
    #[error("the signature file can't be read: {0}")]
    Unreadable(&'static str),
    #[error("the signature isn't by a Clavren release key")]
    NotSigned,
    #[error("the signature is for \"{found}\", not \"{expected}\"")]
    OtherRelease { expected: String, found: String },
    #[error("the file isn't the one that was signed")]
    OtherFile,
    #[error("a trusted comment can't contain a line break")]
    LineBreak,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub key_id: [u8; 8],
    pub file_signature: [u8; 64],
    pub trusted_comment: String,
    pub global_signature: [u8; 64],
}

impl Signature {
    /// Signs a file, given its BLAKE2b-512 hash, with `comment` as the trusted comment.
    pub fn create(key: &SigningKey, blake2b: &[u8; 64], comment: &str) -> Result<Self, SignatureError> {
        if comment.contains(['\n', '\r']) {
            return Err(SignatureError::LineBreak);
        }
        let file_signature = key.sign(blake2b).to_bytes();
        let global_signature = key.sign(&global_message(&file_signature, comment)).to_bytes();
        let key_id = PublicKey::from_verifying_key(key.verifying_key()).id();
        Ok(Self { key_id, file_signature, trusted_comment: comment.to_string(), global_signature })
    }

    pub fn to_text(&self) -> String {
        let mut first = Vec::with_capacity(74);
        first.extend_from_slice(PREHASHED);
        first.extend_from_slice(&self.key_id);
        first.extend_from_slice(&self.file_signature);
        format!(
            "{UNTRUSTED_COMMENT}\n{}\n{TRUSTED_PREFIX}{}\n{}\n",
            STANDARD.encode(first),
            self.trusted_comment,
            STANDARD.encode(self.global_signature)
        )
    }

    /// Reads the four lines; `\n` or `\r\n` line ends.
    pub fn parse(text: &str) -> Result<Self, SignatureError> {
        let mut lines = text.lines();
        let mut next = |what| lines.next().ok_or(SignatureError::Unreadable(what));
        if !next("it is empty")?.starts_with(UNTRUSTED_PREFIX) {
            return Err(SignatureError::Unreadable("the first line isn't an untrusted comment"));
        }
        let first = decode_line(next("the signature line is missing")?)?;
        let comment = next("the trusted comment is missing")?
            .strip_prefix(TRUSTED_PREFIX)
            .ok_or(SignatureError::Unreadable("the third line isn't a trusted comment"))?;
        let global = decode_line(next("the second signature is missing")?)?;
        let (key_id, file_signature) = split_first(&first)?;
        let global_signature =
            global.try_into().map_err(|_| SignatureError::Unreadable("the second signature has the wrong length"))?;
        Ok(Self { key_id, file_signature, trusted_comment: comment.to_string(), global_signature })
    }

    /// The check made before a download: the trusted comment is signed by one of `keys` (the one
    /// whose ID the signature names) and is exactly `expected`. Returns that key.
    pub fn check_statement<'k>(&self, keys: &'k [PublicKey], expected: &str) -> Result<&'k PublicKey, SignatureError> {
        let message = global_message(&self.file_signature, &self.trusted_comment);
        let signature = Ed25519::from_bytes(&self.global_signature);
        let key = keys
            .iter()
            .find(|key| key.id() == self.key_id && key.verifying_key().verify_strict(&message, &signature).is_ok())
            .ok_or(SignatureError::NotSigned)?;
        if self.trusted_comment != expected {
            return Err(SignatureError::OtherRelease {
                expected: expected.to_string(),
                found: self.trusted_comment.clone(),
            });
        }
        Ok(key)
    }

    /// The check made after a download: the first signature covers these bytes' BLAKE2b-512 hash.
    pub fn check_file(&self, key: &PublicKey, blake2b: &[u8; 64]) -> Result<(), SignatureError> {
        let signature = Ed25519::from_bytes(&self.file_signature);
        key.verifying_key().verify_strict(blake2b, &signature).map_err(|_| SignatureError::OtherFile)
    }
}

fn global_message(file_signature: &[u8; 64], comment: &str) -> Vec<u8> {
    [file_signature.as_slice(), comment.as_bytes()].concat()
}

fn decode_line(line: &str) -> Result<Vec<u8>, SignatureError> {
    STANDARD.decode(line.trim()).map_err(|_| SignatureError::Unreadable("a signature line isn't base64"))
}

fn split_first(bytes: &[u8]) -> Result<([u8; 8], [u8; 64]), SignatureError> {
    if bytes.len() != 74 {
        return Err(SignatureError::Unreadable("the signature line has the wrong length"));
    }
    match &bytes[..2] {
        tag if tag == PREHASHED => {}
        tag if tag == LEGACY => {
            return Err(SignatureError::Unreadable("it is in minisign's legacy mode, not prehashed"));
        }
        _ => return Err(SignatureError::Unreadable("the signature line has an unknown algorithm")),
    }
    let mut key_id = [0u8; 8];
    key_id.copy_from_slice(&bytes[2..10]);
    let mut signature = [0u8; 64];
    signature.copy_from_slice(&bytes[10..]);
    Ok((key_id, signature))
}
