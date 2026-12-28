/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:11.371527
+ Revised: 	2026/12/28 14:23:40.791890
*/

//! The trial: how long the application may run on this computer without a key. The server gives the
//! whole trial, signed, the first time it is asked; from then on this computer counts the time the
//! application is open, online or offline, and reports it when it can. Only an application that
//! opts in ([`crate::Config::with_trial`]) has one. Counting the time is in [`counting`].

use std::time::Duration;

use clavren_protocol::encoding;
use clavren_protocol::trial::{GrantClaims, verify_grant};
use clavren_protocol::wire::{ErrorCode, TrialResponse};
use serde_json::{Value, json};

use crate::client::{Client, waiting_outcome};
use crate::online::{error_code, parsed, retry_after};
use crate::outcome::{Outcome, Temporary};
use crate::state::{State, Trial};
use crate::store::StoreError;
use crate::transport::Answer;

mod counting;
pub(crate) mod saved;

/// The background checker tells the application once this little of the trial is left, so it can
/// warn before the trial ends.
pub const TRIAL_WARNING: Duration = Duration::from_secs(5 * 60);
/// The time used is reported once it grew this much.
const REPORT_EVERY_SECONDS: i64 = 15 * 60;

impl Client {
    /// Whether the trial is what this computer would run on: the application has one, and it
    /// never had a licence.
    pub(crate) fn trial_applies(&self, state: &State) -> bool {
        self.config.trial_computer.is_some() && !state.had_licence
    }

    /// The trial's outcome; `None` when it doesn't apply or the product has none. A trial whose
    /// time can't be saved doesn't run, or write-protecting the file would make it endless.
    pub(crate) fn trial_outcome(&self, state: &State) -> Option<Outcome> {
        match self.trial_saved_as(state) {
            Some(Outcome::Trial { .. }) if self.counts_are_lost() => Some(Outcome::TrialNotStarted),
            other => other,
        }
    }

    /// The outcome by what is known of the trial, whether or not its time can be saved.
    fn trial_saved_as(&self, state: &State) -> Option<Outcome> {
        if !self.trial_applies(state) {
            return None;
        }
        let Some(trial) = &state.trial else { return Some(Outcome::TrialNotStarted) };
        if trial.last_check.is_some() && !trial.offered {
            return None;
        }
        let Some(grant) = self.grant(trial) else { return Some(Outcome::TrialNotStarted) };
        Some(if trial.used_seconds < grant.limit {
            Outcome::Trial { remaining: seconds(grant.limit - trial.used_seconds), limit: seconds(grant.limit) }
        } else {
            Outcome::TrialEnded
        })
    }

    fn grant(&self, trial: &Trial) -> Option<GrantClaims> {
        if !trial.is_for(&self.config) {
            return None;
        }
        verify_grant(trial.grant.as_deref()?, &self.config.trusted_keys, &self.config.product, &trial.computer)
            .inspect_err(|problem| tracing::warn!(%problem, "the saved trial can't be used"))
            .ok()
    }

    /// What else waits while the application runs on its trial, which [`Self::status`] then says
    /// nothing about: [`Outcome::ApplicationPending`], [`Outcome::ApplicationRejected`] or
    /// [`Outcome::PurchasePending`]. The background checker calls the application again when it
    /// changes. Never goes online.
    pub fn waiting(&self) -> Option<Outcome> {
        waiting_outcome(&self.lock())
    }

    /// How long until the server must be asked about the trial again; `until_daily` says when the
    /// daily check is due.
    pub(crate) fn trial_due(&self, state: &State, until_daily: impl Fn(&Trial) -> Duration) -> Duration {
        if !self.trial_applies(state) {
            return Duration::MAX;
        }
        let Some(trial) = &state.trial else { return Duration::ZERO };
        let unreported = trial.used_seconds - trial.reported_seconds;
        match self.trial_outcome(state) {
            Some(Outcome::Trial { .. }) if unreported < REPORT_EVERY_SECONDS => Duration::MAX,
            Some(Outcome::TrialEnded) if unreported <= 0 => until_daily(trial),
            Some(_) => Duration::ZERO,
            // the product has none: the administrator may still give it one
            None => until_daily(trial),
        }
    }

    /// Reports the time used and takes the trial as the server has it. `Ok` also when the product
    /// has no trial.
    pub(crate) fn check_trial(&self) -> Result<(), Temporary> {
        let Some((reported, body)) = self.trial_report()? else { return Ok(()) };
        let answer = self.post("/api/v1/trials", &body)?;
        match (answer.status, error_code(&answer)) {
            (200, _) => self.keep_grant(&answer, reported),
            (_, Some(ErrorCode::TrialUnavailable | ErrorCode::ProductUnavailable)) => self.no_trial(),
            (_, Some(ErrorCode::RateLimited)) => Err(Temporary::RateLimited(retry_after(&answer))),
            (status, other) => Err(Temporary::Server(format!("HTTP {status} ({other:?})"))),
        }
    }

    /// The time used so far and the request that reports it; `None` when the trial doesn't apply.
    /// The installation's code is made and saved first: if it weren't, an answer lost on the way
    /// would leave the trial with an installation nobody could prove to be.
    fn trial_report(&self) -> Result<Option<(i64, Value)>, StoreError> {
        let mut state = self.lock();
        if !self.trial_applies(&state) {
            return Ok(None);
        }
        // one started on another computer came with a copied file
        if !state.trial.as_ref().is_some_and(|trial| trial.is_for(&self.config)) {
            let mut code = [0u8; 32];
            getrandom::fill(&mut code)
                .map_err(|error| StoreError::Protect(std::io::Error::other(error.to_string())))?;
            let mut started = state.clone();
            started.trial = Some(Trial {
                installation: encoding::encode(&code),
                computer: self.config.trial_computer.clone().unwrap_or_default(),
                fallback: self.config.trial_fallback.clone(),
                ..Trial::default()
            });
            self.commit(&mut state, started)?;
        }
        Ok(state.trial.as_ref().map(|trial| {
            let body = json!({
                "product": self.config.product,
                "computer": trial.computer,
                "installation": trial.installation,
                "used_seconds": trial.used_seconds,
            });
            (trial.used_seconds, body)
        }))
    }

    fn keep_grant(&self, answer: &Answer, reported: i64) -> Result<(), Temporary> {
        let unusable = || Temporary::Server("the trial's grant can't be used".into());
        let TrialResponse { grant, .. } = parsed(answer).ok_or_else(unusable)?;
        let known = self.lock().trial.clone().ok_or(StoreError::ChangedElsewhere)?;
        let new = Trial { grant: Some(grant), ..known };
        let claims = self.grant(&new).ok_or_else(unusable)?;
        self.change_trial(|trial| {
            // what was counted while the answer came is still to be reported; another copy may have
            // reported meanwhile too, and what it reported is in the server's count already
            let since = (trial.used_seconds - reported.max(trial.reported_seconds)).max(0);
            trial.reported_seconds = claims.used.max(trial.reported_seconds);
            trial.used_seconds = trial.reported_seconds.saturating_add(since);
            if self.grant(trial).is_none_or(|held| held.used <= claims.used) {
                trial.grant.clone_from(&new.grant);
            }
            trial.offered = true;
        })?;
        tracing::info!(used = claims.used, limit = claims.limit, "trial checked");
        Ok(())
    }

    /// The time used is kept, for when the product gets a trial again.
    fn no_trial(&self) -> Result<(), Temporary> {
        self.change_trial(|trial| {
            trial.reported_seconds = trial.used_seconds;
            trial.offered = false;
        })?;
        tracing::info!("the product has no trial");
        Ok(())
    }

    fn change_trial(&self, change: impl Fn(&mut Trial)) -> Result<(), StoreError> {
        let now = self.clock.now();
        let mut state = self.lock();
        // gone when another copy of the application saved a state without one meanwhile
        if state.trial.is_none() {
            return Err(StoreError::ChangedElsewhere);
        }
        self.commit_change(&mut state, |changed| {
            if let Some(trial) = changed.trial.as_mut() {
                change(trial);
                trial.last_check = Some(now);
            }
        })?;
        self.count_saved();
        Ok(())
    }
}

fn seconds(count: i64) -> Duration {
    Duration::from_secs(count.max(0).cast_unsigned())
}
