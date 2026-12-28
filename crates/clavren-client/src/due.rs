/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 11:48:57.550384
+ Revised: 	2026/12/28 14:23:36.228830
*/

//! When the next online check is due.

use crate::client::Client;
use crate::state::{Application, Purchase, State};
use jiff::{SignedDuration, Timestamp};
use std::time::Duration;

impl Client {
    /// Whether an online check is due: the last successful one is older than the interval, or
    /// there is nothing valid to run on, or the trial's time is to be reported, or a waiting licence
    /// application or purchase is due to be asked about. A revoked licence is never checked again.
    pub fn needs_check(&self) -> bool {
        self.time_until_due().is_zero()
    }

    /// How long until the next online check is due (zero when it is due now).
    pub fn time_until_due(&self) -> Duration {
        let now = self.clock.now();
        let state = self.lock();
        if state.activation.is_none() {
            let waiting = match &state.application {
                Some(Application::Pending { last_check: Some(last), .. }) => {
                    until(*last, self.config.application_check_interval, now)
                }
                Some(Application::Pending { last_check: None, .. }) => Duration::ZERO,
                _ => self.waiting_purchase_due(&state, now),
            };
            return waiting.min(self.trial_wait(&state, now));
        }
        self.licence_due(&state, now).min(self.waiting_purchase_due(&state, now))
    }

    pub(crate) fn trial_wait(&self, state: &State, now: Timestamp) -> Duration {
        self.trial_due(state, |trial| {
            trial.last_check.map_or(Duration::ZERO, |last| until(last, self.config.check_interval, now))
        })
    }

    fn licence_due(&self, state: &State, now: Timestamp) -> Duration {
        let licensed = self.offline_outcome(state, now).is_licensed();
        match state.last_check {
            // a refusal is an answer too: ask again at the usual pace (an expiry may be extended)
            Some(last) if licensed || state.refusal.is_some() => until(last, self.config.check_interval, now),
            _ => Duration::ZERO,
        }
    }

    fn waiting_purchase_due(&self, state: &State, now: Timestamp) -> Duration {
        let activated = state.activation.is_some();
        state.purchase.as_ref().map_or(Duration::MAX, |purchase| self.purchase_due(purchase, activated, now))
    }

    /// A purchase is asked about at once, then every [`PURCHASE_CHECK_INTERVAL`] for the first
    /// [`PURCHASE_FAST_CHECKS`] (the buyer is likely paying right now), then at the application
    /// interval; always at that interval on an `activated` computer, where each question comes with
    /// a licence check, which the server limits per hour.
    pub(crate) fn purchase_due(&self, purchase: &Purchase, activated: bool, now: Timestamp) -> Duration {
        let Some(last) = purchase.last_check else { return Duration::ZERO };
        let fast = !activated && now.duration_since(purchase.started_at) < PURCHASE_FAST_CHECKS;
        let interval = if fast { PURCHASE_CHECK_INTERVAL } else { self.config.application_check_interval };
        until(last, interval, now)
    }
}

/// How often a purchase is asked about while the buyer is likely paying.
pub const PURCHASE_CHECK_INTERVAL: Duration = Duration::from_secs(60);
/// How long after starting a purchase it is asked about every [`PURCHASE_CHECK_INTERVAL`].
pub const PURCHASE_FAST_CHECKS: SignedDuration = SignedDuration::from_mins(30);

/// How long from `now` until `interval` has passed since `last` (zero when it has). Never longer
/// than `interval`: `last` may be from when the clock was ahead.
fn until(last: Timestamp, interval: Duration, now: Timestamp) -> Duration {
    // an interval too long for the calendar means "not again"
    let Ok(due) = last.checked_add(interval) else { return Duration::MAX };
    Duration::try_from(due.duration_since(now)).unwrap_or(Duration::ZERO).min(interval)
}
