// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:48.548363
//+ Revised: 	2026/11/22 00:10:48.548363
// -----------------------------------------------------------------------------

//! Asking how a licence application went, and acting on the answer: activate the approved key,
//! keep waiting, or keep the rejection with the administrator's reason.

use clavren_protocol::wire::{ApplicationStatus, ApplicationStatusResponse, ErrorCode};
use serde_json::json;
use uuid::Uuid;
use zeroize::Zeroize;

use crate::client::Client;
use crate::online::{error_code, parsed, retry_after};
use crate::outcome::{Outcome, Temporary};
use crate::state::Application;
use crate::transport::Answer;

impl Client {
    /// Asks how the waiting licence application went. Approved: activates its key and returns the
    /// outcome of activating (usually [`Outcome::Licensed`]). Rejected or withdrawn: keeps the
    /// rejection and returns [`Outcome::ApplicationRejected`]. Still waiting:
    /// [`Outcome::ApplicationPending`]. Without an application waiting, the current status.
    /// Anything temporary (no network, a server error, a state that can't be saved) is `Err` and
    /// changes nothing.
    pub fn check_application(&self) -> Result<Outcome, Temporary> {
        let Some((id, secret)) = self.pending() else { return Ok(self.status()) };
        let answer = self.transport.post("/api/v1/applications/status", &json!({ "secret": secret }));
        let answer = answer.map_err(Temporary::Unreachable)?;
        if answer.status != 200 {
            return self.status_refused(id, &answer);
        }
        let Some(status) = parsed::<ApplicationStatusResponse>(&answer).filter(|status| status.application == id)
        else {
            return Err(Temporary::Server("the application's status is malformed".into()));
        };
        self.follow(id, status)
    }

    fn status_refused(&self, id: Uuid, answer: &Answer) -> Result<Outcome, Temporary> {
        match error_code(answer) {
            // deleted by the administrator: it won't be decided now
            Some(ErrorCode::ApplicationUnknown) => self.rejected(id, None),
            Some(ErrorCode::RateLimited) => Err(Temporary::RateLimited(retry_after(answer))),
            other => Err(Temporary::Server(format!("HTTP {} ({other:?})", answer.status))),
        }
    }

    /// Acts on how the application went: activate, keep waiting, or keep the rejection.
    fn follow(&self, id: Uuid, mut status: ApplicationStatusResponse) -> Result<Outcome, Temporary> {
        match (status.status, status.key.take()) {
            (ApplicationStatus::Approved, Some(mut key)) => {
                let activated = self.activate_approved(id, &key);
                key.zeroize();
                activated
            }
            (ApplicationStatus::Pending, _) => self.still_pending(id),
            (ApplicationStatus::Rejected, _) => self.rejected(id, status.reason.take()),
            (ApplicationStatus::Withdrawn, _) => self.rejected(id, None),
            (ApplicationStatus::Approved, None) => Err(Temporary::Server("an approval without a key".into())),
        }
    }

    fn activate_approved(&self, id: Uuid, key: &str) -> Result<Outcome, Temporary> {
        // the application may have been set aside, or a key typed, while the answer came
        if self.pending().map(|(pending, _)| pending) != Some(id) {
            return Err(Temporary::Server("the application changed while asking about it".into()));
        }
        let outcome = self.activate(key)?;
        match outcome {
            // activating ended the application; the outcome kinds below would come again
            Outcome::Licensed { .. } => Ok(outcome),
            Outcome::Unreachable => Err(Temporary::Unreachable("activating the approved key".into())),
            Outcome::RateLimited { retry_after } => Err(Temporary::RateLimited(retry_after)),
            refused => {
                tracing::warn!(outcome = ?refused, "the approved licence couldn't be activated");
                self.dismiss_application()?;
                Ok(refused)
            }
        }
    }

    fn still_pending(&self, id: Uuid) -> Result<Outcome, Temporary> {
        let now = self.clock.now();
        self.update_application(id, |application| {
            if let Application::Pending { last_check, .. } = application {
                *last_check = Some(now);
            }
        })?;
        Ok(Outcome::ApplicationPending)
    }

    fn rejected(&self, id: Uuid, reason: Option<String>) -> Result<Outcome, Temporary> {
        let kept = reason.clone();
        self.update_application(id, move |application| *application = Application::Rejected { reason: kept })?;
        tracing::warn!("the licence application was rejected");
        Ok(Outcome::ApplicationRejected { reason })
    }

    /// Changes the waiting application `id` and saves it; `Err` when another took its place.
    fn update_application(&self, id: Uuid, change: impl FnOnce(&mut Application)) -> Result<(), Temporary> {
        let mut state = self.lock();
        let mut updated = state.clone();
        let current = matches!(&updated.application, Some(Application::Pending { id: pending, .. }) if *pending == id);
        match updated.application.as_mut() {
            Some(application) if current => change(application),
            _ => return Err(Temporary::Server("the application changed while asking about it".into())),
        }
        self.commit(&mut state, updated)?;
        Ok(())
    }
}
