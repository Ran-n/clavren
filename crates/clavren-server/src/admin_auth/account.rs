/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 19:43:34.824500
+ Revised: 	2026/12/28 22:41:22.058923
*/

//! What a signed-in admin can change about their own account: password, recovery codes and
//! authenticator app. Each needs a session from a password sign-in and asks for the password again;
//! failed attempts count towards the login rate limit, so a stolen session can't be used to guess it.

use std::net::IpAddr;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use sqlx::{Postgres, Transaction};

use super::factors::second_factor_matches;
use super::guard::SignedIn;
use super::repository::{self, AdminRecord};
use super::{passwords, recovery_codes, sessions, totp};
use crate::audit::{self, AuditAction, AuditEntry};
use crate::http::AppState;
use crate::http::error::ApiError;

#[derive(Deserialize)]
pub struct ChangePassword {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Deserialize)]
pub struct ConfirmIdentity {
    pub password: String,
    pub code: String,
}

#[derive(Deserialize)]
pub struct ReplaceAuthenticator {
    pub password: String,
    /// The Base32 secret from [`new_authenticator_secret`].
    pub secret: String,
    /// A code from the app, set up with the new secret.
    pub code: String,
}

pub struct NewAuthenticatorSecret {
    pub secret: String,
    pub uri: String,
}

/// Sets a new password and signs the admin out everywhere else.
pub async fn change_password(
    state: &AppState,
    signed_in: &SignedIn,
    request: ChangePassword,
    ip: IpAddr,
) -> Result<(), ApiError> {
    let admin = confirm_password(state, signed_in, request.current_password, ip).await?;
    passwords::validate_new(&request.new_password).map_err(|error| ApiError::weak_password(error.to_string()))?;
    let hash = passwords::hash(request.new_password).await.map_err(ApiError::internal)?;
    let now = state.clock.now();
    let mut transaction = begin_unchanged(state, &admin).await?;
    repository::set_password(&mut *transaction, admin.id, &hash).await?;
    let others = sessions::revoke_all(&mut *transaction, admin.id, Some(signed_in.session.session_id), now).await?;
    let entry =
        AuditEntry::admin_account(AuditAction::AdminPasswordChanged, Some(admin.id), Some(admin.id), Some(ip), now)
            .with_metadata(json!({ "sessions_revoked": others }));
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(admin = %admin.username, sessions_revoked = others, "admin changed their password");
    Ok(())
}

/// Replaces all recovery codes; returns the new ones (shown once).
pub async fn regenerate_recovery_codes(
    state: &AppState,
    signed_in: &SignedIn,
    request: ConfirmIdentity,
    ip: IpAddr,
) -> Result<Vec<String>, ApiError> {
    let admin = confirm_identity(state, signed_in, request, ip).await?;
    let now = state.clock.now();
    let (codes, hashes) = new_recovery_codes()?;
    let mut transaction = begin_unchanged(state, &admin).await?;
    repository::replace_recovery_codes(&mut transaction, admin.id, &hashes).await?;
    let entry = AuditEntry::admin_account(
        AuditAction::AdminRecoveryCodesRegenerated,
        Some(admin.id),
        Some(admin.id),
        Some(ip),
        now,
    );
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(admin = %admin.username, "admin regenerated their recovery codes");
    Ok(codes)
}

/// The signed-in admin, once the password and the authenticator (or a recovery) code are right; a
/// paired device's session is refused.
pub async fn confirm_identity(
    state: &AppState,
    signed_in: &SignedIn,
    request: ConfirmIdentity,
    ip: IpAddr,
) -> Result<AdminRecord, ApiError> {
    let admin = confirm_password(state, signed_in, request.password, ip).await?;
    check_second_factor(state, &admin, &request.code, state.clock.now()).await?;
    Ok(admin)
}

/// A transaction that holds the row of `admin`, whose password was just checked. Refused when they were
/// disabled or reset since the check: what follows would outlive that.
pub async fn begin_unchanged(
    state: &AppState,
    admin: &AdminRecord,
) -> Result<Transaction<'static, Postgres>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    if repository::lock_unchanged(&mut *transaction, admin).await? {
        Ok(transaction)
    } else {
        Err(ApiError::invalid_credentials())
    }
}

/// The authenticator (or a recovery) code must match; a wrong one counts towards the login limit.
async fn check_second_factor(
    state: &AppState,
    admin: &AdminRecord,
    code: &str,
    now: DateTime<Utc>,
) -> Result<(), ApiError> {
    if second_factor_matches(state, admin, code, now).await? {
        return Ok(());
    }
    state.login_failures.record_failure(&username_key(admin), now);
    Err(ApiError::invalid_credentials())
}

/// Fresh recovery codes, as the admin is shown them, and their hashes as they are stored.
fn new_recovery_codes() -> Result<(Vec<String>, Vec<[u8; 32]>), ApiError> {
    let codes = recovery_codes::generate().map_err(ApiError::internal)?;
    let hashes = recovery_codes::hash_all(&codes)
        .ok_or_else(|| ApiError::internal("a new recovery code doesn't read back as one"))?;
    Ok((codes, hashes))
}

/// A fresh secret to set up in the authenticator app. Nothing is stored until
/// [`replace_authenticator`] confirms a code made with it.
pub fn new_authenticator_secret(signed_in: &SignedIn) -> Result<NewAuthenticatorSecret, ApiError> {
    signed_in.require_password_session()?;
    let secret = totp::new_secret().map_err(ApiError::internal)?;
    let uri = totp::setup_uri(&secret, &signed_in.session.username).map_err(ApiError::internal)?;
    Ok(NewAuthenticatorSecret { secret: totp::secret_text(&secret), uri })
}

pub async fn replace_authenticator(
    state: &AppState,
    signed_in: &SignedIn,
    request: ReplaceAuthenticator,
    ip: IpAddr,
) -> Result<(), ApiError> {
    let admin = confirm_password(state, signed_in, request.password, ip).await?;
    let secret = totp::secret_from_text(&request.secret).ok_or_else(|| {
        ApiError::invalid_request("the secret must be a 20-byte Base32 key, as the setup answer gives it")
    })?;
    let now = state.clock.now();
    let step = totp::matching_step(&secret, &admin.username, request.code.trim(), now)
        .ok_or_else(|| ApiError::invalid_request("the code doesn't match the new secret; check the app's clock"))?;
    let sealed = totp::seal(&state.keys, admin.id, &secret).map_err(ApiError::internal)?;
    let mut transaction = begin_unchanged(state, &admin).await?;
    repository::set_totp(&mut *transaction, admin.id, &sealed.ciphertext, &sealed.nonce, step).await?;
    let entry = AuditEntry::admin_account(AuditAction::AdminTotpChanged, Some(admin.id), Some(admin.id), Some(ip), now);
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(admin = %admin.username, "admin set up a new authenticator app");
    Ok(())
}

/// The signed-in admin, once the password is right; a paired device's session is refused first.
async fn confirm_password(
    state: &AppState,
    signed_in: &SignedIn,
    password: String,
    ip: IpAddr,
) -> Result<AdminRecord, ApiError> {
    signed_in.require_password_session()?;
    let admin = find_signed_in(state, signed_in).await?;
    let key = username_key(&admin);
    let now = state.clock.now();
    // counted first, as at sign-in, and taken back when the password is right
    state.login_failures.attempt(std::slice::from_ref(&key), now).map_err(ApiError::rate_limited)?;
    // only a wrong password stays counted: a check that couldn't run says nothing about the guess
    match passwords::verify(password, admin.password_hash.clone()).await {
        Ok(true) => {
            state.login_failures.forgive(&key, now);
            Ok(admin)
        }
        Ok(false) => {
            tracing::warn!(admin = %admin.username, %ip, "wrong password when changing account settings");
            Err(ApiError::invalid_credentials())
        }
        Err(error) => {
            state.login_failures.forgive(&key, now);
            Err(ApiError::internal(error))
        }
    }
}

/// The admin the signed-in session belongs to.
async fn find_signed_in(state: &AppState, signed_in: &SignedIn) -> Result<AdminRecord, ApiError> {
    repository::find_by_id(&state.pool, signed_in.session.admin_user_id).await?.ok_or_else(ApiError::unauthorized)
}

/// The same key login uses, so both kinds of failure share one limit.
fn username_key(admin: &AdminRecord) -> String {
    super::login::username_key(&admin.username)
}
