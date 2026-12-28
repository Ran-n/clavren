/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:41:40.096177
+ Revised: 	2026/12/28 14:23:41.553540
*/

//! Trials measured in running time. The first installation of an application that asks on a
//! computer gets the whole trial at once, signed, so it works offline from then on; it reports the
//! time used when it can. Only that installation's count is believed: for any other on the same
//! computer (its data was deleted, or it is another account's) all that was given counts as used,
//! so deleting the data gains nothing. Nothing about a computer is stored but its hash for this
//! product, and nothing here is audited: a trial is no administrator's act.

mod repository;

use axum::extract::{DefaultBodyLimit, State};
use axum::routing::post;
use axum::{Json, Router};
use chrono::{DateTime, TimeDelta, Utc};
use clavren_protocol::encoding;
use clavren_protocol::trial::{self, GrantClaims};
use clavren_protocol::wire::{ErrorCode, TrialRequest, TrialResponse};
use uuid::Uuid;

use crate::activations::public_routes::MAX_BODY_BYTES;
use crate::activations::tokens::{kid, signing_key};
use crate::http::AppState;
use crate::http::client_ip::ClientIp;
use crate::http::error::ApiError;
use crate::http::extract::ApiJson;
use crate::http::public::{limit, refused};
use crate::products::{self, Product};
use crate::wire_time::to_wire;
use repository::Trial;

/// An installation that hasn't asked for this long no longer holds back a longer trial from another
/// on the same computer: its data was likely deleted.
const GONE_AFTER: TimeDelta = TimeDelta::days(30);

pub fn routes() -> Router<AppState> {
    Router::new().route("/trials", post(ask)).layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

async fn ask(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    request: Result<ApiJson<TrialRequest>, ApiError>,
) -> Result<Json<TrialResponse>, ApiError> {
    let now = state.clock.now();
    let answer = async {
        limit(&state.public_limits.trials, ip, now)?;
        let ApiJson(request) = request?;
        let computer = bytes("computer", &request.computer)?;
        let installation = blake3::hash(&bytes("installation", &request.installation)?);
        let (product, limit_seconds) = trial_of(&state, &request.product).await?;
        let mut transaction = state.pool.begin().await?;
        let row = (product.id, &computer);
        let new = Trial {
            installation_hash: installation.as_bytes().to_vec(),
            used_seconds: 0,
            granted_seconds: limit_seconds,
            last_asked_at: now,
        };
        let started = repository::insert_if_new(&mut transaction, row, &new).await?;
        if started {
            // refused, the transaction is dropped and the trial isn't started
            limit(&state.public_limits.new_trials, ip, now)?;
        }
        let known = repository::find_for_update(&mut transaction, row).await?;
        let (used, kept) = settle(&known, installation.as_bytes(), request.used_seconds, limit_seconds, now);
        if let Some(kept) = kept {
            repository::update(&mut transaction, row, &kept).await?;
        }
        transaction.commit().await?;
        tracing::info!(product = %product.code, started, used, limit = limit_seconds, %ip, "trial asked for");
        Ok(Json(response(&state, (product.code, request.computer), used, limit_seconds, now)))
    };
    answer.await.map_err(|error| refused(error, "trial", ip, now))
}

fn bytes(field: &str, value: &str) -> Result<[u8; 32], ApiError> {
    encoding::decode_array::<32>(value)
        .ok_or_else(|| ApiError::invalid_request(format!("{field} must be 32 bytes, base64url")))
}

/// The active product with this code and its trial length in seconds.
async fn trial_of(state: &AppState, code: &str) -> Result<(Product, i64), ApiError> {
    let product = products::repository::find_active_by_code(&state.pool, code)
        .await?
        .ok_or_else(|| ApiError::refused(ErrorCode::ProductUnavailable, "the product is not available"))?;
    let minutes = product
        .trial_minutes
        .ok_or_else(|| ApiError::refused(ErrorCode::TrialUnavailable, "the product has no trial"))?;
    Ok((product, i64::from(minutes) * 60))
}

/// The time used as far as this installation goes, and the trial to keep when it changes. The
/// holder's count is believed up to what it was given, and never goes down. For any other
/// installation the trial is over and the holder's stays as it was, unless the product's has been
/// made longer since and the holder is done with its own: then the other takes it over, for the
/// time added.
fn settle(
    known: &Trial,
    installation: &[u8; 32],
    reported: i64,
    limit_seconds: i64,
    now: DateTime<Utc>,
) -> (i64, Option<Trial>) {
    let holder = known.installation_hash == installation;
    let done = known.used_seconds >= known.granted_seconds || now - known.last_asked_at > GONE_AFTER;
    let used = if holder {
        known.used_seconds.max(reported.clamp(0, known.granted_seconds))
    } else if done && known.granted_seconds < limit_seconds {
        known.granted_seconds
    } else {
        return (known.granted_seconds.max(limit_seconds), None);
    };
    // the most ever given stays, or a trial shortened and made long again would be given twice
    let granted_seconds = known.granted_seconds.max(limit_seconds);
    let installation_hash = installation.to_vec();
    (used, Some(Trial { installation_hash, used_seconds: used, granted_seconds, last_asked_at: now }))
}

fn response(
    state: &AppState,
    (aud, cmp): (String, String),
    used: i64,
    limit: i64,
    now: DateTime<Utc>,
) -> TrialResponse {
    let claims = GrantClaims {
        iss: state.settings.public_url.clone(),
        aud,
        cmp,
        used,
        limit,
        iat: now.timestamp(),
        jti: Uuid::now_v7(),
    };
    let version = state.settings.licensing.signing_key_version;
    TrialResponse {
        grant: trial::sign_grant(&claims, &kid(version), &signing_key(&state.keys, version)),
        used_seconds: used,
        limit_seconds: limit,
        server_time: to_wire(now),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3600;
    const HOLDER: [u8; 32] = [1; 32];
    const OTHER: [u8; 32] = [2; 32];

    fn trial(installation: [u8; 32], used_seconds: i64, granted_seconds: i64) -> Trial {
        let last_asked_at = DateTime::UNIX_EPOCH;
        Trial { installation_hash: installation.to_vec(), used_seconds, granted_seconds, last_asked_at }
    }

    fn asked(known: &Trial, installation: [u8; 32], reported: i64, limit: i64) -> (i64, Option<Trial>) {
        settle(known, &installation, reported, limit, DateTime::UNIX_EPOCH)
    }

    #[test]
    fn the_holders_count_is_believed_and_never_goes_down() {
        let known = trial(HOLDER, 900, HOUR);
        assert_eq!(asked(&known, HOLDER, 1000, HOUR), (1000, Some(trial(HOLDER, 1000, HOUR))));
        assert_eq!(asked(&known, HOLDER, 0, HOUR).0, 900);
        assert_eq!(asked(&known, HOLDER, -5, HOUR).0, 900);
        assert_eq!(asked(&known, HOLDER, i64::MAX, HOUR).0, HOUR, "no more than it was given");
    }

    #[test]
    fn for_another_installation_it_is_over_and_the_holder_loses_nothing() {
        assert_eq!(asked(&trial(HOLDER, 900, HOUR), OTHER, 0, HOUR), (HOUR, None));
    }

    /// Regression: another account asking first after the trial was made longer took it from the one
    /// still using it, which lost the rest of its own.
    #[test]
    fn a_longer_trial_goes_to_another_installation_only_once_the_holder_is_done() {
        let using = trial(HOLDER, 900, HOUR);
        assert_eq!(asked(&using, OTHER, 0, 3 * HOUR), (3 * HOUR, None));
        assert_eq!(asked(&using, HOLDER, 900, 3 * HOUR), (900, Some(trial(HOLDER, 900, 3 * HOUR))));
        let taken = (HOUR, Some(trial(OTHER, HOUR, 3 * HOUR)));
        assert_eq!(asked(&trial(HOLDER, HOUR, HOUR), OTHER, 0, 3 * HOUR), taken, "only the time added is new");
        let later = DateTime::UNIX_EPOCH + GONE_AFTER + TimeDelta::seconds(1);
        assert_eq!(settle(&using, &OTHER, 0, 3 * HOUR, later).0, HOUR, "nor does one that is gone hold it back");
    }

    #[test]
    fn a_trial_shortened_and_made_long_again_is_given_once() {
        let (used, kept) = asked(&trial(HOLDER, 900, 2 * HOUR), HOLDER, 900, 600);
        assert_eq!((used, &kept), (900, &Some(trial(HOLDER, 900, 2 * HOUR))));
        assert_eq!(asked(&kept.unwrap(), OTHER, 0, 2 * HOUR).0, 2 * HOUR);
    }
}
