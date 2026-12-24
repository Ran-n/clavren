// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 04:54:12.712018
//+ Revised: 	2026/11/22 00:10:41.060665
// -----------------------------------------------------------------------------

//! The daily check: the application asks for a challenge, signs it with its device key, and gets a
//! fresh token if its licence is still good. A challenge works once, for two minutes, and only for
//! the activation it was made for; it is used up before the signature is even looked at, so a
//! refused attempt can't be replayed.

use std::net::IpAddr;

use chrono::{DateTime, Duration, Utc};
use clavren_protocol::check::{NONCE_LENGTH, check_message};
use clavren_protocol::encoding;
use clavren_protocol::wire::{CheckRequest, ErrorCode};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::RevocationReason;
use super::activate::MAX_TEXT;
use super::check_repository::{self, CheckTarget};
use super::repository;
use super::tokens::{self, Subject};
use crate::audit::{self, AuditAction, AuditEntry};
use crate::crypto::random::random_bytes;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::fields;

pub const CHALLENGE_LIFETIME: Duration = Duration::minutes(2);

pub struct Challenge {
    pub id: Uuid,
    pub nonce: [u8; NONCE_LENGTH],
    pub expires_at: DateTime<Utc>,
}

pub async fn challenge(state: &AppState, activation_id: Uuid, now: DateTime<Utc>) -> Result<Challenge, ApiError> {
    if !repository::is_active(&state.pool, activation_id).await? {
        return Err(ApiError::refused(ErrorCode::ActivationRevoked, "this computer's activation has ended"));
    }
    let nonce = random_bytes::<NONCE_LENGTH>().map_err(ApiError::internal)?;
    let challenge = Challenge { id: Uuid::now_v7(), nonce, expires_at: now + CHALLENGE_LIFETIME };
    check_repository::insert_challenge(
        &state.pool,
        challenge.id,
        activation_id,
        blake3::hash(&nonce).as_bytes(),
        now,
        challenge.expires_at,
    )
    .await?;
    Ok(challenge)
}

pub struct Checked {
    pub token: tokens::Issued,
    pub licence_expires_at: Option<DateTime<Utc>>,
}

pub async fn check(
    state: &AppState,
    activation_id: Uuid,
    request: &CheckRequest,
    ip: IpAddr,
    now: DateTime<Utc>,
) -> Result<Checked, ApiError> {
    let app_version = fields::required("app_version", &request.app_version, MAX_TEXT)?;
    let nonce = consume_challenge_for(state, request, activation_id, now).await?;
    let mut transaction = state.pool.begin().await?;
    let target =
        check_repository::check_target(&mut transaction, activation_id).await?.ok_or_else(challenge_invalid)?;
    let device_public_key = signed_device_key(&target, activation_id, request, &nonce)?;
    if let Err(refusal) = refuse_unusable(&target, now) {
        audit::record(&mut *transaction, refusal_entry(activation_id, ip, now, &refusal)).await?;
        transaction.commit().await?;
        return Err(refusal);
    }
    check_repository::record_check(&mut *transaction, activation_id, &app_version, now).await?;
    count_unless_test(&mut transaction, &target, now).await?;
    transaction.commit().await?;
    let subject = subject_for(&target, activation_id, &device_public_key);
    Ok(Checked { token: tokens::issue(state, &subject, now), licence_expires_at: target.licence_expires_at })
}

/// Counts the check for the Overview, which leaves test licences out.
async fn count_unless_test(
    transaction: &mut Transaction<'_, Postgres>,
    target: &CheckTarget,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    if !target.licence_is_test {
        check_repository::count_check(&mut **transaction, now).await?;
    }
    Ok(())
}

fn challenge_invalid() -> ApiError {
    ApiError::refused(ErrorCode::ChallengeInvalid, "the challenge is unknown, used, expired or wrongly signed")
}

/// Uses up the challenge the request names and returns the nonce it must match; any failure is
/// the same refusal, so a probe learns nothing from which check failed.
async fn consume_challenge_for(
    state: &AppState,
    request: &CheckRequest,
    activation_id: Uuid,
    now: DateTime<Utc>,
) -> Result<[u8; NONCE_LENGTH], ApiError> {
    let nonce_hash = check_repository::consume_challenge(&state.pool, request.challenge, activation_id, now)
        .await?
        .ok_or_else(challenge_invalid)?;
    // Counted only once a challenge this activation asked for is used: made-up activation IDs
    // never reach here, so they add no counters (the limiter keeps one per ID in memory).
    state.public_limits.checks_per_activation.hit(&activation_id.to_string(), now).map_err(ApiError::rate_limited)?;
    let nonce = encoding::decode_array::<NONCE_LENGTH>(&request.nonce).ok_or_else(challenge_invalid)?;
    if blake3::hash(&nonce).as_bytes().as_slice() != nonce_hash.as_slice() {
        return Err(challenge_invalid());
    }
    Ok(nonce)
}

/// The device key the target stores, once the request is signed with it for this challenge.
fn signed_device_key(
    target: &CheckTarget,
    activation_id: Uuid,
    request: &CheckRequest,
    nonce: &[u8; NONCE_LENGTH],
) -> Result<[u8; 32], ApiError> {
    let device_public_key: [u8; 32] =
        target.device_public_key.as_slice().try_into().map_err(|_| challenge_invalid())?;
    let message = check_message(activation_id, request.challenge, nonce);
    if !signature_matches(&device_public_key, &message, &request.signature) {
        return Err(challenge_invalid());
    }
    Ok(device_public_key)
}

fn refusal_entry(activation_id: Uuid, ip: IpAddr, now: DateTime<Utc>, refusal: &ApiError) -> AuditEntry {
    AuditEntry::by_application(AuditAction::CheckRefused, activation_id, ip, now)
        .with_metadata(json!({ "reason": refusal.code() }))
}

fn subject_for<'a>(target: &'a CheckTarget, activation_id: Uuid, device_public_key: &'a [u8; 32]) -> Subject<'a> {
    Subject {
        licence_id: target.licence_id,
        activation_id,
        product_code: &target.product_code,
        device_public_key,
        licence_expires_at: target.licence_expires_at,
        offline_days: target.product_offline_days,
        test: target.licence_is_test,
    }
}

fn signature_matches(device_public_key: &[u8; 32], message: &str, signature: &str) -> bool {
    let (Ok(key), Some(signature)) =
        (VerifyingKey::from_bytes(device_public_key), encoding::decode_array::<64>(signature))
    else {
        return false;
    };
    key.verify_strict(message.as_bytes(), &Signature::from_bytes(&signature)).is_ok()
}

/// Why this computer may no longer use the licence, if it may not. A revoked licence also ended
/// its activation; the application is told the licence was revoked, not just this computer. A
/// check that waited for a revoke to finish sees the ended activation next to the licence as it
/// was before (the lock re-reads only the activation), so the activation's reason counts too.
fn refuse_unusable(target: &CheckTarget, now: DateTime<Utc>) -> Result<(), ApiError> {
    let ended_by_revoke = target.revocation_reason.as_deref() == Some(RevocationReason::LicenceRevoked.as_str());
    if target.licence_revoked_at.is_some() || ended_by_revoke {
        return Err(ApiError::refused(ErrorCode::LicenceRevoked, "the licence was revoked"));
    }
    if target.revoked_at.is_some() {
        let reason = target.revocation_reason.as_deref().unwrap_or("revoked");
        return Err(ApiError::refused(
            ErrorCode::ActivationRevoked,
            format!("this computer's activation ended ({reason})"),
        ));
    }
    if !target.product_active {
        return Err(ApiError::refused(ErrorCode::ProductUnavailable, "the product is no longer available"));
    }
    if target.licence_expires_at.is_some_and(|at| at <= now) {
        return Err(ApiError::refused(ErrorCode::LicenceExpired, "the licence has expired"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
