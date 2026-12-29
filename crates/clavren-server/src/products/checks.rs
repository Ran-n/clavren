/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 11:59:04.335065
+ Revised: 	2026/12/29 17:38:20.645857
*/

//! The checks of a product's fields that have rules of their own: its code, message template,
//! key instructions, website and offline days.

use super::{MAX_OFFLINE_DAYS, MAX_TRIAL_MINUTES, MIN_OFFLINE_DAYS, message_template};
use crate::http::error::ApiError;
use crate::http::fields;
use serde::Deserialize;

pub(super) const MAX_KEY_INSTRUCTIONS: usize = 2000;

pub(super) const MAX_WEBSITE_URL: usize = 500;

pub(super) const MAX_TEMPLATE: usize = 10_000;

pub(super) const MAX_CODE: usize = 63;

/// A whole number when the field is there: `null` is refused, not taken as "unchanged".
pub(super) fn whole_days<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<i32>, D::Error> {
    i32::deserialize(deserializer).map(Some)
}

/// Within [`MIN_OFFLINE_DAYS`] and [`MAX_OFFLINE_DAYS`].
pub(super) fn offline_days(days: i32) -> Result<i32, ApiError> {
    if (MIN_OFFLINE_DAYS..=MAX_OFFLINE_DAYS).contains(&days) {
        Ok(days)
    } else {
        Err(ApiError::invalid_request(format!(
            "offline_days must be from {MIN_OFFLINE_DAYS} to {MAX_OFFLINE_DAYS} days, got {days}"
        )))
    }
}

/// From 1 to [`MAX_TRIAL_MINUTES`].
pub(super) fn trial_minutes(minutes: i32) -> Result<i32, ApiError> {
    if (1..=MAX_TRIAL_MINUTES).contains(&minutes) {
        Ok(minutes)
    } else {
        Err(ApiError::invalid_request(format!(
            "trial_minutes must be from 1 to {MAX_TRIAL_MINUTES} minutes, or null for no trial, got {minutes}"
        )))
    }
}

/// The instructions in one language, in the request's `field`: trimmed, blank as none, at most
/// 2,000 characters.
pub(super) fn key_instructions(field: &str, value: Option<&str>) -> Result<Option<String>, ApiError> {
    fields::optional(field, value, MAX_KEY_INSTRUCTIONS)
}

/// The website's address, blank as none: `https://` with a host, as it becomes a link on a public
/// page.
pub(super) fn website_url(value: Option<&str>) -> Result<Option<String>, ApiError> {
    let Some(address) = fields::optional("website_url", value, MAX_WEBSITE_URL)? else { return Ok(None) };
    // by hand rather than with `Uri`, which refuses accented domains
    let has_host = address
        .strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty() && !rest.starts_with(['/', '?', '#', ':']));
    if has_host && !address.contains(|c: char| c.is_whitespace() || c.is_control()) {
        Ok(Some(address))
    } else {
        Err(ApiError::invalid_request("the website must be a whole address starting with https://"))
    }
}

/// Another product already has the code, typed or made.
pub(super) fn code_taken_error() -> ApiError {
    ApiError::conflict("product_code_taken", "another product already has this code")
}

/// Lowercase letters, digits and `-`, starting with a letter or digit; typed in any case.
pub(super) fn code(value: &str) -> Result<String, ApiError> {
    let code = value.trim().to_ascii_lowercase();
    let mut characters = code.chars();
    let valid = characters.next().is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
        && characters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && code.len() <= MAX_CODE;
    if valid {
        Ok(code)
    } else {
        Err(ApiError::invalid_request(
            "code must be up to 63 lowercase letters, digits and dashes, starting with a letter or digit",
        ))
    }
}

pub(super) fn template_text(value: &str) -> Result<String, ApiError> {
    if value.contains('\0') {
        return Err(ApiError::invalid_request("message_template must not contain a null character"));
    }
    if value.chars().count() > MAX_TEMPLATE {
        return Err(ApiError::invalid_request(format!("message_template must be at most {MAX_TEMPLATE} characters")));
    }
    match message_template::unknown_placeholder(value) {
        Some(name) => Err(ApiError::invalid_request(format!(
            "message_template uses {{{name}}}; the placeholders are {{customer_name}}, {{product_name}} and {{key}}"
        ))),
        None => Ok(value.to_string()),
    }
}
