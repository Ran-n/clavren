/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:06.206223
+ Revised: 	2026/12/24 19:44:21.809409
*/

//! Keys sold through Stripe, against a stand-in for its API: opening the checkout page is in
//! `checkout.rs`, and what Stripe reports afterwards in `reports.rs`. The reports are signed the
//! way Stripe signs them.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod checkout;
#[path = "../common/mod.rs"]
mod common;
mod reports;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::body::{Body, to_bytes};
use axum::extract::State;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::routing::post;
use axum::{Form, Router};
use clavren::config::StripeSettings;
use clavren::http::Settings;
use common::api::{Call, Reply};
use common::licensing::{Licensing, PRODUCT};
use common::test_settings;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const SECRET_KEY: &str = "sk_test_a-secret-nobody-may-see";
const WEBHOOK_SECRET: &str = "whsec_another-secret";
/// €19.99.
const PRICE: i64 = 1999;

/// What the stand-in was asked, and what it answers.
struct FakeStripe {
    asked: Mutex<Vec<(HeaderMap, HashMap<String, String>)>>,
    answer: Mutex<(StatusCode, String)>,
}

impl FakeStripe {
    /// Starts it; returns it and its address.
    async fn start() -> (Arc<Self>, String) {
        let session = json!({ "id": "cs_test_1", "url": "https://checkout.stripe.com/c/pay/cs_test_1",
            "managed_payments": { "enabled": true } });
        let fake =
            Arc::new(Self { asked: Mutex::default(), answer: Mutex::new((StatusCode::OK, session.to_string())) });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route("/v1/checkout/sessions", post(Self::sessions)).with_state(fake.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        (fake, format!("http://{address}"))
    }

    async fn sessions(
        State(fake): State<Arc<Self>>,
        headers: HeaderMap,
        Form(form): Form<HashMap<String, String>>,
    ) -> (StatusCode, String) {
        fake.asked.lock().unwrap().push((headers, form));
        fake.answer.lock().unwrap().clone()
    }

    fn answers(&self, status: StatusCode, body: impl ToString) {
        *self.answer.lock().unwrap() = (status, body.to_string());
    }
}

fn stripe_settings(api_url: &str) -> Settings {
    let mut settings = test_settings();
    settings.payments.stripe = Some(StripeSettings {
        secret_key: SECRET_KEY.into(),
        webhook_secret: WEBHOOK_SECRET.into(),
        api_url: api_url.into(),
    });
    settings
}

/// A server that sells the [`Licensing`] product at €19.99 through the stand-in.
struct Shop {
    licensing: Licensing,
    stripe: Arc<FakeStripe>,
}

impl Shop {
    async fn new(pool: PgPool) -> Self {
        let (stripe, address) = FakeStripe::start().await;
        let shop = Self { licensing: Licensing::with_settings(pool, stripe_settings(&address)).await, stripe };
        let path = format!("/api/admin/products/{}", shop.licensing.product_id);
        let selling = json!({ "price": { "amount": PRICE, "currency": "EUR" }, "sells_online": true });
        let reply = shop.licensing.admin.call(Method::PATCH, &path, Some(selling)).await;
        assert!(reply.status.is_success(), "{:?}", reply.body);
        shop
    }

    fn pool(&self) -> &PgPool {
        self.licensing.admin.pool()
    }

    async fn buy(&self, quantity: u8) -> Reply {
        let body = json!({ "product": PRODUCT, "quantity": quantity });
        Call::new(Method::POST, "/api/v1/purchases").json(body).send(self.licensing.app()).await
    }

    /// [`Self::buy`], expecting it started; returns the purchase's ID and secret.
    async fn bought(&self, quantity: u8) -> (Uuid, String) {
        let reply = self.buy(quantity).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
        (reply.body["purchase"].as_str().unwrap().parse().unwrap(), reply.body["secret"].as_str().unwrap().into())
    }

    /// The purchase as its buyer sees it.
    async fn status(&self, secret: &str) -> Value {
        let call = Call::new(Method::POST, "/api/v1/purchases/status").json(json!({ "secret": secret }));
        call.send(self.licensing.app()).await.body
    }

    /// Stripe reporting `kind` about `object`, signed now.
    async fn report(&self, kind: &str, object: Value) -> (StatusCode, Value) {
        self.report_of(kind, object, self.licensing.now().timestamp()).await
    }

    /// [`Self::report`] of something that happened at `created`: Stripe signs each delivery anew.
    async fn report_of(&self, kind: &str, object: Value, created: i64) -> (StatusCode, Value) {
        let now = self.licensing.now().timestamp();
        let body = json!({ "id": "evt_1", "object": "event", "type": kind, "created": created, "livemode": false,
            "data": { "object": object } })
        .to_string();
        let signature = format!("t={now},v1={}", sign(&format!("{now}.{body}")));
        self.deliver(body, &signature).await
    }

    async fn deliver(&self, body: String, signature: &str) -> (StatusCode, Value) {
        let request = Request::post("/api/v1/payments/stripe")
            .header("content-type", "application/json")
            .header("stripe-signature", signature)
            .body(Body::from(body))
            .unwrap();
        let response = self.licensing.app().clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// Stripe reporting the checkout of `purchase` completed, paid by Ana.
    async fn pay(&self, purchase: Uuid) -> StatusCode {
        self.report("checkout.session.completed", session(purchase, "paid")).await.0
    }
}

/// A Checkout Session as Stripe reports it, with fields Clavren doesn't read.
fn session(purchase: Uuid, payment_status: &str) -> Value {
    json!({ "id": "cs_test_1", "object": "checkout.session", "client_reference_id": purchase,
        "payment_intent": payment_of(purchase), "payment_status": payment_status, "amount_total": PRICE,
        "currency": "eur", "status": "complete",
        "customer_details": { "name": "Ana Pérez", "email": "ana@example.com", "phone": null } })
}

fn payment_of(purchase: Uuid) -> String {
    format!("pi_{}", purchase.simple())
}

fn sign(payload: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(WEBHOOK_SECRET.as_bytes()).unwrap();
    mac.update(payload.as_bytes());
    mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}
