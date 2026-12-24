// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 04:54:13.128612
//+ Revised: 	2026/11/22 00:10:42.263318
// -----------------------------------------------------------------------------

//! `GET /api/admin/audit`: who did what, when, from where; newest first.

use std::collections::HashMap;
use std::net::IpAddr;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::admin_auth::guard::Admin;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::expand::{Expand, Expandable, by_id, distinct};
use crate::http::extract::ApiQuery;
use crate::http::fields;
use crate::http::pagination::{Cursor, Page, PageParams, fetch_count};

use super::action::{UNKNOWN_ENTITY, actions_about, entity_type_of};

pub fn routes() -> Router<AppState> {
    Router::new().route("/audit", get(list))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListParams {
    /// An action (`licence.revoked`) or a prefix ending in a dot (`licence.`).
    action: Option<String>,
    admin: Option<Uuid>,
    entity_type: Option<String>,
    entity: Option<Uuid>,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    limit: Option<u32>,
    after: Option<String>,
}

#[derive(Debug, FromRow)]
struct Row {
    id: Uuid,
    admin_user_id: Option<Uuid>,
    action: String,
    entity_id: Option<Uuid>,
    metadata: Value,
    ip_address: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AdminSummary {
    pub id: Uuid,
    pub username: String,
}

#[derive(Debug, Serialize)]
struct Entry {
    id: Uuid,
    admin_user: Option<Expandable<AdminSummary>>,
    action: String,
    entity_type: String,
    entity_id: Option<Uuid>,
    metadata: Value,
    ip_address: Option<IpAddr>,
    created_at: DateTime<Utc>,
}

/// The audit log's SQL, newest first; each filter is NULL when the request doesn't ask for it.
const LIST_SQL: &str =
    "SELECT id, admin_user_id, action, entity_id, metadata, host(ip_address) AS ip_address, created_at
         FROM audit_logs
         WHERE ($1::text IS NULL OR action = $1 OR action LIKE $9)
           AND ($2::uuid IS NULL OR admin_user_id = $2)
           AND ($3::text[] IS NULL OR action = ANY($3))
           AND ($4::uuid IS NULL OR entity_id = $4)
           AND ($5::timestamptz IS NULL OR created_at >= $5)
           AND ($6::timestamptz IS NULL OR created_at < $6)
           AND ($7::uuid IS NULL OR id < $7)
         ORDER BY id DESC LIMIT $8";

async fn list(
    State(state): State<AppState>,
    _admin: Admin,
    expand: Expand,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Json<Page<Entry>>, ApiError> {
    expand.check(&["admin_user"])?;
    let (limit, cursor) = bounds(&params)?;
    let rows = fetch_rows(&state.pool, &params, limit, cursor).await?;
    let page = Page::from_rows(rows, limit, |row| Cursor { key: None, id: row.id });
    let admins = expanded_admins(&state.pool, &expand, &page).await?;
    warn_of_unknown_actions(&page.data);
    Ok(Json(page.map(|row| Entry {
        id: row.id,
        admin_user: row.admin_user_id.map(|id| Expandable::of(id, &admins)),
        entity_type: entity_type_of(&row.action).unwrap_or(UNKNOWN_ENTITY).to_string(),
        action: row.action,
        entity_id: row.entity_id,
        metadata: row.metadata,
        ip_address: row.ip_address.and_then(|ip| ip.parse().ok()),
        created_at: row.created_at,
    })))
}

/// The page size and the cursor the request asks for.
fn bounds(params: &ListParams) -> Result<(u32, Option<Cursor>), ApiError> {
    let page = PageParams { limit: params.limit, after: params.after.clone() };
    Ok((page.limit()?, page.cursor_by_id()?))
}

/// One page of entries under the filters the request asks for.
async fn fetch_rows(
    pool: &PgPool,
    params: &ListParams,
    limit: u32,
    cursor: Option<Cursor>,
) -> Result<Vec<Row>, ApiError> {
    let action = params.action.as_deref().map(str::trim).filter(|action| !action.is_empty());
    let rows: Vec<Row> = sqlx::query_as(LIST_SQL)
        .bind(action)
        .bind(params.admin)
        // the record type isn't stored: it is the list of actions about that type
        .bind(params.entity_type.as_deref().map(str::trim).map(actions_about))
        .bind(params.entity)
        .bind(params.from)
        .bind(params.to)
        .bind(cursor.map(|cursor| cursor.id))
        .bind(fetch_count(limit))
        // "licence." names a family of actions; the audit_logs_action index serves both forms
        .bind(action.filter(|action| action.ends_with('.')).map(fields::prefix_pattern))
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// The admins the page's entries were made by, when the request expands them; empty otherwise.
async fn expanded_admins(
    pool: &PgPool,
    expand: &Expand,
    page: &Page<Row>,
) -> Result<HashMap<Uuid, AdminSummary>, ApiError> {
    if !expand.has("admin_user") {
        return Ok(HashMap::new());
    }
    let ids = distinct(&page.data, |row| row.admin_user_id);
    let found: Vec<AdminSummary> =
        sqlx::query_as("SELECT id, username FROM admin_users WHERE id = ANY($1)").bind(ids).fetch_all(pool).await?;
    Ok(by_id(found, |admin| admin.id))
}

/// Entries of actions this version doesn't know (written by a newer one, then downgraded) are
/// shown with the record type "unknown" and said once per request, never hidden.
fn warn_of_unknown_actions(rows: &[Row]) {
    let unknown: Vec<&str> =
        rows.iter().map(|row| row.action.as_str()).filter(|action| entity_type_of(action).is_none()).collect();
    if let Some(first) = unknown.first() {
        tracing::warn!(count = unknown.len(), example = %first, "audit entries with actions this version doesn't know");
    }
}
