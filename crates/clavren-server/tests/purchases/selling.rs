/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 01:27:35.266945
+ Revised: 	2026/12/28 14:23:39.115789
*/

//! Which products may sell online, and the housekeeping that ends checkouts never paid.

use std::time::Duration;

use axum::http::{Method, StatusCode};
use clavren::maintenance;
use serde_json::json;
use sqlx::PgPool;

use clavren::payments::Payments;

use crate::common::api::Call;
use crate::common::licensing::{Licensing, PRODUCT};
use crate::common::paying::Selling;

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn nothing_sells_online_without_a_payment_provider(pool: PgPool) {
    let licensing = Licensing::new(pool).await;
    let path = format!("/api/admin/products/{}", licensing.product_id);
    let changes = json!({ "price": { "amount": 1999, "currency": "EUR" }, "sells_online": true });
    let refused = licensing.admin.call(Method::PATCH, &path, Some(changes)).await;
    assert_eq!((refused.status, refused.error()), (StatusCode::CONFLICT, "payments_unavailable"));
    let overview = licensing.admin.get("/api/admin/overview").await.body;
    assert_eq!(overview["payment_methods"], json!([]));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_product_sells_online_only_with_a_price_above_zero(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let product = selling.licensing.admin.get(&format!("/api/admin/products/{}", selling.product())).await.body;
    assert_eq!(product["sells_online"], true);
    let overview = selling.licensing.admin.get("/api/admin/overview").await.body;
    assert_eq!(overview["payment_methods"], json!(["card"]));

    for price in [json!(null), json!({ "amount": 0, "currency": "EUR" })] {
        let refused = selling.edit_product(json!({ "price": price })).await;
        assert_eq!((refused.status, refused.error()), (StatusCode::BAD_REQUEST, "invalid_request"), "{price}");
    }
    let stopped = selling.edit_product(json!({ "sells_online": false })).await;
    assert_eq!(stopped.body["sells_online"], false);
    let freed = selling.edit_product(json!({ "price": null })).await;
    assert!(freed.status.is_success(), "a product that doesn't sell may be free");
    let refused = selling.edit_product(json!({ "sells_online": true })).await;
    assert_eq!(refused.error(), "invalid_request");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_key_page_offers_buying_only_while_the_product_sells(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let path = format!("/api/v1/applications/products/{PRODUCT}");
    let key_page = || async { Call::new(Method::GET, &path).send(selling.licensing.app()).await.body };
    let offered = key_page().await;
    assert_eq!(
        (&offered["price"], &offered["sells_online"]),
        (&json!({ "amount": 1999, "currency": "EUR" }), &json!(true))
    );
    assert!(selling.edit_product(json!({ "sells_online": false })).await.status.is_success());
    let priced = key_page().await;
    assert_eq!((&priced["price"]["amount"], &priced["sells_online"]), (&json!(1999), &json!(false)));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_product_selling_online_stops_being_offered_without_a_provider(pool: PgPool) {
    let selling = Selling::new(pool).await;
    // the same database, served by a server with no payment provider configured
    let fixture = &selling.licensing.admin.fixture;
    let without = fixture.state.clone().with_payments(Payments::default());
    let app = crate::common::test_app(without, crate::common::api::client());
    let page = Call::new(Method::GET, &format!("/api/v1/applications/products/{PRODUCT}")).send(&app).await.body;
    assert_eq!(page["sells_online"], false, "nothing takes the card");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn checkouts_unpaid_after_48_hours_end(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let old = selling.start(1).await;
    let paid = selling.start(1).await;
    selling.pay(paid, "ana@example.com").await.unwrap();
    let clock = &selling.licensing.admin.fixture.clock;
    clock.advance(Duration::from_secs(47 * 3600));
    let recent = selling.start(1).await;
    clock.advance(Duration::from_secs(2 * 3600));

    let cleaned = maintenance::run_once(&selling.licensing.admin.fixture.state).await.unwrap();
    assert_eq!(cleaned.purchases_ended, 1);
    let ended: Vec<uuid::Uuid> = sqlx::query_scalar("SELECT id FROM purchases WHERE ended_at IS NOT NULL")
        .fetch_all(selling.pool())
        .await
        .unwrap();
    assert_eq!(ended, [old], "the paid one and the 2-hour-old one stay ({paid}, {recent})");
    let audited: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT entity_id FROM audit_logs WHERE action = 'purchase.ended'")
            .fetch_all(selling.pool())
            .await
            .unwrap();
    assert_eq!(audited, [old]);
}
