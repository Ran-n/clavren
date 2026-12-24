// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 04:54:11.244813
//+ Revised: 	2026/11/22 00:10:40.362952
// -----------------------------------------------------------------------------

//! What going online shares: keeping a refusal, taking a token in, and reading the server's
//! answers. The state lock is never held while waiting for the network, so [`Client::status`]
//! answers at once from the UI thread.

use std::time::Duration;

use chrono::{DateTime, Utc};
use clavren_protocol::token;
use clavren_protocol::wire::{ErrorCode, ErrorResponse};
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::client::{Client, refusal_outcome, server_now};
use crate::outcome::{Outcome, Temporary};
use crate::state::{Refusal, State};
use crate::transport::Answer;

impl Client {
    /// Keeps a definitive refusal; reports anything else as temporary.
    pub(crate) fn refused(&self, activation: Uuid, answer: &Answer) -> Result<Outcome, Temporary> {
        let refusal = match error_code(answer) {
            Some(ErrorCode::LicenceRevoked | ErrorCode::ActivationRevoked) => Refusal::Revoked,
            Some(ErrorCode::LicenceExpired) => Refusal::Expired { at: self.licence_expiry() },
            Some(ErrorCode::ProductUnavailable) => Refusal::ProductUnavailable,
            Some(ErrorCode::RateLimited) => return Err(Temporary::RateLimited(retry_after(answer))),
            other => return Err(Temporary::Server(format!("HTTP {} ({other:?})", answer.status))),
        };
        let mut state = self.lock();
        if state.activation != Some(activation) {
            // a new activation happened meanwhile; this answer is about the old one
            return Err(Temporary::Server("the activation changed during the check".into()));
        }
        // kept only once saved: a refusal that couldn't be saved changes nothing, like any failure
        let mut refused = state.clone();
        refused.token = None;
        refused.refusal = Some(refusal);
        refused.last_check = Some(self.clock.now());
        if refusal == Refusal::Revoked {
            // this activation is over for good; a new key (or the same one, after a reset) starts afresh
            refused.activation = None;
        }
        self.commit(&mut state, refused)?;
        drop(state);
        tracing::warn!(?refusal, "the licence server refused the licence");
        Ok(refusal_outcome(refusal))
    }

    /// The licence expiry the last token carried, for telling the user when it ended.
    fn licence_expiry(&self) -> Option<DateTime<Utc>> {
        let state = self.lock();
        let claims = token::unverified_claims(state.token.as_deref()?)?;
        DateTime::from_timestamp(claims.lic_exp?, 0)
    }
}

impl Client {
    /// Takes `token` into `state` when it can be run on, with the clock measured anew (see
    /// [`accept_clock`]); leaves `state` as it was when it can't.
    pub(crate) fn accept_token(&self, state: &mut State, token: String, now: DateTime<Utc>) -> Result<(), String> {
        let issued_at = token::unverified_claims(&token).ok_or("it is not a token")?.iat;
        let mut accepted = state.clone();
        accept_clock(&mut accepted, now, issued_at);
        self.usable_claims(&accepted, &token, server_now(&accepted, now))?;
        accepted.token = Some(token);
        *state = accepted;
        Ok(())
    }
}

/// After the server vouched for the licence, the system clock as it is now is the baseline again,
/// and its distance from the server's clock is measured anew: a computer whose clock is simply
/// wrong works normally, and a clock set back before a check gains nothing, because tokens are
/// judged by the server's time. The server's time is the token's signed issue time (`iat`), never
/// the answer's unsigned `server_time`, which anything between the two could change.
fn accept_clock(state: &mut State, now: DateTime<Utc>, issued_at: i64) {
    state.last_check = Some(now);
    state.latest_seen = Some(now);
    state.last_seen = Some(now);
    state.rewound_seconds = 0;
    state.clock_offset_seconds = issued_at.saturating_sub(now.timestamp());
}

/// The answer's body as `T`, the shape both sides share; `None` when it isn't one.
pub(crate) fn parsed<T: DeserializeOwned>(answer: &Answer) -> Option<T> {
    T::deserialize(&answer.body).ok()
}

pub(crate) fn error_code(answer: &Answer) -> Option<ErrorCode> {
    parsed::<ErrorResponse>(answer).and_then(|error| ErrorCode::parse(&error.error))
}

/// How long the server asked to wait: a minute when it didn't say, and never more than a day,
/// whatever the header says.
pub(crate) fn retry_after(answer: &Answer) -> Duration {
    Duration::from_secs(answer.retry_after.unwrap_or(DEFAULT_RETRY_AFTER_SECONDS)).min(LONGEST_RETRY_AFTER)
}

const DEFAULT_RETRY_AFTER_SECONDS: u64 = 60;
const LONGEST_RETRY_AFTER: Duration = Duration::from_secs(24 * 3600);
/// What the server takes as a device name (1 to 200 characters).
const MAX_DEVICE_NAME: usize = 200;
const UNNAMED_DEVICE: &str = "computer";

/// The device name as the server takes it: trimmed, at most 200 characters, never empty.
pub(crate) fn device_name(configured: &str) -> String {
    let name: String = configured.trim().chars().take(MAX_DEVICE_NAME).collect();
    if name.is_empty() { UNNAMED_DEVICE.to_string() } else { name }
}

#[cfg(test)]
mod tests;
