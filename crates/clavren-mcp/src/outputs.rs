/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.388613
+ Revised: 	2026/12/29 17:38:20.291185
*/

//! What the tools answer. Each type names the fields that reach Claude, and the rest of the server's
//! answer is dropped on reading it: with any token, only the types in [`personal`]
//! hold a person's name, email or words, or a computer's name.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

mod personal;
pub use personal::{Applicant, Customer, LicenceNotes};

/// One page of a list.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Page_of_{T}")]
pub struct Page<T> {
    #[serde(rename(deserialize = "data"))]
    pub items: Vec<T>,
    /// Give it as `cursor` for the next page; `null` on the last one.
    pub next_cursor: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Price {
    /// In the currency's smallest unit: 1999 in EUR is €19.99.
    #[serde(rename(deserialize = "amount"))]
    pub amount_in_minor_units: i64,
    pub currency: String,
}

/// The product a record is of.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ProductName {
    pub id: String,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Product {
    pub id: String,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub is_active: bool,
    /// Whether people can apply for a licence.
    pub accepts_applications: bool,
    pub sells_online: bool,
    pub price: Option<Price>,
    /// How many days its applications work without a check.
    pub offline_days: i64,
    /// The trial's length in minutes of use; `null`: no trial.
    pub trial_minutes: Option<i64>,
    pub website_url: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ProductTexts {
    #[serde(flatten)]
    pub product: Product,
    /// The message the seller sends with a key.
    pub message_template: String,
    /// What the product's page says about getting a key: the default text (English), for visitors
    /// whose language has none of its own.
    pub key_instructions: Option<String>,
    /// The same in Galician. A server older than 0.13 has none.
    #[serde(default)]
    pub key_instructions_gl: Option<String>,
    /// The same in Spanish.
    #[serde(default)]
    pub key_instructions_es: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Usage {
    /// All its licences, test and revoked ones included.
    pub licences: i64,
    pub in_use: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ProductDetails {
    #[serde(flatten)]
    pub details: ProductTexts,
    pub usage: Usage,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Licence {
    pub id: String,
    pub product: ProductName,
    /// The customer's ID.
    pub customer: Option<String>,
    /// `unused`, `redeemed` (in use) or `revoked`.
    pub state: String,
    pub is_test: bool,
    pub active_computers: i64,
    /// The latest computer it is in use on.
    #[serde(rename(serialize = "latest_computer"))]
    pub active_activation: Option<Computer>,
    pub created_at: String,
    /// `null`: permanent.
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
    /// What its key was charged; `null`: not recorded.
    pub price: Option<Price>,
    /// The ID of the purchase that paid for it.
    pub purchase: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Computer {
    pub platform: String,
    pub app_version: String,
    pub activated_at: String,
    pub last_checked_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Activation {
    pub id: String,
    /// The licence's ID.
    pub licence: String,
    #[serde(flatten)]
    pub computer: Computer,
    pub revoked_at: Option<String>,
    /// `reset` (freed for another computer) or `licence_revoked`.
    pub revocation_reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Application {
    pub id: String,
    pub product: ProductName,
    /// `app` (sent from the application) or `web`.
    pub source: String,
    /// `pending`, `approved` or `rejected`.
    pub state: String,
    pub created_at: String,
    pub decided_at: Option<String>,
    /// The ID of the licence its approval issued.
    pub licence: Option<String>,
    pub key_collected_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Purchase {
    pub id: String,
    /// `null` once the product was deleted.
    pub product: Option<ProductName>,
    /// The customer's ID.
    pub customer: Option<String>,
    /// `pending`, `paid` or `ended` (never paid).
    pub state: String,
    pub quantity: i64,
    pub unit_price: Price,
    pub total: Price,
    pub method: String,
    pub provider: String,
    pub created_at: String,
    pub paid_at: Option<String>,
    pub ended_at: Option<String>,
    pub keys_collected_at: Option<String>,
    /// What was refunded so far.
    pub refunded: Option<Price>,
    pub refunded_at: Option<String>,
    /// When an open dispute started.
    pub disputed_at: Option<String>,
    pub dispute_lost_at: Option<String>,
    /// The IDs of the licences it paid for.
    pub licences: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Overview {
    pub active_products: i64,
    pub inactive_products: i64,
    /// Licences by state, test ones left out, as in every other number here.
    pub unused: i64,
    pub redeemed: i64,
    pub revoked: i64,
    pub active_computers: i64,
    pub computers_checked_last_24h: i64,
    pub checks_last_24h: i64,
    /// Licence applications waiting for a decision.
    pub pending_applications: i64,
    /// What keys were charged, less refunds, per currency.
    pub charged: Vec<Charged>,
    /// Licences without a recorded price.
    pub unpriced: i64,
    pub last_backup: Option<Backup>,
    pub backup_overdue: bool,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Charged {
    pub currency: String,
    /// In the currency's smallest unit: 1999 in EUR is €19.99.
    #[serde(rename(serialize = "last_30_days_in_minor_units"))]
    pub last_30_days: i64,
    #[serde(rename(serialize = "total_in_minor_units"))]
    pub total: i64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Backup {
    pub finished_at: String,
}
