// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.470611
//+ Revised: 	2026/11/22 00:10:52.470611
// -----------------------------------------------------------------------------

//! Release secret keys: one line of hex (32 bytes), so a key fits in a password manager and can be
//! piped in. A key read from `-` comes from a prompt that doesn't echo (in a terminal) or from
//! standard input (a decrypted key piped in), so it never has to rest in a plain file.

use std::fs::OpenOptions;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

use ed25519_dalek::SigningKey;
use zeroize::Zeroizing;

use crate::hex;
use crate::keys::PublicKey;

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("{0} already exists; a key file is never overwritten")]
    Exists(PathBuf),
    #[error("cannot read the secret key from {path}: {source}")]
    Read { path: String, source: io::Error },
    #[error("cannot write {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("the secret key from {0} is not 64 hex characters")]
    NotHex(String),
    #[error("no random bytes for a new key: {0}")]
    Random(String),
}

/// Makes a new key at `path` (never over an existing file; mode 600 on Unix) and returns its
/// public half.
pub fn generate(path: &Path) -> Result<PublicKey, SecretError> {
    let mut seed = Zeroizing::new([0u8; 32]);
    getrandom::fill(seed.as_mut()).map_err(|error| SecretError::Random(error.to_string()))?;
    let key = SigningKey::from_bytes(&seed);
    let mut file = create_new(path)?;
    let text = Zeroizing::new(format!("{}\n", hex::encode(seed.as_ref())));
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|source| SecretError::Write { path: path.into(), source })?;
    Ok(public_of(&key))
}

fn create_new(path: &Path) -> Result<std::fs::File, SecretError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map_err(|source| match source.kind() {
        io::ErrorKind::AlreadyExists => SecretError::Exists(path.into()),
        _ => SecretError::Write { path: path.into(), source },
    })
}

/// Reads a key from a file, or from `-` (prompt or standard input).
pub fn read(from: &str) -> Result<SigningKey, SecretError> {
    let text = if from == "-" { read_stdin()? } else { read_file(from)? };
    parse(&text, from)
}

/// Whitespace around the key is ignored, so a trailing newline from a pipe never breaks it.
pub fn parse(text: &str, from: &str) -> Result<SigningKey, SecretError> {
    let bytes = Zeroizing::new(hex::decode::<32>(text.trim()).ok_or_else(|| SecretError::NotHex(from.to_string()))?);
    Ok(SigningKey::from_bytes(&bytes))
}

/// The public half; an Ed25519 signing key always has one.
pub fn public_of(key: &SigningKey) -> PublicKey {
    PublicKey::from_verifying_key(key.verifying_key())
}

fn read_file(path: &str) -> Result<Zeroizing<String>, SecretError> {
    std::fs::read_to_string(path).map(Zeroizing::new).map_err(|source| SecretError::Read { path: path.into(), source })
}

fn read_stdin() -> Result<Zeroizing<String>, SecretError> {
    let failed = |source| SecretError::Read { path: "standard input".into(), source };
    if io::stdin().is_terminal() {
        return rpassword::prompt_password("Release secret key (hex): ").map(Zeroizing::new).map_err(failed);
    }
    let mut text = Zeroizing::new(String::new());
    io::stdin().read_to_string(&mut text).map_err(failed)?;
    Ok(text)
}
