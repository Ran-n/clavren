/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.585967
+ Revised: 	2026/12/29 12:43:00.162872
*/

//! Making, listing and revoking an admin's own API tokens. Making one asks for the password and an
//! authenticator code from a password sign-in, so neither a stolen session nor a paired device can.

use std::net::IpAddr;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::repository::{self, ApiToken};
use crate::admin_auth::account::{self, ConfirmIdentity};
use crate::admin_auth::guard::SignedIn;
use crate::admin_auth::sessions::token_hash;
use crate::audit::{self, Actor, AuditAction, AuditEntry};
use crate::crypto::random::random_bytes;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::fields;

/// What a token that only reads starts with, so people and leak scanners recognise one.
pub const READ_PREFIX: &str = "clavren_read_";
/// What a token that also changes things starts with.
pub const CHANGE_PREFIX: &str = "clavren_change_";
const TOKEN_BYTES: usize = 32;
const MAX_NAME: usize = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewToken {
    password: String,
    code: String,
    name: String,
    #[serde(default)]
    reads_personal_data: bool,
    #[serde(default)]
    makes_changes: bool,
}

/// A new token for the signed-in admin, and its text, which is never shown again.
pub async fn create(
    state: &AppState,
    signed_in: &SignedIn,
    request: NewToken,
    ip: IpAddr,
) -> Result<(ApiToken, String), ApiError> {
    signed_in.require_password_session()?;
    // before the code is spent on a request that can't succeed
    let name = fields::required("name", &request.name, MAX_NAME)?;
    if request.makes_changes && !request.reads_personal_data {
        return Err(ApiError::invalid_request(
            "a token that makes changes has to see personal data too: the answers to them name people",
        ));
    }
    let identity = ConfirmIdentity { password: request.password, code: request.code };
    let admin = account::confirm_identity(state, signed_in, identity, ip).await?;
    let now = state.clock.now();
    let secret = random_bytes::<TOKEN_BYTES>().map_err(ApiError::internal)?;
    let prefix = if request.makes_changes { CHANGE_PREFIX } else { READ_PREFIX };
    let text = format!("{prefix}{}", URL_SAFE_NO_PAD.encode(secret));
    let token = ApiToken {
        id: Uuid::now_v7(),
        name,
        reads_personal_data: request.reads_personal_data,
        makes_changes: request.makes_changes,
        created_at: now,
        last_used_at: None,
    };
    let mut transaction = account::begin_unchanged(state, &admin).await?;
    repository::insert(&mut *transaction, admin.id, &token, &token_hash(&text)).await?;
    let metadata = json!({
        "name": token.name,
        "reads_personal_data": token.reads_personal_data,
        "makes_changes": token.makes_changes,
    });
    let entry = AuditEntry::by(&Actor::admin(admin.id, ip, now), AuditAction::ApiTokenCreated, token.id)
        .with_metadata(metadata);
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(admin = %admin.username, token = %token.id, makes_changes = token.makes_changes, "API token made");
    Ok((token, text))
}

pub async fn list(state: &AppState, signed_in: &SignedIn) -> Result<Vec<ApiToken>, ApiError> {
    Ok(repository::list(&state.pool, signed_in.session.admin_user_id).await?)
}

/// Revokes the token: it opens nothing from the next request on.
pub async fn revoke(state: &AppState, signed_in: &SignedIn, id: Uuid, ip: IpAddr) -> Result<(), ApiError> {
    let session = &signed_in.session;
    let mut transaction = state.pool.begin().await?;
    let name =
        repository::delete(&mut *transaction, session.admin_user_id, id).await?.ok_or_else(ApiError::not_found)?;
    let actor = Actor::admin(session.admin_user_id, ip, state.clock.now());
    let entry = AuditEntry::by(&actor, AuditAction::ApiTokenRevoked, id).with_metadata(json!({ "name": name }));
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(admin = %session.username, token = %id, "API token revoked");
    Ok(())
}
