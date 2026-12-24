// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 03:17:41.564428
//+ Revised: 	2026/11/23 10:48:21.361933
// -----------------------------------------------------------------------------

//! A buyer asking with the purchase's secret how it went: pending, paid with its keys (collected
//! once, those revoked since left out), ended; a wrong secret; and the limit per address.

use axum::http::{Method, StatusCode, header};
use clavren::purchases;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::capture_logs;
use crate::common::paying::{PRICE_CENTS, Selling, purchase_audit};

async fn licences_of(pool: &PgPool, purchase: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar("SELECT id FROM licenses WHERE purchase_id = $1 ORDER BY id")
        .bind(purchase)
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_secret_answers_how_the_purchase_went_and_its_keys_once_paid(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let (id, secret) = selling.bought(json!({ "quantity": 2 })).await;
    let pending = selling.ask(&secret).await;
    assert_eq!(pending.status, StatusCode::OK, "{:?}", pending.body);
    assert_eq!(pending.headers[header::CACHE_CONTROL], "no-store");
    let body = &pending.body;
    assert_eq!(
        (&body["purchase"], &body["product"], &body["status"]),
        (&json!(id), &json!("avalio-lite"), &json!("pending"))
    );
    assert_eq!(
        (&body["quantity"], &body["unit_price"]),
        (&json!(2), &json!({ "amount": PRICE_CENTS, "currency": "EUR" }))
    );
    assert_eq!((&body["paid_at"], &body["keys"]), (&Value::Null, &json!([])));

    let (logs, _guard) = capture_logs();
    selling.pay(id, "ana@example.com").await.unwrap();
    let paid = selling.ask(&secret).await.body;
    assert_eq!(paid["status"], "paid");
    assert!(paid["paid_at"].is_string());
    let keys: Vec<&str> = paid["keys"].as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect();
    assert_eq!(keys.len(), 2);
    assert_ne!(keys[0], keys[1]);
    let text = logs.text();
    assert!(!keys.iter().any(|key| text.contains(key)), "logged a key: {text}");

    assert_eq!(selling.ask(&secret).await.body["keys"], paid["keys"], "asking again answers the same keys");
    let collected: Vec<_> = purchase_audit(selling.pool())
        .await
        .into_iter()
        .filter(|(action, ..)| action == "purchase.keys_collected")
        .collect();
    assert_eq!(collected.len(), 1, "collected once over two answers");
    assert_eq!((&collected[0].1["keys"], collected[0].2), (&json!(2), true));

    let licences = licences_of(selling.pool(), id).await;
    let path = format!("/api/admin/licences/{}/revoke", licences[0]);
    assert!(selling.licensing.admin.call(Method::POST, &path, Some(json!({}))).await.status.is_success());
    let after_revoking = selling.ask(&secret).await.body;
    assert_eq!(after_revoking["keys"], json!([keys[1]]), "a revoked licence's key is left out");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_purchase_ended_or_whose_product_is_gone_has_no_keys(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let (ended, ended_secret) = selling.bought(json!({})).await;
    assert!(purchases::end(&selling.licensing.admin.fixture.state, ended).await.unwrap());
    let answer = selling.ask(&ended_secret).await.body;
    assert_eq!((&answer["status"], &answer["keys"]), (&json!("ended"), &json!([])));

    let (id, secret) = selling.bought(json!({})).await;
    let path = format!("/api/admin/products/{}", selling.product());
    assert!(selling.licensing.admin.call(Method::DELETE, &path, None).await.status.is_success());
    selling.pay(id, "ana@example.com").await.unwrap();
    let answer = selling.ask(&secret).await.body;
    assert_eq!((&answer["status"], &answer["product"], &answer["keys"]), (&json!("paid"), &Value::Null, &json!([])));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_wrong_secret_is_an_unknown_purchase(pool: PgPool) {
    let selling = Selling::new(pool).await;
    selling.bought(json!({})).await;
    let other = clavren_protocol::encoding::encode(&[7u8; 32]);
    for secret in [other.as_str(), "not base64", ""] {
        let unknown = selling.ask(secret).await;
        assert_eq!((unknown.status, unknown.error()), (StatusCode::NOT_FOUND, "purchase_unknown"), "{secret}");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn each_address_asks_about_purchases_120_times_an_hour(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let (_, secret) = selling.bought(json!({})).await;
    for n in 0..120 {
        assert_eq!(selling.ask(&secret).await.status, StatusCode::OK, "{n}");
    }
    let limited = selling.ask(&secret).await;
    assert_eq!((limited.status, limited.error()), (StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    assert!(limited.headers.contains_key("retry-after"));
}
