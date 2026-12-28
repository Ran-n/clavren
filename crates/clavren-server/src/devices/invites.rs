/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.550090
+ Revised: 	2026/12/28 22:23:00.590687
*/

//! The invite that pairs one device: a code of 128 random bits, for ten minutes, of which only the
//! hash is stored. Making one asks for the password and an authenticator code, so neither a stolen
//! session nor a paired device can add devices.

use std::net::IpAddr;

use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use sqlx::PgExecutor;
use uuid::Uuid;

use super::repository;
use crate::admin_auth;
use crate::admin_auth::account::{self, ConfirmIdentity};
use crate::admin_auth::guard::SignedIn;
use crate::admin_auth::recovery_codes;
use crate::audit::{self, Actor, AuditAction, AuditEntry};
use crate::http::AppState;
use crate::http::error::ApiError;

pub const LIFETIME: TimeDelta = TimeDelta::minutes(10);

/// An invite as the admin is shown it, once.
pub struct Invite {
    pub code: String,
    pub expires_at: DateTime<Utc>,
}

/// What the QR code holds.
#[derive(Serialize)]
struct QrText<'a> {
    v: u8,
    server: &'a str,
    code: &'a str,
}

impl Invite {
    /// The text of the QR code the app scans; `server` is the public address.
    pub fn qr_text(&self, server: &str) -> Result<String, serde_json::Error> {
        serde_json::to_string(&QrText { v: 1, server, code: &self.code })
    }
}

/// A new invite for the signed-in admin, in place of an earlier one.
pub async fn create(
    state: &AppState,
    signed_in: &SignedIn,
    request: ConfirmIdentity,
    ip: IpAddr,
) -> Result<Invite, ApiError> {
    let admin = account::confirm_identity(state, signed_in, request, ip).await?;
    let now = state.clock.now();
    let mut transaction = state.pool.begin().await?;
    // a reset or a disable in between took the invites it saw: this one must not outlive it
    if !admin_auth::repository::lock_unchanged(&mut *transaction, &admin).await? {
        return Err(ApiError::invalid_credentials());
    }
    let invite = issue(&mut *transaction, admin.id, now).await?;
    let entry = AuditEntry::by_without_id(&Actor::admin(admin.id, ip, now), AuditAction::DeviceInvited);
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(admin = %admin.username, "admin invited a device");
    Ok(invite)
}

/// Stores a new invite for the admin. The one way to make one without the admin's password, so only
/// [`create`] and the tests' server call it.
pub async fn issue(executor: impl PgExecutor<'_>, admin_id: Uuid, now: DateTime<Utc>) -> Result<Invite, ApiError> {
    let code = recovery_codes::new_code().map_err(ApiError::internal)?;
    let hash = code_hash(&code).ok_or_else(|| ApiError::internal("a new invite code doesn't read back as one"))?;
    let expires_at = now + LIFETIME;
    repository::replace_invite(executor, admin_id, &hash, expires_at).await?;
    Ok(Invite { code, expires_at })
}

/// The stored form of a code, however it was typed; `None` when it can't be one. Invites are written
/// like recovery codes: the same length and alphabet, in the same groups.
pub(super) fn code_hash(typed: &str) -> Option<[u8; 32]> {
    recovery_codes::normalize(typed).map(|canonical| recovery_codes::hash(&canonical))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_qr_code_holds_the_version_the_server_and_the_code() {
        let invite = Invite { code: "ABCDE-F".into(), expires_at: DateTime::UNIX_EPOCH };
        let text = invite.qr_text("https://licences.example.com").unwrap();
        assert_eq!(text, r#"{"v":1,"server":"https://licences.example.com","code":"ABCDE-F"}"#);
    }
}
