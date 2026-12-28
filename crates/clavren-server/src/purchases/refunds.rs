/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 10:00:56.258188
+ Revised: 	2026/12/28 14:23:38.301767
*/

//! What a payment provider reports after a payment: money refunded, or a dispute (a chargeback)
//! opened, won or lost. Refunds are made at the provider, never here. When all the money goes back
//! (a full refund, or a lost dispute) the purchase's keys are revoked, so its computers lock at
//! their next check. Providers resend their reports, so each is safe to receive twice; a refund
//! total lower than the one known changes nothing, and neither does anything after a lost dispute
//! reported again. A report that arrives before the payment's is refused, to be sent again.

use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use super::Purchase;
use super::fulfil::{check_provider, unknown};
use super::repository;
use crate::audit::{self, Actor, AuditAction, AuditEntry};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::licences;

/// The reason a fully refunded purchase's licences carry.
pub const REFUNDED_REASON: &str = "Refunded";
/// The reason the licences of a purchase whose dispute was lost carry.
pub const DISPUTE_LOST_REASON: &str = "Dispute lost";

/// A provider's report of money refunded.
#[derive(Debug, Clone)]
pub struct Refunded {
    pub purchase: Uuid,
    /// The reporting provider's name: it must be the one the purchase started with.
    pub provider: &'static str,
    /// The total refunded so far, in minor units of the purchase's currency (not this refund alone):
    /// a repeated or late report then can't count a refund twice.
    pub amount: i64,
    pub at: DateTime<Utc>,
}

/// Where a dispute stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisputeOutcome {
    /// The buyer's bank disputes the payment; the keys stay until it is decided.
    Opened,
    /// Decided for the seller.
    Won,
    /// Decided for the buyer: the money went back.
    Lost,
}

/// A provider's report on a dispute.
#[derive(Debug, Clone)]
pub struct Disputed {
    pub purchase: Uuid,
    pub provider: &'static str,
    pub outcome: DisputeOutcome,
    pub at: DateTime<Utc>,
}

/// What a report did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reported {
    /// Recorded; it revoked this many licences.
    Recorded { revoked: usize },
    /// Already known, or older than what is known: nothing changed.
    Unchanged,
}

impl DisputeOutcome {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Won => "won",
            Self::Lost => "lost",
        }
    }
}

/// Records a refund; a full one revokes the purchase's keys. Refused for a purchase not paid, or
/// a total above what was paid.
pub async fn refunded(state: &AppState, report: Refunded) -> Result<Reported, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let purchase = paid_purchase(&mut transaction, report.purchase, report.provider).await?;
    if report.amount < 1 || report.amount > purchase.total_amount() {
        return Err(ApiError::invalid_request(format!(
            "a refund of {} doesn't fit a purchase of {}",
            report.amount,
            purchase.total_amount()
        )));
    }
    if report.amount <= purchase.refunded_amount {
        return Ok(Reported::Unchanged);
    }
    repository::set_refunded(&mut *transaction, purchase.id, report.amount, report.at).await?;
    let actor = Actor::system(state.clock.now());
    let full = report.amount == purchase.total_amount();
    let revoked = if full {
        licences::revoke_of_purchase(&mut transaction, &actor, purchase.id, REFUNDED_REASON).await?
    } else {
        0
    };
    let metadata = json!({ "amount": report.amount, "full": full, "licences": revoked });
    record(&mut transaction, &actor, AuditAction::PurchaseRefunded, purchase.id, metadata).await?;
    transaction.commit().await?;
    tracing::info!(purchase = %purchase.id, amount = report.amount, full, revoked, "purchase refunded");
    Ok(Reported::Recorded { revoked })
}

/// Records a dispute: opened keeps the keys, won clears it, lost revokes the keys. A lost dispute
/// is final: a later report changes nothing.
pub async fn disputed(state: &AppState, report: Disputed) -> Result<Reported, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let purchase = paid_purchase(&mut transaction, report.purchase, report.provider).await?;
    let Some((disputed_at, lost_at)) = next_dispute(&purchase, report.outcome, report.at) else {
        return Ok(Reported::Unchanged);
    };
    // Stripe may resend a report late: one from before a dispute was won doesn't open it again
    if report.outcome != DisputeOutcome::Lost
        && repository::dispute_won_at(&mut *transaction, purchase.id).await?.is_some_and(|won| report.at <= won)
    {
        return Ok(Reported::Unchanged);
    }
    repository::set_dispute(&mut *transaction, purchase.id, disputed_at, lost_at).await?;
    let actor = Actor::system(state.clock.now());
    let revoked = if report.outcome == DisputeOutcome::Lost {
        licences::revoke_of_purchase(&mut transaction, &actor, purchase.id, DISPUTE_LOST_REASON).await?
    } else {
        0
    };
    let metadata = json!({ "outcome": report.outcome.as_str(), "licences": revoked, "reported_at": report.at });
    record(&mut transaction, &actor, AuditAction::PurchaseDisputed, purchase.id, metadata).await?;
    transaction.commit().await?;
    tracing::info!(purchase = %purchase.id, outcome = report.outcome.as_str(), revoked, "purchase disputed");
    Ok(Reported::Recorded { revoked })
}

/// A dispute's `(disputed_at, dispute_lost_at)`.
type DisputeTimes = (Option<DateTime<Utc>>, Option<DateTime<Utc>>);

/// The dispute's new `(disputed_at, dispute_lost_at)`, or `None` when the report changes nothing.
fn next_dispute(purchase: &Purchase, outcome: DisputeOutcome, at: DateTime<Utc>) -> Option<DisputeTimes> {
    if purchase.dispute_lost_at.is_some() {
        return None;
    }
    match (outcome, purchase.disputed_at) {
        (DisputeOutcome::Opened, None) => Some((Some(at), None)),
        // with none open too: its opening may still come, late, and mustn't count then
        (DisputeOutcome::Won, _) => Some((None, None)),
        (DisputeOutcome::Lost, opened) => Some((Some(opened.unwrap_or(at)), Some(at))),
        (DisputeOutcome::Opened, Some(_)) => None,
    }
}

/// The purchase, locked until the transaction ends; refused unless it is paid and `provider` is
/// the one it started with.
async fn paid_purchase(connection: &mut PgConnection, id: Uuid, provider: &str) -> Result<Purchase, ApiError> {
    let purchase = repository::find_for_update(connection, id).await?.ok_or_else(unknown)?;
    check_provider(&purchase, provider)?;
    if purchase.paid_at.is_none() {
        return Err(ApiError::conflict("purchase_not_paid", "only a paid purchase can be refunded or disputed"));
    }
    Ok(purchase)
}

async fn record(
    connection: &mut PgConnection,
    actor: &Actor,
    action: AuditAction,
    purchase: Uuid,
    metadata: serde_json::Value,
) -> Result<(), ApiError> {
    let entry = AuditEntry::by_without_id(actor, action);
    audit::record(connection, AuditEntry { entity_id: Some(purchase), ..entry }.with_metadata(metadata)).await?;
    Ok(())
}
