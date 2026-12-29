/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:20.172491
+ Revised: 	2026/12/29 12:43:20.172491
*/

//! What the tools that change licences or hand out their keys are told.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Fields, Holder, Money, clearable, parse_ids};
use crate::api::ApiFailure;
use crate::keys::Destination;

clearable!(LicenceField {
    Customer => "customer",
    ExpiresAt => "expires_at",
    InternalNotes => "internal_notes",
    Price => "price",
    RevocationReason => "revocation_reason"
});

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewLicences {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    /// The product's code (such as `my-app`) or its ID.
    pub product: String,
    /// 1 when left out, up to 1000.
    pub quantity: Option<u32>,
    #[serde(flatten)]
    pub holder: Holder,
    /// When they end, as 2027-07-01T00:00:00Z; permanent when left out.
    pub expires_at: Option<String>,
    pub internal_notes: Option<String>,
    /// Test licences work on any number of computers and count for no sale.
    pub test: Option<bool>,
    /// What each was charged; the product's price when left out.
    pub price: Option<Money>,
    #[serde(flatten)]
    pub handing: Handing,
}

impl NewLicences {
    /// `product` is the ID the code was looked up as.
    pub fn body(self, product: Uuid) -> Result<Value, ApiFailure> {
        if self.handing.as_message && self.holder.customer.is_none() && self.holder.new_customer.is_none() {
            return Err(ApiFailure::BadInput("a message needs a customer to be for".into()));
        }
        Ok(Fields::default()
            .set("product", Some(product))
            .set("quantity", self.quantity)
            .set("customer", self.holder.body()?)
            .set("expires_at", self.expires_at)
            .set("internal_notes", self.internal_notes)
            .set("test", self.test)
            .set("price", self.price.as_ref().map(Money::body))
            .body())
    }
}

/// How the user gets the keys.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Handing {
    /// Where the user gets the keys. Left out: the clipboard for one, a file for several.
    pub keys_to: Option<Destination>,
    /// The product's message to the customer, with the keys in it, instead of the bare keys. It needs
    /// a customer.
    #[serde(default)]
    pub as_message: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LicencesEdit {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    /// The licences' IDs, up to 1000: all of them change, or none.
    pub licences: Vec<String>,
    #[serde(flatten)]
    pub holder: Holder,
    /// When they end, as 2027-07-01T00:00:00Z. A past date ends them now.
    pub expires_at: Option<String>,
    pub internal_notes: Option<String>,
    /// What each was charged.
    pub price: Option<Money>,
    /// Only for licences that are revoked already.
    pub revocation_reason: Option<String>,
    /// Fields to empty; without `expires_at` they are permanent.
    #[serde(default)]
    pub clear: Vec<LicenceField>,
}

impl LicencesEdit {
    pub fn body(self) -> Result<Value, ApiFailure> {
        let ids = parse_ids(&self.licences)?;
        let mut body = Fields::default()
            .set("customer", self.holder.body()?)
            .set("expires_at", self.expires_at)
            .set("internal_notes", self.internal_notes)
            .set("price", self.price.as_ref().map(Money::body))
            .set("revocation_reason", self.revocation_reason)
            .clear(self.clear.into_iter().map(LicenceField::name))?
            .edit()?;
        body["ids"] = json!(ids);
        Ok(body)
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct KeysAsked {
    /// One plain sentence for the user, who approves this: whose keys, of which product.
    pub explanation: String,
    /// The licences' IDs: up to 1000 for a file, or 100 for the clipboard or as messages.
    pub licences: Vec<String>,
    #[serde(flatten)]
    pub handing: Handing,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct KeyShown {
    /// One plain sentence for the user, who approves this: whose key, of which product.
    pub explanation: String,
    /// The licence's ID.
    pub licence: String,
    /// The product's message to the customer, with the key in it, instead of the bare key.
    #[serde(default)]
    pub as_message: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::inputs::{ID, told};

    #[test]
    fn licences_go_to_one_customer_at_most() {
        let new = |value: Value| serde_json::from_value::<NewLicences>(value).unwrap().body(Uuid::nil());
        let person = json!({ "name": "Ana" });
        let body = new(json!({ "explanation": "x", "product": "p", "new_customer": person })).unwrap();
        assert_eq!(body, json!({ "product": Uuid::nil(), "customer": person }));
        let both = json!({ "explanation": "x", "product": "p", "customer": ID, "new_customer": person });
        assert!(told(new(both)).contains("either customer"));
        let nobody = json!({ "explanation": "x", "product": "p", "as_message": true });
        assert!(told(new(nobody)).contains("needs a customer"));
    }
}
