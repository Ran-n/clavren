/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 11:42:03.889848
+ Revised: 	2026/12/29 17:38:20.726213
*/

//! What a request may say about a product, new or changed, and a new one checked before it reaches
//! the database; what an edit does to a product is in `changes.rs`.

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
    pub key_instructions_gl: Option<String>,
    #[serde(default)]
    pub key_instructions_es: Option<String>,
    #[serde(default)]
    pub website_url: Option<String>,
    /// Missing: the server's `CLAVREN_TOKEN_DAYS`.
    #[serde(default, deserialize_with = "whole_days")]
    pub offline_days: Option<i32>,
    /// Missing or `null`: no trial.
    #[serde(default)]
    pub trial_minutes: Option<i32>,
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
    pub key_instructions_gl: Patch<String>,
    pub key_instructions_es: Patch<String>,
    pub website_url: Patch<String>,
    #[serde(deserialize_with = "whole_days")]
    pub offline_days: Option<i32>,
    pub trial_minutes: Patch<i32>,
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
            key_instructions: key_instructions("key_instructions", self.key_instructions.as_deref())?,
            key_instructions_gl: key_instructions("key_instructions_gl", self.key_instructions_gl.as_deref())?,
            key_instructions_es: key_instructions("key_instructions_es", self.key_instructions_es.as_deref())?,
            website_url: website_url(self.website_url.as_deref())?,
            has_logo: false,
            offline_days: offline_days(self.offline_days.unwrap_or(default_offline_days))?,
            trial_minutes: self.trial_minutes.map(trial_minutes).transpose()?,
            price: PriceColumns::from(self.price),
            sells_online: false,
            created_at: now,
            updated_at: now,
        })
    }
}
