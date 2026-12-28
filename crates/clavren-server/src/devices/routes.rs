/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.792992
+ Revised: 	2026/12/28 15:17:10.792992
*/

//! The device endpoints, under `/api/admin/devices`. Pairing, challenges and signing in take no
//! session; the alerts take only a device's alert token.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::alerts::{self, AlertToken, Alerts};
use super::invites;
use super::manage::{self, Rename};
use super::pairing::{self, PairRequest};
use super::repository::Device;
use super::sign_in::{self, SessionRequest};
use crate::admin_auth::account::ConfirmIdentity;
use crate::admin_auth::guard::SignedIn;
use crate::admin_auth::{self, sessions};
use crate::http::AppState;
use crate::http::client_ip::ClientIp;
use crate::http::error::ApiError;
use crate::http::extract::{ApiJson, ApiPath};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/devices", get(list))
        .route("/devices/{id}", patch(rename).delete(remove))
        .route("/devices/invites", post(invite))
        .route("/devices/pair", post(pair))
        .route("/devices/challenges", post(challenge))
        .route("/devices/session", post(open_session))
        .route("/devices/alerts", get(show_alerts))
}

async fn invite(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    signed_in: SignedIn,
    ApiJson(request): ApiJson<ConfirmIdentity>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let invite = invites::create(&state, &signed_in, request, ip).await?;
    let address = &state.settings.public_url;
    let qr_svg = admin_auth::qr_svg(&invite.qr_text(address).map_err(ApiError::internal)?)?;
    let body = json!({ "code": invite.code, "expires_at": invite.expires_at, "address": address, "qr_svg": qr_svg });
    Ok((StatusCode::CREATED, Json(body)))
}

async fn pair(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    ApiJson(request): ApiJson<PairRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let paired = pairing::pair(&state, request, ip).await?;
    let body = json!({ "device": paired.device, "username": paired.username, "alert_token": paired.alert_token });
    Ok((StatusCode::CREATED, Json(body)))
}

#[derive(Deserialize)]
struct ChallengeRequest {
    device: Uuid,
}

async fn challenge(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    ApiJson(request): ApiJson<ChallengeRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let given = sign_in::challenge(&state, request.device, ip).await?;
    Ok((StatusCode::CREATED, Json(json!({ "challenge": given.challenge, "expires_at": given.expires_at }))))
}

async fn open_session(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    ApiJson(request): ApiJson<SessionRequest>,
) -> Result<Response, ApiError> {
    let signed_in = sign_in::sign_in(&state, request, ip).await?;
    Ok(admin_auth::session_opened(&state, &signed_in, sessions::DEVICE_LIFETIME))
}

async fn list(State(state): State<AppState>, signed_in: SignedIn) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "data": manage::list(&state, &signed_in).await? })))
}

async fn rename(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    signed_in: SignedIn,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(request): ApiJson<Rename>,
) -> Result<Json<Device>, ApiError> {
    Ok(Json(manage::rename(&state, &signed_in, (id, request), ip).await?))
}

async fn remove(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    signed_in: SignedIn,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    manage::remove(&state, &signed_in, id, ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn show_alerts(State(state): State<AppState>, _token: AlertToken) -> Result<Json<Alerts>, ApiError> {
    Ok(Json(alerts::alerts(&state).await?))
}
