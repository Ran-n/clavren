/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.825152
+ Revised: 	2026/12/28 15:17:10.825152
*/

//! Signing in with a paired device: the server gives a challenge, the device signs it together with
//! the address it connects to and its own ID, and the signature opens a session.

use std::net::IpAddr;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, TimeDelta, Utc};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::attempts::{Refusal, counted};
use super::repository;
use crate::admin_auth::login::SignedInAdmin;
use crate::admin_auth::{self, sessions};
use crate::audit::{self, AuditAction, AuditEntry};
use crate::crypto::random::random_bytes;
use crate::http::AppState;
use crate::http::client_ip::limit_key;
use crate::http::error::ApiError;

pub const CHALLENGE_LIFETIME: TimeDelta = TimeDelta::minutes(2);
const CHALLENGE_BYTES: usize = 32;
/// The first signed line: a signature made for anything else is never taken for a sign-in.
const PURPOSE: &str = "clavren-admin-device-v1";

pub struct Challenge {
    pub challenge: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct SessionRequest {
    pub device: Uuid,
    pub challenge: String,
    pub signature: String,
}

/// A challenge for `device`, which may not exist: the answer and the work are the same. Every one
/// counts towards its own limit, since counting only the unknown ones would tell them apart.
pub async fn challenge(state: &AppState, device: Uuid, ip: IpAddr) -> Result<Challenge, ApiError> {
    let now = state.clock.now();
    state.public_limits.device_challenges.hit(&limit_key(ip), now).map_err(ApiError::rate_limited)?;
    let bytes = random_bytes::<CHALLENGE_BYTES>().map_err(ApiError::internal)?;
    let expires_at = now + CHALLENGE_LIFETIME;
    repository::insert_challenge(&state.pool, &challenge_hash(&bytes), device, expires_at).await?;
    Ok(Challenge { challenge: URL_SAFE_NO_PAD.encode(bytes), expires_at })
}

pub async fn sign_in(state: &AppState, request: SessionRequest, ip: IpAddr) -> Result<SignedInAdmin, ApiError> {
    let now = state.clock.now();
    let work = async {
        match check(state, &request, now).await? {
            Ok(()) => open_session(state, request.device, ip, now).await,
            Err(refusal) => Ok(Err(refusal)),
        }
    };
    let admin = counted(state, (ip, now), work, ApiError::device_refused).await?;
    tracing::info!(admin = %admin.username, device = %request.device, %ip, "admin signed in with a device");
    Ok(admin)
}

/// The challenge is this device's and still good, and the signature over it is the device's. The
/// challenge is spent whatever comes after.
async fn check(
    state: &AppState,
    request: &SessionRequest,
    now: DateTime<Utc>,
) -> Result<Result<(), Refusal>, ApiError> {
    let device = request.device;
    let challenge = URL_SAFE_NO_PAD.decode(&request.challenge).unwrap_or_default();
    let fresh = repository::spend_challenge(&state.pool, &challenge_hash(&challenge), device, now).await?;
    let Some(key) = repository::find_key(&state.pool, device).await? else {
        return Ok(Err(Refusal::new("unknown_device")));
    };
    if !fresh {
        return Ok(Err(Refusal::of(device, "challenge")));
    }
    // from the server's own values: its address, and the ID and challenge in the spelling it gave
    let text = signed_text(&state.settings.public_url, device, &challenge);
    let signature = URL_SAFE_NO_PAD.decode(&request.signature).unwrap_or_default();
    if key.verifies(text.as_bytes(), &signature) { Ok(Ok(())) } else { Ok(Err(Refusal::of(device, "signature"))) }
}

/// Opens the session. The admin's row is locked before the device's, the order pairing, disabling
/// and resetting use; a device removed since the check is refused.
async fn open_session(
    state: &AppState,
    device: Uuid,
    ip: IpAddr,
    now: DateTime<Utc>,
) -> Result<Result<SignedInAdmin, Refusal>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let admin = repository::lock_admin_of(&mut *transaction, device).await?;
    let Some(admin) = admin else { return Ok(Err(Refusal::new("unknown_device"))) };
    if !repository::record_use(&mut *transaction, device, now).await? {
        return Ok(Err(Refusal::new("unknown_device")));
    }
    let session =
        sessions::create_for_device(&mut *transaction, admin.id, device, now).await.map_err(ApiError::internal)?;
    admin_auth::repository::record_login(&mut *transaction, admin.id, now).await?;
    let entry = AuditEntry::admin_account(AuditAction::AdminLogin, Some(admin.id), Some(admin.id), Some(ip), now)
        .with_metadata(json!({ "device": device }));
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    Ok(Ok(SignedInAdmin { id: admin.id, username: admin.username, session }))
}

fn challenge_hash(challenge: &[u8]) -> [u8; 32] {
    *blake3::hash(challenge).as_bytes()
}

/// What the device signs, for the server at `public_url`.
fn signed_text(public_url: &str, device: Uuid, challenge: &[u8]) -> String {
    let challenge = URL_SAFE_NO_PAD.encode(challenge);
    format!("{PURPOSE}\n{}\n{device}\n{challenge}", signed_host(public_url))
}

/// The host of `public_url` in one spelling: lowercase, without the DNS root's final dot, and with
/// its port only when it isn't the scheme's own.
fn signed_host(public_url: &str) -> String {
    let url = public_url.to_lowercase();
    let (scheme, address) = url.split_once("://").unwrap_or(("https", &url));
    let own_port = if scheme == "http" { ":80" } else { ":443" };
    let address = address.strip_suffix(own_port).unwrap_or(address);
    match address.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => {
            format!("{}:{port}", host.trim_end_matches('.'))
        }
        _ => address.trim_end_matches('.').to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The vector of docs/api.md, which the app's tests can use too.
    #[test]
    fn the_signed_text_is_the_documented_one() {
        let device = Uuid::parse_str("01900000-0000-7000-8000-000000000001").unwrap();
        let bytes: Vec<u8> = (0..32).collect();
        assert_eq!(
            signed_text("https://licences.example.com", device, &bytes),
            "clavren-admin-device-v1\nlicences.example.com\n01900000-0000-7000-8000-000000000001\n\
             AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8"
        );
    }

    #[test]
    fn the_host_has_one_spelling_and_only_an_unusual_port() {
        for (url, host) in [
            ("https://Licences.Example.com", "licences.example.com"),
            ("https://licences.example.com:443", "licences.example.com"),
            ("https://licences.example.com.", "licences.example.com"),
            ("https://licences.example.com.:8443", "licences.example.com:8443"),
            ("https://licences.example.com:80", "licences.example.com:80"),
            ("http://localhost", "localhost"),
            ("http://localhost:80", "localhost"),
            ("http://127.0.0.1:8091", "127.0.0.1:8091"),
            ("http://[::1]:8091", "[::1]:8091"),
            ("http://[::1]", "[::1]"),
        ] {
            assert_eq!(signed_host(url), host, "{url}");
        }
    }
}
