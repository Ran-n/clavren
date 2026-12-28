/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:11.926414
+ Revised: 	2026/12/28 14:23:36.734570
*/

//! A licence server in memory: answers the public API as Clavren does, with tokens signed by a
//! test key, and can be told to refuse, fail or go offline. It takes licence applications and
//! purchases too, and answers how one went as the test decides.

mod applications;
mod purchases;
mod scripted;
mod trials;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use clavren_client::clock::{Clock, ManualClock};
use clavren_client::transport::{Answer, Transport};
use clavren_protocol::check::{check_message, device_hash};
use clavren_protocol::encoding;
use clavren_protocol::token::{self, Claims, TrustedKeys};
use ed25519_dalek::{Signature, SigningKey, VerifyingKey};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use uuid::Uuid;

#[allow(unused_imports)] // only the buying tests buy
pub use purchases::{PURCHASE, PURCHASED_KEYS, Sale, purchase_secret};
#[allow(unused_imports)] // not every test binary scripts an answer
pub use scripted::Scripted;

pub const PRODUCT: &str = "avalio-lite";
/// The ID and secret of every application the server takes.
pub const APPLICATION: Uuid = Uuid::from_u128(5);
pub const APPROVED_KEY: &str = "BRN-7KPX-4M9D-QW2R-8NFC";

/// How the application went, as the server will say.
#[allow(dead_code)] // only the applying tests decide applications
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Pending,
    Approved,
    Rejected(Option<&'static str>),
    Withdrawn,
    /// Deleted: the secret names no application.
    Unknown,
}

pub fn application_secret() -> String {
    encoding::encode(&[9; 32])
}

/// What the server does with the next requests.
#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    Normal,
    /// Answers every request with this error code and status.
    Refuse(&'static str, u16),
    /// No answer at all (no network).
    Offline,
    /// Status 200 with a body that isn't Clavren's (a proxy's or captive portal's page).
    Garbage,
    /// Tokens signed with a key the client doesn't trust (a signing key it wasn't built with).
    UntrustedToken,
}

pub struct FakeServer {
    pub clock: Arc<ManualClock>,
    pub mode: Mutex<Mode>,
    pub calls: AtomicUsize,
    pub licence_expires_at: Mutex<Option<Timestamp>>,
    /// Whether the tokens are for a test licence.
    pub test_licence: Mutex<bool>,
    /// Added to the unsigned `server_time` of every answer (something in between changing it).
    pub server_time_shift: Mutex<SignedDuration>,
    pub decision: Mutex<Decision>,
    /// How the purchase went, as the server will say.
    pub sale: Mutex<Sale>,
    /// What the paths ending in a suffix answer instead of the usual: see [`Self::script`].
    scripted: Mutex<Vec<(&'static str, Scripted)>>,
    /// The applications sent: their bodies.
    pub applications: Mutex<Vec<Value>>,
    /// The purchases started: their bodies.
    pub purchases: Mutex<Vec<Value>>,
    /// What happens while the next purchase is being answered.
    meanwhile: Mutex<Option<purchases::Meanwhile>>,
    /// The product's trial and who used it.
    pub trials: Mutex<trials::Trials>,
    /// The keys activated, in order.
    pub activated_keys: Mutex<Vec<String>>,
    signing: SigningKey,
    device: Mutex<Option<[u8; 32]>>,
    nonces: Mutex<Vec<(Uuid, [u8; 32])>>,
}

impl FakeServer {
    pub fn new(clock: Arc<ManualClock>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            mode: Mutex::new(Mode::Normal),
            calls: AtomicUsize::new(0),
            licence_expires_at: Mutex::new(None),
            test_licence: Mutex::new(false),
            server_time_shift: Mutex::new(SignedDuration::ZERO),
            decision: Mutex::new(Decision::Pending),
            sale: Mutex::new(Sale::Pending),
            scripted: Mutex::new(Vec::new()),
            applications: Mutex::new(Vec::new()),
            purchases: Mutex::new(Vec::new()),
            meanwhile: Mutex::default(),
            trials: Mutex::default(),
            activated_keys: Mutex::new(Vec::new()),
            signing: SigningKey::from_bytes(&[42; 32]),
            device: Mutex::new(None),
            nonces: Mutex::new(Vec::new()),
        })
    }

    pub fn trusted_keys() -> TrustedKeys {
        TrustedKeys::from([("v1".to_string(), SigningKey::from_bytes(&[42; 32]).verifying_key())])
    }

    pub fn set_mode(&self, mode: Mode) {
        *self.mode.lock().unwrap() = mode;
    }

    /// From now on, the paths ending in `suffix` answer `scripted`; the others stay as they are.
    #[allow(dead_code)] // not every test binary scripts an answer
    pub fn script(&self, suffix: &'static str, scripted: Scripted) {
        self.scripted.lock().unwrap().push((suffix, scripted));
    }

    fn token(&self, device: &[u8; 32]) -> Value {
        let now = self.clock.now();
        let licence_end = *self.licence_expires_at.lock().unwrap();
        let end = licence_end.map_or(now + days(30), |at| at.min(now + days(30)));
        let untrusted = *self.mode.lock().unwrap() == Mode::UntrustedToken;
        let claims = Claims {
            iss: "https://licences.example.com".into(),
            aud: PRODUCT.into(),
            sub: Uuid::from_u128(1),
            act: Uuid::from_u128(2),
            dev: device_hash(device),
            lic_exp: licence_end.map(|at| at.as_second()),
            test: *self.test_licence.lock().unwrap(),
            iat: now.as_second(),
            exp: end.as_second(),
            jti: Uuid::from_u128(3),
        };
        json!({
            "activation": Uuid::from_u128(2),
            "token": if untrusted {
                token::sign(&claims, "v1", &SigningKey::from_bytes(&[7; 32]))
            } else {
                token::sign(&claims, "v1", &self.signing)
            },
            "token_expires_at": end,
            "licence_expires_at": licence_end,
            "server_time": now + *self.server_time_shift.lock().unwrap(),
        })
    }
}

/// `count` days of 24 hours, as the client counts them.
pub fn days(count: i64) -> SignedDuration {
    SignedDuration::from_hours(24 * count)
}

fn answer(status: u16, body: Value) -> Answer {
    Answer { status, body, retry_after: if status == 429 { Some(120) } else { None } }
}

impl Transport for FakeServer {
    fn page_url(&self, path: &str) -> String {
        format!("http://fake{path}")
    }

    fn post(&self, path: &str, body: &Value) -> Result<Answer, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let now = self.clock.now();
        match self.mode.lock().unwrap().clone() {
            Mode::Offline => return Err("connection refused".into()),
            Mode::Refuse(code, status) => {
                return Ok(answer(status, json!({ "error": code, "message": "no", "server_time": now })));
            }
            Mode::Garbage => return Ok(answer(200, Value::Null)),
            Mode::Normal | Mode::UntrustedToken => {}
        }
        let scripted = self.scripted.lock().unwrap().iter().find(|(suffix, _)| path.ends_with(suffix)).cloned();
        if let Some((_, scripted)) = scripted {
            return scripted.answer();
        }
        if path == "/api/v1/applications" {
            assert_eq!((&body["product"], &body["source"]), (&json!(PRODUCT), &json!("app")));
            self.applications.lock().unwrap().push(body.clone());
            return Ok(answer(
                201,
                json!({ "application": APPLICATION, "secret": application_secret(), "server_time": now }),
            ));
        }
        if path == "/api/v1/applications/status" {
            assert_eq!(body["secret"], application_secret());
            return Ok(self.application_status(now));
        }
        if let Some(answer) = self.purchase_answer(path, body, now) {
            return Ok(answer);
        }
        if path == "/api/v1/trials" {
            return self.trial_answer(body, now);
        }
        if path == "/api/v1/activations" {
            assert_eq!(body["product"], PRODUCT);
            self.activated_keys.lock().unwrap().push(body["key"].as_str().unwrap().to_string());
            let device = encoding::decode_array::<32>(body["device_public_key"].as_str().unwrap()).unwrap();
            *self.device.lock().unwrap() = Some(device);
            return Ok(answer(201, self.token(&device)));
        }
        if path.ends_with("/challenges") {
            let (id, nonce) = (Uuid::from_u128(1000 + self.calls.load(Ordering::SeqCst) as u128), [7u8; 32]);
            self.nonces.lock().unwrap().push((id, nonce));
            return Ok(answer(
                200,
                json!({ "challenge": id, "nonce": encoding::encode(&nonce), "expires_at": now, "server_time": now }),
            ));
        }
        // a check: the signature must come from the activated device
        let challenge = Uuid::parse_str(body["challenge"].as_str().unwrap()).unwrap();
        let nonce =
            self.nonces.lock().unwrap().iter().find(|(id, _)| *id == challenge).map(|(_, nonce)| *nonce).unwrap();
        let device = self.device.lock().unwrap().unwrap();
        let signature = encoding::decode_array::<64>(body["signature"].as_str().unwrap()).unwrap();
        let message = check_message(Uuid::from_u128(2), challenge, &nonce);
        VerifyingKey::from_bytes(&device)
            .unwrap()
            .verify_strict(message.as_bytes(), &Signature::from_bytes(&signature))
            .unwrap();
        Ok(answer(200, self.token(&device)))
    }
}
