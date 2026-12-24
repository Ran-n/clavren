// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 03:17:41.171702
//+ Revised: 	2026/11/23 10:48:19.924252
// -----------------------------------------------------------------------------

//! The buyer's first step: a purchase is recorded, then the payment provider for the chosen
//! method opens its checkout page. A provider that can't open one leaves the purchase ended.

use std::net::IpAddr;

use chrono::{DateTime, Utc};
use clavren_protocol::encoding;
use clavren_protocol::wire::{ErrorCode, PurchaseRequest};
use serde_json::json;
use uuid::Uuid;

use super::repository::{self, NewPurchase};
use super::{MAX_QUANTITY, end};
use crate::audit::{self, AuditAction, AuditEntry};
use crate::crypto::random::random_bytes;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::money::Price;
use crate::payments::{Checkout, PaymentProvider};
use crate::products::{self, Product};

/// A purchase whose checkout is open.
pub struct Started {
    pub id: Uuid,
    /// The secret, base64url: shown to the buyer once.
    pub secret: String,
    pub checkout_url: String,
}

/// Where the buyer lands after paying or giving up: the purchase's page, which asks how it went.
pub fn return_url(public_url: &str, purchase: Uuid) -> String {
    format!("{public_url}/buy/status?purchase={purchase}")
}

/// Starts a purchase of `request.quantity` keys and opens its checkout.
pub async fn start(
    state: &AppState,
    request: &PurchaseRequest,
    ip: IpAddr,
    now: DateTime<Utc>,
) -> Result<Started, ApiError> {
    let quantity = checked_quantity(request.quantity)?;
    let (product, price) = selling_product(state, &request.product).await?;
    let provider = state.payments.for_method(request.method.trim()).ok_or_else(unavailable)?.clone();
    let bytes = random_bytes::<32>().map_err(ApiError::internal)?;
    let secret_hash = blake3::hash(&bytes);
    let id = Uuid::now_v7();
    let new = NewPurchase {
        id,
        product_id: product.id,
        quantity,
        price: &price,
        method: provider.method(),
        provider: provider.name(),
        secret_hash: secret_hash.as_bytes(),
        created_at: now,
    };
    record(state, &new, ip).await?;
    let checkout = Checkout {
        purchase: id,
        product_code: product.code,
        product_name: product.name,
        quantity,
        unit_price: price,
        return_url: return_url(&state.settings.public_url, id),
    };
    let checkout_url = open_checkout(state, provider.as_ref(), &checkout).await?;
    Ok(Started { id, secret: encoding::encode(&bytes), checkout_url })
}

fn checked_quantity(quantity: u8) -> Result<u8, ApiError> {
    if (1..=MAX_QUANTITY).contains(&quantity) {
        Ok(quantity)
    } else {
        Err(ApiError::invalid_request(format!("quantity must be from 1 to {MAX_QUANTITY}")))
    }
}

/// The same refusal for every product that can't be bought, as keys never tell products apart.
fn unavailable() -> ApiError {
    ApiError::product_not_found()
}

/// The product, when it is active and sells online, with its price.
async fn selling_product(state: &AppState, code: &str) -> Result<(Product, Price), ApiError> {
    let product = products::repository::find_by_code(&state.pool, code.trim())
        .await?
        .filter(|product| product.is_active && product.sells_online)
        .ok_or_else(unavailable)?;
    // selling online needs a price above 0 (a database check), so one is always there
    let price = product.price.price().ok_or_else(unavailable)?;
    Ok((product, price))
}

/// Stores the purchase and audits it, in one transaction.
async fn record(state: &AppState, new: &NewPurchase<'_>, ip: IpAddr) -> Result<(), ApiError> {
    let mut transaction = state.pool.begin().await?;
    repository::insert(&mut *transaction, new).await?;
    let metadata = json!({ "product": new.product_id, "method": new.method, "quantity": new.quantity });
    let entry = AuditEntry::by_application(AuditAction::PurchaseCreated, new.id, ip, new.created_at);
    audit::record(&mut *transaction, entry.with_metadata(metadata)).await?;
    transaction.commit().await?;
    Ok(())
}

/// The provider's checkout page, stored with the purchase; a provider error ends the purchase and
/// answers `payments_unavailable`, with the provider's message only in the log.
async fn open_checkout(
    state: &AppState,
    provider: &dyn PaymentProvider,
    checkout: &Checkout,
) -> Result<String, ApiError> {
    match provider.open(checkout).await {
        Ok(page) => {
            repository::set_checkout(&state.pool, checkout.purchase, &page.reference).await?;
            Ok(page.url)
        }
        Err(message) => {
            tracing::error!(
                purchase = %checkout.purchase,
                provider = provider.name(),
                error = %message,
                "the payment provider couldn't open a checkout"
            );
            end(state, checkout.purchase).await?;
            Err(ApiError::refused(ErrorCode::PaymentsUnavailable, "payments are unavailable; try again later"))
        }
    }
}
