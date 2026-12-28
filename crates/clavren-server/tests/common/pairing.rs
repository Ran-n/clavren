/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.882234
+ Revised: 	2026/12/28 22:23:00.955308
*/

//! A device as the admin app is one: it holds a key, pairs with an invite and signs challenges.

use axum::Router;
use axum::http::{Method, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair, RSA_PKCS1_SHA256, RsaKeyPair};
use serde_json::{Value, json};

use super::admin::PASSWORD;
use super::api::{Browser, Call, Fixture, Reply};

const RS256: &[u8] = include_bytes!("../device_keys/rs256.spki");
const RS256_PRIVATE: &[u8] = include_bytes!("../device_keys/rs256-test-key.pk8");
/// The start of every P-256 SubjectPublicKeyInfo; the point follows.
const P256_HEAD: &[u8] = &[
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce,
    0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];
/// The host of `test_settings`' public address.
pub const HOST: &str = "licences.example.com";

pub enum PrivateKey {
    Es256(EcdsaKeyPair),
    Rs256(RsaKeyPair),
}

impl PrivateKey {
    pub fn es256() -> Self {
        let random = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random).unwrap();
        Self::Es256(EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &random).unwrap())
    }

    pub fn rs256() -> Self {
        Self::Rs256(RsaKeyPair::from_pkcs8(RS256_PRIVATE).unwrap())
    }

    pub fn algorithm(&self) -> &'static str {
        match self {
            Self::Es256(_) => "es256",
            Self::Rs256(_) => "rs256",
        }
    }

    pub fn public(&self) -> String {
        match self {
            Self::Es256(pair) => encode(&[P256_HEAD, pair.public_key().as_ref()].concat()),
            Self::Rs256(_) => encode(RS256),
        }
    }

    pub fn sign(&self, text: &str) -> String {
        let random = SystemRandom::new();
        match self {
            Self::Es256(pair) => encode(pair.sign(&random, text.as_bytes()).unwrap().as_ref()),
            Self::Rs256(pair) => {
                let mut signature = vec![0; pair.public().modulus_len()];
                pair.sign(&RSA_PKCS1_SHA256, &random, text.as_bytes(), &mut signature).unwrap();
                encode(&signature)
            }
        }
    }
}

pub fn encode(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// A paired device.
pub struct PairedDevice {
    pub key: PrivateKey,
    pub id: String,
    pub alert_token: String,
}

impl PairedDevice {
    /// What the app signs for `challenge`, as docs/api.md says.
    pub fn text(&self, host: &str, challenge: &str) -> String {
        format!("clavren-admin-device-v1\n{host}\n{}\n{challenge}", self.id)
    }

    pub async fn challenge(&self, app: &Router) -> String {
        let reply = challenge(app, &self.id).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
        reply.body["challenge"].as_str().unwrap().to_string()
    }

    /// Signs `challenge` for the real host and sends it.
    pub async fn answer(&self, app: &Router, challenge: &str) -> Reply {
        open(app, &self.id, challenge, &self.key.sign(&self.text(HOST, challenge))).await
    }

    pub async fn try_sign_in(&self, app: &Router) -> Reply {
        let challenge = self.challenge(app).await;
        self.answer(app, &challenge).await
    }

    pub async fn sign_in(&self, app: &Router) -> Browser {
        let reply = self.try_sign_in(app).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
        Browser {
            cookie: reply.session_cookie().unwrap(),
            csrf: reply.body["csrf_token"].as_str().unwrap().to_string(),
        }
    }
}

pub async fn challenge(app: &Router, device: &str) -> Reply {
    Call::new(Method::POST, "/api/admin/devices/challenges").json(json!({ "device": device })).send(app).await
}

/// `POST /devices/session` with exactly these values.
pub async fn open(app: &Router, device: &str, challenge: &str, signature: &str) -> Reply {
    Call::new(Method::POST, "/api/admin/devices/session")
        .json(json!({ "device": device, "challenge": challenge, "signature": signature }))
        .send(app)
        .await
}

pub async fn invite(fixture: &Fixture, browser: &Browser, password: &str, code: &str) -> Reply {
    Call::new(Method::POST, "/api/admin/devices/invites")
        .signed_in(browser)
        .json(json!({ "password": password, "code": code }))
        .send(&fixture.app)
        .await
}

/// An invite's code, made with the password and the current authenticator code; the clock then
/// moves on to the next one.
pub async fn invite_code(fixture: &Fixture, browser: &Browser) -> String {
    let reply = invite(fixture, browser, PASSWORD, &fixture.code()).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    fixture.clock.advance(std::time::Duration::from_secs(30));
    reply.body["code"].as_str().unwrap().to_string()
}

pub fn pair_body(code: &str, key: &PrivateKey) -> Value {
    json!({
        "code": code, "name": "Pixel 7", "platform": "android",
        "algorithm": key.algorithm(), "public_key": key.public(),
    })
}

pub async fn pair(app: &Router, body: Value) -> Reply {
    Call::new(Method::POST, "/api/admin/devices/pair").json(body).send(app).await
}

/// A device with `key`, paired by the admin signed in as `browser`.
pub async fn paired(fixture: &Fixture, browser: &Browser, key: PrivateKey) -> PairedDevice {
    paired_with(&fixture.app, &invite_code(fixture, browser).await, key).await
}

/// A device with `key`, paired with an invite's `code`.
pub async fn paired_with(app: &Router, code: &str, key: PrivateKey) -> PairedDevice {
    let reply = pair(app, pair_body(code, &key)).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    let text = |field: &str| reply.body[field].as_str().unwrap().to_string();
    PairedDevice { key, id: text("device"), alert_token: text("alert_token") }
}
