// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 07:52:06.397068
//+ Revised: 	2026/11/23 10:48:21.211147
// -----------------------------------------------------------------------------

//! What the administrator sees of purchases: every one newest first, by state, product and
//! customer, with its keys' licences; never its secret.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::api::Call;
use crate::common::paying::{PRICE_CENTS, Selling};

fn ids(page: &Value) -> Vec<Uuid> {
    page["data"].as_array().unwrap().iter().map(|row| row["id"].as_str().unwrap().parse().unwrap()).collect()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn purchases_are_listed_newest_first_by_state(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let ended = selling.start(1).await;
    assert!(clavren::purchases::end(&selling.licensing.admin.fixture.state, ended).await.unwrap());
    let paid = selling.start(3).await;
    selling.pay(paid, "ana@example.com").await.unwrap();
    let pending = selling.start(2).await;
    let admin = &selling.licensing.admin;

    assert_eq!(ids(&admin.get("/api/admin/purchases").await.body), [pending, paid, ended]);
    for (state, expected) in [("pending", pending), ("paid", paid), ("ended", ended)] {
        assert_eq!(ids(&admin.get(&format!("/api/admin/purchases?state={state}")).await.body), [expected], "{state}");
    }
    assert_eq!(ids(&admin.get("/api/admin/purchases?q=ANA@example").await.body), [paid], "by the customer's email");
    let product = selling.product();
    assert_eq!(ids(&admin.get(&format!("/api/admin/purchases?product={product}")).await.body).len(), 3);
    assert_eq!(
        ids(&admin.get(&format!("/api/admin/purchases?product={}", Uuid::now_v7())).await.body),
        Vec::<Uuid>::new()
    );

    let first = admin.get("/api/admin/purchases?limit=2").await.body;
    assert_eq!(ids(&first), [pending, paid]);
    let cursor = first["next_cursor"].as_str().unwrap();
    assert_eq!(ids(&admin.get(&format!("/api/admin/purchases?limit=2&after={cursor}")).await.body), [ended]);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_paid_purchase_shows_its_customer_total_and_licences(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let id = selling.start(3).await;
    selling.pay(id, "ana@example.com").await.unwrap();
    let admin = &selling.licensing.admin;

    let plain = admin.get(&format!("/api/admin/purchases/{id}")).await;
    assert_eq!(plain.status, StatusCode::OK, "{:?}", plain.body);
    let purchase = &plain.body;
    assert_eq!((&purchase["state"], &purchase["quantity"]), (&json!("paid"), &json!(3)));
    assert_eq!(purchase["unit_price"], json!({ "amount": PRICE_CENTS, "currency": "EUR" }));
    assert_eq!(purchase["total"], json!({ "amount": PRICE_CENTS * 3, "currency": "EUR" }));
    assert_eq!((&purchase["provider"], &purchase["method"]), (&json!("fake"), &json!("card")));
    assert!(purchase["customer"].is_string() && purchase["product"].is_string(), "IDs unless expanded");
    assert_eq!(purchase["licences"].as_array().unwrap().len(), 3);
    assert!(purchase.get("secret_hash").is_none() && purchase.get("secret").is_none());
    let licence = purchase["licences"][0].as_str().unwrap();
    assert_eq!(admin.get(&format!("/api/admin/licences/{licence}")).await.body["purchase"], json!(id));

    let expanded = admin.get(&format!("/api/admin/purchases/{id}?expand=product&expand=customer")).await.body;
    assert_eq!(
        (&expanded["product"]["code"], &expanded["customer"]["email"]),
        (&json!("avalio-lite"), &json!("ana@example.com"))
    );
    let refused = admin.get(&format!("/api/admin/purchases/{id}?expand=licences")).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    let unknown = admin.get(&format!("/api/admin/purchases/{}", Uuid::now_v7())).await;
    assert_eq!((unknown.status, unknown.error()), (StatusCode::NOT_FOUND, "purchase_unknown"));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_purchase_paid_after_its_product_was_deleted_has_no_licences(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let id = selling.start(1).await;
    let path = format!("/api/admin/products/{}", selling.product());
    assert!(selling.licensing.admin.call(Method::DELETE, &path, None).await.status.is_success());
    selling.pay(id, "ana@example.com").await.unwrap();
    let purchase = selling.licensing.admin.get(&format!("/api/admin/purchases/{id}")).await.body;
    assert_eq!(
        (&purchase["state"], &purchase["product"], &purchase["licences"]),
        (&json!("paid"), &Value::Null, &json!([]))
    );
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn purchases_need_a_signed_in_administrator(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let id = selling.start(1).await;
    for path in ["/api/admin/purchases".to_string(), format!("/api/admin/purchases/{id}")] {
        let reply = Call::new(Method::GET, &path).send(selling.licensing.app()).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{path}");
    }
}
