/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 11:09:43.560119
+ Revised: 	2026/12/29 12:42:57.271183
*/

//! What the tools that change something are told, and the body it becomes. Each starts with an
//! `explanation`: the user sees it in Claude Code's question, beside IDs that mean nothing to them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::named::customer_named;
use crate::api::{Api, ApiFailure};
use crate::inputs::parse_id;

pub mod licences;
pub mod people;
pub mod products;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Money {
    /// In the currency's smallest unit: 1999 in EUR is €19.99.
    pub amount_in_minor_units: i64,
    /// Three capital letters, such as EUR.
    pub currency: String,
}

impl Money {
    fn body(&self) -> Value {
        json!({ "amount": self.amount_in_minor_units, "currency": self.currency })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// A body holding only what was asked for: a field left out stays as it is.
#[derive(Default)]
pub struct Fields(Map<String, Value>);

impl Fields {
    pub fn set(mut self, name: &str, value: Option<impl Serialize>) -> Self {
        if let Some(value) = value {
            self.0.insert(name.into(), json!(value));
        }
        self
    }

    /// Empties these. One both set and cleared is a mistake, not a choice to make here.
    fn clear(mut self, names: impl IntoIterator<Item = &'static str>) -> Result<Self, ApiFailure> {
        for name in names {
            if self.0.insert(name.into(), Value::Null).is_some() {
                return Err(ApiFailure::BadInput(format!("{name} is both set and cleared")));
            }
        }
        Ok(self)
    }

    pub fn body(self) -> Value {
        Value::Object(self.0)
    }

    /// The body of an edit, which has to change something.
    fn edit(self) -> Result<Value, ApiFailure> {
        if self.0.is_empty() {
            return Err(ApiFailure::BadInput("nothing to change was given".into()));
        }
        Ok(self.body())
    }
}

/// The fields an edit can empty, in the server's words.
macro_rules! clearable {
    ($kind:ident { $($variant:ident => $name:literal),+ }) => {
        #[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
        #[serde(rename_all = "snake_case")]
        pub enum $kind { $($variant),+ }

        impl $kind {
            fn name(self) -> &'static str {
                match self { $(Self::$variant => $name),+ }
            }
        }
    };
}
use clearable;

/// Whose a licence is, when it is somebody's.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Holder {
    /// An existing customer, by ID, with `customer_name`. Not together with `new_customer`.
    pub customer: Option<String>,
    /// The name of `customer`, as `personal_read_customer` gives it. Refused unless it matches.
    pub customer_name: Option<String>,
    /// Someone who isn't a customer yet; they become one.
    pub new_customer: Option<Person>,
}

impl Holder {
    /// The server's record has to agree with the name the user read.
    pub fn check(&self, api: &Api) -> Result<(), ApiFailure> {
        match (&self.customer, &self.customer_name) {
            (Some(id), Some(name)) => customer_named(api, id, name).map(|_| ()),
            (None, None) => Ok(()),
            _ => Err(ApiFailure::BadInput("customer and customer_name go together".into())),
        }
    }

    fn body(self) -> Result<Option<Value>, ApiFailure> {
        match (self.customer, self.new_customer) {
            (Some(_), Some(_)) => Err(ApiFailure::BadInput("give either customer or new_customer".into())),
            (Some(id), None) => Ok(Some(json!(parse_id(&id)?))),
            (None, person) => Ok(person.map(|person| json!(person))),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct One {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    /// Its ID.
    pub id: String,
}

pub fn parse_ids(ids: &[String]) -> Result<Vec<Uuid>, ApiFailure> {
    if ids.is_empty() {
        return Err(ApiFailure::BadInput("no IDs were given".into()));
    }
    ids.iter().map(|id| parse_id(id)).collect()
}

#[cfg(test)]
const ID: &str = "01900000-0000-7000-8000-000000000001";

#[cfg(test)]
fn told<T: std::fmt::Debug>(result: Result<T, ApiFailure>) -> String {
    result.unwrap_err().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_or_person_with_an_unknown_field_is_refused() {
        assert!(serde_json::from_value::<Person>(json!({ "name": "Ana", "mail": "ana@example.com" })).is_err());
        let price = json!({ "amount_in_minor_units": 1, "currency": "EUR", "tax": 2 });
        assert!(serde_json::from_value::<Money>(price).is_err());
    }

    #[test]
    fn a_list_of_ids_holds_ids_only() {
        assert_eq!(parse_ids(&[ID.into()]).unwrap().len(), 1);
        assert!(told(parse_ids(&[])).contains("no IDs"));
        assert!(told(parse_ids(&[ID.into(), "../tokens".into()])).contains("isn't an ID"));
    }
}
