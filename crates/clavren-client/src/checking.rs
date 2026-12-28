/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:48.699618
+ Revised: 	2026/12/28 14:23:36.038025
*/

//! The check that renews the token: ask for a challenge, sign it, send the check, keep the
//! renewed token. The state lock is never held while waiting for the network.

use clavren_protocol::check::check_message;
use clavren_protocol::encoding;
use clavren_protocol::wire::{ChallengeResponse, CheckResponse};
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::client::{Client, signing_key, waiting_outcome};
use crate::online::parsed;
use crate::outcome::{Outcome, Temporary};
use crate::state::Application;
use crate::transport::Answer;

/// What a check is about, decided under one lock.
enum Subject {
    /// Boxed: the key is large next to the other cases.
    Activation(Uuid, Box<SigningKey>),
    Application,
    Purchase,
    Nothing,
}

/// A challenge as the server sent it: its id, its nonce as text (sent back as is) and as bytes.
struct Challenge {
    id: Uuid,
    nonce_text: String,
    nonce: [u8; 32],
}

impl Client {
    /// Asks the server whether the licence still holds and renews the token. A definitive answer
    /// (revoked, reset, expired, withdrawn) is kept and returned; anything else is `Err` and
    /// changes nothing. Without an activation but with a licence application waiting, asks how
    /// the application went instead ([`Self::check_application`]); with a purchase waiting, how
    /// the purchase went ([`Self::check_purchase`]). A purchase still waiting on an activated
    /// computer is asked about too, so its keys are never lost.
    ///
    /// Without a licence, an application with a trial also reports the time used and gets more.
    /// While the trial runs, that is the answer, and [`Self::waiting`] says what else waits; only
    /// how a purchase or an approved key ended still comes, once, and doesn't stop the trial:
    /// [`Self::status`] says whether the application may run.
    pub fn check(&self) -> Result<Outcome, Temporary> {
        let trial = if self.asks_about_trial() { self.check_trial() } else { Ok(()) };
        let checked = self.check_subject();
        match (trial, checked) {
            // how a purchase or an approved key ended is told once: nothing may hide it
            (_, Ok(outcome)) if outcome.is_told_once() || outcome.is_licensed() => Ok(outcome),
            (Err(problem), Ok(_)) => Err(problem),
            (_, Ok(_)) if self.trial_running() => Ok(self.status()),
            (_, checked) => checked,
        }
    }

    /// An application or purchase is asked about more often than the trial needs.
    fn asks_about_trial(&self) -> bool {
        let (now, state) = (self.clock.now(), self.lock());
        waiting_outcome(&state).is_none() || self.trial_wait(&state, now).is_zero()
    }

    fn check_subject(&self) -> Result<Outcome, Temporary> {
        let (activation, key) = match self.subject() {
            Subject::Activation(activation, key) => (activation, key),
            Subject::Application => return self.check_application(),
            Subject::Purchase => return self.check_purchase(),
            Subject::Nothing => return Ok(self.status()),
        };
        self.collect_waiting_purchase();
        let answer = self.post(&format!("/api/v1/activations/{activation}/challenges"), &json!({}))?;
        if answer.status != 200 {
            return self.refused(activation, &answer);
        }
        let challenge = interpret_challenge(&answer)?;
        let answer = self.post(
            &format!("/api/v1/activations/{activation}/checks"),
            &self.signed_check(&key, activation, &challenge),
        )?;
        if answer.status != 200 {
            return self.refused(activation, &answer);
        }
        let Some(CheckResponse { token, .. }) = parsed(&answer) else {
            return Err(Temporary::Server(format!("HTTP {} without a token", answer.status)));
        };
        self.persist_renewed(activation, token)?;
        tracing::info!("licence checked");
        Ok(self.status())
    }

    fn subject(&self) -> Subject {
        let state = self.lock();
        match (state.activation, signing_key(&state)) {
            (Some(activation), Some(key)) => Subject::Activation(activation, Box::new(key)),
            _ if matches!(state.application, Some(Application::Pending { .. })) => Subject::Application,
            _ if state.purchase.is_some() => Subject::Purchase,
            _ => Subject::Nothing,
        }
    }

    fn signed_check(&self, key: &SigningKey, activation: Uuid, challenge: &Challenge) -> Value {
        let signature = key.sign(check_message(activation, challenge.id, &challenge.nonce).as_bytes());
        json!({
            "challenge": challenge.id,
            "nonce": challenge.nonce_text,
            "signature": encoding::encode(&signature.to_bytes()),
            "app_version": self.config.app_version,
        })
    }

    /// Keeps the renewed token, unless the activation changed while the check was out.
    fn persist_renewed(&self, activation: Uuid, token: String) -> Result<(), Temporary> {
        let now = self.clock.now();
        let mut state = self.lock();
        if state.activation != Some(activation) {
            return Err(Temporary::Server("the activation changed during the check".into()));
        }
        let mut renewed = state.clone();
        renewed.refusal = None;
        if let Err(problem) = self.accept_token(&mut renewed, token, now) {
            return Err(Temporary::Server(format!("the renewed token can't be used: {problem}")));
        }
        self.commit(&mut state, renewed)?;
        Ok(())
    }

    pub(crate) fn post(&self, path: &str, body: &Value) -> Result<Answer, Temporary> {
        self.transport.post(path, body).map_err(Temporary::Unreachable)
    }
}

fn interpret_challenge(answer: &Answer) -> Result<Challenge, Temporary> {
    let malformed = || Temporary::Server("the challenge is malformed".into());
    let ChallengeResponse { challenge, nonce, .. } = parsed(answer).ok_or_else(malformed)?;
    let bytes = encoding::decode_array::<32>(&nonce).ok_or_else(malformed)?;
    Ok(Challenge { id: challenge, nonce_text: nonce, nonce: bytes })
}
