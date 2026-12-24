// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/11 16:32:48.289637
//+ Revised: 	2026/11/23 10:48:12.609151
// -----------------------------------------------------------------------------

//! Applying for a licence from inside the application: send the applicant's name, address and an
//! optional message; keep the secret the server answers with; ask now and then how it went; and,
//! once approved, activate the key the answer carries, so the applicant never has to type it. A
//! rejection is kept, with the administrator's reason, until the application is set aside.

use clavren_protocol::wire::{ApplicationCreated, ErrorCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::client::Client;
use crate::online::{error_code, parsed, retry_after};
use crate::outcome::Applied;
use crate::state::Application;
use crate::store::StoreError;
use crate::transport::Answer;

/// Who applies for the licence, as they typed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applicant {
    pub name: String,
    pub email: String,
    /// Anything the applicant wants the administrator to know (at most 2,000 characters).
    pub message: Option<String>,
}

impl Client {
    /// Sends a licence application for this product. Once sent, [`Self::status`] says
    /// [`Outcome::ApplicationPending`], and [`Self::check`] (so the background checker) asks how
    /// it went every 15 minutes. With one already waiting from this computer, nothing is sent
    /// ([`Applied::AlreadyPending`]): set it aside first to apply again; nor with a purchase
    /// waiting ([`Applied::PurchasePending`]). Sending one sets aside the
    /// licence this computer had (one that is locked or needs a check; a valid one sends nothing).
    /// `Err` when the server took the application but its
    /// secret couldn't be saved: sending again then answers [`Applied::AlreadyPending`] until the
    /// administrator decides, since only the lost secret could ask how it went.
    pub fn apply(&self, applicant: &Applicant) -> Result<Applied, StoreError> {
        if let Some(already) = self.reason_not_to_apply() {
            return Ok(already);
        }
        let answer =
            match self.transport.post("/api/v1/applications", &application_body(&self.config.product, applicant)) {
                Ok(answer) => answer,
                Err(error) => {
                    tracing::warn!(%error, "the licence application couldn't reach the licence server");
                    return Ok(Applied::Unreachable);
                }
            };
        if answer.status != 201 {
            return Ok(refused_application(&answer));
        }
        let Some(ApplicationCreated { application, secret, .. }) = parsed(&answer) else {
            tracing::error!(status = 201, "the licence application got an answer without an application and a secret");
            return Ok(Applied::Unreachable);
        };
        self.persist_sent(application, secret)?;
        tracing::info!("licence application sent");
        Ok(Applied::Sent)
    }

    fn reason_not_to_apply(&self) -> Option<Applied> {
        if self.status().is_licensed() {
            return Some(Applied::AlreadyLicensed);
        }
        if self.lock().purchase.is_some() {
            return Some(Applied::PurchasePending);
        }
        // a second one would replace the first one's secret, and its approval would never arrive
        self.pending().map(|_| Applied::AlreadyPending)
    }

    fn persist_sent(&self, application: Uuid, secret: String) -> Result<(), StoreError> {
        let mut state = self.lock();
        let mut sent = state.clone();
        sent.application = Some(Application::Pending { id: application, secret, last_check: None });
        // the licence this computer had isn't valid (checked before sending): the application replaces it
        sent.refusal = None;
        sent.activation = None;
        sent.token = None;
        self.commit(&mut state, sent)
    }

    /// Sets aside the licence application (waiting or rejected): [`Self::status`] goes back to
    /// [`Outcome::NeedsActivation`]. A waiting one stays waiting on the server, where the
    /// administrator can still decide it; this computer just stops asking.
    pub fn dismiss_application(&self) -> Result<(), StoreError> {
        let mut state = self.lock();
        if state.application.is_none() {
            return Ok(());
        }
        let mut dismissed = state.clone();
        dismissed.application = None;
        self.commit(&mut state, dismissed)
    }

    /// The waiting application's ID and secret.
    pub(crate) fn pending(&self) -> Option<(Uuid, String)> {
        match &self.lock().application {
            Some(Application::Pending { id, secret, .. }) => Some((*id, secret.clone())),
            _ => None,
        }
    }
}

fn application_body(product: &str, applicant: &Applicant) -> Value {
    json!({
        "product": product,
        "name": applicant.name,
        "email": applicant.email,
        "message": applicant.message,
        "source": "app",
    })
}

fn refused_application(answer: &Answer) -> Applied {
    match error_code(answer) {
        Some(ErrorCode::ApplicationPending) => Applied::AlreadyPending,
        Some(ErrorCode::InvalidRequest) => Applied::InvalidDetails,
        Some(ErrorCode::ProductUnavailable) => Applied::ProductUnavailable,
        Some(ErrorCode::RateLimited) => Applied::RateLimited { retry_after: retry_after(answer) },
        other => {
            tracing::error!(status = answer.status, code = ?other, "the licence application failed");
            Applied::Unreachable
        }
    }
}
