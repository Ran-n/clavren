/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:05.761268
+ Revised: 	2026/12/24 17:30:05.761268
*/

//! The settings of the payment providers that sell keys online. Each provider is configured by its
//! own variables and stays off without them; with none, no product can sell online.

use std::fmt;

use super::groups::Read;
use super::vars::{STRIPE_API_URL_VAR, STRIPE_SECRET_KEY_VAR, STRIPE_WEBHOOK_SECRET_VAR};
use super::{ConfigError, parse};

pub const DEFAULT_STRIPE_API_URL: &str = "https://api.stripe.com";

#[derive(Clone, Debug, Default)]
pub struct PaymentSettings {
    pub stripe: Option<StripeSettings>,
}

/// Stripe: the key Clavren calls it with, and the secret it signs its reports with.
#[derive(Clone)]
pub struct StripeSettings {
    pub secret_key: String,
    pub webhook_secret: String,
    /// Without a trailing slash; only tests change it.
    pub api_url: String,
}

impl StripeSettings {
    /// Whether the key is one of Stripe's test keys, which take no real money.
    pub fn is_test(&self) -> bool {
        self.secret_key.contains("_test_")
    }
}

/// The secrets are never printed.
impl fmt::Debug for StripeSettings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StripeSettings")
            .field("secret_key", &"<redacted>")
            .field("webhook_secret", &"<redacted>")
            .field("api_url", &self.api_url)
            .finish()
    }
}

/// The providers with their keys set.
pub(super) fn payments(read: &Read) -> Result<PaymentSettings, ConfigError> {
    Ok(PaymentSettings { stripe: stripe(read)? })
}

/// Stripe's two secrets, both or neither, each checked by its prefix: pasted into each other's
/// variable, they would only fail at the first purchase.
fn stripe(read: &Read) -> Result<Option<StripeSettings>, ConfigError> {
    let api_url = parse::service_url(STRIPE_API_URL_VAR, read(STRIPE_API_URL_VAR), DEFAULT_STRIPE_API_URL)?;
    match (read(STRIPE_SECRET_KEY_VAR), read(STRIPE_WEBHOOK_SECRET_VAR)) {
        (Some(key), Some(webhook)) => Ok(Some(StripeSettings {
            secret_key: prefixed(STRIPE_SECRET_KEY_VAR, &key, &["rk_", "sk_"])?,
            webhook_secret: prefixed(STRIPE_WEBHOOK_SECRET_VAR, &webhook, &["whsec_"])?,
            api_url: api_url.trim_end_matches('/').to_string(),
        })),
        (None, None) => Ok(None),
        (Some(_), None) => Err(missing(STRIPE_WEBHOOK_SECRET_VAR, STRIPE_SECRET_KEY_VAR)),
        (None, Some(_)) => Err(missing(STRIPE_SECRET_KEY_VAR, STRIPE_WEBHOOK_SECRET_VAR)),
    }
}

fn missing(name: &'static str, other: &str) -> ConfigError {
    parse::invalid(name, format!("must be set when {other} is"))
}

/// `value` when it starts with one of `prefixes`; the error never quotes it.
fn prefixed(name: &'static str, value: &str, prefixes: &[&str]) -> Result<String, ConfigError> {
    let value = value.trim();
    if prefixes.iter().any(|prefix| value.starts_with(prefix)) {
        return Ok(value.to_string());
    }
    Err(parse::invalid(name, format!("must start with {}", prefixes.join(" or "))))
}
