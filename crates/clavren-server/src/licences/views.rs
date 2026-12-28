/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:15.810047
+ Revised: 	2026/12/29 00:30:06.577293
*/

//! What the admin API shows of a licence. Related records are IDs unless expanded
//! (`product`, `customer`, `active_activation`); a page is expanded with one query per field.
//! The key itself only appears where it is asked for: issuing, reveal, message and export.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{LicenceRow, State};
use crate::activations::{self, Activation};
use crate::customers::{self, Customer};
use crate::http::expand::{Expand, Expandable, by_id, distinct};
use crate::money::Price;
use crate::products::{self, Product};

pub const EXPANDABLE: [&str; 3] = ["product", "customer", "active_activation"];

#[derive(Debug, Clone, Serialize)]
pub struct LicenceView {
    pub id: Uuid,
    pub product: Expandable<Product>,
    pub customer: Option<Expandable<Customer>>,
    pub state: State,
    /// The latest computer it is active on; a test licence can be on several.
    pub active_activation: Option<Expandable<Activation>>,
    /// How many computers it is active on.
    pub active_computers: i64,
    pub is_test: bool,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub revocation_reason: Option<String>,
    pub internal_notes: Option<String>,
    /// What its key was charged; `null`: not recorded (always on a test licence).
    pub price: Option<Price>,
    /// The purchase that paid for it, when it was bought online; `null` otherwise.
    pub purchase: Option<Uuid>,
}

impl LicenceView {
    /// Without what may name a person: the administrator's own texts, and the computer's name. The
    /// customer stays an ID, because expanding them is refused first (`Reader::check_expand`).
    pub fn without_personal_data(self) -> Self {
        Self {
            active_activation: self.active_activation.map(|it| it.map(Activation::without_personal_data)),
            revocation_reason: None,
            internal_notes: None,
            ..self
        }
    }
}

/// The views of `rows`, with the fields `expand` asks for loaded.
pub async fn present(pool: &PgPool, rows: Vec<LicenceRow>, expand: &Expand) -> Result<Vec<LicenceView>, sqlx::Error> {
    let products = expanded_products(pool, &rows, expand).await?;
    let customers = expanded_customers(pool, &rows, expand).await?;
    let activations = expanded_activations(pool, &rows, expand).await?;
    Ok(rows.into_iter().map(|row| view(row, &products, &customers, &activations)).collect())
}

/// The products the rows are of, when the request expands them; empty otherwise.
async fn expanded_products(
    pool: &PgPool,
    rows: &[LicenceRow],
    expand: &Expand,
) -> Result<HashMap<Uuid, Product>, sqlx::Error> {
    if !expand.has("product") {
        return Ok(HashMap::new());
    }
    let found = products::repository::find_many(pool, &distinct(rows, |row| Some(row.product_id))).await?;
    Ok(by_id(found, |p| p.id))
}

/// The customers the rows belong to, when the request expands them; empty otherwise.
async fn expanded_customers(
    pool: &PgPool,
    rows: &[LicenceRow],
    expand: &Expand,
) -> Result<HashMap<Uuid, Customer>, sqlx::Error> {
    if !expand.has("customer") {
        return Ok(HashMap::new());
    }
    let found = customers::repository::find_many(pool, &distinct(rows, |row| row.customer_id)).await?;
    Ok(by_id(found, |c| c.id))
}

/// The computers the rows have active, when the request expands them; empty otherwise.
async fn expanded_activations(
    pool: &PgPool,
    rows: &[LicenceRow],
    expand: &Expand,
) -> Result<HashMap<Uuid, Activation>, sqlx::Error> {
    if !expand.has("active_activation") {
        return Ok(HashMap::new());
    }
    let found = activations::repository::find_many(pool, &distinct(rows, |row| row.active_activation_id)).await?;
    Ok(by_id(found, |a| a.id))
}

fn view(
    row: LicenceRow,
    products: &HashMap<Uuid, Product>,
    customers: &HashMap<Uuid, Customer>,
    activations: &HashMap<Uuid, Activation>,
) -> LicenceView {
    LicenceView {
        id: row.id,
        product: Expandable::of(row.product_id, products),
        customer: row.customer_id.map(|id| Expandable::of(id, customers)),
        state: row.state(),
        active_activation: row.active_activation_id.map(|id| Expandable::of(id, activations)),
        active_computers: row.active_computers,
        is_test: row.is_test,
        created_at: row.created_at,
        expires_at: row.expires_at,
        revoked_at: row.revoked_at,
        revocation_reason: row.revocation_reason,
        price: row.price.price(),
        purchase: row.purchase_id,
        internal_notes: row.internal_notes,
    }
}

#[derive(Serialize)]
pub(super) struct IssuedLicence {
    #[serde(flatten)]
    pub(super) licence: LicenceView,
    pub(super) key: String,
}

#[derive(Serialize)]
pub(super) struct IssueResponse {
    pub(super) licences: Vec<IssuedLicence>,
    pub(super) customer: Option<Customer>,
    /// The product's message for the customer, with every key; only when there is a customer.
    pub(super) message: Option<String>,
}
