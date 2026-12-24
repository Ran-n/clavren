// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 04:54:16.338815
//+ Revised: 	2026/11/23 10:48:17.362440
// -----------------------------------------------------------------------------

//! `GET /api/admin/overview`: the numbers on the dashboard's first page. Test licences, their
//! computers and their checks are left out: they are no customer's. What keys were charged is
//! summed per currency (never converted), over the licences that still exist.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};

use crate::admin_auth::guard::Admin;
use crate::applications;
use crate::backups::{self, BackupRun};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::money::Currency;

/// A backup older than this is shown as a warning.
pub const BACKUP_WARNING_AGE: TimeDelta = TimeDelta::hours(48);

pub fn routes() -> Router<AppState> {
    Router::new().route("/overview", get(overview))
}

#[derive(Debug, Serialize, FromRow)]
struct Counts {
    active_products: i64,
    inactive_products: i64,
    unused: i64,
    redeemed: i64,
    revoked: i64,
    /// Computers with an active activation.
    active_computers: i64,
    /// Of those, the ones that checked in (or activated) in the last 24 hours.
    computers_checked_last_24h: i64,
    /// Successful checks in the last 24 hours, counted by the hour: the current hour and the 23
    /// before it.
    checks_last_24h: i64,
}

#[derive(Debug, Serialize)]
struct Overview {
    #[serde(flatten)]
    counts: Counts,
    last_backup: Option<BackupRun>,
    /// No backup at all, or the last one is over 48 hours old.
    backup_overdue: bool,
    /// Licence applications waiting for a decision.
    pending_applications: i64,
    /// What keys were charged, per currency, A to Z.
    charged: Vec<Charged>,
    /// Licences (not test ones) with no recorded price.
    unpriced: i64,
    /// The currency the dashboard preselects for prices (`CLAVREN_CURRENCY`).
    default_currency: Currency,
    /// The payment methods buyers can use, one per configured provider; empty: nothing sells
    /// online.
    payment_methods: Vec<&'static str>,
}

/// The sums of one currency, in its minor unit. A free key counts as 0.
#[derive(Debug, Serialize, FromRow)]
struct Charged {
    currency: String,
    last_30_days: i64,
    total: i64,
}

async fn overview(State(state): State<AppState>, admin: Admin) -> Result<Json<Overview>, ApiError> {
    let since = admin.actor.at - TimeDelta::hours(24);
    let counts = counts_since(&state.pool, since).await?;
    let last_backup = backups::latest(&state.pool, 1).await?.pop();
    let pending_applications = applications::repository::pending_count(&state.pool).await?;
    let backup_overdue = last_backup.as_ref().is_none_or(|run| overdue(run.finished_at, admin.actor.at));
    let charged = charged_sums(&state.pool, admin.actor.at).await?;
    let unpriced = unpriced_count(&state.pool).await?;
    let default_currency = state.settings.licensing.default_currency.clone();
    Ok(Json(Overview {
        counts,
        last_backup,
        backup_overdue,
        pending_applications,
        charged,
        unpriced,
        default_currency,
        payment_methods: state.payments.methods(),
    }))
}

/// The product, licence and computer counts, and the checks made after `since`.
async fn counts_since(pool: &PgPool, since: DateTime<Utc>) -> Result<Counts, sqlx::Error> {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM products WHERE is_active) AS active_products,
                (SELECT count(*) FROM products WHERE NOT is_active) AS inactive_products,
                count(*) FILTER (WHERE s.state = 'unused') AS unused,
                count(*) FILTER (WHERE s.state = 'redeemed') AS redeemed,
                count(*) FILTER (WHERE s.state = 'revoked') AS revoked,
                (SELECT count(*) FROM activations a JOIN licenses al ON al.id = a.license_id
                 WHERE a.revoked_at IS NULL AND NOT al.is_test) AS active_computers,
                (SELECT count(*) FROM activations a JOIN licenses al ON al.id = a.license_id
                 WHERE a.revoked_at IS NULL AND NOT al.is_test AND COALESCE(a.last_checked_at, a.activated_at) > $1)
                    AS computers_checked_last_24h,
                (SELECT COALESCE(sum(checks), 0)::bigint FROM check_counts WHERE hour > $1) AS checks_last_24h
         FROM license_states s JOIN licenses l ON l.id = s.license_id
         WHERE NOT l.is_test",
    )
    .bind(since)
    .fetch_one(pool)
    .await
}

/// The sums per currency of what keys were charged, less the money that went back (refunds, and
/// the whole purchase for a lost dispute): the last 30 days, and in total. Never takes off more
/// than the purchase's licences add: one whose product or licences were deleted adds nothing.
async fn charged_sums(pool: &PgPool, now: DateTime<Utc>) -> Result<Vec<Charged>, sqlx::Error> {
    sqlx::query_as(
        "WITH moves AS (
             SELECT price_currency AS currency, price_amount AS amount, created_at AS at
             FROM licenses WHERE NOT is_test AND price_amount IS NOT NULL
             UNION ALL
             SELECT p.currency,
                    -LEAST(CASE WHEN p.dispute_lost_at IS NOT NULL THEN p.quantity * p.unit_amount
                                ELSE p.refunded_amount END,
                           sum(l.price_amount)),
                    COALESCE(p.dispute_lost_at, p.refunded_at)
             FROM purchases p
             JOIN licenses l ON l.purchase_id = p.id AND NOT l.is_test AND l.price_currency = p.currency
             WHERE p.refunded_amount > 0 OR p.dispute_lost_at IS NOT NULL
             GROUP BY p.id
         )
         SELECT currency,
                COALESCE(sum(amount) FILTER (WHERE at > $1), 0)::bigint AS last_30_days,
                sum(amount)::bigint AS total
         FROM moves GROUP BY currency ORDER BY currency",
    )
    .bind(now - TimeDelta::days(30))
    .fetch_all(pool)
    .await
}

/// The licences (not test ones) that have no price recorded.
async fn unpriced_count(pool: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM licenses WHERE NOT is_test AND price_amount IS NULL").fetch_one(pool).await
}

fn overdue(finished_at: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    now - finished_at > BACKUP_WARNING_AGE
}
