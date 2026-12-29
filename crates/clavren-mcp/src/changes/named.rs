/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 11:29:10.254299
+ Revised: 	2026/12/29 12:42:57.642719
*/

//! What is named beside the IDs of a change that can't be undone, or gives a licence to someone. An ID
//! says nothing to the user who approves it, and the explanation is only Claude's word, so the server's
//! records have to agree with these names or nothing is done.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Deserialize;
use uuid::Uuid;

use super::inputs::{Fields, parse_ids};
use crate::api::{Api, ApiFailure};
use crate::asking::expanding;
use crate::inputs::parse_id;

/// Each record is looked up on its own, so not more than this at a time.
pub const MOST_LOOKED_UP: usize = 100;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LicencesNamed {
    /// One plain sentence for the user, who approves this: what will be lost, by names, not IDs.
    pub explanation: String,
    /// The licences' IDs, up to 100: it happens to all of them, or to none.
    pub ids: Vec<String>,
    /// The code of the product they are all for. Another product's licence is refused.
    pub product: String,
    /// The names of everyone these licences belong to, as `personal_read_customer` gives them; empty
    /// when they are nobody's. Refused unless they match.
    pub customers: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Revocation {
    #[serde(flatten)]
    pub licences: LicencesNamed,
    /// Why: a note of the administrator's.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApplicationsNamed {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    /// The applications' IDs, up to 100: it happens to all of them, or to none.
    pub ids: Vec<String>,
    /// The code of the product they are all for. An application for another is refused.
    pub product: String,
    /// The names of everyone who sent them, as `personal_read_application` gives them. Refused unless
    /// they match.
    pub applicants: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Rejection {
    #[serde(flatten)]
    pub applications: ApplicationsNamed,
    /// Why. Each applicant is shown it.
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CustomerErasure {
    /// One plain sentence for the user, who approves this: what will be lost, by names, not IDs.
    pub explanation: String,
    /// The customer's ID.
    pub id: String,
    /// The customer's name, as `personal_read_customer` gives it. Refused unless it matches.
    pub name: String,
}

impl LicencesNamed {
    /// The body with the IDs, once the server's records agree with the names.
    pub fn checked(&self, api: &Api) -> Result<Fields, ApiFailure> {
        checked(api, "licences", &self.ids, &self.product, &self.customers)
    }
}

impl ApplicationsNamed {
    /// The body with the IDs, once the server's records agree with the names.
    pub fn checked(&self, api: &Api) -> Result<Fields, ApiFailure> {
        checked(api, "applications", &self.ids, &self.product, &self.applicants)
    }
}

impl CustomerErasure {
    /// The customer's ID, once the server's record agrees with the name.
    pub fn checked(&self, api: &Api) -> Result<Uuid, ApiFailure> {
        customer_named(api, &self.id, &self.name)
    }
}

/// The customer's ID, once the server's record agrees with `name`.
pub fn customer_named(api: &Api, id: &str, name: &str) -> Result<Uuid, ApiFailure> {
    let id = parse_id(id)?;
    let customer: Holder = api.get(&format!("/customers/{id}"), &vec![])?;
    if customer.name.trim() == name.trim() { Ok(id) } else { Err(other_name(id)) }
}

#[derive(Deserialize)]
struct Coded {
    code: String,
}

#[derive(Deserialize)]
struct Holder {
    name: String,
}

/// A licence, whose person is its `customer`, or an application, which has their `name` itself.
#[derive(Deserialize)]
struct Record {
    id: Uuid,
    product: Coded,
    customer: Option<Holder>,
    name: Option<String>,
}

impl Record {
    fn person(&self) -> Option<&str> {
        self.customer.as_ref().map(|holder| holder.name.as_str()).or(self.name.as_deref()).map(str::trim)
    }
}

fn checked(api: &Api, kind: &str, ids: &[String], product: &str, people: &[String]) -> Result<Fields, ApiFailure> {
    let ids = parse_ids(ids)?;
    if ids.len() > MOST_LOOKED_UP {
        return Err(ApiFailure::BadInput(format!("at most {MOST_LOOKED_UP} at a time")));
    }
    // only a licence has a customer to expand
    let fields = if kind == "licences" { "product,customer" } else { "product" };
    let read = |id: &Uuid| api.get(&format!("/{kind}/{id}"), &expanding(vec![], fields));
    let records = ids.iter().map(read).collect::<Result<Vec<Record>, _>>()?;
    agree(&records, product, people)?;
    Ok(Fields::default().set("ids", Some(ids)))
}

/// Whether `records` are all of `product` and belong to exactly `people`. What doesn't match is told by
/// ID: the names stay out of the answer.
fn agree(records: &[Record], product: &str, people: &[String]) -> Result<(), ApiFailure> {
    let named: BTreeSet<&str> = people.iter().map(|name| name.trim()).collect();
    let mut met = BTreeSet::new();
    for record in records {
        if !record.product.code.eq_ignore_ascii_case(product.trim()) {
            return Err(ApiFailure::BadInput(format!(
                "{} is of the product `{}`, not the one named. Nothing was changed",
                record.id, record.product.code
            )));
        }
        match record.person() {
            Some(name) if named.contains(name) => _ = met.insert(name),
            None if named.is_empty() => {}
            None => {
                return Err(ApiFailure::BadInput(format!(
                    "{} is nobody's, so it can't go with those of the people named. Nothing was changed",
                    record.id
                )));
            }
            Some(_) => return Err(other_name(record.id)),
        }
    }
    if met.len() == named.len() {
        return Ok(());
    }
    Err(ApiFailure::BadInput("someone named has nothing among these IDs. Nothing was changed".into()))
}

fn other_name(id: Uuid) -> ApiFailure {
    ApiFailure::BadInput(format!(
        "{id} belongs to someone who wasn't named. Nothing was changed: read whose it is, and tell the user first"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(code: &str, name: Option<&str>) -> Record {
        let customer = name.map(|name| Holder { name: name.into() });
        Record { id: Uuid::nil(), product: Coded { code: code.into() }, customer, name: None }
    }

    #[test]
    fn the_names_the_user_read_have_to_be_the_records() {
        let of_ana = || record("my-app", Some("Ana"));
        let agree = |records: &[Record], people: &[&str]| {
            let people: Vec<String> = people.iter().map(ToString::to_string).collect();
            agree(records, "my-app", &people).map_err(|failure| failure.to_string())
        };
        assert_eq!(agree(&[of_ana(), of_ana()], &["Ana "]), Ok(()));
        assert_eq!(agree(&[record("my-app", None)], &[]), Ok(()));
        for (records, people, part) in [
            (vec![record("other-app", Some("Ana"))], vec!["Ana"], "of the product `other-app`"),
            (vec![of_ana()], vec!["Bo"], "wasn't named"),
            (vec![of_ana()], vec![], "wasn't named"),
            (vec![of_ana(), record("my-app", None)], vec!["Ana"], "nobody's"),
            (vec![of_ana()], vec!["Ana", "Bo"], "someone named has nothing"),
        ] {
            let told = agree(&records, &people).unwrap_err();
            assert!(told.contains(part) && !told.contains("Ana"), "{told}");
        }
    }
}
