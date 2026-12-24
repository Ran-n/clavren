/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 01:27:34.351236
+ Revised: 	2026/12/24 17:30:04.424933
*/

//! Payment providers: the companies that sell a key to the buyer and take the money. Each one is a
//! [`PaymentProvider`] (Strategy): it opens a checkout page for a purchase, and later reports the
//! purchase paid or ended through [`crate::purchases::fulfil`] and [`crate::purchases::end`].
//! Everything else (purchases, issuing their keys, the public endpoints) doesn't know which
//! provider took the money, so another one can be added or swapped without touching it.
//!
//! [`stripe`] is the one built in. Until a provider is configured, [`Payments`] is empty and no
//! product can sell online.

pub mod stripe;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use uuid::Uuid;

use crate::config::PaymentSettings;
use crate::money::Price;

/// What a provider needs to open a checkout page for one purchase.
#[derive(Debug, Clone)]
pub struct Checkout {
    pub purchase: Uuid,
    pub product_code: String,
    pub product_name: String,
    pub quantity: u8,
    /// The price of one key, tax included.
    pub unit_price: Price,
    /// Where the buyer lands after paying or giving up.
    pub return_url: String,
}

/// The provider's page the buyer pays on, and the provider's reference for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckoutPage {
    pub url: String,
    pub reference: String,
}

/// A checkout page, or why the provider couldn't open one (for the log; never shown to buyers).
pub type Opening<'a> = Pin<Box<dyn Future<Output = Result<CheckoutPage, String>> + Send + 'a>>;

pub trait PaymentProvider: Send + Sync {
    /// The provider's name as stored with each purchase, such as `stripe`: lowercase letters and
    /// `_`, at most 32.
    fn name(&self) -> &'static str;

    /// The payment method it takes, as buyers ask for it, such as `card`: lowercase letters and
    /// `_`, at most 32. One provider per method.
    fn method(&self) -> &'static str;

    /// Opens a checkout page for `checkout`.
    fn open<'a>(&'a self, checkout: &'a Checkout) -> Opening<'a>;
}

/// The configured providers, one per payment method.
#[derive(Clone, Default)]
pub struct Payments {
    providers: Vec<Arc<dyn PaymentProvider>>,
}

impl Payments {
    /// The providers whose keys are set.
    pub fn from_settings(settings: &PaymentSettings) -> Self {
        let stripe = settings.stripe.clone().map(|settings| {
            tracing::info!(test_mode = settings.is_test(), "keys sell online through Stripe");
            Arc::new(stripe::Stripe::new(settings)) as Arc<dyn PaymentProvider>
        });
        Self::new(stripe.into_iter().collect())
    }

    /// `providers`, keeping the first one for each method.
    pub fn new(providers: Vec<Arc<dyn PaymentProvider>>) -> Self {
        let mut kept: Vec<Arc<dyn PaymentProvider>> = Vec::with_capacity(providers.len());
        for provider in providers {
            if kept.iter().any(|other| other.method() == provider.method()) {
                tracing::warn!(
                    method = provider.method(),
                    provider = provider.name(),
                    "a second provider for a method is ignored"
                );
            } else {
                kept.push(provider);
            }
        }
        Self { providers: kept }
    }

    /// The methods buyers can pay with, in the order the providers were configured.
    pub fn methods(&self) -> Vec<&'static str> {
        self.providers.iter().map(|provider| provider.method()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }

    /// The provider that takes `method`, if any.
    pub fn for_method(&self, method: &str) -> Option<&Arc<dyn PaymentProvider>> {
        self.providers.iter().find(|provider| provider.method() == method)
    }

    /// The provider called `name`, if configured (purchases name theirs).
    pub fn named(&self, name: &str) -> Option<&Arc<dyn PaymentProvider>> {
        self.providers.iter().find(|provider| provider.name() == name)
    }
}

impl std::fmt::Debug for Payments {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Payments").field("methods", &self.methods()).finish()
    }
}

#[cfg(test)]
mod tests;
