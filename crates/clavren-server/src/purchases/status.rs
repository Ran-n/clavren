// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 03:17:41.319761
//+ Revised: 	2026/11/23 10:48:20.885514
// -----------------------------------------------------------------------------

//! The buyer asking with the secret how the purchase went. A paid purchase answers its keys, those
//! whose licences still have one (not revoked or deleted since); the first answer with keys is
//! audited.

use std::net::IpAddr;

use chrono::{DateTime, Utc};
use clavren_protocol::encoding;
use serde_json::json;
use uuid::Uuid;

use super::repository;
use super::{Purchase, State};
use crate::audit::{self, AuditAction, AuditEntry};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::licences::{self, secrets};
use crate::products;

/// How the purchase with a secret went.
pub struct Status {
    pub purchase: Purchase,
    /// `None` once the product was deleted.
    pub product_code: Option<String>,
    /// The keys, formatted, once paid.
    pub keys: Vec<String>,
}

pub async fn status(state: &AppState, secret: &str, ip: IpAddr, now: DateTime<Utc>) -> Result<Status, ApiError> {
    let bytes = encoding::decode_array::<32>(secret.trim()).ok_or_else(ApiError::purchase_unknown)?;
    let purchase = repository::find_by_secret(&state.pool, blake3::hash(&bytes).as_bytes())
        .await?
        .ok_or_else(ApiError::purchase_unknown)?;
    let product_code = match purchase.product_id {
        Some(product) => products::repository::find(&state.pool, product).await?.map(|product| product.code),
        None => None,
    };
    let keys = if purchase.state() == State::Paid { keys_of(state, purchase.id).await? } else { Vec::new() };
    if !keys.is_empty() {
        collected(state, &purchase, keys.len(), ip, now).await?;
    }
    Ok(Status { purchase, product_code, keys })
}

/// The keys of the purchase's licences that still have one, in the order they were issued.
async fn keys_of(state: &AppState, purchase: Uuid) -> Result<Vec<String>, ApiError> {
    let licences = licences::repository::ids_of_purchase(&state.pool, purchase).await?;
    let mut stored = licences::repository::stored_keys(&state.pool, &licences).await?;
    stored.sort_by_key(|stored| stored.license_id);
    stored
        .iter()
        .map(|stored| {
            secrets::open(&state.keys, &stored.ciphertext, &stored.nonce, stored.license_id, stored.product_id)
                .map(|key| key.formatted())
                .map_err(ApiError::internal)
        })
        .collect()
}

/// Records the first time the buyer got the keys.
async fn collected(
    state: &AppState,
    purchase: &Purchase,
    keys: usize,
    ip: IpAddr,
    now: DateTime<Utc>,
) -> Result<(), ApiError> {
    if purchase.keys_collected_at.is_some() {
        return Ok(());
    }
    let mut transaction = state.pool.begin().await?;
    if repository::mark_keys_collected(&mut *transaction, purchase.id, now).await? {
        let entry = AuditEntry::by_application(AuditAction::PurchaseKeysCollected, purchase.id, ip, now)
            .with_metadata(json!({ "keys": keys }));
        audit::record(&mut *transaction, entry).await?;
        tracing::info!(purchase = %purchase.id, keys, %ip, "a paid purchase's keys were collected");
    }
    transaction.commit().await?;
    Ok(())
}
