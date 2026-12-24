/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 18:05:40.376451
+ Revised: 	2026/12/24 18:33:21.757861
*/

//! The front page's list: the active products someone can apply for or buy, by name.

use axum::Router;
use axum::http::{Method, StatusCode, header};
use clavren::payments::Payments;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::api::{Call, client};
use crate::common::licensing::PRODUCT;
use crate::common::paying::Selling;
use crate::common::test_app;

async fn listed(app: &Router) -> Vec<Value> {
    let reply = Call::new(Method::GET, "/api/v1/applications/products").send(app).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    assert!(reply.body["server_time"].is_string());
    reply.body["products"].as_array().unwrap().clone()
}

fn codes(products: &[Value]) -> Vec<&str> {
    products.iter().map(|product| product["code"].as_str().unwrap()).collect()
}

/// `PRODUCT` sells; `open` takes applications; the others can't be asked for or are inactive.
async fn products(pool: PgPool) -> Selling {
    let selling = Selling::new(pool).await;
    for (code, name, accepts, active) in
        [("open", "abacus", true, true), ("closed", "Closed", false, true), ("paused", "Paused", true, false)]
    {
        let body = json!({ "code": code, "name": name, "accepts_applications": accepts, "is_active": active, "test_licence": false });
        selling.licensing.admin.create("/api/admin/products", body).await;
    }
    selling
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_front_page_lists_what_can_be_asked_for_or_bought_by_name(pool: PgPool) {
    let selling = products(pool).await;
    let app = selling.licensing.app();
    let list = listed(app).await;
    assert_eq!(codes(&list), ["open", PRODUCT], "by name, whatever its case");
    let open = json!({ "code": "open", "name": "abacus", "description": null, "price": null, "logo_url": null });
    assert_eq!(list[0], open);
    assert_eq!(list[1]["price"], json!({ "amount": 1999, "currency": "EUR" }));

    selling.edit_product(json!({ "sells_online": false })).await;
    assert_eq!(codes(&listed(app).await), ["open"], "a price alone doesn't list it");
    selling.edit_product(json!({ "accepts_applications": true, "is_active": false })).await;
    assert_eq!(codes(&listed(app).await), ["open"], "an inactive product never is");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_product_that_only_sells_is_not_listed_without_a_provider(pool: PgPool) {
    let selling = products(pool).await;
    let without = selling.licensing.admin.fixture.state.clone().with_payments(Payments::default());
    let app = test_app(without, client());
    assert_eq!(codes(&listed(&app).await), ["open"], "nothing takes the card");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_logo_and_website_reach_the_public_pages(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let app = selling.licensing.app();
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#;
    let path = format!("/api/admin/products/{}/logo", selling.product());
    selling.edit_product(json!({ "website_url": "https://example.com/" })).await;
    selling.licensing.admin.call(Method::PUT, &path, Some(json!({ "svg": svg }))).await;

    let page = Call::new(Method::GET, &format!("/api/v1/applications/products/{PRODUCT}")).send(app).await.body;
    assert_eq!(page["website_url"], "https://example.com/");
    let logo = page["logo_url"].as_str().unwrap().to_string();
    assert_eq!(listed(app).await[0]["logo_url"], logo, "the same address on both pages");
    assert_eq!(Call::new(Method::GET, &logo).send(app).await.text, svg);

    selling.licensing.admin.fixture.clock.advance(std::time::Duration::from_secs(1));
    selling.licensing.admin.call(Method::PUT, &path, Some(json!({ "svg": svg }))).await;
    assert_ne!(listed(app).await[0]["logo_url"], logo, "a new logo has a new address, so none stays cached");
}
