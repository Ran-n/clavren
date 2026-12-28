/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.295607
+ Revised: 	2026/12/29 00:30:08.549499
*/

//! Which server to ask, and with which token. `login` keeps both in one file, protected by Windows
//! for this Windows account only (DPAPI). Elsewhere, and in tests, they come from the environment.

use std::path::PathBuf;

use clavren_client::store::{FileStore, Protector, SecretStore, StoreError};
use serde::{Deserialize, Serialize};

const SERVER_VAR: &str = "CLAVREN_MCP_SERVER";
const TOKEN_VAR: &str = "CLAVREN_MCP_TOKEN";
/// The folder of the connection file, instead of `.clavren` in the home folder.
const FOLDER_VAR: &str = "CLAVREN_MCP_DIR";

/// Never `Debug`: the token must not reach a log.
#[derive(Clone, Serialize, Deserialize)]
pub struct Connection {
    pub server: String,
    pub token: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ConnectionError {
    #[error(
        "not connected to a Clavren server yet. The user has to run `clavren-mcp login <the server's address>` in a \
         terminal, with an API token made on the Account page of the server's dashboard"
    )]
    Missing,
    #[error("the saved connection can't be read or written ({0}); run `clavren-mcp login` again")]
    Store(String),
    #[error("there is no home folder to keep the connection in; set {FOLDER_VAR}")]
    NoHome,
}

/// The environment's connection when it names one, else the saved one.
pub fn load() -> Result<Connection, ConnectionError> {
    if let (Ok(server), Ok(token)) = (std::env::var(SERVER_VAR), std::env::var(TOKEN_VAR)) {
        return Ok(Connection { server, token });
    }
    if !file()?.exists() {
        return Err(ConnectionError::Missing);
    }
    let saved = store()?.load().map_err(told)?.ok_or(ConnectionError::Missing)?;
    serde_json::from_slice(&saved).map_err(|error| ConnectionError::Store(error.to_string()))
}

pub fn save(connection: &Connection) -> Result<(), ConnectionError> {
    let bytes = serde_json::to_vec(connection).map_err(|error| ConnectionError::Store(error.to_string()))?;
    store()?.save(&bytes).map_err(told)
}

/// Deletes the saved connection; `false` when there was none.
pub fn forget() -> Result<bool, ConnectionError> {
    match std::fs::remove_file(file()?) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(ConnectionError::Store(error.to_string())),
    }
}

/// In the home folder rather than `%APPDATA%`, which Windows shows differently to programs started by
/// a packaged application, such as Claude's: a login made inside one would be missing outside it.
fn file() -> Result<PathBuf, ConnectionError> {
    let folder = match std::env::var_os(FOLDER_VAR) {
        Some(folder) => PathBuf::from(folder),
        None => std::env::home_dir().ok_or(ConnectionError::NoHome)?.join(".clavren"),
    };
    Ok(folder.join("mcp-connection"))
}

fn store() -> Result<FileStore, ConnectionError> {
    Ok(FileStore::new(file()?, protector()))
}

/// The store's own errors speak of a licence, which this isn't.
fn told(error: StoreError) -> ConnectionError {
    ConnectionError::Store(match error {
        StoreError::Io { source, .. } | StoreError::Protect(source) | StoreError::Unprotect(source) => {
            source.to_string()
        }
        StoreError::Corrupt | StoreError::Unreadable(_) | StoreError::ChangedElsewhere => "it is damaged".into(),
    })
}

#[cfg(windows)]
fn protector() -> Box<dyn Protector> {
    Box::new(clavren_client::Dpapi::new("clavren-mcp"))
}

#[cfg(not(windows))]
fn protector() -> Box<dyn Protector> {
    Box::new(NoProtector)
}

/// Where there is no DPAPI nothing is saved, rather than saved for anyone to read.
#[cfg(not(windows))]
struct NoProtector;

#[cfg(not(windows))]
impl NoProtector {
    fn refusal() -> std::io::Error {
        std::io::Error::other(format!("only Windows can protect it; set {SERVER_VAR} and {TOKEN_VAR} instead"))
    }
}

#[cfg(not(windows))]
impl Protector for NoProtector {
    fn protect(&self, _plain: &[u8]) -> Result<Vec<u8>, StoreError> {
        Err(StoreError::Protect(Self::refusal()))
    }

    fn unprotect(&self, _protected: &[u8]) -> Result<Vec<u8>, StoreError> {
        Err(StoreError::Unprotect(Self::refusal()))
    }
}
