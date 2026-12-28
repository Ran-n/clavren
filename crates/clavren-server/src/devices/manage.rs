/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.636154
+ Revised: 	2026/12/28 15:17:10.636154
*/

//! An admin's own devices: listing, renaming and removing them. Another admin's device answers as
//! one that doesn't exist.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use std::net::IpAddr;
use uuid::Uuid;

use super::pairing::MAX_NAME;
use super::repository::{self, Device};
use crate::admin_auth::guard::SignedIn;
use crate::audit::{self, Actor, AuditAction, AuditEntry};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::fields;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    pub name: String,
}

pub async fn list(state: &AppState, signed_in: &SignedIn) -> Result<Vec<Device>, ApiError> {
    let session = &signed_in.session;
    Ok(repository::list(&state.pool, session.admin_user_id, session.device_id).await?)
}

/// The device, renamed. The name it already has changes nothing, the audit log included.
pub async fn rename(
    state: &AppState,
    signed_in: &SignedIn,
    (id, request): (Uuid, Rename),
    ip: IpAddr,
) -> Result<Device, ApiError> {
    let name = fields::required("name", &request.name, MAX_NAME)?;
    let session = &signed_in.session;
    let mut transaction = state.pool.begin().await?;
    let device = repository::find_for_update(&mut *transaction, session.admin_user_id, id, session.device_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if device.name == name {
        return Ok(device);
    }
    repository::rename(&mut *transaction, id, &name).await?;
    let entry = AuditEntry::by(&actor(signed_in, ip, state.clock.now()), AuditAction::DeviceRenamed, id)
        .with_metadata(json!({ "from": device.name, "to": name }));
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(admin = %session.username, device = %id, "device renamed");
    Ok(Device { name, ..device })
}

/// Removes the device: its sessions end, and its key and alert token stop working.
pub async fn remove(state: &AppState, signed_in: &SignedIn, id: Uuid, ip: IpAddr) -> Result<(), ApiError> {
    let session = &signed_in.session;
    let mut transaction = state.pool.begin().await?;
    let device = repository::find_for_update(&mut *transaction, session.admin_user_id, id, session.device_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    repository::delete(&mut *transaction, id).await?;
    let entry = AuditEntry::by(&actor(signed_in, ip, state.clock.now()), AuditAction::DeviceRemoved, id)
        .with_metadata(json!({ "name": device.name }));
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(admin = %session.username, device = %id, "device removed");
    Ok(())
}

fn actor(signed_in: &SignedIn, ip: IpAddr, at: DateTime<Utc>) -> Actor {
    Actor::admin(signed_in.session.admin_user_id, ip, at)
}
