/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 19:43:35.314774
+ Revised: 	2026/12/28 22:23:00.553253
*/

//! Database access for admin accounts: finding, creating, enabling and disabling them. Their
//! passwords, authenticator secrets and recovery codes are in [`credentials`].

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

mod credentials;
pub use credentials::{
    claim_totp_step, replace_recovery_codes, set_password, set_totp, unused_recovery_codes, use_recovery_code,
};

#[derive(Debug, Clone, FromRow)]
pub struct AdminRecord {
    pub id: Uuid,
    pub username: String,
    pub password_hash: String,
    pub totp_secret_ciphertext: Vec<u8>,
    pub totp_secret_nonce: Vec<u8>,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub disabled_at: Option<DateTime<Utc>>,
}

/// Everything needed to create an admin or replace their credentials.
pub struct Credentials {
    pub password_hash: String,
    pub totp_secret_ciphertext: Vec<u8>,
    pub totp_secret_nonce: Vec<u8>,
    /// The step of the code used to confirm the authenticator, so it can't be reused to log in.
    pub totp_last_used_step: u64,
    pub recovery_code_hashes: Vec<[u8; 32]>,
}

/// `SELECT <every AdminRecord column> FROM admin_users <rest>`, as one literal: sqlx only accepts
/// SQL fixed at compile time.
macro_rules! select_admins {
    ($rest:literal) => {
        concat!(
            "SELECT id, username, password_hash, totp_secret_ciphertext, totp_secret_nonce, created_at, last_login_at, ",
            "disabled_at FROM admin_users ",
            $rest
        )
    };
}

pub async fn find_by_username(
    executor: impl PgExecutor<'_>,
    username: &str,
) -> Result<Option<AdminRecord>, sqlx::Error> {
    sqlx::query_as(select_admins!("WHERE lower(username) = lower($1)")).bind(username).fetch_optional(executor).await
}

pub async fn find_by_id(executor: impl PgExecutor<'_>, id: Uuid) -> Result<Option<AdminRecord>, sqlx::Error> {
    sqlx::query_as(select_admins!("WHERE id = $1")).bind(id).fetch_optional(executor).await
}

/// Locks the row of `admin`, as read before, until the transaction ends; `false` when they were
/// disabled or got another password since.
pub async fn lock_unchanged(executor: impl PgExecutor<'_>, admin: &AdminRecord) -> Result<bool, sqlx::Error> {
    let locked = sqlx::query(
        "SELECT 1 FROM admin_users
         WHERE id = $1 AND password_hash = $2 AND disabled_at IS NULL FOR NO KEY UPDATE",
    )
    .bind(admin.id)
    .bind(&admin.password_hash)
    .fetch_optional(executor)
    .await?;
    Ok(locked.is_some())
}

pub async fn list(executor: impl PgExecutor<'_>) -> Result<Vec<AdminRecord>, sqlx::Error> {
    sqlx::query_as(select_admins!("ORDER BY lower(username)")).fetch_all(executor).await
}

/// Inserts the account; its recovery codes are stored with [`replace_recovery_codes`].
pub async fn insert(
    executor: impl PgExecutor<'_>,
    id: Uuid,
    username: &str,
    credentials: &Credentials,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_users (id, username, password_hash, totp_secret_ciphertext, totp_secret_nonce,
                                  totp_last_used_step, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(username)
    .bind(&credentials.password_hash)
    .bind(&credentials.totp_secret_ciphertext)
    .bind(&credentials.totp_secret_nonce)
    .bind(step(credentials.totp_last_used_step))
    .bind(now)
    .execute(executor)
    .await?;
    Ok(())
}

pub async fn record_login(executor: impl PgExecutor<'_>, id: Uuid, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE admin_users SET last_login_at = $2 WHERE id = $1").bind(id).bind(now).execute(executor).await?;
    Ok(())
}

/// Sets or clears `disabled_at`; returns whether anything changed.
pub async fn set_disabled(
    executor: impl PgExecutor<'_>,
    id: Uuid,
    disabled_at: Option<DateTime<Utc>>,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE admin_users SET disabled_at = $2 WHERE id = $1 AND (disabled_at IS NULL) <> ($2::timestamptz IS NULL)",
    )
    .bind(id)
    .bind(disabled_at)
    .execute(executor)
    .await?;
    Ok(changed.rows_affected() == 1)
}

/// TOTP steps fit easily: the current one is about 59 million.
fn step(step: u64) -> i64 {
    i64::try_from(step).unwrap_or(i64::MAX)
}
