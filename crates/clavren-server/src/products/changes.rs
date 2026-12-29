/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 17:38:15.240086
+ Revised: 	2026/12/29 17:38:15.240086
*/

//! An edit applied to a product: each given field checked, the rest kept, and the names of those
//! that changed, for the audit log. What a request may say is in `input.rs`.

use super::checks::*;
use super::input::{MAX_DESCRIPTION, MAX_NAME};
use super::{Product, ProductChanges};
use crate::http::error::ApiError;
use crate::http::fields;
use crate::http::patch::Patch;
use crate::money::PriceColumns;
use chrono::{DateTime, Utc};

impl ProductChanges {
    /// `product` with these changes, and the names of the fields that changed.
    pub fn apply(self, product: Product, now: DateTime<Utc>) -> Result<(Product, Vec<&'static str>), ApiError> {
        let changed = Product {
            code: self.code.as_deref().map(code).transpose()?.unwrap_or_else(|| product.code.clone()),
            name: patched_name(self.name.as_deref(), &product.name)?,
            description: patched(self.description, product.description.clone(), |text| {
                fields::optional("description", Some(&text), MAX_DESCRIPTION)
            })?,
            message_template: patched_template(self.message_template.as_deref(), &product.message_template)?,
            is_active: self.is_active.unwrap_or(product.is_active),
            accepts_applications: self.accepts_applications.unwrap_or(product.accepts_applications),
            key_instructions: patched_instructions(
                "key_instructions",
                self.key_instructions,
                &product.key_instructions,
            )?,
            key_instructions_gl: patched_instructions(
                "key_instructions_gl",
                self.key_instructions_gl,
                &product.key_instructions_gl,
            )?,
            key_instructions_es: patched_instructions(
                "key_instructions_es",
                self.key_instructions_es,
                &product.key_instructions_es,
            )?,
            website_url: patched(self.website_url, product.website_url.clone(), |address| website_url(Some(&address)))?,
            offline_days: self.offline_days.map(offline_days).transpose()?.unwrap_or(product.offline_days),
            trial_minutes: patched(self.trial_minutes, product.trial_minutes, |minutes| {
                trial_minutes(minutes).map(Some)
            })?,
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

/// The instructions of one language after a patch.
fn patched_instructions(
    field: &str,
    patch: Patch<String>,
    current: &Option<String>,
) -> Result<Option<String>, ApiError> {
    patched(patch, current.clone(), |text| key_instructions(field, Some(&text)))
}

/// An optional field after a patch: a new value goes through `check`, a clear or a keep applies as
/// it is.
fn patched<T>(
    patch: Patch<T>,
    current: Option<T>,
    check: impl FnOnce(T) -> Result<Option<T>, ApiError>,
) -> Result<Option<T>, ApiError> {
    match patch {
        Patch::Set(value) => check(value),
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
        ("key_instructions_gl", before.key_instructions_gl != after.key_instructions_gl),
        ("key_instructions_es", before.key_instructions_es != after.key_instructions_es),
        ("website_url", before.website_url != after.website_url),
        ("offline_days", before.offline_days != after.offline_days),
        ("trial_minutes", before.trial_minutes != after.trial_minutes),
        ("price", before.price != after.price),
        ("sells_online", before.sells_online != after.sells_online),
    ]
    .into_iter()
    .filter_map(|(field, changed)| changed.then_some(field))
    .collect()
}
