// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.392369
//+ Revised: 	2026/11/22 00:10:52.392369
// -----------------------------------------------------------------------------

//! Signing and checking one release file, as the release steps and the update scripts do it.

use std::io;
use std::path::{Path, PathBuf};

use ed25519_dalek::SigningKey;

use crate::asset;
use crate::hashes::{self, Hashes};
use crate::keys::PublicKey;
use crate::minisign::{Signature, SignatureError, statement};

#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    #[error("{0} has no usable file name")]
    NoName(PathBuf),
    #[error("{name} isn't a file of Clavren {version} (clavren-{version}-…); sign from the tag's checkout")]
    OtherVersion { name: String, version: String },
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot write {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("{0} is not a BLAKE3 checksum line")]
    BadChecksum(PathBuf),
    #[error("{name} doesn't match its checksum file")]
    ChecksumMismatch { name: String },
    #[error("{path}: {source}")]
    Signature { path: PathBuf, source: SignatureError },
}

/// Writes `<asset>.minisig`, signing the asset as `version`.
pub fn sign(key: &SigningKey, asset_path: &Path, version: &str) -> Result<PathBuf, ReleaseError> {
    let name = file_name(asset_path)?;
    if !asset::belongs_to(&name, version) {
        return Err(ReleaseError::OtherVersion { name, version: version.to_string() });
    }
    let hashes = hash(asset_path)?;
    let signature = Signature::create(key, &hashes.blake2b, &statement(version, &name, &hashes.blake3))
        .map_err(|source| ReleaseError::Signature { path: asset_path.into(), source })?;
    let out = asset_path.with_file_name(asset::signature_name(&name));
    std::fs::write(&out, signature.to_text()).map_err(|source| ReleaseError::Write { path: out.clone(), source })?;
    tracing::info!(file = %out.display(), "signed");
    Ok(out)
}

/// Checks an asset as a server does: the `.b3` hash and the `.minisig` statement first, then the
/// bytes against both. Returns the key that signed it.
pub fn verify<'k>(asset_path: &Path, version: &str, keys: &'k [PublicKey]) -> Result<&'k PublicKey, ReleaseError> {
    let name = file_name(asset_path)?;
    let expected_hash = read_checksum(&asset_path.with_file_name(asset::checksum_name(&name)))?;
    let signature_path = asset_path.with_file_name(asset::signature_name(&name));
    let text = std::fs::read_to_string(&signature_path)
        .map_err(|source| ReleaseError::Read { path: signature_path.clone(), source })?;
    let failed = |source| ReleaseError::Signature { path: signature_path.clone(), source };
    let signature = Signature::parse(&text).map_err(failed)?;
    let key = signature.check_statement(keys, &statement(version, &name, &expected_hash)).map_err(failed)?;
    let hashes = hash(asset_path)?;
    if !hashes.blake3.eq_ignore_ascii_case(&expected_hash) {
        return Err(ReleaseError::ChecksumMismatch { name });
    }
    signature.check_file(key, &hashes.blake2b).map_err(failed)?;
    Ok(key)
}

/// The hash of a `.b3` file: the first 64 characters of its first line, hex in either case.
pub fn read_checksum(path: &Path) -> Result<String, ReleaseError> {
    let text = std::fs::read_to_string(path).map_err(|source| ReleaseError::Read { path: path.into(), source })?;
    let hash = text.lines().next().and_then(|line| line.get(..64)).unwrap_or_default();
    if hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(hash.to_ascii_lowercase())
    } else {
        Err(ReleaseError::BadChecksum(path.into()))
    }
}

/// The `.b3` line for a file: `<hash>  <bare name>\n`, the only form the updater accepts.
pub fn checksum_line(asset_path: &Path) -> Result<String, ReleaseError> {
    Ok(format!("{}  {}\n", hash(asset_path)?.blake3, file_name(asset_path)?))
}

fn hash(path: &Path) -> Result<Hashes, ReleaseError> {
    hashes::of_file(path).map_err(|source| ReleaseError::Read { path: path.into(), source })
}

fn file_name(path: &Path) -> Result<String, ReleaseError> {
    path.file_name().and_then(|name| name.to_str()).map(str::to_string).ok_or_else(|| ReleaseError::NoName(path.into()))
}
