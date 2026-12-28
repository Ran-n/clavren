/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.521836
+ Revised: 	2026/12/28 15:17:10.521836
*/

//! What goes without anybody asking for it: every device of an admin who is reset or disabled, and
//! the invites and challenges nobody used in time.

use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::audit::{self, Actor, AuditAction};

/// Removes the admin's devices, with their sessions, and their invite; returns how many devices.
/// Run it in the transaction that disables or resets the admin, after the change to their row, so
/// a device being paired at that moment is removed too or never made.
pub async fn remove_all(connection: &mut PgConnection, admin_id: Uuid, now: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    sqlx::query("DELETE FROM admin_device_invites WHERE admin_user_id = $1")
        .bind(admin_id)
        .execute(&mut *connection)
        .await?;
    let removed: Vec<Uuid> = sqlx::query_scalar("DELETE FROM admin_devices WHERE admin_user_id = $1 RETURNING id")
        .bind(admin_id)
        .fetch_all(&mut *connection)
        .await?;
    audit::record_for_each(connection, &Actor::system(now), AuditAction::DeviceRemoved, &removed, json!({})).await?;
    Ok(removed.len() as u64)
}

/// Deletes the invites and challenges that ran out; returns how many.
pub async fn delete_expired(pool: &PgPool, now: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    let invites =
        sqlx::query("DELETE FROM admin_device_invites WHERE expires_at <= $1").bind(now).execute(pool).await?;
    let challenges =
        sqlx::query("DELETE FROM admin_device_challenges WHERE expires_at <= $1").bind(now).execute(pool).await?;
    Ok(invites.rows_affected() + challenges.rows_affected())
}
