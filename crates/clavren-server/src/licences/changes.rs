// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.748147
//+ Revised: 	2026/11/22 00:10:49.748147
// -----------------------------------------------------------------------------

//! The changes to one licence, over HTTP: edit, revoke, reset and delete. Each answers with the
//! licence as it is after the change; a delete answers with nothing.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use uuid::Uuid;

use super::editing::{self, LicenceChanges, OnTestLicence};
use super::lifecycle;
use super::routes::{single, view};
use super::views::{EXPANDABLE, LicenceView};
use crate::admin_auth::guard::Admin;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::expand::Expand;
use crate::http::extract::{ApiJson, ApiPath};

pub(super) async fn edit(
    State(state): State<AppState>,
    admin: Admin,
    expand: Expand,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(changes): ApiJson<LicenceChanges>,
) -> Result<Json<LicenceView>, ApiError> {
    expand.check(&EXPANDABLE)?;
    editing::edit(&state, &admin.actor, &[id], changes, OnTestLicence::Refuse).await.map_err(single)?;
    view(&state, id, &expand).await.map(Json)
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct RevokeRequest {
    reason: Option<String>,
}

pub(super) async fn revoke(
    State(state): State<AppState>,
    admin: Admin,
    expand: Expand,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(request): ApiJson<RevokeRequest>,
) -> Result<Json<LicenceView>, ApiError> {
    expand.check(&EXPANDABLE)?;
    lifecycle::revoke(&state, &admin.actor, &[id], request.reason.as_deref()).await.map_err(single)?;
    view(&state, id, &expand).await.map(Json)
}

pub(super) async fn reset(
    State(state): State<AppState>,
    admin: Admin,
    expand: Expand,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<LicenceView>, ApiError> {
    expand.check(&EXPANDABLE)?;
    lifecycle::reset(&state, &admin.actor, id).await.map_err(single)?;
    view(&state, id, &expand).await.map(Json)
}

pub(super) async fn remove(
    State(state): State<AppState>,
    admin: Admin,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    lifecycle::delete(&state, &admin.actor, &[id], false).await.map_err(single)?;
    Ok(StatusCode::NO_CONTENT)
}
