// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:48.963461
//+ Revised: 	2026/11/22 00:10:48.963461
// -----------------------------------------------------------------------------

//! Database access for an admin's credentials: the password, the authenticator secret (and the
//! step it last accepted) and the recovery codes.

use chrono::{DateTime, Utc};
use sqlx::PgExecutor;
use uuid::Uuid;

use super::step;

pub async fn set_password(executor: impl PgExecutor<'_>, id: Uuid, password_hash: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE admin_users SET password_hash = $2 WHERE id = $1")
        .bind(id)
        .bind(password_hash)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn set_totp(
    executor: impl PgExecutor<'_>,
    id: Uuid,
    ciphertext: &[u8],
    nonce: &[u8],
    last_used_step: u64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE admin_users SET totp_secret_ciphertext = $2, totp_secret_nonce = $3, totp_last_used_step = $4
         WHERE id = $1",
    )
    .bind(id)
    .bind(ciphertext)
    .bind(nonce)
    .bind(step(last_used_step))
    .execute(executor)
    .await?;
    Ok(())
}

/// Records `step` as used, if it is newer than the last one used. `false` means the code (or a
/// later one) was already used: a replay.
pub async fn claim_totp_step(executor: impl PgExecutor<'_>, id: Uuid, step_used: u64) -> Result<bool, sqlx::Error> {
    let claimed = sqlx::query(
        "UPDATE admin_users SET totp_last_used_step = $2
         WHERE id = $1 AND (totp_last_used_step IS NULL OR totp_last_used_step < $2)",
    )
    .bind(id)
    .bind(step(step_used))
    .execute(executor)
    .await?;
    Ok(claimed.rows_affected() == 1)
}

/// Marks the recovery code with this hash as used, if it is one of the admin's unused codes.
pub async fn use_recovery_code(
    executor: impl PgExecutor<'_>,
    admin_id: Uuid,
    code_hash: &[u8; 32],
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let used = sqlx::query(
        "UPDATE admin_recovery_codes SET used_at = $3
         WHERE admin_user_id = $1 AND code_hash = $2 AND used_at IS NULL",
    )
    .bind(admin_id)
    .bind(code_hash.as_slice())
    .bind(now)
    .execute(executor)
    .await?;
    Ok(used.rows_affected() == 1)
}

pub async fn unused_recovery_codes(executor: impl PgExecutor<'_>, admin_id: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM admin_recovery_codes WHERE admin_user_id = $1 AND used_at IS NULL")
        .bind(admin_id)
        .fetch_one(executor)
        .await
}

/// Deletes the admin's codes and stores `hashes` instead. Run in a transaction.
pub async fn replace_recovery_codes(
    transaction: &mut sqlx::PgConnection,
    admin_id: Uuid,
    hashes: &[[u8; 32]],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM admin_recovery_codes WHERE admin_user_id = $1")
        .bind(admin_id)
        .execute(&mut *transaction)
        .await?;
    for hash in hashes {
        sqlx::query("INSERT INTO admin_recovery_codes (id, admin_user_id, code_hash) VALUES ($1, $2, $3)")
            .bind(Uuid::now_v7())
            .bind(admin_id)
            .bind(hash.as_slice())
            .execute(&mut *transaction)
            .await?;
    }
    Ok(())
}
