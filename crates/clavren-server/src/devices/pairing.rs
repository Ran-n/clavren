/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.693797
+ Revised: 	2026/12/28 15:17:10.693797
*/

//! Pairing: an invite's code and the public half of a new key make a device, and the device gets
//! its alert token, once. The request is checked whole before the invite is spent.

use std::net::IpAddr;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use super::attempts::{Refusal, counted};
use super::keys::{Algorithm, DeviceKey};
use super::{invites, repository};
use crate::admin_auth::sessions::token_hash;
use crate::audit::{self, Actor, AuditAction, AuditEntry};
use crate::crypto::random::random_bytes;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::fields;

pub const MAX_NAME: usize = 100;
const MAX_PLATFORM: usize = 32;
const ALERT_TOKEN_BYTES: usize = 32;

#[derive(Deserialize)]
pub struct PairRequest {
    pub code: String,
    pub name: String,
    pub platform: String,
    pub algorithm: Algorithm,
    pub public_key: String,
}

/// A device about to be stored, every field checked.
pub(super) struct NewDevice {
    pub id: Uuid,
    pub name: String,
    pub platform: String,
    pub key: DeviceKey,
    pub alert_token_hash: [u8; 32],
    pub created_at: DateTime<Utc>,
}

pub struct Paired {
    pub device: Uuid,
    pub username: String,
    /// Given only now; the server keeps its hash.
    pub alert_token: String,
}

pub async fn pair(state: &AppState, request: PairRequest, ip: IpAddr) -> Result<Paired, ApiError> {
    let now = state.clock.now();
    let alert_token = URL_SAFE_NO_PAD.encode(random_bytes::<ALERT_TOKEN_BYTES>().map_err(ApiError::internal)?);
    let device = NewDevice {
        id: Uuid::now_v7(),
        name: fields::required("name", &request.name, MAX_NAME)?,
        platform: platform(&request.platform)?,
        key: public_key(request.algorithm, &request.public_key)?,
        alert_token_hash: token_hash(&alert_token),
        created_at: now,
    };
    let work = redeem(state, &request.code, &device, ip);
    let username = counted(state, (ip, now), work, ApiError::invite_invalid).await?;
    tracing::info!(admin = %username, device = %device.id, platform = %device.platform, "device paired");
    Ok(Paired { device: device.id, username, alert_token })
}

/// Spends the invite and stores the device, both or neither; answers the admin's username.
async fn redeem(
    state: &AppState,
    code: &str,
    device: &NewDevice,
    ip: IpAddr,
) -> Result<Result<String, Refusal>, ApiError> {
    let now = device.created_at;
    let Some(hash) = invites::code_hash(code) else { return Ok(Err(Refusal::new("invite"))) };
    let mut transaction = state.pool.begin().await?;
    let Some(admin) = spend_invite(&mut transaction, &hash, now).await? else {
        return Ok(Err(Refusal::new("invite")));
    };
    repository::insert_device(&mut *transaction, admin.id, device).await?;
    let entry = AuditEntry::by(&Actor::admin(admin.id, ip, now), AuditAction::DevicePaired, device.id)
        .with_metadata(json!({ "name": device.name, "platform": device.platform }));
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    Ok(Ok(admin.username))
}

/// The admin whose invite it was. Their row is locked first, as disabling and resetting do, so an
/// invite is either spent before the admin's devices are removed, or not at all.
async fn spend_invite(
    connection: &mut PgConnection,
    code_hash: &[u8; 32],
    now: DateTime<Utc>,
) -> Result<Option<repository::DeviceAdmin>, sqlx::Error> {
    let Some(admin) = repository::lock_inviting_admin(&mut *connection, code_hash, now).await? else {
        return Ok(None);
    };
    let spent = repository::delete_invite(connection, admin.id, code_hash).await?;
    Ok(spent.then_some(admin))
}

fn platform(text: &str) -> Result<String, ApiError> {
    let platform = fields::required("platform", text, MAX_PLATFORM)?;
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-".contains(&byte);
    if platform.bytes().all(plain) {
        Ok(platform)
    } else {
        Err(ApiError::invalid_request("platform must be lowercase letters, digits, - and _ only"))
    }
}

fn public_key(algorithm: Algorithm, text: &str) -> Result<DeviceKey, ApiError> {
    URL_SAFE_NO_PAD
        .decode(text)
        .ok()
        .and_then(|spki| DeviceKey::parse(&spki))
        .filter(|key| key.algorithm() == algorithm)
        .ok_or_else(|| {
            ApiError::invalid_request("public_key must be a P-256 key for es256, or a 2048-bit RSA key for rs256")
        })
}
