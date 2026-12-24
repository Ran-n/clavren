// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:50.069411
//+ Revised: 	2026/11/22 00:10:50.069411
// -----------------------------------------------------------------------------

//! Which update the dashboard is shown: the install request still waiting, or the update running or
//! last run, read from the files the scripts write.

use super::files::{UpdateStage, UpdateState, UpdateStatus};
use super::status::{Found, Requested};
use super::version::Version;
use chrono::{DateTime, TimeDelta, Utc};

/// `clavren-update.service` gives up after 15 minutes; an update still "running" well after that
/// died without saying so (power cut, killed), and must not block the button for ever.
const STALE_UPDATE: TimeDelta = TimeDelta::minutes(20);

/// `clavren-update.path` hands a request to the updater within seconds; one still waiting after
/// this was never picked up (the path unit isn't running) and must not block the button for ever.
pub(super) const UNANSWERED_REQUEST: std::time::Duration = std::time::Duration::from_secs(120);

pub(super) const UNANSWERED_MESSAGE: &str = "The updater never picked up the request; turn it on with \
    sudo systemctl enable --now clavren-update.path on the server, then try again.";

/// The update as the dashboard should see it: a request not yet picked up counts as starting (or
/// as failed once it has waited too long), and a run that died without a word as failed.
pub(super) fn current_update(found: &Found, running: Version, now: DateTime<Utc>) -> Option<UpdateStatus> {
    if let Some(requested) = found.requested.as_ref().filter(|requested| !picked_up(found, requested)) {
        return Some(waiting_update(requested, now));
    }
    let status = stale_as_failed(found.status.clone()?, now);
    // A finished update is news only until the server runs a newer version; a running one always.
    let relevant = status.state == UpdateState::Running || status.version.is_none_or(|version| version > running);
    relevant.then_some(status)
}

/// The updater has started the run for this request.
fn picked_up(found: &Found, requested: &Requested) -> bool {
    found
        .status
        .as_ref()
        .is_some_and(|status| status.state == UpdateState::Running && status.version == Some(requested.request.version))
}

/// The status shown while a request waits: running, or failed when nobody answered in time.
fn waiting_update(requested: &Requested, now: DateTime<Utc>) -> UpdateStatus {
    let unanswered = requested.waiting > UNANSWERED_REQUEST;
    UpdateStatus {
        version: Some(requested.request.version),
        state: if unanswered { UpdateState::Failed } else { UpdateState::Running },
        stage: Some(UpdateStage::Starting),
        message: unanswered.then(|| UNANSWERED_MESSAGE.to_string()),
        started_at: now,
        finished_at: unanswered.then_some(now),
    }
}

/// A run still "running" long after it should have ended is shown as failed.
fn stale_as_failed(mut status: UpdateStatus, now: DateTime<Utc>) -> UpdateStatus {
    if status.state == UpdateState::Running && now - status.started_at > STALE_UPDATE {
        status.state = UpdateState::Failed;
        status.message =
            Some("The update stopped without finishing; see journalctl -u clavren-update on the server.".into());
    }
    status
}
