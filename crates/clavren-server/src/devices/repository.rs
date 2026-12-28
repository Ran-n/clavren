/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.724043
+ Revised: 	2026/12/28 15:17:10.724043
*/

//! Database access for paired devices. Their invites and challenges are in [`codes`].

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

use super::keys::DeviceKey;
use super::pairing::NewDevice;

mod codes;
pub(super) use codes::{delete_invite, insert_challenge, lock_inviting_admin, replace_invite, spend_challenge};

/// The admin a device or an invite belongs to.
#[derive(FromRow)]
pub(super) struct DeviceAdmin {
    pub id: Uuid,
    pub username: String,
}

/// A device as its admin sees it.
#[derive(Debug, Serialize, FromRow)]
pub struct Device {
    pub id: Uuid,
    pub name: String,
    pub platform: String,
    pub created_at: DateTime<Utc>,
    /// Its last sign-in; `None` until the first.
    pub last_used_at: Option<DateTime<Utc>>,
    /// The device the request comes from.
    pub current: bool,
}

pub(super) async fn insert_device(
    executor: impl PgExecutor<'_>,
    admin_id: Uuid,
    device: &NewDevice,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_devices (id, admin_user_id, name, platform, public_key, alert_token_hash, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(device.id)
    .bind(admin_id)
    .bind(&device.name)
    .bind(&device.platform)
    .bind(device.key.as_spki())
    .bind(device.alert_token_hash.as_slice())
    .bind(device.created_at)
    .execute(executor)
    .await?;
    Ok(())
}

/// The device's key; `None` when there is no such device.
pub(super) async fn find_key(executor: impl PgExecutor<'_>, device: Uuid) -> Result<Option<DeviceKey>, sqlx::Error> {
    let spki: Option<Vec<u8>> = sqlx::query_scalar("SELECT public_key FROM admin_devices WHERE id = $1")
        .bind(device)
        .fetch_optional(executor)
        .await?;
    match spki.map(|spki| DeviceKey::parse(&spki)) {
        None => Ok(None),
        Some(Some(key)) => Ok(Some(key)),
        // only keys that parse are stored: the database holds something Clavren didn't write
        Some(None) => Err(sqlx::Error::Decode("a stored device key can't be read".into())),
    }
}

/// The device's admin, when enabled, their row locked until the transaction ends.
pub(super) async fn lock_admin_of(
    executor: impl PgExecutor<'_>,
    device: Uuid,
) -> Result<Option<DeviceAdmin>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.id, a.username FROM admin_users a JOIN admin_devices d ON d.admin_user_id = a.id
         WHERE d.id = $1 AND a.disabled_at IS NULL FOR NO KEY UPDATE OF a",
    )
    .bind(device)
    .fetch_optional(executor)
    .await
}

/// Records a sign-in; `false` when the device is gone.
pub(super) async fn record_use(
    executor: impl PgExecutor<'_>,
    device: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let used = sqlx::query("UPDATE admin_devices SET last_used_at = $2 WHERE id = $1")
        .bind(device)
        .bind(now)
        .execute(executor)
        .await?;
    Ok(used.rows_affected() == 1)
}

/// The admin's devices, the first paired first; `current` is the one asking, if a device is.
pub(super) async fn list(
    executor: impl PgExecutor<'_>,
    admin_id: Uuid,
    current: Option<Uuid>,
) -> Result<Vec<Device>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, name, platform, created_at, last_used_at, id IS NOT DISTINCT FROM $2 AS current
         FROM admin_devices WHERE admin_user_id = $1 ORDER BY created_at, id",
    )
    .bind(admin_id)
    .bind(current)
    .fetch_all(executor)
    .await
}

/// One of the admin's devices, locked until the transaction ends.
pub(super) async fn find_for_update(
    executor: impl PgExecutor<'_>,
    admin_id: Uuid,
    id: Uuid,
    current: Option<Uuid>,
) -> Result<Option<Device>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, name, platform, created_at, last_used_at, id IS NOT DISTINCT FROM $3 AS current
         FROM admin_devices WHERE admin_user_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(admin_id)
    .bind(id)
    .bind(current)
    .fetch_optional(executor)
    .await
}

pub(super) async fn rename(executor: impl PgExecutor<'_>, id: Uuid, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE admin_devices SET name = $2 WHERE id = $1").bind(id).bind(name).execute(executor).await?;
    Ok(())
}

/// Deletes the device, and with it its sessions.
pub(super) async fn delete(executor: impl PgExecutor<'_>, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM admin_devices WHERE id = $1").bind(id).execute(executor).await?;
    Ok(())
}
