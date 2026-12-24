// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 03:17:40.885512
//+ Revised: 	2026/11/23 10:48:18.984824
// -----------------------------------------------------------------------------

//! The messages of buying keys online: starting a purchase, and asking with its secret how it
//! went, which answers its keys once the payment provider reports it paid.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// `POST /api/v1/purchases`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PurchaseRequest {
    /// The product code.
    pub product: String,
    /// How many keys, 1 to 10; 1 when missing.
    #[serde(default = "one")]
    pub quantity: u8,
    /// How the buyer pays, such as `card`; `card` when missing.
    #[serde(default = "card")]
    pub method: String,
}

fn one() -> u8 {
    1
}

fn card() -> String {
    "card".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchaseStarted {
    pub purchase: Uuid,
    /// 32 random bytes: the only way to ask how the purchase went and to collect its keys. Shown
    /// once; the server keeps only its hash.
    pub secret: String,
    /// The payment provider's page the buyer pays on.
    pub checkout_url: String,
    pub server_time: DateTime<Utc>,
}

/// `POST /api/v1/purchases/status`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PurchaseStatusRequest {
    pub secret: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PurchaseStatus {
    /// Started; the payment provider hasn't reported it paid yet.
    Pending,
    /// Paid: the answer carries its keys.
    Paid,
    /// Abandoned or expired before it was paid.
    Ended,
    /// Paid, then all the money went back (a refund or a lost dispute): its keys were revoked.
    Refunded,
    /// A status this version doesn't know, from a newer server.
    #[serde(other)]
    Unknown,
}

/// A price in minor units of an ISO 4217 currency: 1999 EUR is 19.99 €.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchasePrice {
    pub amount: i64,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchaseStatusResponse {
    pub purchase: Uuid,
    /// The product code; `None` once the product was deleted.
    pub product: Option<String>,
    pub status: PurchaseStatus,
    pub quantity: u8,
    /// The price of one key, as agreed when the purchase started.
    pub unit_price: PurchasePrice,
    pub created_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
    /// The licence keys, formatted, once paid; a key revoked or deleted since is left out.
    pub keys: Vec<String>,
    pub server_time: DateTime<Utc>,
}
