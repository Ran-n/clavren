// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 01:27:35.103278
//+ Revised: 	2026/11/23 10:48:21.131112
// -----------------------------------------------------------------------------

//! Selling keys in tests: a stand-in payment provider that records the checkouts it opens, a
//! product that sells online through it, and purchases started and paid without any network.

use std::sync::{Arc, Mutex};

use axum::http::Method;
use clavren::customers::Buyer;
use clavren::http::error::ApiError;
use clavren::money::{Currency, Price};
use clavren::payments::{Checkout, CheckoutPage, Opening, PaymentProvider, Payments};
use clavren::purchases::repository::{self, NewPurchase};
use clavren::purchases::{self, DisputeOutcome, Disputed, Fulfilled, Paid, Refunded, Reported};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::api::{Call, Reply, client};
use super::licensing::{Licensing, PRODUCT};
use super::test_app;

/// The stand-in's name, as purchases store it.
pub const PROVIDER: &str = "fake";
/// The price per key the selling product has: €19.99.
pub const PRICE_CENTS: i64 = 1999;

/// Opens a checkout page at `https://pay.example/<purchase>`, or fails when told to.
#[derive(Default)]
pub struct FakeProvider {
    pub opened: Mutex<Vec<Checkout>>,
    pub failing: Mutex<bool>,
}

impl PaymentProvider for FakeProvider {
    fn name(&self) -> &'static str {
        PROVIDER
    }

    fn method(&self) -> &'static str {
        "card"
    }

    fn open<'a>(&'a self, checkout: &'a Checkout) -> Opening<'a> {
        let failing = *self.failing.lock().unwrap();
        self.opened.lock().unwrap().push(checkout.clone());
        let page = CheckoutPage {
            url: format!("https://pay.example/{}", checkout.purchase),
            reference: format!("cs_{}", checkout.purchase.simple()),
        };
        Box::pin(async move { if failing { Err("the provider is down".to_string()) } else { Ok(page) } })
    }
}

/// The [`Licensing`] product, priced at €19.99 and selling online through a [`FakeProvider`].
pub struct Selling {
    pub licensing: Licensing,
    pub provider: Arc<FakeProvider>,
}

impl Selling {
    pub async fn new(pool: PgPool) -> Self {
        let mut licensing = Licensing::new(pool).await;
        let provider = Arc::new(FakeProvider::default());
        let fixture = &mut licensing.admin.fixture;
        fixture.state = fixture.state.clone().with_payments(Payments::new(vec![provider.clone()]));
        fixture.app = test_app(fixture.state.clone(), client());
        let selling = Self { licensing, provider };
        let reply = selling
            .edit_product(json!({ "price": { "amount": PRICE_CENTS, "currency": "EUR" }, "sells_online": true }))
            .await;
        assert!(reply.status.is_success(), "{:?}", reply.body);
        selling
    }

    pub async fn edit_product(&self, changes: serde_json::Value) -> Reply {
        let path = format!("/api/admin/products/{}", self.licensing.product_id);
        self.licensing.admin.call(Method::PATCH, &path, Some(changes)).await
    }

    pub fn pool(&self) -> &PgPool {
        self.licensing.admin.pool()
    }

    pub fn product(&self) -> Uuid {
        self.licensing.product_id.parse().unwrap()
    }

    /// A pending purchase of `quantity` keys of the product, started now; returns its ID.
    pub async fn start(&self, quantity: u8) -> Uuid {
        let id = Uuid::now_v7();
        let price = Price { amount: PRICE_CENTS, currency: Currency::euro() };
        let secret = Uuid::new_v4();
        let new = NewPurchase {
            id,
            product_id: self.product(),
            quantity,
            price: &price,
            method: "card",
            provider: PROVIDER,
            secret_hash: secret.as_bytes(),
            created_at: self.licensing.now(),
        };
        repository::insert(self.pool(), &new).await.unwrap();
        id
    }

    /// A buyer's `POST /api/v1/purchases` for the product, with `extra` fields added or replaced.
    pub async fn buy(&self, extra: serde_json::Value) -> Reply {
        let mut body = json!({ "product": PRODUCT });
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        Call::new(Method::POST, "/api/v1/purchases").json(body).send(self.licensing.app()).await
    }

    /// [`Self::buy`], expecting it started; returns the purchase's ID and secret.
    pub async fn bought(&self, extra: serde_json::Value) -> (Uuid, String) {
        let reply = self.buy(extra).await;
        assert_eq!(reply.status, axum::http::StatusCode::CREATED, "{:?}", reply.body);
        let id = reply.body["purchase"].as_str().unwrap().parse().unwrap();
        (id, reply.body["secret"].as_str().unwrap().to_string())
    }

    /// A buyer's `POST /api/v1/purchases/status` with `secret`.
    pub async fn ask(&self, secret: &str) -> Reply {
        let body = json!({ "secret": secret });
        Call::new(Method::POST, "/api/v1/purchases/status").json(body).send(self.licensing.app()).await
    }

    /// The provider reporting `purchase` paid by `email`.
    pub async fn pay(&self, purchase: Uuid, email: &str) -> Result<Fulfilled, ApiError> {
        purchases::fulfil(&self.licensing.admin.fixture.state, paid(purchase, email)).await
    }

    /// The provider reporting `amount` refunded so far on `purchase`.
    pub async fn refund(&self, purchase: Uuid, amount: i64) -> Result<Reported, ApiError> {
        let report = Refunded { purchase, provider: PROVIDER, amount, at: self.licensing.now() };
        purchases::refunded(&self.licensing.admin.fixture.state, report).await
    }

    /// The provider reporting where `purchase`'s dispute stands.
    pub async fn dispute(&self, purchase: Uuid, outcome: DisputeOutcome) -> Result<Reported, ApiError> {
        let report = Disputed { purchase, provider: PROVIDER, outcome, at: self.licensing.now() };
        purchases::disputed(&self.licensing.admin.fixture.state, report).await
    }
}

/// A report that Ana (at `email`) paid `purchase`.
pub fn paid(purchase: Uuid, email: &str) -> Paid {
    Paid {
        purchase,
        provider: PROVIDER,
        payment_ref: format!("pi_{}", purchase.simple()),
        buyer: Buyer { name: "Ana Pérez".into(), email: email.into() },
        paid_at: chrono::Utc::now(),
    }
}

/// The purchase actions audited, in order: (action, metadata, whether a client address was kept).
pub async fn purchase_audit(pool: &PgPool) -> Vec<(String, serde_json::Value, bool)> {
    sqlx::query_as(
        "SELECT action, metadata, ip_address IS NOT NULL FROM audit_logs WHERE action LIKE 'purchase.%' ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}
