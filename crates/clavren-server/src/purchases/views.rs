// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 07:52:06.200269
//+ Revised: 	2026/11/23 10:48:21.050550
// -----------------------------------------------------------------------------

//! What the admin API shows of a purchase. The product and the customer are IDs unless expanded
//! (`product`, `customer`); the licences it paid for are IDs. The secret never leaves the server,
//! and neither does its hash.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{Purchase, State, listing};
use crate::customers::{self, Customer};
use crate::http::expand::{Expand, Expandable, by_id, distinct};
use crate::money::Price;
use crate::products::{self, Product};

pub const EXPANDABLE: [&str; 2] = ["product", "customer"];

#[derive(Debug, Clone, Serialize)]
pub struct PurchaseView {
    pub id: Uuid,
    /// `None` once the product was deleted.
    pub product: Option<Expandable<Product>>,
    /// Who the keys went to; `None` before payment, and once that customer was deleted.
    pub customer: Option<Expandable<Customer>>,
    pub state: State,
    pub quantity: i32,
    /// The price of one key the buyer agreed to.
    pub unit_price: Price,
    /// `quantity` × `unit_price`.
    pub total: Price,
    pub method: String,
    pub provider: String,
    /// The provider's reference for the payment, once paid (for refunds and support).
    pub payment_ref: Option<String>,
    pub created_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub keys_collected_at: Option<DateTime<Utc>>,
    /// What the provider refunded so far; `None` when nothing was.
    pub refunded: Option<Price>,
    pub refunded_at: Option<DateTime<Utc>>,
    /// An open or lost dispute; `None` when there is none, or it was won.
    pub disputed_at: Option<DateTime<Utc>>,
    pub dispute_lost_at: Option<DateTime<Utc>>,
    /// The licences it paid for that still exist, oldest first.
    pub licences: Vec<Uuid>,
}

pub async fn present(pool: &PgPool, rows: Vec<Purchase>, expand: &Expand) -> Result<Vec<PurchaseView>, sqlx::Error> {
    let products = if expand.has("product") {
        by_id(products::repository::find_many(pool, &distinct(&rows, |row| row.product_id)).await?, |product| {
            product.id
        })
    } else {
        HashMap::new()
    };
    let customers = if expand.has("customer") {
        by_id(customers::repository::find_many(pool, &distinct(&rows, |row| row.customer_id)).await?, |customer| {
            customer.id
        })
    } else {
        HashMap::new()
    };
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let mut licences: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for (purchase, licence) in listing::licences_of(pool, &ids).await? {
        licences.entry(purchase).or_default().push(licence);
    }
    Ok(rows.into_iter().map(|row| view(row, &products, &customers, &mut licences)).collect())
}

fn view(
    row: Purchase,
    products: &HashMap<Uuid, Product>,
    customers: &HashMap<Uuid, Customer>,
    licences: &mut HashMap<Uuid, Vec<Uuid>>,
) -> PurchaseView {
    let unit_price = row.unit_price();
    let total = Price { amount: row.total_amount(), currency: unit_price.currency.clone() };
    let refunded =
        (row.refunded_amount > 0).then(|| Price { amount: row.refunded_amount, currency: unit_price.currency.clone() });
    PurchaseView {
        id: row.id,
        product: row.product_id.map(|id| Expandable::of(id, products)),
        customer: row.customer_id.map(|id| Expandable::of(id, customers)),
        state: row.state(),
        quantity: row.quantity,
        unit_price,
        total,
        licences: licences.remove(&row.id).unwrap_or_default(),
        method: row.method,
        provider: row.provider,
        payment_ref: row.payment_ref,
        created_at: row.created_at,
        paid_at: row.paid_at,
        ended_at: row.ended_at,
        keys_collected_at: row.keys_collected_at,
        refunded,
        refunded_at: row.refunded_at,
        disputed_at: row.disputed_at,
        dispute_lost_at: row.dispute_lost_at,
    }
}
