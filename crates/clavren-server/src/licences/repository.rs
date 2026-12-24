// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 04:54:15.624141
//+ Revised: 	2026/11/23 10:48:17.142590
// -----------------------------------------------------------------------------

//! Database access for licences and their encrypted keys: lookups by ID, locks, and the keys. The
//! filtered list is in [`super::search`].

use std::sync::LazyLock;

use sqlx::{FromRow, PgConnection, PgExecutor};
use uuid::Uuid;

use super::LicenceRow;

pub use super::search::{cursor_after, cursor_fits, page};

/// Every [`LicenceRow`] column.
pub(super) const SELECT_LICENCES: &str =
    "SELECT l.id, l.product_id, l.customer_id, s.state, s.active_activation_id, s.active_computers, l.is_test,
            l.created_at, l.expires_at, l.revoked_at, l.revocation_reason, l.internal_notes, l.price_amount,
            l.price_currency, l.purchase_id
     FROM licenses l
     JOIN license_states s ON s.license_id = l.id
     LEFT JOIN customers c ON c.id = l.customer_id";

static FIND_MANY: LazyLock<String> =
    LazyLock::new(|| format!("{SELECT_LICENCES} WHERE l.id = ANY($1) ORDER BY l.id DESC"));

pub async fn find_many(executor: impl PgExecutor<'_>, ids: &[Uuid]) -> Result<Vec<LicenceRow>, sqlx::Error> {
    sqlx::query_as(FIND_MANY.as_str()).bind(ids).fetch_all(executor).await
}

/// The state of each licence in `ids` that exists, as `(id, state)`.
pub async fn states(executor: impl PgExecutor<'_>, ids: &[Uuid]) -> Result<Vec<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as("SELECT license_id, state FROM license_states WHERE license_id = ANY($1) ORDER BY license_id")
        .bind(ids)
        .fetch_all(executor)
        .await
}

/// Every licence of the product, locked until the transaction ends.
pub async fn ids_of_product(connection: &mut PgConnection, product_id: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM licenses WHERE product_id = $1 ORDER BY id FOR UPDATE")
        .bind(product_id)
        .fetch_all(connection)
        .await
}

/// The licences a purchase paid for, oldest first.
pub async fn ids_of_purchase(executor: impl PgExecutor<'_>, purchase_id: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM licenses WHERE purchase_id = $1 ORDER BY id")
        .bind(purchase_id)
        .fetch_all(executor)
        .await
}

/// The test licences among `ids`.
pub async fn test_ids(executor: impl PgExecutor<'_>, ids: &[Uuid]) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM licenses WHERE id = ANY($1) AND is_test ORDER BY id")
        .bind(ids)
        .fetch_all(executor)
        .await
}

/// Locks the licences in `ids` until the transaction ends; returns `(id, revoked)` for those that
/// exist.
pub async fn lock(connection: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<(Uuid, bool)>, sqlx::Error> {
    sqlx::query_as("SELECT id, revoked_at IS NOT NULL FROM licenses WHERE id = ANY($1) ORDER BY id FOR UPDATE")
        .bind(ids)
        .fetch_all(connection)
        .await
}

/// A licence's encrypted key, with what opening it needs.
#[derive(Debug, FromRow)]
pub struct StoredKey {
    pub license_id: Uuid,
    pub product_id: Uuid,
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
}

/// The encrypted keys of `ids`; revoked licences have none.
pub async fn stored_keys(executor: impl PgExecutor<'_>, ids: &[Uuid]) -> Result<Vec<StoredKey>, sqlx::Error> {
    sqlx::query_as(
        "SELECT k.license_id, l.product_id, k.ciphertext, k.nonce
         FROM license_key_secrets k JOIN licenses l ON l.id = k.license_id
         WHERE k.license_id = ANY($1)",
    )
    .bind(ids)
    .fetch_all(executor)
    .await
}
