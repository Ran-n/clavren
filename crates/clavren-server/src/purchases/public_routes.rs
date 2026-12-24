// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 03:17:41.395079
//+ Revised: 	2026/11/23 10:48:19.454169
// -----------------------------------------------------------------------------

//! `/api/v1/purchases`: starting a purchase, and asking with its secret how it went.
//! Like the rest of `/api/v1`, every answer carries the server's time and nothing is cached.
//! Both are limited per client address; the secret and the keys are never logged.

use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use clavren_protocol::wire::{
    PurchaseRequest, PurchaseStarted, PurchaseStatus, PurchaseStatusRequest, PurchaseStatusResponse,
};

use super::{start, status};
use crate::activations::public_routes::MAX_BODY_BYTES;
use crate::http::AppState;
use crate::http::client_ip::ClientIp;
use crate::http::error::ApiError;
use crate::http::extract::ApiJson;
use crate::http::public::{limit, refused};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/purchases", post(create))
        .route("/purchases/status", post(ask))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    request: Result<ApiJson<PurchaseRequest>, ApiError>,
) -> Result<(StatusCode, Json<PurchaseStarted>), ApiError> {
    let now = state.clock.now();
    let answer = async {
        limit(&state.public_limits.purchases, ip, now)?;
        let ApiJson(request) = request?;
        let started = start::start(&state, &request, ip, now).await?;
        tracing::info!(purchase = %started.id, method = request.method.trim(), quantity = request.quantity, %ip, "purchase started");
        let body = PurchaseStarted {
            purchase: started.id,
            secret: started.secret,
            checkout_url: started.checkout_url,
            server_time: now,
        };
        Ok((StatusCode::CREATED, Json(body)))
    };
    answer.await.map_err(|error| refused(error, "purchase", ip, now))
}

async fn ask(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    request: Result<ApiJson<PurchaseStatusRequest>, ApiError>,
) -> Result<Json<PurchaseStatusResponse>, ApiError> {
    let now = state.clock.now();
    let answer = async {
        limit(&state.public_limits.purchase_status, ip, now)?;
        let ApiJson(request) = request?;
        let found = status::status(&state, &request.secret, ip, now).await?;
        let purchase = found.purchase;
        Ok(Json(PurchaseStatusResponse {
            purchase: purchase.id,
            product: found.product_code,
            status: wire_status(&purchase),
            quantity: u8::try_from(purchase.quantity).map_err(ApiError::internal)?,
            unit_price: purchase.unit_price().to_wire(),
            created_at: purchase.created_at,
            paid_at: purchase.paid_at,
            keys: found.keys,
            server_time: now,
        }))
    };
    answer.await.map_err(|error| refused(error, "purchase status", ip, now))
}

fn wire_status(purchase: &super::Purchase) -> PurchaseStatus {
    if purchase.money_returned() {
        return PurchaseStatus::Refunded;
    }
    match purchase.state() {
        super::State::Pending => PurchaseStatus::Pending,
        super::State::Paid => PurchaseStatus::Paid,
        super::State::Ended => PurchaseStatus::Ended,
    }
}
