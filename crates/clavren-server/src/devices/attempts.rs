/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.492570
+ Revised: 	2026/12/29 12:43:02.934482
*/

//! What pairing and signing in with a device share: each try counts towards the sign-in limit of
//! the client's address, and each refusal is logged and audited with its reason, which the client
//! never learns.

use std::net::IpAddr;

use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::audit::{self, AuditAction, AuditEntry};
use crate::http::AppState;
use crate::http::client_ip::limit_key;
use crate::http::error::ApiError;

/// Why a try was refused, for the audit log and the server log only.
#[derive(Debug)]
pub(super) struct Refusal {
    pub reason: &'static str,
    /// The device, only when it exists: a made-up ID is never recorded.
    pub device: Option<Uuid>,
}

impl Refusal {
    pub fn new(reason: &'static str) -> Self {
        Self { reason, device: None }
    }

    pub fn of(device: Uuid, reason: &'static str) -> Self {
        Self { reason, device: Some(device) }
    }
}

/// Runs `work` as one try from `ip`: counted before it runs, so tries sent at once can't all get
/// through, and taken back unless it was refused. `refused` is the one answer for every refusal.
pub(super) async fn counted<T>(
    state: &AppState,
    (ip, now): (IpAddr, DateTime<Utc>),
    work: impl Future<Output = Result<Result<T, Refusal>, ApiError>>,
    refused: fn() -> ApiError,
) -> Result<T, ApiError> {
    let key = limit_key(ip);
    state.login_failures.attempt(std::slice::from_ref(&key), now).map_err(|wait| {
        tracing::warn!(%ip, "device refused: too many failed attempts");
        ApiError::rate_limited(wait)
    })?;
    let outcome = work.await;
    if !matches!(outcome, Ok(Err(_))) {
        state.login_failures.forgive(&key, now);
    }
    match outcome? {
        Ok(done) => Ok(done),
        Err(refusal) => {
            record(state, &refusal, ip, now).await?;
            Err(refused())
        }
    }
}

async fn record(state: &AppState, refusal: &Refusal, ip: IpAddr, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    tracing::warn!(%ip, device = ?refusal.device, reason = refusal.reason, "device refused");
    let entry = AuditEntry {
        admin_user_id: None,
        api_token: None,
        action: AuditAction::DeviceRefused,
        entity_id: refusal.device,
        metadata: json!({ "reason": refusal.reason }),
        ip_address: Some(ip),
        at: now,
    };
    audit::record(&state.pool, entry).await
}
