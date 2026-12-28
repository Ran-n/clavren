/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.727015
+ Revised: 	2026/12/29 00:30:09.878900
*/

//! The API token endpoints, under `/api/admin/tokens`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde_json::{Value, json};
use uuid::Uuid;

use super::manage::{self, NewToken};
use super::reader::TokenInUse;
use crate::admin_auth::guard::SignedIn;
use crate::http::AppState;
use crate::http::client_ip::ClientIp;
use crate::http::error::ApiError;
use crate::http::extract::{ApiJson, ApiPath};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/tokens", get(list).post(create))
        .route("/tokens/current", get(current))
        .route("/tokens/{id}", delete(revoke))
}

async fn list(State(state): State<AppState>, signed_in: SignedIn) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "data": manage::list(&state, &signed_in).await? })))
}

async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    signed_in: SignedIn,
    ApiJson(request): ApiJson<NewToken>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (token, text) = manage::create(&state, &signed_in, request, ip).await?;
    Ok((StatusCode::CREATED, Json(json!({ "token": token, "secret": text }))))
}

/// The token the request carries, for a program to check the one it was given.
async fn current(TokenInUse(token): TokenInUse) -> Json<Value> {
    Json(json!(token))
}

async fn revoke(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    signed_in: SignedIn,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    manage::revoke(&state, &signed_in, id, ip).await?;
    Ok(StatusCode::NO_CONTENT)
}
