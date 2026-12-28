/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 11:38:23.579523
+ Revised: 	2026/12/28 14:23:38.458884
*/

//! What the dashboard is told about updates: the running version, the last check, the newer
//! release and how an update in progress is going, read from the files the scripts write.

use super::current::current_update;
#[cfg(test)]
use super::current::{UNANSWERED_MESSAGE, UNANSWERED_REQUEST};
#[cfg(test)]
use super::files::UpdateStage;
use super::files::{
    self, FileError, InstallRequest, LatestCheck, NotInstallable, ReleaseUrl, UpdateState, UpdateStatus,
};
use super::sources;
use super::version::Version;
use crate::config::UpdateSettings;
use crate::http::error::ApiError;
#[cfg(test)]
use chrono::TimeDelta;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Checking {
    On,
    Off,
    NeverChecked,
}

#[derive(Debug, Serialize)]
pub struct LastCheck {
    pub checked_at: DateTime<Utc>,
    pub error: Option<String>,
    /// A forge that failed while the other answered, in one sentence ("GitHub didn't answer (the
    /// request timed out); checked GitLab."); `None` when both answered or the check failed.
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Available {
    pub version: Version,
    pub release_url: Option<ReleaseUrl>,
    pub published_at: Option<DateTime<Utc>>,
    /// Its files are uploaded and its signature verifies; until then it can't be installed.
    pub installable: bool,
    /// Why it can't be installed, when it can't.
    pub not_installable: Option<NotInstallable>,
}

#[derive(Debug, Serialize)]
pub struct Updates {
    pub running_version: Version,
    pub checking: Checking,
    pub last_check: Option<LastCheck>,
    /// Set only when the release is newer than the running version.
    pub available: Option<Available>,
    pub backup_drive_mounted: bool,
    /// The current or last update, while it is still relevant (it was for a newer version).
    pub update: Option<UpdateStatus>,
    /// The root updater is installed (a release installation); without it there is no Update button.
    pub updater_installed: bool,
    pub can_install: bool,
}

/// Everything the scripts left, read once per request.
pub(super) struct Found {
    pub(super) latest: Option<LatestCheck>,
    pub(super) status: Option<UpdateStatus>,
    pub(super) requested: Option<Requested>,
    pub(super) installer_present: bool,
}

/// Logs why the last check's file can't be read and tells the dashboard what writes it again.
fn unreadable_check(error: FileError, path: &Path) -> ApiError {
    tracing::error!(%error, "an update file can't be read");
    ApiError::update_file_unreadable(format!(
        "Clavren can't read {}; run sudo systemctl start clavren-update-check to write it again",
        path.display()
    ))
}

/// What was read, or nothing when it can't be: the next update writes the status and the request
/// again, so a damaged one is logged and must not keep the dashboard from asking for that update.
fn or_absent<T>(read: Result<Option<T>, FileError>) -> Option<T> {
    read.unwrap_or_else(|error| {
        tracing::error!(%error, "an update file can't be read; going on without it");
        None
    })
}

pub(super) async fn find(settings: &UpdateSettings) -> Result<Found, ApiError> {
    let (latest_path, request_path) = (settings.dir.join(files::LATEST), settings.dir.join(files::INSTALL_REQUEST));
    let (latest, status, requested, installer) = tokio::join!(
        files::read::<LatestCheck>(&latest_path),
        files::read::<UpdateStatus>(&settings.status),
        files::read::<InstallRequest>(&request_path),
        tokio::fs::try_exists(&settings.installer),
    );
    let installer = installer.map(|present| present.then_some(()));
    let installer_present =
        or_absent(installer.map_err(|source| FileError::Read { path: settings.installer.clone(), source })).is_some();
    let requested = match or_absent(requested) {
        Some(request) => or_absent(files::age(&request_path).await).map(|waiting| Requested { request, waiting }),
        None => None,
    };
    let latest = latest.map_err(|error| unreadable_check(error, &latest_path))?;
    Ok(Found { latest, status: or_absent(status), requested, installer_present })
}

pub(super) fn view(found: &Found, settings: &UpdateSettings, now: DateTime<Utc>) -> Updates {
    let running = Version::running();
    let checking = match (&found.latest, settings.checking) {
        (_, false) => Checking::Off,
        (None, true) => Checking::NeverChecked,
        (Some(_), true) => Checking::On,
    };
    let latest = found.latest.as_ref().filter(|_| settings.checking);
    let available = available_release(latest, running);
    let update = current_update(found, running, now);
    let busy = update.as_ref().is_some_and(|update| update.state == UpdateState::Running);
    let can_install = found.installer_present && available.as_ref().is_some_and(|release| release.installable) && !busy;
    Updates {
        running_version: running,
        checking,
        last_check: latest.map(last_check),
        available,
        backup_drive_mounted: latest.is_some_and(|latest| latest.backup_drive_mounted),
        update,
        updater_installed: found.installer_present,
        can_install,
    }
}

/// The newer release the last check found, when there is one.
fn available_release(latest: Option<&LatestCheck>, running: Version) -> Option<Available> {
    let latest = latest?;
    let version = latest.version.filter(|version| *version > running)?;
    Some(Available {
        version,
        release_url: latest.release_url.clone(),
        published_at: latest.published_at,
        installable: latest.installable,
        not_installable: (!latest.installable).then_some(latest.reason.unwrap_or(NotInstallable::NotUploaded)),
    })
}

fn last_check(latest: &LatestCheck) -> LastCheck {
    LastCheck {
        checked_at: latest.checked_at,
        error: latest.error.clone(),
        note: sources::note(&latest.sources, latest.error.is_some()),
    }
}

/// An install request still waiting for the updater, and how long it has waited (by the file's
/// age on the system clock, which the updater shares, not the server's own clock).
pub(super) struct Requested {
    pub(super) request: InstallRequest,
    pub(super) waiting: std::time::Duration,
}

#[cfg(test)]
mod tests;
