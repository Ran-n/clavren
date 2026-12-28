/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/09 09:57:45.672709
+ Revised: 	2026/12/28 14:23:38.378837
*/

//! The files the server shares with the update scripts in `CLAVREN_DATA_DIR/updates`:
//!
//! - `latest.json`, written by `clavren-update-check.sh`: the newest release and how the last
//!   check went.
//! - `status.json`, written by the root `clavren-update.sh` in its own folder (see
//!   [`crate::config::UpdateSettings::status`]): how the current or last update went.
//! - `check-request` and `request.json`, written here: a path unit turns each into a run of its
//!   script. A file is the only channel from the server to them; the server gains no privilege.

use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

use super::version::Version;

mod staging;
pub use staging::{Staged, discard, stage};

pub const LATEST: &str = "latest.json";
pub const CHECK_REQUEST: &str = "check-request";
pub const INSTALL_REQUEST: &str = "request.json";

/// What the last check found. Release fields are kept from the last good check when one fails.
#[derive(Debug, Clone, Deserialize)]
pub struct LatestCheck {
    pub checked_at: DateTime<Utc>,
    pub version: Option<Version>,
    pub release_url: Option<ReleaseUrl>,
    pub published_at: Option<DateTime<Utc>>,
    /// The bundle, its `.b3` and its `.minisig` are uploaded, and the signature verifies.
    #[serde(default)]
    pub installable: bool,
    /// Why the release can't be installed; `None` when it can (or with files written before 0.8,
    /// which didn't say).
    #[serde(default)]
    pub reason: Option<NotInstallable>,
    #[serde(default)]
    pub backup_drive_mounted: bool,
    /// How each forge answered the last check, GitHub first.
    #[serde(default)]
    pub sources: Vec<SourceAnswer>,
    /// Why the last check failed, in one English sentence.
    pub error: Option<String>,
}

/// Why a newer release can't be installed from the dashboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotInstallable {
    /// Its bundle, checksum or signature isn't uploaded yet.
    NotUploaded,
    /// Its signature doesn't verify against Clavren's release keys.
    Unsigned,
}

/// One forge's answer to the last check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceAnswer {
    /// `github` or `gitlab`.
    pub name: String,
    pub ok: bool,
    /// Why it couldn't be used, in plain English.
    pub reason: Option<String>,
}

/// A release page: always https://, since the dashboard links to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct ReleaseUrl(String);

impl TryFrom<String> for ReleaseUrl {
    type Error = String;

    fn try_from(url: String) -> Result<Self, Self::Error> {
        let host = url.strip_prefix("https://").unwrap_or_default();
        if host.is_empty() || url.contains(|character: char| character.is_whitespace() || character == '"') {
            return Err(format!("{url:?} is not an https:// address"));
        }
        Ok(Self(url))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateState {
    Running,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStage {
    Starting,
    Downloading,
    Checking,
    BackingUp,
    Installing,
    Restarting,
}

/// How the current or last update went, as `clavren-update.sh` reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateStatus {
    /// `None` when the request itself was refused before a version could be read.
    pub version: Option<Version>,
    pub state: UpdateState,
    /// `None` too for a stage this version doesn't know: the rest still says how the update went.
    #[serde(default, deserialize_with = "known_stage")]
    pub stage: Option<UpdateStage>,
    /// For a failure: what went wrong and what to do, in plain English.
    pub message: Option<String>,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

fn known_stage<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<UpdateStage>, D::Error> {
    let Some(name) = Option::<String>::deserialize(deserializer)? else { return Ok(None) };
    let stage = serde_json::from_value(name.as_str().into());
    if stage.is_err() {
        tracing::warn!(stage = %name, "the update status names an unknown stage");
    }
    Ok(stage.ok())
}

/// What the server asks `clavren-update.sh` to do. Only these two fields: the root script decides
/// everything else itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallRequest {
    pub version: Version,
    pub skip_backup: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path} is not valid: {source}")]
    Invalid { path: PathBuf, source: serde_json::Error },
    #[error("cannot write {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
}

/// The file at `path`, parsed; `None` when it doesn't exist.
pub async fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, FileError> {
    let path = path.to_path_buf();
    let bytes = match tokio::fs::read(&path).await {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(FileError::Read { path, source }),
    };
    serde_json::from_slice(&bytes).map(Some).map_err(|source| FileError::Invalid { path, source })
}

/// Writes `name` in `dir` in one step: a reader (a path unit, a script) sees the whole file or
/// none of it.
pub async fn write(dir: &Path, name: &str, contents: &[u8]) -> Result<(), FileError> {
    stage(dir, name, contents).await?.publish().await
}

/// How long ago the file at `path` was last written, by the system clock; `None` when it doesn't
/// exist (any more). A file dated in the future counts as just written.
pub async fn age(path: &Path) -> Result<Option<std::time::Duration>, FileError> {
    let read_failed = |source| FileError::Read { path: path.to_path_buf(), source };
    let modified = match tokio::fs::metadata(path).await {
        Ok(metadata) => metadata.modified().map_err(read_failed)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(read_failed(source)),
    };
    Ok(Some(std::time::SystemTime::now().duration_since(modified).unwrap_or_default()))
}

#[cfg(test)]
mod tests;
