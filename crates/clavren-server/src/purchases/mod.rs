// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 01:27:34.512468
//+ Revised: 	2026/11/23 10:48:19.391100
// -----------------------------------------------------------------------------

//! Purchases: keys sold online. A buyer starts a checkout with a payment provider ([`start`], at
//! `POST /api/v1/purchases`), the provider takes the money and reports the purchase paid, and Clavren then
//! issues its keys to a customer made from the buyer's name and email ([`fulfil`]); the buyer
//! collects them with the purchase's secret ([`status`]). A checkout the
//! buyer never finishes ends, reported by the provider ([`end`]) or after 48 hours by the hourly
//! housekeeping. Which provider took the money is stored, never assumed: see [`crate::payments`].
//! The provider also reports refunds and disputes ([`refunded`], [`disputed`]): when all the money
//! goes back, the purchase's keys are revoked.
//!
//! A purchase keeps the price per key the buyer agreed to; the buyer's name and email live on the
//! customer, not here, so deleting the customer erases them. Purchases outlive their product,
//! licences and customer: those links become empty.

mod admin_routes;
mod fulfil;
mod listing;
mod public_routes;
mod refunds;
pub mod repository;
pub mod start;
pub mod status;
mod views;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub use admin_routes::routes;
pub use fulfil::{Fulfilled, Paid, end, fulfil};
pub use public_routes::routes as public_routes;
pub use refunds::{DisputeOutcome, Disputed, Refunded, Reported, disputed, refunded};

use crate::money::{Currency, Price};

/// The most keys one purchase buys.
pub const MAX_QUANTITY: u8 = 10;

/// How long a checkout may stay unfinished before housekeeping ends it.
pub const PENDING_HOURS: i64 = 48;

/// Where a purchase stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Started; the provider hasn't reported it paid or ended.
    Pending,
    /// The provider reported the payment; its keys were issued.
    Paid,
    /// Abandoned or expired before it was paid.
    Ended,
}

/// A purchase as stored, without its secret's hash.
#[derive(Debug, Clone, FromRow)]
pub struct Purchase {
    pub id: Uuid,
    /// `None` once the product was deleted.
    pub product_id: Option<Uuid>,
    pub quantity: i32,
    pub unit_amount: i64,
    pub currency: String,
    pub method: String,
    pub provider: String,
    pub checkout_ref: Option<String>,
    pub payment_ref: Option<String>,
    /// Who the keys went to, once paid; `None` before, or once that customer was deleted.
    pub customer_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub keys_collected_at: Option<DateTime<Utc>>,
    /// The total the provider refunded so far, in the purchase's currency; 0 when none.
    pub refunded_amount: i64,
    /// When the refunded total last grew.
    pub refunded_at: Option<DateTime<Utc>>,
    /// An open or lost dispute (a chargeback); a won one clears it.
    pub disputed_at: Option<DateTime<Utc>>,
    pub dispute_lost_at: Option<DateTime<Utc>>,
}

impl State {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Paid => "paid",
            Self::Ended => "ended",
        }
    }
}

impl Purchase {
    /// Paid wins over ended: a payment reported after the checkout expired still issued the keys.
    pub fn state(&self) -> State {
        match (self.paid_at, self.ended_at) {
            (Some(_), _) => State::Paid,
            (None, Some(_)) => State::Ended,
            (None, None) => State::Pending,
        }
    }

    /// What the buyer paid: quantity × the price per key.
    pub fn total_amount(&self) -> i64 {
        self.unit_amount * i64::from(self.quantity)
    }

    /// The money went back, all of it: a full refund or a lost dispute. Its keys are revoked.
    pub fn money_returned(&self) -> bool {
        self.dispute_lost_at.is_some() || (self.refunded_amount > 0 && self.refunded_amount >= self.total_amount())
    }

    /// The price of one key, as agreed when the purchase started.
    pub fn unit_price(&self) -> Price {
        // the table's check keeps the currency's shape, so it always reads back
        let currency = Currency::parse(&self.currency).unwrap_or_else(|_| Currency::euro());
        Price { amount: self.unit_amount, currency }
    }
}

#[cfg(test)]
mod tests;
