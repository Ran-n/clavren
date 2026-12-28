/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.330691
+ Revised: 	2026/12/29 00:48:08.872512
*/

//! What the tools can be asked, and how it becomes the server's query.

use schemars::JsonSchema;
use serde::Deserialize;
use uuid::Uuid;

use crate::api::{ApiFailure, Query};

mod kinds;
use kinds::{ActivationState, ApplicationState, Expiry, LicenceOrder, LicenceState, PurchaseState};

/// Fewer than the server's own 50: an answer goes into Claude's context whole.
const DEFAULT_LIMIT: u32 = 25;

/// Which page of a list.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct PageOf {
    /// How many to return, 1 to 100; 25 when left out.
    pub limit: Option<u32>,
    /// The `next_cursor` of the previous page, with the same filters.
    pub cursor: Option<String>,
}

impl PageOf {
    fn query(self) -> Query {
        let mut query = vec![("limit", self.limit.unwrap_or(DEFAULT_LIMIT).to_string())];
        push(&mut query, "after", self.cursor);
        query
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ById {
    /// The record's ID.
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProductAsked {
    /// The product's code (such as `my-app`) or its ID.
    pub product: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProductsAsked {
    /// `true`: only active products; `false`: only inactive ones.
    pub active: Option<bool>,
    #[serde(flatten)]
    pub page: PageOf,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LicencesAsked {
    /// Only this product's: its code or its ID.
    pub product: Option<String>,
    /// Only this customer's, by ID.
    pub customer: Option<String>,
    pub state: Option<LicenceState>,
    pub expiry: Option<Expiry>,
    /// `true`: only test licences; `false`: only real ones.
    pub test: Option<bool>,
    /// `newest` when left out.
    pub order: Option<LicenceOrder>,
    #[serde(flatten)]
    pub page: PageOf,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ActivationsAsked {
    /// Only this licence's, by ID.
    pub licence: Option<String>,
    /// Only this product's: its code or its ID.
    pub product: Option<String>,
    pub state: Option<ActivationState>,
    /// `true`: only computers of test licences; `false`: only the others.
    pub test: Option<bool>,
    #[serde(flatten)]
    pub page: PageOf,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApplicationsAsked {
    /// Only this product's: its code or its ID.
    pub product: Option<String>,
    pub state: Option<ApplicationState>,
    #[serde(flatten)]
    pub page: PageOf,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PurchasesAsked {
    /// Only this product's: its code or its ID.
    pub product: Option<String>,
    pub state: Option<PurchaseState>,
    /// `true`: only what waits for the seller, which is open disputes and money owed back.
    pub waiting: Option<bool>,
    #[serde(flatten)]
    pub page: PageOf,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CustomersAsked {
    /// Part of the name or the email of the person asked about, at least 2 characters.
    pub search: String,
    #[serde(flatten)]
    pub page: PageOf,
}

/// `product` in each of these is the ID the code was looked up as.
impl LicencesAsked {
    pub fn query(self, product: Option<Uuid>) -> Result<Query, ApiFailure> {
        let mut query = self.page.query();
        push(&mut query, "product", product);
        push(&mut query, "customer", self.customer.map(|id| parse_id(&id)).transpose()?);
        push(&mut query, "state", self.state.map(LicenceState::name));
        push(&mut query, "expiry", self.expiry.map(Expiry::name));
        push(&mut query, "test", self.test);
        push(&mut query, "order", self.order.map(LicenceOrder::name));
        Ok(query)
    }
}

impl ActivationsAsked {
    pub fn query(self, product: Option<Uuid>) -> Result<Query, ApiFailure> {
        let mut query = self.page.query();
        push(&mut query, "licence", self.licence.map(|id| parse_id(&id)).transpose()?);
        push(&mut query, "product", product);
        push(&mut query, "state", self.state.map(ActivationState::name));
        push(&mut query, "test", self.test);
        Ok(query)
    }
}

impl ApplicationsAsked {
    pub fn query(self, product: Option<Uuid>) -> Query {
        let mut query = self.page.query();
        push(&mut query, "product", product);
        push(&mut query, "state", self.state.map(ApplicationState::name));
        query
    }
}

impl PurchasesAsked {
    pub fn query(self, product: Option<Uuid>) -> Query {
        let mut query = self.page.query();
        push(&mut query, "product", product);
        push(&mut query, "state", self.state.map(PurchaseState::name));
        push(&mut query, "waiting", self.waiting);
        query
    }
}

impl ProductsAsked {
    pub fn query(self) -> Query {
        let mut query = self.page.query();
        push(&mut query, "active", self.active);
        query
    }
}

impl CustomersAsked {
    /// Refuses a search that would list everyone.
    pub fn query(self) -> Result<Query, ApiFailure> {
        let search = self.search.trim();
        if search.chars().count() < 2 {
            return Err(ApiFailure::BadInput("search needs at least 2 characters of a name or an email".into()));
        }
        let mut query = self.page.query();
        push(&mut query, "q", Some(search));
        Ok(query)
    }
}

fn push(query: &mut Query, name: &'static str, value: Option<impl ToString>) {
    query.extend(value.map(|value| (name, value.to_string())));
}

/// IDs go into the address, so only an ID passes.
pub fn parse_id(text: &str) -> Result<Uuid, ApiFailure> {
    text.trim().parse().map_err(|_| ApiFailure::BadInput(format!("`{text}` isn't an ID; the lists give them")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_asked_reaches_the_server() {
        let asked: LicencesAsked =
            serde_json::from_str(r#"{"state": "unused", "test": false, "limit": 5, "cursor": "abc"}"#).unwrap();
        let expected = [("limit", "5"), ("after", "abc"), ("state", "unused"), ("test", "false")];
        assert_eq!(asked.query(None).unwrap(), expected.map(|(name, value)| (name, value.to_string())));
        let nothing: LicencesAsked = serde_json::from_str("{}").unwrap();
        assert_eq!(nothing.query(None).unwrap(), [("limit", "25".to_string())]);
    }

    #[test]
    fn only_an_id_passes_for_one() {
        assert!(parse_id(" 01900000-0000-7000-8000-000000000001 ").is_ok());
        for text in ["", "../session", "my-app", "01900000-0000-7000-8000-000000000001/reveal"] {
            assert!(matches!(parse_id(text), Err(ApiFailure::BadInput(_))), "{text}");
        }
    }
}
