// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/14 11:38:24.018173
//+ Revised: 	2026/11/22 00:10:43.275112
// -----------------------------------------------------------------------------

//! Editing licences, one or many at once: customer, expiry, notes, revocation reason and price,
//! all or nothing, each change audited.

#[cfg(test)]
use super::MAX_REASON;
use super::lifecycle::{check_batch, lock_existing};
use super::{repository, writes};
use crate::audit::{self, Actor, AuditAction};
use crate::customers::{self, CustomerChoice};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::patch::Patch;
use crate::money::Price;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Postgres, Transaction};
use std::collections::HashSet;
use uuid::Uuid;

/// The fields of a licence an admin can change; the product, key, state and dates can't be.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LicenceChanges {
    /// An existing customer's ID, a new customer typed in place, or `null` for none.
    pub customer: Patch<CustomerChoice>,
    /// `null` makes the licence permanent; a past date ends it now.
    pub expires_at: Patch<DateTime<Utc>>,
    pub internal_notes: Patch<String>,
    /// Only a revoked licence has one.
    pub revocation_reason: Patch<String>,
    /// What the key was charged; a test licence has none.
    pub price: Patch<Price>,
}

/// What to do with test licences when a price is set: a single edit refuses, a bulk one leaves
/// them unpriced and counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnTestLicence {
    Refuse,
    Skip,
}

/// What an edit changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Edited {
    /// How many licences changed.
    pub updated: usize,
    /// How many test licences were left without the price asked for.
    pub kept_test: usize,
}

/// Applies `changes` to every licence in `ids` or to none; returns how many actually changed. A
/// price set on test licences is refused or skipped as `on_test` says.
pub async fn edit(
    state: &AppState,
    actor: &Actor,
    ids: &[Uuid],
    changes: LicenceChanges,
    on_test: OnTestLicence,
) -> Result<Edited, ApiError> {
    check_batch(ids)?;
    let Parsed { customer, mut changes, fields } = parse(changes)?;
    let mut transaction = state.pool.begin().await?;
    changes.customer_id = customer_id_for(&mut transaction, actor, customer).await?;
    let live = lock_live(&mut transaction, ids).await?;
    refuse_reason_on_live(&changes, live)?;
    let tests = priced_test_licences(&mut transaction, ids, &changes, on_test).await?;
    let changed = writes::update(&mut *transaction, ids, &changes).await?;
    record_changes(&mut transaction, actor, &changed).await?;
    transaction.commit().await?;
    tracing::info!(asked = ids.len(), changed = changed.len(), ?fields, "licences updated");
    let priced: Vec<Uuid> = changed.iter().filter(|changed| changed.5).map(|changed| changed.0).collect();
    if !priced.is_empty() {
        tracing::info!(target: "clavren::licences", licences = ?priced, kept_test = tests.len(), "licence prices changed");
    }
    Ok(Edited { updated: changed.len(), kept_test: tests.len() })
}

/// The customer the change names, created or found, as the licences will hold it: `None` leaves
/// the customer alone, `Some(None)` clears it.
async fn customer_id_for(
    transaction: &mut Transaction<'_, Postgres>,
    actor: &Actor,
    customer: Option<Option<CustomerChoice>>,
) -> Result<Option<Option<Uuid>>, ApiError> {
    Ok(match customer {
        None => None,
        Some(None) => Some(None),
        // the customer before the licences, in the order a customer's deletion locks them
        Some(Some(choice)) => Some(Some(customers::choose(transaction, actor, choice).await?.id)),
    })
}

/// Locks the licences in `ids` and returns those that are not revoked.
async fn lock_live(transaction: &mut Transaction<'_, Postgres>, ids: &[Uuid]) -> Result<Vec<Uuid>, ApiError> {
    let revoked: HashSet<Uuid> = lock_existing(transaction, ids).await?.into_iter().collect();
    Ok(ids.iter().filter(|id| !revoked.contains(id)).copied().collect())
}

/// A revocation reason is only for revoked licences: any live one in the batch is refused, named.
fn refuse_reason_on_live(changes: &writes::Changes, live: Vec<Uuid>) -> Result<(), ApiError> {
    if changes.revocation_reason.is_some() && !live.is_empty() {
        return Err(
            ApiError::conflict("licence_not_revoked", "only a revoked licence has a revocation reason").with_ids(live)
        );
    }
    Ok(())
}

/// The test licences in `ids` when the change sets a price; refused, named, when `on_test` says so.
async fn priced_test_licences(
    transaction: &mut Transaction<'_, Postgres>,
    ids: &[Uuid],
    changes: &writes::Changes,
    on_test: OnTestLicence,
) -> Result<Vec<Uuid>, ApiError> {
    let pricing = matches!(changes.price, Some(Some(_)));
    let tests = if pricing { repository::test_ids(&mut **transaction, ids).await? } else { Vec::new() };
    if on_test == OnTestLicence::Refuse && !tests.is_empty() {
        return Err(ApiError::conflict("test_licence_price", "test licences can't have a price").with_ids(tests));
    }
    Ok(tests)
}

/// One audit entry per group of licences that changed the same fields, naming those fields.
async fn record_changes(
    transaction: &mut Transaction<'_, Postgres>,
    actor: &Actor,
    changed: &[writes::Changed],
) -> Result<(), ApiError> {
    for (names, group_ids) in group_by_fields(changed) {
        let metadata = json!({ "fields": names });
        audit::record_for_each(&mut **transaction, actor, AuditAction::LicenceUpdated, &group_ids, metadata).await?;
    }
    Ok(())
}

/// The changed licences grouped by the names of the fields that changed, in first-seen order.
fn group_by_fields(changed: &[writes::Changed]) -> Vec<(Vec<&'static str>, Vec<Uuid>)> {
    let mut by_fields: Vec<(Vec<&'static str>, Vec<Uuid>)> = Vec::new();
    for &(id, customer, expires_at, notes, reason, price) in changed {
        let names: Vec<&'static str> = CHANGEABLE
            .iter()
            .zip([customer, expires_at, notes, reason, price])
            .filter_map(|(name, on)| on.then_some(*name))
            .collect();
        match by_fields.iter_mut().find(|(group, _)| *group == names) {
            Some((_, group_ids)) => group_ids.push(id),
            None => by_fields.push((names, vec![id])),
        }
    }
    by_fields
}

/// The fields [`writes::update`] reports on, in its order.
const CHANGEABLE: [&str; 5] = ["customer", "expires_at", "internal_notes", "revocation_reason", "price"];

mod parse;
use parse::{Parsed, parse};

#[cfg(test)]
mod tests;
