// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 04:54:13.060231
//+ Revised: 	2026/11/23 10:48:16.465767
// -----------------------------------------------------------------------------

//! What the dashboard remembers for each admin, on any browser: theme, the last page, per table
//! its filters, search, order, page size and columns, and whether the Issue panel is open with
//! the product, quantity, expiry, customer (by ID only) and notes typed in it, until the keys are
//! issued. Stored as JSON, checked against a versioned schema; unknown fields are refused, and so
//! is anything that looks like a licence key, so a key typed into a search box is never saved.

mod drafts;
mod validation;

pub use drafts::forget_customer;

use std::collections::BTreeMap;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::admin_auth::guard::Admin;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::ApiJson;

pub const VERSION: u32 = 1;
const TABLES: [&str; 8] =
    ["licences", "customers", "products", "activations", "applications", "purchases", "audit", "backups"];
const MAX_TEXT: usize = 200;
const MAX_FILTERS: usize = 20;
const MAX_COLUMNS: usize = 30;
/// The page sizes the dashboard offers end at the most a list returns.
const PAGE_SIZES: std::ops::RangeInclusive<u32> = 10..=crate::http::pagination::MAX_LIMIT;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub version: u32,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_page: Option<String>,
    #[serde(default)]
    pub tables: BTreeMap<String, Table>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Follow the operating system.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    #[serde(default)]
    pub filters: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<String>>,
    /// The Issue panel, on the licences table only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<IssueDraft>,
}

/// The Issue panel as the admin left it. The customer by ID only (their name and email stay in
/// `customers`, and deleting them removes the ID here too); never whether the keys are test
/// licences, which a forgotten tick would issue for free by mistake.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssueDraft {
    pub open: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/preferences", get(read).put(replace))
}

/// The admin's preferences; the defaults (theme following the system) until they save any.
async fn read(State(state): State<AppState>, admin: Admin) -> Result<Json<Value>, ApiError> {
    let saved: Option<Value> = sqlx::query_scalar("SELECT preferences FROM admin_preferences WHERE admin_user_id = $1")
        .bind(admin.id)
        .fetch_optional(&state.pool)
        .await?;
    let defaults =
        || serde_json::to_value(Preferences { version: VERSION, ..Preferences::default() }).unwrap_or_default();
    Ok(Json(saved.filter(|value| value.as_object().is_some_and(|object| !object.is_empty())).unwrap_or_else(defaults)))
}

async fn replace(
    State(state): State<AppState>,
    admin: Admin,
    ApiJson(preferences): ApiJson<Preferences>,
) -> Result<Json<Preferences>, ApiError> {
    preferences.check()?;
    let value = serde_json::to_value(&preferences).map_err(ApiError::internal)?;
    sqlx::query(
        "INSERT INTO admin_preferences (admin_user_id, preferences, updated_at) VALUES ($1, $2, $3)
         ON CONFLICT (admin_user_id) DO UPDATE SET preferences = $2, updated_at = $3",
    )
    .bind(admin.id)
    .bind(value)
    .bind(admin.actor.at)
    .execute(&state.pool)
    .await?;
    Ok(Json(preferences))
}

#[cfg(test)]
mod tests;
