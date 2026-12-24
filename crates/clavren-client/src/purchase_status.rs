// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 10:48:18.476461
//+ Revised: 	2026/11/23 10:48:18.476461
// -----------------------------------------------------------------------------

//! Asking how a purchase went, and acting on the answer: activate the first key once paid and
//! keep every key for the application to show, keep waiting, or forget a purchase that ended or
//! whose money went back. A computer licensed meanwhile (a key typed while the purchase waited)
//! stays on its licence and only keeps the keys.

use clavren_protocol::wire::{ErrorCode, PurchaseStatus, PurchaseStatusResponse};
use serde_json::json;
use uuid::Uuid;
use zeroize::Zeroize;

use crate::client::Client;
use crate::online::{error_code, parsed, retry_after};
use crate::outcome::{Outcome, Temporary};
use crate::state::Purchase;
use crate::transport::Answer;

impl Client {
    /// Asks how the waiting purchase went. Paid: activates its first key and returns the outcome
    /// of activating (usually [`Outcome::Licensed`]); [`Self::purchased_keys`] then gives every
    /// key. Ended unpaid, refunded, or gone: forgets it and returns [`Outcome::PurchaseEnded`].
    /// Still waiting: [`Outcome::PurchasePending`]. Without a purchase waiting, or on a computer
    /// activated meanwhile (which keeps its own licence), the current status. Anything temporary (no network, a server error, a state that can't be saved) is
    /// `Err` and changes nothing.
    pub fn check_purchase(&self) -> Result<Outcome, Temporary> {
        let Some((id, secret)) = self.lock().purchase.as_ref().map(|purchase| (purchase.id, purchase.secret.clone()))
        else {
            return Ok(self.status());
        };
        let answer = self.transport.post("/api/v1/purchases/status", &json!({ "secret": secret }));
        let answer = answer.map_err(Temporary::Unreachable)?;
        if answer.status != 200 {
            return self.purchase_refused(id, &answer);
        }
        let Some(status) = parsed::<PurchaseStatusResponse>(&answer).filter(|status| status.purchase == id) else {
            return Err(Temporary::Server("the purchase's status is malformed".into()));
        };
        self.follow_purchase(id, status)
    }

    fn purchase_refused(&self, id: Uuid, answer: &Answer) -> Result<Outcome, Temporary> {
        match error_code(answer) {
            Some(ErrorCode::PurchaseUnknown) => self.purchase_ended(id),
            Some(ErrorCode::RateLimited) => Err(Temporary::RateLimited(retry_after(answer))),
            other => Err(Temporary::Server(format!("HTTP {} ({other:?})", answer.status))),
        }
    }

    fn follow_purchase(&self, id: Uuid, mut status: PurchaseStatusResponse) -> Result<Outcome, Temporary> {
        match status.status {
            PurchaseStatus::Paid if !status.keys.is_empty() => {
                let keys = std::mem::take(&mut status.keys);
                self.activate_purchased(id, keys)
            }
            PurchaseStatus::Paid => {
                // paid after its product was deleted: the administrator refunds it, and then it ends
                tracing::warn!("the purchase is paid but has no keys; waiting for the seller");
                self.purchase_still_pending(id)
            }
            PurchaseStatus::Pending => self.purchase_still_pending(id),
            PurchaseStatus::Ended | PurchaseStatus::Refunded => self.purchase_ended(id),
            _ => Err(Temporary::Server("the purchase's status is one this version doesn't know".into())),
        }
    }

    /// Collects a purchase that still waits on a computer activated meanwhile, when it is due. A
    /// problem is only logged: it must never keep the licence from being checked. It is recorded as
    /// asked first, so a failing question waits its interval too.
    pub(crate) fn collect_waiting_purchase(&self) {
        let now = self.clock.now();
        let due = {
            let state = self.lock();
            state
                .purchase
                .as_ref()
                .filter(|_| state.activation.is_some())
                .and_then(|purchase| self.purchase_due(purchase, true, now).is_zero().then_some(purchase.id))
        };
        let Some(id) = due else { return };
        if let Err(problem) = self.purchase_asked(id).and_then(|()| self.check_purchase()) {
            tracing::warn!(%problem, "the waiting purchase couldn't be asked about");
        }
    }

    fn activate_purchased(&self, id: Uuid, mut keys: Vec<String>) -> Result<Outcome, Temporary> {
        // the purchase may have been set aside while the answer came
        if self.lock().purchase.as_ref().map(|purchase| purchase.id) != Some(id) {
            keys.zeroize();
            return Err(Temporary::Server("the purchase changed while asking about it".into()));
        }
        if self.lock().activation.is_some() {
            self.keep_purchased(id, keys)?;
            return Ok(self.status());
        }
        let outcome = match self.activate(&keys[0]) {
            Ok(Outcome::RateLimited { retry_after }) => Err(Temporary::RateLimited(retry_after)),
            Ok(Outcome::Unreachable) => Err(Temporary::Unreachable("activating the purchased key".into())),
            Ok(outcome) => Ok(outcome),
            Err(error) => Err(Temporary::from(error)),
        };
        let Ok(outcome) = outcome else {
            keys.zeroize();
            return outcome;
        };
        if !outcome.is_licensed() {
            tracing::warn!(?outcome, "the purchased key couldn't be activated; its keys are kept");
        }
        self.keep_purchased(id, keys)?;
        Ok(outcome)
    }

    /// Ends the purchase `id` and keeps its keys for [`Self::purchased_keys`].
    fn keep_purchased(&self, id: Uuid, keys: Vec<String>) -> Result<(), Temporary> {
        self.change_purchase(id, move |state| {
            state.purchase = None;
            // keys of an earlier purchase nobody read yet stay: they were paid for
            let unread = std::mem::replace(&mut state.purchased_keys, keys);
            state.purchased_keys.extend(unread);
        })
    }

    fn purchase_still_pending(&self, id: Uuid) -> Result<Outcome, Temporary> {
        self.purchase_asked(id)?;
        Ok(self.status())
    }

    fn purchase_asked(&self, id: Uuid) -> Result<(), Temporary> {
        let now = self.clock.now();
        self.change_purchase(id, |state| {
            if let Some(Purchase { last_check, .. }) = state.purchase.as_mut() {
                *last_check = Some(now);
            }
        })
    }

    fn purchase_ended(&self, id: Uuid) -> Result<Outcome, Temporary> {
        self.change_purchase(id, |state| state.purchase = None)?;
        tracing::warn!("the purchase ended without keys");
        let activated = self.lock().activation.is_some();
        Ok(if activated { self.status() } else { Outcome::PurchaseEnded })
    }

    /// Changes the state while the purchase `id` is the one waiting, and saves it; `Err` when
    /// another took its place.
    fn change_purchase(&self, id: Uuid, change: impl FnOnce(&mut crate::state::State)) -> Result<(), Temporary> {
        let mut state = self.lock();
        if state.purchase.as_ref().map(|purchase| purchase.id) != Some(id) {
            return Err(Temporary::Server("the purchase changed while asking about it".into()));
        }
        let mut changed = state.clone();
        change(&mut changed);
        self.commit(&mut state, changed)?;
        Ok(())
    }
}
