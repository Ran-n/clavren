// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 03:17:41.472771
//+ Revised: 	2026/11/23 10:48:21.285751
// -----------------------------------------------------------------------------

//! A buyer starting a purchase: the provider's checkout opens, unless the product can't be
//! bought, the quantity is wrong or the provider fails; and the limit per address.

use std::time::Duration;

use axum::http::{StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::capture_logs;
use crate::common::paying::{PRICE_CENTS, Selling, purchase_audit};

/// The refusal without its time, which differs between answers.
fn refusal(reply: &crate::common::api::Reply) -> (StatusCode, Value) {
    let mut body = reply.body.clone();
    body.as_object_mut().unwrap().remove("server_time");
    (reply.status, body)
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn starting_a_purchase_opens_the_providers_checkout(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let (logs, _guard) = capture_logs();
    let reply = selling.buy(json!({ "quantity": 2 })).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    assert!(reply.body["server_time"].is_string());
    let id: Uuid = reply.body["purchase"].as_str().unwrap().parse().unwrap();
    assert_eq!(reply.body["checkout_url"], format!("https://pay.example/{id}"));
    let secret = reply.body["secret"].as_str().unwrap();
    let bytes = clavren_protocol::encoding::decode_array::<32>(secret).expect("32 bytes, base64url");

    let (hash, checkout_ref, method): (Vec<u8>, Option<String>, String) =
        sqlx::query_as("SELECT secret_hash, checkout_ref, method FROM purchases WHERE id = $1")
            .bind(id)
            .fetch_one(selling.pool())
            .await
            .unwrap();
    assert_eq!(hash, blake3::hash(&bytes).as_bytes(), "only the secret's hash is stored");
    assert_eq!((checkout_ref, method.as_str()), (Some(format!("cs_{}", id.simple())), "card"));
    let opened = selling.provider.opened.lock().unwrap().clone();
    assert_eq!(opened.len(), 1);
    assert_eq!((opened[0].purchase, opened[0].quantity, opened[0].unit_price.amount), (id, 2, PRICE_CENTS));
    assert!(opened[0].return_url.ends_with(&format!("/buy/status?purchase={id}")), "{}", opened[0].return_url);

    let audit = purchase_audit(selling.pool()).await;
    assert_eq!(audit.len(), 1);
    let (action, metadata, has_ip) = &audit[0];
    assert_eq!(
        (action.as_str(), &metadata["method"], &metadata["quantity"], has_ip),
        ("purchase.created", &json!("card"), &json!(2), &true)
    );
    let text = logs.text();
    assert!(text.contains("purchase started"), "{text}");
    assert!(!text.contains(secret), "logged the secret: {text}");

    let (default, _) = selling.bought(json!({})).await;
    let quantity: i32 = sqlx::query_scalar("SELECT quantity FROM purchases WHERE id = $1")
        .bind(default)
        .fetch_one(selling.pool())
        .await
        .unwrap();
    assert_eq!(quantity, 1, "a missing quantity is one key");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn every_product_that_cant_be_bought_gets_the_same_answer(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let unknown = selling.buy(json!({ "product": "nothing-here" })).await;
    let expected = refusal(&unknown);
    assert_eq!((expected.0, unknown.error()), (StatusCode::NOT_FOUND, "product_unavailable"));
    assert_eq!(refusal(&selling.buy(json!({ "method": "bitcoin" })).await), expected, "a method no provider takes");

    assert!(selling.edit_product(json!({ "is_active": false })).await.status.is_success());
    assert_eq!(refusal(&selling.buy(json!({})).await), expected, "inactive");
    assert!(selling.edit_product(json!({ "is_active": true, "sells_online": false })).await.status.is_success());
    assert_eq!(refusal(&selling.buy(json!({})).await), expected, "not selling online");

    let started: i64 = sqlx::query_scalar("SELECT count(*) FROM purchases").fetch_one(selling.pool()).await.unwrap();
    assert_eq!(started, 0);
    assert!(selling.provider.opened.lock().unwrap().is_empty());
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_purchase_buys_one_to_ten_keys(pool: PgPool) {
    let selling = Selling::new(pool).await;
    for quantity in [json!(0), json!(11), json!(300), json!("two")] {
        let refused = selling.buy(json!({ "quantity": quantity })).await;
        assert_eq!((refused.status, refused.error()), (StatusCode::BAD_REQUEST, "invalid_request"), "{quantity}");
    }
    assert_eq!(selling.buy(json!({ "quantity": 10 })).await.status, StatusCode::CREATED);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_provider_that_cant_open_a_checkout_ends_the_purchase(pool: PgPool) {
    let selling = Selling::new(pool).await;
    *selling.provider.failing.lock().unwrap() = true;
    let (logs, _guard) = capture_logs();
    let refused = selling.buy(json!({})).await;
    assert_eq!((refused.status, refused.error()), (StatusCode::SERVICE_UNAVAILABLE, "payments_unavailable"));
    assert!(!refused.text.contains("the provider is down"), "the provider's message stays in the log");
    assert!(logs.text().contains("the provider is down"), "{}", logs.text());

    let (ended, checkout_ref): (bool, Option<String>) =
        sqlx::query_as("SELECT ended_at IS NOT NULL, checkout_ref FROM purchases")
            .fetch_one(selling.pool())
            .await
            .unwrap();
    assert!(ended && checkout_ref.is_none());
    let actions: Vec<String> = purchase_audit(selling.pool()).await.into_iter().map(|(action, ..)| action).collect();
    assert_eq!(actions, ["purchase.created", "purchase.ended"]);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn each_address_starts_ten_purchases_an_hour(pool: PgPool) {
    let selling = Selling::new(pool).await;
    for n in 0..10 {
        assert_eq!(selling.buy(json!({})).await.status, StatusCode::CREATED, "{n}");
    }
    let limited = selling.buy(json!({})).await;
    assert_eq!((limited.status, limited.error()), (StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    assert!(limited.headers.contains_key("retry-after"));
    selling.licensing.admin.fixture.clock.advance(Duration::from_secs(3600));
    assert_eq!(selling.buy(json!({})).await.status, StatusCode::CREATED);
}
