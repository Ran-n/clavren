/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/11 16:32:48.815352
+ Revised: 	2026/12/24 18:33:19.727454
*/

//! `/api/v1/applications`: what the form offers, sending an application, and asking how it went.
//! The products' own pages answer from `key_pages.rs`.
//! Like the rest of `/api/v1`, every answer carries the server's time and nothing is cached.
//! Sending is limited per client address, and so is asking; the name and email are never logged.

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use clavren_protocol::wire::{
    ApplicationCreated, ApplicationFormResponse, ApplicationProduct, ApplicationRequest, ApplicationStatusRequest,
    ApplicationStatusResponse,
};

use super::{key_pages, submit};
use crate::activations::public_routes::MAX_BODY_BYTES;
use crate::http::AppState;
use crate::http::client_ip::ClientIp;
use crate::http::error::ApiError;
use crate::http::extract::ApiJson;
use crate::http::public::{limit, refused};
use crate::products;
use crate::wire_time::to_wire;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/applications/form", get(form))
        .route("/applications/products", get(key_pages::list))
        .route("/applications/products/{code}", get(key_pages::key_page))
        .route("/applications", post(create))
        .route("/applications/status", post(status))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

async fn form(State(state): State<AppState>) -> Result<Json<ApplicationFormResponse>, ApiError> {
    let now = state.clock.now();
    let products = products::repository::accepting_applications(&state.pool)
        .await
        .map_err(|error| ApiError::from(error).at(now))?
        .into_iter()
        .map(|product| ApplicationProduct { code: product.code, name: product.name, description: product.description })
        .collect();
    let turnstile_site_key = state.settings.applications.turnstile.as_ref().map(|turnstile| turnstile.site_key.clone());
    Ok(Json(ApplicationFormResponse { products, turnstile_site_key, server_time: to_wire(now) }))
}

async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    request: Result<ApiJson<ApplicationRequest>, ApiError>,
) -> Result<(StatusCode, Json<ApplicationCreated>), ApiError> {
    let now = state.clock.now();
    let answer = async {
        limit(&state.public_limits.applications, ip, now)?;
        let ApiJson(request) = request?;
        let sent = submit::submit(&state, &request, ip, now).await?;
        tracing::info!(application = %sent.id, source = request.source.as_str(), %ip, "licence application received");
        Ok((
            StatusCode::CREATED,
            Json(ApplicationCreated { application: sent.id, secret: sent.secret, server_time: to_wire(now) }),
        ))
    };
    answer.await.map_err(|error| refused(error, "application", ip, now))
}

async fn status(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    request: Result<ApiJson<ApplicationStatusRequest>, ApiError>,
) -> Result<Json<ApplicationStatusResponse>, ApiError> {
    let now = state.clock.now();
    let answer = async {
        limit(&state.public_limits.application_status, ip, now)?;
        let ApiJson(request) = request?;
        let status = submit::status(&state, &request.secret, ip, now).await?;
        Ok(Json(ApplicationStatusResponse {
            application: status.application.id,
            product: status.product_code,
            status: status.status,
            created_at: to_wire(status.application.created_at),
            decided_at: status.application.decided_at.map(to_wire),
            reason: status.application.rejection_reason,
            key: status.key,
            licence_expires_at: status.licence_expires_at.map(to_wire),
            server_time: to_wire(now),
        }))
    };
    answer.await.map_err(|error| refused(error, "application status", ip, now))
}
