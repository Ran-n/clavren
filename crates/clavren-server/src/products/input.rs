/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 11:42:03.889848
+ Revised: 	2026/12/24 18:33:20.043973
*/

//! What a request may say about a product, new or changed, and the checks every field goes
//! through before it reaches the database.

use super::checks::*;
use super::{Product, message_template};
use crate::http::error::ApiError;
use crate::http::fields;
use crate::http::patch::Patch;
use crate::money::{Price, PriceColumns};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use uuid::Uuid;

pub(super) const MAX_NAME: usize = 200;

pub(super) const MAX_DESCRIPTION: usize = 2000;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewProduct {
    /// Missing or blank: made from the name.
    #[serde(default)]
    pub code: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub message_template: Option<String>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub accepts_applications: Option<bool>,
    #[serde(default)]
    pub key_instructions: Option<String>,
    #[serde(default)]
    pub website_url: Option<String>,
    /// Missing: the server's `CLAVREN_TOKEN_DAYS`.
    #[serde(default, deserialize_with = "whole_days")]
    pub offline_days: Option<i32>,
    #[serde(default)]
    pub price: Option<Price>,
    /// Issue one test licence with the product; on unless `false`.
    #[serde(default = "yes")]
    pub test_licence: bool,
}

pub(super) fn yes() -> bool {
    true
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ProductChanges {
    pub code: Option<String>,
    pub name: Option<String>,
    pub description: Patch<String>,
    pub message_template: Option<String>,
    pub is_active: Option<bool>,
    pub accepts_applications: Option<bool>,
    pub key_instructions: Patch<String>,
    pub website_url: Patch<String>,
    #[serde(deserialize_with = "whole_days")]
    pub offline_days: Option<i32>,
    pub price: Patch<Price>,
    pub sells_online: Option<bool>,
}

impl NewProduct {
    /// The code as typed, trimmed; `None` when it is missing or blank.
    pub fn typed_code(&self) -> Option<&str> {
        self.code.as_deref().map(str::trim).filter(|code| !code.is_empty())
    }

    /// Checks the name on its own, before a code is made from it.
    pub fn check_name(&self) -> Result<(), ApiError> {
        fields::required("name", &self.name, MAX_NAME).map(drop)
    }

    /// The product to store with `code` (typed or made: both meet the same check), checked and
    /// tidied; `default_offline_days` when the request gives none.
    pub fn into_product(
        self,
        id: Uuid,
        now: DateTime<Utc>,
        code: &str,
        default_offline_days: i32,
    ) -> Result<Product, ApiError> {
        let template = self.message_template.unwrap_or_else(|| message_template::DEFAULT.to_string());
        Ok(Product {
            id,
            code: self::code(code)?,
            name: fields::required("name", &self.name, MAX_NAME)?,
            description: fields::optional("description", self.description.as_deref(), MAX_DESCRIPTION)?,
            message_template: template_text(&template)?,
            is_active: self.is_active.unwrap_or(true),
            accepts_applications: self.accepts_applications.unwrap_or(false),
            key_instructions: key_instructions(self.key_instructions.as_deref())?,
            website_url: website_url(self.website_url.as_deref())?,
            has_logo: false,
            offline_days: offline_days(self.offline_days.unwrap_or(default_offline_days))?,
            price: PriceColumns::from(self.price),
            sells_online: false,
            created_at: now,
            updated_at: now,
        })
    }
}

impl ProductChanges {
    /// `product` with these changes, and the names of the fields that changed.
    pub fn apply(self, product: Product, now: DateTime<Utc>) -> Result<(Product, Vec<&'static str>), ApiError> {
        let changed = Product {
            code: self.code.as_deref().map(code).transpose()?.unwrap_or_else(|| product.code.clone()),
            name: patched_name(self.name.as_deref(), &product.name)?,
            description: patched_description(self.description, product.description.clone())?,
            message_template: patched_template(self.message_template.as_deref(), &product.message_template)?,
            is_active: self.is_active.unwrap_or(product.is_active),
            accepts_applications: self.accepts_applications.unwrap_or(product.accepts_applications),
            key_instructions: patched_instructions(self.key_instructions, product.key_instructions.clone())?,
            website_url: patched_website(self.website_url, product.website_url.clone())?,
            offline_days: self.offline_days.map(offline_days).transpose()?.unwrap_or(product.offline_days),
            price: PriceColumns::from(self.price.apply(product.price.price())),
            sells_online: self.sells_online.unwrap_or(product.sells_online),
            updated_at: now,
            ..product.clone()
        };
        sale_priced(&changed)?;
        let fields = changed_fields(&product, &changed);
        Ok((if fields.is_empty() { product } else { changed }, fields))
    }
}

/// A product that sells online has a price above 0: buyers must be charged something, and a free
/// key needs no payment provider.
fn sale_priced(product: &Product) -> Result<(), ApiError> {
    let priced = product.price.price().is_some_and(|price| price.amount > 0);
    if product.sells_online && !priced {
        return Err(ApiError::invalid_request("a product sells online only with a price above 0"));
    }
    Ok(())
}

/// The name after a change: a new one is checked, none keeps the current one.
fn patched_name(name: Option<&str>, current: &str) -> Result<String, ApiError> {
    match name {
        Some(name) => fields::required("name", name, MAX_NAME),
        None => Ok(current.to_string()),
    }
}

/// The message template after a change: a new one is checked, none keeps the current one.
fn patched_template(template: Option<&str>, current: &str) -> Result<String, ApiError> {
    match template {
        Some(template) => template_text(template),
        None => Ok(current.to_string()),
    }
}

/// The description after a patch: a new text is checked, a clear or a keep applies as it is.
fn patched_description(patch: Patch<String>, current: Option<String>) -> Result<Option<String>, ApiError> {
    match patch {
        Patch::Set(text) => fields::optional("description", Some(&text), MAX_DESCRIPTION),
        other => Ok(other.apply(current)),
    }
}

/// The key instructions after a patch: a new text is checked, a clear or a keep applies as it is.
fn patched_instructions(patch: Patch<String>, current: Option<String>) -> Result<Option<String>, ApiError> {
    match patch {
        Patch::Set(text) => key_instructions(Some(&text)),
        other => Ok(other.apply(current)),
    }
}

/// The website after a patch: a new address is checked, a clear or a keep applies as it is.
fn patched_website(patch: Patch<String>, current: Option<String>) -> Result<Option<String>, ApiError> {
    match patch {
        Patch::Set(address) => website_url(Some(&address)),
        other => Ok(other.apply(current)),
    }
}

pub(super) fn changed_fields(before: &Product, after: &Product) -> Vec<&'static str> {
    [
        ("code", before.code != after.code),
        ("name", before.name != after.name),
        ("description", before.description != after.description),
        ("message_template", before.message_template != after.message_template),
        ("is_active", before.is_active != after.is_active),
        ("accepts_applications", before.accepts_applications != after.accepts_applications),
        ("key_instructions", before.key_instructions != after.key_instructions),
        ("website_url", before.website_url != after.website_url),
        ("offline_days", before.offline_days != after.offline_days),
        ("price", before.price != after.price),
        ("sells_online", before.sells_online != after.sells_online),
    ]
    .into_iter()
    .filter_map(|(field, changed)| changed.then_some(field))
    .collect()
}
