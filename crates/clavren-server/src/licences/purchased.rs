// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 01:27:35.027547
//+ Revised: 	2026/11/23 01:27:35.027547
// -----------------------------------------------------------------------------

//! Issuing the keys of a paid purchase: permanent, not test licences at the price the buyer paid,
//! linked to the purchase. Unlike an administrator's issue, an inactive product still gets them:
//! the buyer paid before it was made inactive.

use clavren_protocol::licence_key::LicenceKey;
use sqlx::PgConnection;
use uuid::Uuid;

use super::batch::{Batch, Minting, insert_audited};
use super::secrets;
use crate::audit::Actor;
use crate::customers::Customer;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::money::Price;
use crate::products;

/// The keys one paid purchase is owed.
pub struct PurchasedKeys<'a> {
    pub purchase: Uuid,
    pub product: Uuid,
    pub customer: &'a Customer,
    pub quantity: usize,
    pub price: &'a Price,
}

/// The purchase's licences with their keys, in the caller's transaction; `None` when the product
/// no longer exists (deleted since the checkout started).
pub async fn issue_purchased_in(
    state: &AppState,
    connection: &mut PgConnection,
    actor: &Actor,
    owed: PurchasedKeys<'_>,
) -> Result<Option<Vec<(Uuid, LicenceKey)>>, ApiError> {
    let Some(product) = products::repository::find_for_share(&mut *connection, owed.product).await? else {
        return Ok(None);
    };
    let batch = Batch {
        product: &product,
        customer: Some(owed.customer),
        expires_at: None,
        notes: None,
        is_test: false,
        price: Some(owed.price),
        purchase: Some(owed.purchase),
    };
    let minting = Minting { batch: &batch, actor, quantity: owed.quantity };
    insert_audited(state, connection, &minting, &mut secrets::generate).await.map(Some)
}
