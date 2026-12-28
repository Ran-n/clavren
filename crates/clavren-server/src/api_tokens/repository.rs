/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.696978
+ Revised: 	2026/12/29 00:30:09.803292
*/

//! Database access for API tokens.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgConnection, PgExecutor};
use uuid::Uuid;

use crate::audit::{self, Actor, AuditAction};

/// A token as its admin sees it. The token itself is shown once, when it is made.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ApiToken {
    pub id: Uuid,
    pub name: String,
    /// Whether it may see names, emails, notes and computers' names.
    pub reads_personal_data: bool,
    pub created_at: DateTime<Utc>,
    /// Its last request, to the minute; `None` until the first.
    pub last_used_at: Option<DateTime<Utc>>,
}

pub(super) async fn insert(
    executor: impl PgExecutor<'_>,
    admin_id: Uuid,
    token: &ApiToken,
    hash: &[u8; 32],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_api_tokens (id, admin_user_id, name, token_hash, reads_personal_data, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(token.id)
    .bind(admin_id)
    .bind(&token.name)
    .bind(hash.as_slice())
    .bind(token.reads_personal_data)
    .bind(token.created_at)
    .execute(executor)
    .await?;
    Ok(())
}

/// The token with this hash, while its admin is enabled.
pub(super) async fn find_by_hash(
    executor: impl PgExecutor<'_>,
    hash: &[u8; 32],
) -> Result<Option<ApiToken>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.id, t.name, t.reads_personal_data, t.created_at, t.last_used_at
         FROM admin_api_tokens t JOIN admin_users a ON a.id = t.admin_user_id
         WHERE t.token_hash = $1 AND a.disabled_at IS NULL",
    )
    .bind(hash.as_slice())
    .fetch_optional(executor)
    .await
}

pub(super) async fn record_use(executor: impl PgExecutor<'_>, id: Uuid, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE admin_api_tokens SET last_used_at = $2 WHERE id = $1")
        .bind(id)
        .bind(now)
        .execute(executor)
        .await?;
    Ok(())
}

/// The admin's tokens, the oldest first.
pub(super) async fn list(executor: impl PgExecutor<'_>, admin_id: Uuid) -> Result<Vec<ApiToken>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, name, reads_personal_data, created_at, last_used_at
         FROM admin_api_tokens WHERE admin_user_id = $1 ORDER BY created_at, id",
    )
    .bind(admin_id)
    .fetch_all(executor)
    .await
}

/// Deletes one of the admin's tokens; its name, or `None` when they have no such token.
pub(super) async fn delete(
    executor: impl PgExecutor<'_>,
    admin_id: Uuid,
    id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("DELETE FROM admin_api_tokens WHERE admin_user_id = $1 AND id = $2 RETURNING name")
        .bind(admin_id)
        .bind(id)
        .fetch_optional(executor)
        .await
}

/// Revokes every token of an admin who is reset or disabled; returns how many. Run it in that
/// transaction, after the change to their row, so a token being made at that moment goes too.
pub async fn revoke_all(connection: &mut PgConnection, admin_id: Uuid, now: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    let revoked: Vec<Uuid> = sqlx::query_scalar("DELETE FROM admin_api_tokens WHERE admin_user_id = $1 RETURNING id")
        .bind(admin_id)
        .fetch_all(&mut *connection)
        .await?;
    let metadata = serde_json::json!({});
    audit::record_for_each(connection, &Actor::system(now), AuditAction::ApiTokenRevoked, &revoked, metadata).await?;
    Ok(revoked.len() as u64)
}
