/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.463204
+ Revised: 	2026/12/28 15:17:10.463204
*/

//! `GET /devices/alerts`: how many things wait for the admin, for a device to ask in the background.
//! It takes the device's alert token and nothing else, and the token opens nothing else. Only
//! counts and times: they end up on a locked screen, and a stolen token must show no name or key.
//!
//! Each time is the newest of what its count counts, and `null` when the count is 0.

use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;

use crate::admin_auth::sessions::token_hash;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::updates::version::Version;
use crate::{applications, backups, purchases, updates};

/// How far back sales are counted.
const SALES_PERIOD: TimeDelta = TimeDelta::hours(24);

/// Proof that the request carries the alert token of a device whose admin is enabled.
pub struct AlertToken(());

impl FromRequestParts<AppState> for AlertToken {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token.trim())
            .ok_or_else(ApiError::device_refused)?;
        let known: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM admin_devices d JOIN admin_users a ON a.id = d.admin_user_id
                            WHERE d.alert_token_hash = $1 AND a.disabled_at IS NULL)",
        )
        .bind(token_hash(token).as_slice())
        .fetch_one(&state.pool)
        .await?;
        if known { Ok(Self(())) } else { Err(ApiError::device_refused()) }
    }
}

#[derive(Debug, Serialize)]
pub struct Alerts {
    pending_applications: i64,
    newest_application_at: Option<DateTime<Utc>>,
    paid_purchases_24h: i64,
    newest_paid_at: Option<DateTime<Utc>>,
    open_disputes: i64,
    newest_dispute_at: Option<DateTime<Utc>>,
    backup_overdue: bool,
    new_version: Option<Version>,
}

pub async fn alerts(state: &AppState) -> Result<Alerts, ApiError> {
    let now = state.clock.now();
    let pool = &state.pool;
    let (applications, sales, disputes, backups) = tokio::try_join!(
        applications::repository::pending(pool),
        purchases::counts::paid_since(pool, now - SALES_PERIOD),
        purchases::counts::open_disputes(pool),
        backups::latest(pool, 1),
    )?;
    Ok(Alerts {
        pending_applications: applications.count,
        newest_application_at: applications.newest_at,
        paid_purchases_24h: sales.count,
        newest_paid_at: sales.newest_at,
        open_disputes: disputes.count,
        newest_dispute_at: disputes.newest_at,
        backup_overdue: backups::overdue(backups.first(), now),
        // an unreadable update file is logged there, and must not hide everything else
        new_version: updates::newer_version(&state.settings.updates, now).await.unwrap_or(None),
    })
}
