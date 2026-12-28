/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 01:27:34.662455
+ Revised: 	2026/12/28 14:23:38.207341
*/

//! What a payment provider reports: a purchase paid, which issues its keys, or a checkout ended
//! unpaid. Providers resend their reports, so each is safe to receive twice.

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::repository::{self, Payment};
use super::{PENDING_HOURS, Purchase};
use crate::audit::{self, Actor, AuditAction, AuditEntry};
use crate::customers::{self, Buyer};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::licences::{self, PurchasedKeys};
use crate::products;

/// A provider's report that a purchase was paid.
#[derive(Debug, Clone)]
pub struct Paid {
    pub purchase: Uuid,
    /// The reporting provider's name: it must be the one the purchase started with.
    pub provider: &'static str,
    /// The provider's reference for the payment (for refunds and support).
    pub payment_ref: String,
    pub buyer: Buyer,
    pub paid_at: DateTime<Utc>,
}

/// What a report of a payment did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fulfilled {
    /// The keys were issued: this many.
    Issued(usize),
    /// It had been reported before; nothing changed.
    AlreadyPaid,
    /// Paid, but its product was deleted since the checkout started, so it has no keys: the
    /// administrator should refund it.
    ProductGone,
}

/// Records the payment and issues the purchase's keys to the buyer, in one transaction.
pub async fn fulfil(state: &AppState, paid: Paid) -> Result<Fulfilled, ApiError> {
    let mut transaction = state.pool.begin().await?;
    // the product first, then the purchase: the order deleting the product takes them in
    let product = repository::find(&mut *transaction, paid.purchase).await?.ok_or_else(unknown)?.product_id;
    if let Some(product) = product {
        products::repository::find_for_share(&mut transaction, product).await?;
    }
    let purchase = repository::find_for_update(&mut transaction, paid.purchase).await?.ok_or_else(unknown)?;
    if purchase.paid_at.is_some() {
        return Ok(Fulfilled::AlreadyPaid);
    }
    check_provider(&purchase, paid.provider)?;
    let fulfilled = record_payment(state, &mut transaction, &purchase, &paid).await?;
    transaction.commit().await?;
    log(&purchase, fulfilled);
    Ok(fulfilled)
}

/// Issues the keys, marks the purchase paid and audits it.
async fn record_payment(
    state: &AppState,
    connection: &mut PgConnection,
    purchase: &Purchase,
    paid: &Paid,
) -> Result<Fulfilled, ApiError> {
    let actor = Actor::system(state.clock.now());
    let customer = customers::for_buyer(&mut *connection, &actor, &paid.buyer).await?;
    let fulfilled = match purchase.product_id {
        Some(product) => {
            let price = purchase.unit_price();
            let quantity = usize::try_from(purchase.quantity).map_err(ApiError::internal)?;
            let owed = PurchasedKeys { purchase: purchase.id, product, customer: &customer, quantity, price: &price };
            let keys = licences::issue_purchased_in(state, &mut *connection, &actor, owed).await?;
            keys.map_or(Fulfilled::ProductGone, |keys| Fulfilled::Issued(keys.len()))
        }
        None => Fulfilled::ProductGone,
    };
    let payment = Payment { payment_ref: &paid.payment_ref, customer_id: customer.id, paid_at: paid.paid_at };
    repository::mark_paid(&mut *connection, purchase.id, &payment).await?;
    let issued = if let Fulfilled::Issued(count) = fulfilled { count } else { 0 };
    let metadata = json!({ "quantity": purchase.quantity, "licences": issued, "customer": customer.id });
    let entry = AuditEntry::by_without_id(&actor, AuditAction::PurchasePaid);
    audit::record(connection, AuditEntry { entity_id: Some(purchase.id), ..entry }.with_metadata(metadata)).await?;
    Ok(fulfilled)
}

fn log(purchase: &Purchase, fulfilled: Fulfilled) {
    match fulfilled {
        Fulfilled::Issued(count) => tracing::info!(purchase = %purchase.id, keys = count, "purchase paid; keys issued"),
        Fulfilled::ProductGone => {
            tracing::error!(purchase = %purchase.id, "purchase paid for a deleted product; no keys issued: refund it")
        }
        Fulfilled::AlreadyPaid => {}
    }
}

/// A provider's report that a checkout ended unpaid: the purchase ends unless it was paid. `true`
/// when it ended now.
pub async fn end(state: &AppState, purchase: Uuid) -> Result<bool, ApiError> {
    let now = state.clock.now();
    let mut transaction = state.pool.begin().await?;
    if repository::find(&mut *transaction, purchase).await?.is_none() {
        return Err(unknown());
    }
    let ended = repository::end_pending(&mut *transaction, purchase, now).await?;
    if ended {
        audit::record(&mut *transaction, ended_entry(purchase, now)).await?;
    }
    transaction.commit().await?;
    Ok(ended)
}

/// Ends every purchase nobody paid within [`PENDING_HOURS`]; returns how many.
pub async fn end_abandoned(pool: &PgPool, now: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let ended = repository::end_stale(&mut *transaction, now - TimeDelta::hours(PENDING_HOURS), now).await?;
    for purchase in &ended {
        audit::record(&mut *transaction, ended_entry(*purchase, now)).await?;
    }
    transaction.commit().await?;
    Ok(ended.len() as u64)
}

fn ended_entry(purchase: Uuid, now: DateTime<Utc>) -> AuditEntry {
    let entry = AuditEntry::by_without_id(&Actor::system(now), AuditAction::PurchaseEnded);
    AuditEntry { entity_id: Some(purchase), ..entry }
}

/// Only the provider a purchase started with may report on it.
pub(super) fn check_provider(purchase: &Purchase, provider: &str) -> Result<(), ApiError> {
    if purchase.provider == provider {
        return Ok(());
    }
    Err(ApiError::internal(format!("{provider} reported a purchase made with {}", purchase.provider)))
}

pub(super) fn unknown() -> ApiError {
    ApiError::purchase_unknown()
}
