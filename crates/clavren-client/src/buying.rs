// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 10:23:56.562566
//+ Revised: 	2026/11/23 10:48:18.322654
// -----------------------------------------------------------------------------

//! Buying a key from inside the application: start a purchase, open the provider's checkout page
//! in the browser, keep the secret the server answers with, and, once paid, activate the first key
//! by itself (see [`crate::Client::check_purchase`]), so the buyer never has to type it. Card data
//! never reaches the application: the buyer pays on the provider's page.

use clavren_protocol::wire::{ErrorCode, PurchaseStarted};
use serde_json::{Value, json};
use zeroize::Zeroize;

use crate::client::Client;
use crate::online::{error_code, parsed, retry_after};
use crate::outcome::Bought;
use crate::state::{Application, Purchase};
use crate::store::StoreError;
use crate::transport::Answer;

/// The most keys one purchase buys.
pub const MAX_KEYS: u8 = 10;

impl Client {
    /// Starts buying `quantity` keys (1 to [`MAX_KEYS`]) of this product with a card: open the
    /// answer's checkout URL in the default browser. Once started, [`Self::status`] says
    /// [`Outcome::PurchasePending`], and [`Self::check`] (so the background checker) asks how it
    /// went. Nothing is sent while this computer runs on a valid licence, or a purchase or a
    /// licence application waits. Starting one sets aside the licence this computer had (one that
    /// is locked or needs a check) and a rejected application. `Err` when the server started the
    /// purchase but its secret couldn't be saved: the buyer then shouldn't pay, since only the
    /// lost secret could collect the keys.
    ///
    /// [`Outcome::PurchasePending`]: crate::Outcome::PurchasePending
    pub fn buy(&self, quantity: u8) -> Result<Bought, StoreError> {
        if let Some(refused) = self.reason_not_to_buy(quantity) {
            return Ok(refused);
        }
        let answer = match self.transport.post("/api/v1/purchases", &purchase_body(&self.config.product, quantity)) {
            Ok(answer) => answer,
            Err(error) => {
                tracing::warn!(%error, "the purchase couldn't reach the licence server");
                return Ok(Bought::Unreachable);
            }
        };
        if answer.status != 201 {
            return Ok(refused_purchase(&answer));
        }
        let Some(PurchaseStarted { purchase, secret, checkout_url, .. }) = parsed(&answer) else {
            tracing::error!(status = 201, "the purchase got an answer without a purchase, a secret and a checkout");
            return Ok(Bought::Unreachable);
        };
        let waiting = Purchase { id: purchase, secret, started_at: self.clock.now(), last_check: None };
        self.persist_started(waiting)?;
        tracing::info!(quantity, "purchase started");
        Ok(Bought::Started { checkout_url })
    }

    fn reason_not_to_buy(&self, quantity: u8) -> Option<Bought> {
        if !(1..=MAX_KEYS).contains(&quantity) {
            return Some(Bought::InvalidQuantity);
        }
        if self.status().is_licensed() {
            return Some(Bought::AlreadyLicensed);
        }
        let state = self.lock();
        if state.purchase.is_some() {
            // a second one would replace the first one's secret, and its keys would never arrive
            return Some(Bought::AlreadyPending);
        }
        matches!(state.application, Some(Application::Pending { .. })).then_some(Bought::ApplicationPending)
    }

    fn persist_started(&self, purchase: Purchase) -> Result<(), StoreError> {
        let mut state = self.lock();
        let mut started = state.clone();
        started.purchase = Some(purchase);
        // the licence this computer had isn't valid (checked before starting): the purchase replaces it
        started.application = None;
        started.refusal = None;
        started.activation = None;
        started.token = None;
        self.commit(&mut state, started)
    }

    /// Sets aside the waiting purchase: [`Self::status`] goes back to
    /// [`Outcome::NeedsActivation`]. The purchase stays on the server, so a payment made since
    /// still issues its keys, but only this computer had the secret that collects them: the buyer
    /// then has to ask the seller for them. Offer it only to a buyer who didn't pay.
    ///
    /// [`Outcome::NeedsActivation`]: crate::Outcome::NeedsActivation
    pub fn dismiss_purchase(&self) -> Result<(), StoreError> {
        let mut state = self.lock();
        if state.purchase.is_none() {
            return Ok(());
        }
        let mut dismissed = state.clone();
        dismissed.purchase = None;
        self.commit(&mut state, dismissed)
    }

    /// The keys of the purchases paid, the latest one's activated key first, once: they are forgotten as
    /// soon as they are read, so show them (for the buyer's other computers) or lose them. Empty
    /// when there are none. `Err` when forgetting them couldn't be saved; they stay then.
    pub fn purchased_keys(&self) -> Result<Vec<String>, StoreError> {
        let mut state = self.lock();
        if state.purchased_keys.is_empty() {
            return Ok(Vec::new());
        }
        let keys = state.purchased_keys.clone();
        let mut read = state.clone();
        read.purchased_keys.zeroize();
        read.purchased_keys = Vec::new();
        self.commit(&mut state, read)?;
        Ok(keys)
    }
}

fn purchase_body(product: &str, quantity: u8) -> Value {
    json!({ "product": product, "quantity": quantity, "method": "card" })
}

fn refused_purchase(answer: &Answer) -> Bought {
    match error_code(answer) {
        Some(ErrorCode::InvalidRequest) => Bought::InvalidQuantity,
        Some(ErrorCode::ProductUnavailable) => Bought::ProductUnavailable,
        Some(ErrorCode::PaymentsUnavailable) => Bought::PaymentsUnavailable,
        Some(ErrorCode::RateLimited) => Bought::RateLimited { retry_after: retry_after(answer) },
        other => {
            tracing::error!(status = answer.status, code = ?other, "the purchase failed");
            Bought::Unreachable
        }
    }
}
