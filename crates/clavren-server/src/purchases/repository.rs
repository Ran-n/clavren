/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 01:27:34.587925
+ Revised: 	2026/12/28 14:23:38.341038
*/

//! Database access for purchases.

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::Purchase;
use crate::money::Price;

macro_rules! select_purchases {
    ($rest:literal) => {
        concat!(
            "SELECT id, product_id, quantity, unit_amount, currency, method, provider, checkout_ref, payment_ref,
                    customer_id, created_at, paid_at, ended_at, keys_collected_at, refunded_amount, refunded_at,
                    disputed_at, dispute_lost_at
             FROM purchases ",
            $rest
        )
    };
}
pub(super) use select_purchases;

/// A purchase about to start, before the provider has opened its checkout.
pub struct NewPurchase<'a> {
    pub id: Uuid,
    pub product_id: Uuid,
    pub quantity: u8,
    pub price: &'a Price,
    pub method: &'a str,
    pub provider: &'a str,
    pub secret_hash: &'a [u8],
    pub created_at: DateTime<Utc>,
}

pub async fn insert(executor: impl PgExecutor<'_>, new: &NewPurchase<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO purchases (id, product_id, quantity, unit_amount, currency, method, provider, secret_hash, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(new.id)
    .bind(new.product_id)
    .bind(i32::from(new.quantity))
    .bind(new.price.amount)
    .bind(new.price.currency.as_str())
    .bind(new.method)
    .bind(new.provider)
    .bind(new.secret_hash)
    .bind(new.created_at)
    .execute(executor)
    .await?;
    Ok(())
}

pub async fn find(executor: impl PgExecutor<'_>, id: Uuid) -> Result<Option<Purchase>, sqlx::Error> {
    sqlx::query_as(select_purchases!("WHERE id = $1")).bind(id).fetch_optional(executor).await
}

/// The purchase, locked until the transaction ends, so two reports of one payment issue once.
pub async fn find_for_update(connection: &mut PgConnection, id: Uuid) -> Result<Option<Purchase>, sqlx::Error> {
    sqlx::query_as(select_purchases!("WHERE id = $1 FOR UPDATE")).bind(id).fetch_optional(connection).await
}

/// When the provider says the purchase's last won dispute was won, as the audit log recorded it: a
/// won dispute leaves nothing on the purchase.
pub async fn dispute_won_at(executor: impl PgExecutor<'_>, id: Uuid) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT max((metadata->>'reported_at')::timestamptz) FROM audit_logs
         WHERE entity_id = $1 AND action = 'purchase.disputed' AND metadata->>'outcome' = 'won'",
    )
    .bind(id)
    .fetch_one(executor)
    .await
}

/// The purchase whose secret hashes to `secret_hash`.
pub async fn find_by_secret(
    executor: impl PgExecutor<'_>,
    secret_hash: &[u8],
) -> Result<Option<Purchase>, sqlx::Error> {
    sqlx::query_as(select_purchases!("WHERE secret_hash = $1")).bind(secret_hash).fetch_optional(executor).await
}

/// The purchase paid with the payment `provider` calls `payment_ref`.
pub async fn find_by_payment(
    executor: impl PgExecutor<'_>,
    provider: &str,
    payment_ref: &str,
) -> Result<Option<Purchase>, sqlx::Error> {
    sqlx::query_as(select_purchases!("WHERE provider = $1 AND payment_ref = $2"))
        .bind(provider)
        .bind(payment_ref)
        .fetch_optional(executor)
        .await
}

/// Records the provider's reference for the checkout it opened.
pub async fn set_checkout(executor: impl PgExecutor<'_>, id: Uuid, checkout_ref: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE purchases SET checkout_ref = $2 WHERE id = $1")
        .bind(id)
        .bind(checkout_ref)
        .execute(executor)
        .await?;
    Ok(())
}

/// Who paid, with what, and when.
pub struct Payment<'a> {
    pub payment_ref: &'a str,
    pub customer_id: Uuid,
    pub paid_at: DateTime<Utc>,
}

pub async fn mark_paid(executor: impl PgExecutor<'_>, id: Uuid, payment: &Payment<'_>) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE purchases SET payment_ref = $2, customer_id = $3, paid_at = $4 WHERE id = $1")
        .bind(id)
        .bind(payment.payment_ref)
        .bind(payment.customer_id)
        .bind(payment.paid_at)
        .execute(executor)
        .await?;
    Ok(())
}

/// Records the total refunded so far.
pub async fn set_refunded(
    executor: impl PgExecutor<'_>,
    id: Uuid,
    amount: i64,
    at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE purchases SET refunded_amount = $2, refunded_at = $3 WHERE id = $1")
        .bind(id)
        .bind(amount)
        .bind(at)
        .execute(executor)
        .await?;
    Ok(())
}

/// Records where the purchase's dispute stands: open or lost since `disputed_at`, lost at
/// `lost_at`; both `None` when there is none (or it was won).
pub async fn set_dispute(
    executor: impl PgExecutor<'_>,
    id: Uuid,
    disputed_at: Option<DateTime<Utc>>,
    lost_at: Option<DateTime<Utc>>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE purchases SET disputed_at = $2, dispute_lost_at = $3 WHERE id = $1")
        .bind(id)
        .bind(disputed_at)
        .bind(lost_at)
        .execute(executor)
        .await?;
    Ok(())
}

/// Ends the purchase if it is still pending; `false` when it wasn't.
pub async fn end_pending(executor: impl PgExecutor<'_>, id: Uuid, at: DateTime<Utc>) -> Result<bool, sqlx::Error> {
    let ended =
        sqlx::query("UPDATE purchases SET ended_at = $2 WHERE id = $1 AND paid_at IS NULL AND ended_at IS NULL")
            .bind(id)
            .bind(at)
            .execute(executor)
            .await?;
    Ok(ended.rows_affected() == 1)
}

/// Ends every purchase still pending that started before `started_before`; returns their IDs.
pub async fn end_stale(
    executor: impl PgExecutor<'_>,
    started_before: DateTime<Utc>,
    at: DateTime<Utc>,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE purchases SET ended_at = $2
         WHERE id IN (SELECT id FROM purchases WHERE paid_at IS NULL AND ended_at IS NULL AND created_at < $1
                      ORDER BY id FOR UPDATE)
         RETURNING id",
    )
    .bind(started_before)
    .bind(at)
    .fetch_all(executor)
    .await
}

/// Marks the keys collected, the first time; `true` when this was the first time.
pub async fn mark_keys_collected(
    executor: impl PgExecutor<'_>,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let marked = sqlx::query("UPDATE purchases SET keys_collected_at = $2 WHERE id = $1 AND keys_collected_at IS NULL")
        .bind(id)
        .bind(at)
        .execute(executor)
        .await?;
    Ok(marked.rows_affected() == 1)
}
