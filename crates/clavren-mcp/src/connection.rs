/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.295607
+ Revised: 	2026/12/29 01:12:13.131434
*/

//! Which server to ask, and with which token. `login` keeps both in one file, protected by Windows
//! for this Windows account only (DPAPI). Elsewhere, and in tests, they come from the environment.

use std::path::PathBuf;

use clavren_client::store::{FileStore, SecretStore, StoreError};
use serde::{Deserialize, Serialize};

const SERVER_VAR: &str = "CLAVREN_MCP_SERVER";
const TOKEN_VAR: &str = "CLAVREN_MCP_TOKEN";
/// The folder of the connection file, instead of `.clavren` in the home folder.
const FOLDER_VAR: &str = "CLAVREN_MCP_DIR";

/// `address` without the page after the server's name: what people copy is often the dashboard's own.
pub fn server_of(address: &str) -> String {
    let address = address.trim();
    let name = address.find("://").map_or(0, |scheme| scheme + 3);
    let end = address[name..].find(['/', '?', '#']).map_or(address.len(), |page| name + page);
    address[..end].to_string()
}

/// Never `Debug`: the token must not reach a log.
#[derive(Clone, Serialize, Deserialize)]
pub struct Connection {
    pub server: String,
    pub token: String,
}

#[cfg(windows)]
const HOW_TO_CONNECT: &str = "The user has to run `clavren-mcp login <the server's address>` in a terminal, with an \
                              API token made on the Account page of the server's dashboard";
#[cfg(not(windows))]
const HOW_TO_CONNECT: &str = "The user has to set CLAVREN_MCP_SERVER and CLAVREN_MCP_TOKEN, an API token made on the \
                              Account page of the server's dashboard, for the program that starts clavren-mcp";

#[derive(Debug, thiserror::Error)]
pub enum ConnectionError {
    #[error("not connected to a Clavren server yet. {HOW_TO_CONNECT}")]
    Missing,
    #[error("{0} is not set, though the other half of the connection is: set both, or neither to use the saved one")]
    HalfSet(&'static str),
    #[cfg(not(windows))]
    #[error("only Windows can protect a saved token. {HOW_TO_CONNECT}")]
    NothingProtects,
    #[error("the saved connection can't be read or written ({0}); run `clavren-mcp login` again")]
    Store(String),
    #[error("there is no home folder to keep the connection in; set {FOLDER_VAR}")]
    NoHome,
}

/// A variable's value; one that is blank, as a configuration that fills in unset ones makes it, isn't set.
fn variable(name: &str) -> Option<String> {
    let value = std::env::var(name).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

/// The environment's connection when it names one, else the saved one.
pub fn load() -> Result<Connection, ConnectionError> {
    match (variable(SERVER_VAR), variable(TOKEN_VAR)) {
        (Some(server), Some(token)) => return Ok(Connection { server: server_of(&server), token }),
        // the saved connection may be to another server than the one meant
        (Some(_), None) => return Err(ConnectionError::HalfSet(TOKEN_VAR)),
        (None, Some(_)) => return Err(ConnectionError::HalfSet(SERVER_VAR)),
        (None, None) => {}
    }
    if !file()?.exists() {
        return Err(ConnectionError::Missing);
    }
    let saved = store()?.load().map_err(told)?.ok_or(ConnectionError::Missing)?;
    serde_json::from_slice(&saved).map_err(|error| ConnectionError::Store(error.to_string()))
}

/// Whether [`save`] can work here, to say so before asking for a token.
pub fn can_save() -> Result<(), ConnectionError> {
    store().map(|_| ())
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
    let folder = match variable(FOLDER_VAR) {
        Some(folder) => PathBuf::from(folder),
        None => std::env::home_dir().ok_or(ConnectionError::NoHome)?.join(".clavren"),
    };
    Ok(folder.join("mcp-connection"))
}

#[cfg(windows)]
fn store() -> Result<FileStore, ConnectionError> {
    Ok(FileStore::new(file()?, Box::new(clavren_client::Dpapi::new("clavren-mcp"))))
}

/// Where there is no DPAPI nothing is saved, rather than saved for anyone to read.
#[cfg(not(windows))]
fn store() -> Result<FileStore, ConnectionError> {
    Err(ConnectionError::NothingProtects)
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

#[cfg(test)]
mod tests {
    use super::server_of;

    #[test]
    fn a_page_after_the_servers_name_is_left_out() {
        let server = "https://admin.example.com:8443";
        for page in ["", "/", "/admin", "/admin/account?tab=1#tokens", "?a", "#a"] {
            assert_eq!(server_of(&format!(" {server}{page} ")), server, "{page}");
        }
        assert_eq!(server_of("admin.example.com/admin"), "admin.example.com");
    }
}
