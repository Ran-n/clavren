/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:06.082408
+ Revised: 	2026/12/24 19:44:21.757607
*/

//! `POST /api/v1/payments/stripe`: where Stripe reports. Only a signed body is read. Stripe sends a
//! report again for three days until it is answered with success, so a report that can never apply
//! (another product of the same account, a purchase unknown here) is accepted and logged, and only
//! one that may still apply later is refused. The body holds the buyer's details: it is never
//! logged. There is no rate limit: Stripe sends from few addresses, and a forged report costs one
//! hash.

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::HeaderMap;
use axum::routing::post;
use axum::{Json, Router};
use chrono::{DateTime, TimeDelta, Utc};
use clavren_protocol::wire::ErrorCode;
use serde_json::{Value, json};

use super::events::{self, Refund, Report};
use super::{NAME, signature};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::purchases::repository;
use crate::purchases::{self, DisputeOutcome, Disputed, Refunded};

/// Stripe's reports are a few kilobytes.
const MAX_REPORT_BYTES: usize = 256 * 1024;

/// How long a dispute of an unknown payment is refused, for Stripe to send it again: it can come
/// seconds before the report of the payment itself, and unlike a refund it doesn't name the purchase.
const PAYMENT_MAY_FOLLOW: TimeDelta = TimeDelta::hours(1);

pub fn routes() -> Router<AppState> {
    Router::new().route("/payments/stripe", post(receive)).layer(DefaultBodyLimit::max(MAX_REPORT_BYTES))
}

async fn receive(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    let now = state.clock.now();
    let settings = state.settings.payments.stripe.as_ref().ok_or_else(ApiError::not_found)?;
    let body = body.map_err(|error| ApiError::invalid_request(error.body_text()))?;
    let signed = headers.get("stripe-signature").and_then(|value| value.to_str().ok()).unwrap_or_default();
    signature::verify(&settings.webhook_secret, signed, &body, now).map_err(|reason| {
        tracing::warn!(reason, "a report to Stripe's address was refused: its signature is wrong");
        ApiError::invalid_request("the signature is wrong")
    })?;
    let report = events::read(&body).map_err(|error| {
        tracing::error!(%error, "a report from Stripe couldn't be read");
        ApiError::invalid_request("the report can't be read")
    })?;
    accept(apply(&state, report).await)?;
    Ok(Json(json!({ "received": true })))
}

/// Passes the report on to the purchase it is about.
async fn apply(state: &AppState, report: Report) -> Result<(), ApiError> {
    match report {
        Report::Paid(paid) => purchases::fulfil(state, paid).await.map(drop),
        Report::Ended(purchase) => purchases::end(state, purchase).await.map(drop),
        Report::Refunded(refund) => refunded(state, &refund).await,
        Report::Disputed { payment, outcome, at } => disputed(state, &payment, outcome, at).await,
        Report::Other => Ok(()),
    }
}

/// A purchase unknown here will stay unknown, so its report is taken; every other error goes back
/// to Stripe, which sends the report again.
fn accept(applied: Result<(), ApiError>) -> Result<(), ApiError> {
    match applied {
        Err(error) if error.code() == ErrorCode::PurchaseUnknown.as_str() => {
            tracing::warn!("Stripe reported a purchase this server doesn't have; ignored");
            Ok(())
        }
        Err(error) => {
            tracing::warn!(code = error.code(), "a report from Stripe couldn't be applied; Stripe will send it again");
            Err(error)
        }
        Ok(()) => Ok(()),
    }
}

/// The purchase paid with `payment`, or else the one the refund names (not known as paid yet).
async fn refunded(state: &AppState, refund: &Refund) -> Result<(), ApiError> {
    let paid = repository::find_by_payment(&state.pool, NAME, &refund.payment).await?;
    let purchase = match (paid, refund.purchase) {
        (Some(purchase), _) => Some(purchase),
        (None, Some(id)) => repository::find(&state.pool, id).await?,
        (None, None) => None,
    };
    let purchase = purchase.ok_or_else(ApiError::purchase_unknown)?;
    let amount = refund.of(purchase.total_amount());
    let report = Refunded { purchase: purchase.id, provider: NAME, amount, at: refund.at };
    purchases::refunded(state, report).await.map(drop)
}

async fn disputed(state: &AppState, payment: &str, outcome: DisputeOutcome, at: DateTime<Utc>) -> Result<(), ApiError> {
    let Some(purchase) = repository::find_by_payment(&state.pool, NAME, payment).await? else {
        if state.clock.now() - at < PAYMENT_MAY_FOLLOW {
            return Err(ApiError::conflict("purchase_not_paid", "no payment with this reference is known yet"));
        }
        return Err(ApiError::purchase_unknown());
    };
    purchases::disputed(state, Disputed { purchase: purchase.id, provider: NAME, outcome, at }).await.map(drop)
}
