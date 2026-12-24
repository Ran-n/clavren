/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:05.948611
+ Revised: 	2026/12/24 17:30:05.948611
*/

//! Stripe as the payment provider, always through Stripe Managed Payments: Stripe is the seller
//! (the Merchant of Record), so it charges, files and pays the VAT and handles disputes.
//! [`checkout`] opens Stripe's hosted checkout page; Stripe then reports what happened to
//! [`webhook`], which checks each report's [`signature`], reads it ([`events`]) and passes it on to
//! [`crate::purchases`]. How to set it up is in `docs/deployment.md`.

mod checkout;
mod events;
mod signature;
mod webhook;

use std::time::Duration;

pub use webhook::routes;

use super::{Checkout, CheckoutPage, Opening, PaymentProvider};
use crate::config::StripeSettings;

/// The provider's name, as purchases store it.
pub const NAME: &str = "stripe";

/// The version of Stripe's API the requests are written for. The webhook endpoint is made with the
/// same one (`docs/deployment.md`), because a report has the shape of its endpoint's version.
pub const API_VERSION: &str = "2026-12-16.endive";

/// Well under the server's request timeout, so a slow Stripe is answered as `payments_unavailable`.
const TIMEOUT: Duration = Duration::from_secs(20);

pub struct Stripe {
    agent: ureq::Agent,
    settings: StripeSettings,
}

impl Stripe {
    pub fn new(settings: StripeSettings) -> Self {
        let config = ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).http_status_as_error(false).build();
        Self { agent: config.into(), settings }
    }
}

impl PaymentProvider for Stripe {
    fn name(&self) -> &'static str {
        NAME
    }

    fn method(&self) -> &'static str {
        "card"
    }

    fn open<'a>(&'a self, checkout: &'a Checkout) -> Opening<'a> {
        let (agent, settings, checkout) = (self.agent.clone(), self.settings.clone(), checkout.clone());
        Box::pin(async move {
            tokio::task::spawn_blocking(move || checkout::open(&agent, &settings, &checkout))
                .await
                .map_err(|error| error.to_string())?
        })
    }
}
