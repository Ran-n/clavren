/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.757700
+ Revised: 	2026/12/28 15:17:10.757700
*/

//! Database access for what pairs a device and lets it sign in, once each: invites and challenges.

use chrono::{DateTime, Utc};
use sqlx::PgExecutor;
use uuid::Uuid;

use super::DeviceAdmin;

/// Stores the admin's invite, in place of an earlier one.
pub async fn replace_invite(
    executor: impl PgExecutor<'_>,
    admin_id: Uuid,
    code_hash: &[u8; 32],
    expires_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_device_invites (admin_user_id, code_hash, expires_at) VALUES ($1, $2, $3)
         ON CONFLICT (admin_user_id) DO UPDATE SET code_hash = EXCLUDED.code_hash, expires_at = EXCLUDED.expires_at",
    )
    .bind(admin_id)
    .bind(code_hash.as_slice())
    .bind(expires_at)
    .execute(executor)
    .await?;
    Ok(())
}

/// The enabled admin with this live invite, their row locked until the transaction ends.
pub async fn lock_inviting_admin(
    executor: impl PgExecutor<'_>,
    code_hash: &[u8; 32],
    now: DateTime<Utc>,
) -> Result<Option<DeviceAdmin>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.id, a.username FROM admin_users a JOIN admin_device_invites i ON i.admin_user_id = a.id
         WHERE i.code_hash = $1 AND i.expires_at > $2 AND a.disabled_at IS NULL FOR NO KEY UPDATE OF a",
    )
    .bind(code_hash.as_slice())
    .bind(now)
    .fetch_optional(executor)
    .await
}

/// Whether the invite was still there to spend.
pub async fn delete_invite(
    executor: impl PgExecutor<'_>,
    admin_id: Uuid,
    code_hash: &[u8; 32],
) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query("DELETE FROM admin_device_invites WHERE admin_user_id = $1 AND code_hash = $2")
        .bind(admin_id)
        .bind(code_hash.as_slice())
        .execute(executor)
        .await?;
    Ok(deleted.rows_affected() == 1)
}

pub async fn insert_challenge(
    executor: impl PgExecutor<'_>,
    challenge_hash: &[u8; 32],
    device: Uuid,
    expires_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO admin_device_challenges (challenge_hash, device_id, expires_at) VALUES ($1, $2, $3)")
        .bind(challenge_hash.as_slice())
        .bind(device)
        .bind(expires_at)
        .execute(executor)
        .await?;
    Ok(())
}

/// Deletes the challenge if it was given to `device`; whether it was, and was still good. One
/// statement, so two sign-ins can't both use it.
pub async fn spend_challenge(
    executor: impl PgExecutor<'_>,
    challenge_hash: &[u8; 32],
    device: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let fresh: Option<bool> = sqlx::query_scalar(
        "DELETE FROM admin_device_challenges WHERE challenge_hash = $1 AND device_id = $2 RETURNING expires_at > $3",
    )
    .bind(challenge_hash.as_slice())
    .bind(device)
    .bind(now)
    .fetch_optional(executor)
    .await?;
    Ok(fresh.unwrap_or(false))
}
