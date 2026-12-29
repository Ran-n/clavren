/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:20.208609
+ Revised: 	2026/12/29 12:43:20.208609
*/

//! What the tools that change customers and decide applications are told.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Fields, Holder, Money, clearable};
use crate::api::ApiFailure;

clearable!(CustomerField { Email => "email", Notes => "notes" });

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewCustomer {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    pub name: String,
    pub email: Option<String>,
    pub notes: Option<String>,
}

impl NewCustomer {
    pub fn body(self) -> Value {
        Fields::default().set("name", Some(self.name)).set("email", self.email).set("notes", self.notes).body()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CustomerEdit {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    /// The customer's ID.
    pub id: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub notes: Option<String>,
    /// Fields to empty.
    #[serde(default)]
    pub clear: Vec<CustomerField>,
}

impl CustomerEdit {
    pub fn body(self) -> Result<Value, ApiFailure> {
        let fields = Fields::default().set("name", self.name).set("email", self.email).set("notes", self.notes);
        fields.clear(self.clear.into_iter().map(CustomerField::name))?.edit()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Approval {
    /// One plain sentence for the user, who approves this: whose application, for which product.
    pub explanation: String,
    /// The application's ID.
    pub id: String,
    /// The code of the product it is for. Refused unless it matches.
    pub product: String,
    /// The applicant's name, as `personal_read_application` gives it. Refused unless it matches.
    pub applicant: String,
    /// Whose the licence is: usually the applicant, by `customer` when they are one already or else by
    /// `new_customer`.
    #[serde(flatten)]
    pub holder: Holder,
    /// `true` issues the licence to nobody in particular, only when the user wants that.
    #[serde(default)]
    pub without_customer: bool,
    /// When the licence ends, as 2027-07-01T00:00:00Z; permanent when left out.
    pub expires_at: Option<String>,
    pub internal_notes: Option<String>,
    /// What it was charged; none when left out.
    pub price: Option<Money>,
}

impl Approval {
    pub fn body(self) -> Result<Value, ApiFailure> {
        let customer = self.holder.body()?;
        if customer.is_some() == self.without_customer {
            return Err(ApiFailure::BadInput("give one of customer, new_customer and without_customer".into()));
        }
        Ok(Fields::default()
            .set("customer", customer)
            .set("expires_at", self.expires_at)
            .set("internal_notes", self.internal_notes)
            .set("price", self.price.as_ref().map(Money::body))
            .body())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::changes::inputs::{ID, told};

    #[test]
    fn an_approval_says_whose_the_licence_is() {
        let approve = |mut value: Value| {
            for name in ["explanation", "product", "applicant"] {
                value[name] = json!("x");
            }
            value["id"] = json!(ID);
            serde_json::from_value::<Approval>(value).unwrap().body()
        };
        assert_eq!(approve(json!({ "customer": ID })).unwrap(), json!({ "customer": ID }));
        assert_eq!(approve(json!({ "without_customer": true })).unwrap(), json!({}));
        for unclear in [json!({}), json!({ "customer": ID, "without_customer": true })] {
            assert!(told(approve(unclear)).contains("give one of"));
        }
    }
}
