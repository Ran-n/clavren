/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:05.885971
+ Revised: 	2026/12/24 17:30:05.885971
*/

//! What Stripe's reports say, reduced to what a purchase needs. Events Clavren has no use for, and
//! payments of the same Stripe account that aren't Clavren's, read as [`Report::Other`].

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use uuid::Uuid;

use super::NAME;
use crate::customers::Buyer;
use crate::purchases::{DisputeOutcome, Paid};

/// One report, ready to act on.
#[derive(Debug)]
pub enum Report {
    /// The money is in.
    Paid(Paid),
    /// The checkout expired, or its payment failed after the buyer left.
    Ended(Uuid),
    Refunded(Refund),
    Disputed {
        payment: String,
        outcome: DisputeOutcome,
        at: DateTime<Utc>,
    },
    /// Nothing to do.
    Other,
}

/// A payment some or all of whose money went back.
#[derive(Debug)]
pub struct Refund {
    pub payment: String,
    /// The purchase named on the payment, for a refund reported before the payment was.
    pub purchase: Option<Uuid>,
    /// The total refunded so far, and what was charged, in the charge's currency.
    pub refunded: i64,
    pub charged: i64,
    pub at: DateTime<Utc>,
}

impl Refund {
    /// The refunded part of a purchase of `total`. The buyer may have paid in another currency
    /// (Stripe converts prices for them), so it is worked out from the share that went back; less
    /// than all of it never rounds up to all of it, which would revoke the keys.
    pub fn of(&self, total: i64) -> i64 {
        if self.refunded >= self.charged {
            return total;
        }
        let share = i128::from(total) * i128::from(self.refunded) / i128::from(self.charged);
        i64::try_from(share).unwrap_or(total).max(1)
    }
}

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    created: i64,
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    object: Value,
}

#[derive(Deserialize)]
struct Session {
    id: String,
    client_reference_id: Option<String>,
    payment_intent: Option<String>,
    payment_status: String,
    customer_details: Option<CustomerDetails>,
}

#[derive(Deserialize, Default)]
struct CustomerDetails {
    name: Option<String>,
    email: Option<String>,
}

#[derive(Deserialize)]
struct Charge {
    payment_intent: Option<String>,
    amount: i64,
    amount_refunded: i64,
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Deserialize, Default)]
struct Metadata {
    purchase: Option<String>,
}

#[derive(Deserialize)]
struct Dispute {
    payment_intent: Option<String>,
    status: String,
}

/// Reads a report's body; the error is for the log.
pub fn read(body: &[u8]) -> Result<Report, String> {
    let event: Event = serde_json::from_slice(body).map_err(|error| error.to_string())?;
    let at = DateTime::from_timestamp(event.created, 0).ok_or("its time is out of range")?;
    match event.kind.as_str() {
        "checkout.session.completed" | "checkout.session.async_payment_succeeded" => Ok(paid(object(event.data)?, at)),
        "checkout.session.expired" | "checkout.session.async_payment_failed" => Ok(ended(&object(event.data)?)),
        "charge.refunded" => Ok(refunded(object(event.data)?, at)),
        "charge.dispute.created" | "charge.dispute.updated" | "charge.dispute.closed" => {
            Ok(disputed(object(event.data)?, at))
        }
        _ => Ok(Report::Other),
    }
}

fn object<T: DeserializeOwned>(data: Data) -> Result<T, String> {
    serde_json::from_value(data.object).map_err(|error| error.to_string())
}

/// The purchase a session was opened for; `None` for a session that isn't Clavren's.
fn purchase_of(session: &Session) -> Option<Uuid> {
    session.client_reference_id.as_deref()?.parse().ok()
}

/// A completed checkout isn't always paid: some payment methods take days, and report it later.
fn paid(session: Session, at: DateTime<Utc>) -> Report {
    let Some(purchase) = purchase_of(&session).filter(|_| session.payment_status == "paid") else {
        return Report::Other;
    };
    let details = session.customer_details.unwrap_or_default();
    Report::Paid(Paid {
        purchase,
        provider: NAME,
        payment_ref: session.payment_intent.unwrap_or(session.id),
        buyer: Buyer { name: details.name.unwrap_or_default(), email: details.email.unwrap_or_default() },
        paid_at: at,
    })
}

fn ended(session: &Session) -> Report {
    purchase_of(session).map_or(Report::Other, Report::Ended)
}

fn refunded(charge: Charge, at: DateTime<Utc>) -> Report {
    match charge.payment_intent {
        Some(payment) if charge.amount_refunded > 0 => Report::Refunded(Refund {
            payment,
            purchase: charge.metadata.purchase.and_then(|id| id.parse().ok()),
            refunded: charge.amount_refunded,
            charged: charge.amount,
            at,
        }),
        _ => Report::Other,
    }
}

/// An inquiry (`warning_…`) isn't a dispute yet, and one `prevented` never became one: if money
/// went back over it, a refund says so.
fn disputed(dispute: Dispute, at: DateTime<Utc>) -> Report {
    let outcome = match dispute.status.as_str() {
        "won" => DisputeOutcome::Won,
        "lost" => DisputeOutcome::Lost,
        "needs_response" | "under_review" => DisputeOutcome::Opened,
        _ => return Report::Other,
    };
    dispute.payment_intent.map_or(Report::Other, |payment| Report::Disputed { payment, outcome, at })
}
