/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:15.076583
+ Revised: 	2026/12/29 00:48:09.187142
*/

//! The three ways a stored key leaves the server: **Reveal**, **Copy message** and CSV export.
//! Each is audited per licence. A revoked licence has no key left to show.

use std::collections::HashMap;

use clavren_protocol::licence_key::LicenceKey;
use serde_json::json;
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{LicenceRow, State, repository, secrets};
use crate::audit::{self, Actor, AuditAction};
use crate::customers::{self, Customer};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::expand::{by_id, distinct};
use crate::products::message_template::{self, Values};
use crate::products::{self, Product};

pub const CSV_HEADER: &str =
    "licence_id,product_code,customer_name,customer_email,key,state,issued_at,expires_at,notes,test,price,currency";

pub async fn reveal(state: &AppState, actor: &Actor, id: Uuid) -> Result<LicenceKey, ApiError> {
    let key = key_of(state, id).await?;
    audit::record_for_each(&state.pool, actor, AuditAction::LicenceKeyRevealed, &[id], json!({})).await?;
    tracing::info!(licence = %id, "licence key revealed");
    Ok(key)
}

/// The product's message with the customer's name and the key filled in.
pub async fn message(state: &AppState, actor: &Actor, id: Uuid) -> Result<String, ApiError> {
    let licence = repository::find_many(&state.pool, &[id]).await?.pop().ok_or_else(ApiError::not_found)?;
    let key = key_of(state, id).await?;
    let product = products::repository::find(&state.pool, licence.product_id).await?.ok_or_else(ApiError::not_found)?;
    let customer = match licence.customer_id {
        Some(customer_id) => customers::repository::find(&state.pool, customer_id).await?,
        None => None,
    };
    audit::record_for_each(&state.pool, actor, AuditAction::LicenceMessageCopied, &[id], json!({})).await?;
    tracing::info!(licence = %id, "licence message copied");
    Ok(fill_message(&product, customer.as_ref(), &[key]))
}

/// The message for several keys sent together: each `{key}` becomes the list of keys, one per line.
pub fn fill_message(product: &Product, customer: Option<&Customer>, keys: &[LicenceKey]) -> String {
    let keys = keys.iter().map(LicenceKey::formatted).collect::<Vec<_>>().join("\n");
    let values = Values {
        customer_name: customer.map_or("", |customer| customer.name.as_str()),
        product_name: &product.name,
        key: &keys,
    };
    message_template::fill(&product.message_template, &values)
}

/// `rows` as CSV, with the keys that still exist, read in the snapshot the rows came from. Audited
/// per licence.
pub async fn export(
    state: &AppState,
    snapshot: &mut PgConnection,
    actor: &Actor,
    rows: &[LicenceRow],
) -> Result<String, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let products = by_id(
        products::repository::find_many(&mut *snapshot, &distinct(rows, |row| Some(row.product_id))).await?,
        |p| p.id,
    );
    let customers =
        by_id(customers::repository::find_many(&mut *snapshot, &distinct(rows, |row| row.customer_id)).await?, |c| {
            c.id
        });
    let keys = keys_of(state, &mut *snapshot, &ids).await?;
    ensure_keys_stored(rows, &keys)?;
    let mut csv = String::from(CSV_HEADER);
    csv.push_str("\r\n");
    for row in rows {
        csv.push_str(&csv_line(row, &products, &customers, &keys));
        csv.push_str("\r\n");
    }
    audit::record_for_each(&mut *snapshot, actor, AuditAction::LicenceExported, &ids, json!({})).await?;
    tracing::info!(count = ids.len(), "licences exported");
    Ok(csv)
}

/// Refuses an export when a licence that isn't revoked has no stored key: only revoking deletes a
/// key, so an empty cell for it would pass for a real answer.
fn ensure_keys_stored(rows: &[LicenceRow], keys: &HashMap<Uuid, LicenceKey>) -> Result<(), ApiError> {
    if let Some(row) = rows.iter().find(|row| row.state() != State::Revoked && !keys.contains_key(&row.id)) {
        tracing::error!(licence = %row.id, "a licence that isn't revoked has no stored key");
        return Err(ApiError::internal("a licence that isn't revoked has no stored key"));
    }
    Ok(())
}

/// One licence as a CSV line, without its line break.
fn csv_line(
    row: &LicenceRow,
    products: &HashMap<Uuid, Product>,
    customers: &HashMap<Uuid, Customer>,
    keys: &HashMap<Uuid, LicenceKey>,
) -> String {
    let customer = row.customer_id.and_then(|id| customers.get(&id));
    let cells = [
        row.id.to_string(),
        products.get(&row.product_id).map(|product| product.code.clone()).unwrap_or_default(),
        customer.map(|customer| customer.name.clone()).unwrap_or_default(),
        customer.and_then(|customer| customer.email.clone()).unwrap_or_default(),
        keys.get(&row.id).map(LicenceKey::formatted).unwrap_or_default(),
        row.state().as_str().to_string(),
        row.created_at.to_rfc3339(),
        row.expires_at.map(|at| at.to_rfc3339()).unwrap_or_default(),
        row.internal_notes.clone().unwrap_or_default(),
        row.is_test.to_string(),
        row.price.price().map(|price| price.decimal()).unwrap_or_default(),
        row.price.price_currency.clone().unwrap_or_default(),
    ];
    cells.iter().map(|cell| csv_cell(cell)).collect::<Vec<_>>().join(",")
}

/// One CSV cell. A value a spreadsheet would run as a formula (starting with `=`, `+`, `-`, `@`,
/// tab or carriage return) gets a leading `'`; a value with a comma, quote or line break is quoted.
pub fn csv_cell(value: &str) -> String {
    let guarded =
        if value.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{value}") } else { value.to_string() };
    if guarded.contains([',', '"', '\n', '\r']) { format!("\"{}\"", guarded.replace('"', "\"\"")) } else { guarded }
}

async fn key_of(state: &AppState, id: Uuid) -> Result<LicenceKey, ApiError> {
    if let Some(key) = keys_of(state, &state.pool, &[id]).await?.remove(&id) {
        return Ok(key);
    }
    match repository::find_many(&state.pool, &[id]).await?.pop() {
        Some(licence) if licence.state() == State::Revoked => {
            Err(ApiError::conflict("licence_revoked", "the key was deleted when the licence was revoked"))
        }
        _ => Err(ApiError::not_found()),
    }
}

async fn keys_of(
    state: &AppState,
    executor: impl PgExecutor<'_>,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, LicenceKey>, ApiError> {
    repository::stored_keys(executor, ids)
        .await?
        .into_iter()
        .map(|stored| {
            let key =
                secrets::open(&state.keys, &stored.ciphertext, &stored.nonce, stored.license_id, stored.product_id)
                    .map_err(ApiError::internal)?;
            Ok((stored.license_id, key))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_that_spreadsheets_would_run_are_defused() {
        for (value, written) in [
            ("=SUM(A1)", "'=SUM(A1)"),
            ("+34 600", "'+34 600"),
            ("-1", "'-1"),
            ("@home", "'@home"),
            ("\tx", "'\tx"),
            ("\rx", "\"'\rx\""),
        ] {
            assert_eq!(csv_cell(value), written, "{value:?}");
        }
    }

    #[test]
    fn cells_with_separators_are_quoted() {
        assert_eq!(csv_cell("López, Ana"), "\"López, Ana\"");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_cell("two\nlines"), "\"two\nlines\"");
        assert_eq!(csv_cell("plain"), "plain");
        assert_eq!(csv_cell(""), "");
    }

    #[test]
    fn the_header_has_the_documented_columns() {
        assert_eq!(CSV_HEADER.split(',').count(), 12);
    }
}
