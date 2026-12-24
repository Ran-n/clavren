// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 01:27:35.183375
//+ Revised: 	2026/11/23 10:48:21.438081
// -----------------------------------------------------------------------------

//! Keys sold online: a payment provider reports a purchase paid, and its keys are issued to the
//! buyer as a customer, once, whatever happened to the product meanwhile; a checkout never paid
//! ends. Which products may sell, and the housekeeping of old checkouts, are in `selling.rs`; starting a
//! purchase in `buying.rs`, asking how it went in `collecting.rs`, and refunds and disputes in
//! `refunds.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod admin;
mod buying;
mod collecting;
#[path = "../common/mod.rs"]
mod common;
mod refunds;
mod selling;

use axum::http::Method;
use clavren::purchases::{self, Fulfilled};
use common::paying::{PRICE_CENTS, Selling, paid};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

/// The purchase's licences: (customer, price amount, currency, is_test, expires_at is null).
async fn licences_of(pool: &PgPool, purchase: Uuid) -> Vec<(Option<Uuid>, Option<i64>, Option<String>, bool, bool)> {
    sqlx::query_as(
        "SELECT customer_id, price_amount, price_currency, is_test, expires_at IS NULL FROM licenses
         WHERE purchase_id = $1 ORDER BY id",
    )
    .bind(purchase)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn purchase_row(pool: &PgPool, purchase: Uuid) -> (Option<Uuid>, bool, bool) {
    sqlx::query_as("SELECT customer_id, paid_at IS NOT NULL, ended_at IS NOT NULL FROM purchases WHERE id = $1")
        .bind(purchase)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn customer(pool: &PgPool, id: Uuid) -> (String, Option<String>) {
    sqlx::query_as("SELECT name, email FROM customers WHERE id = $1").bind(id).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_paid_purchase_issues_its_keys_to_the_buyer(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(3).await;
    assert_eq!(selling.pay(purchase, "ana@example.com").await.unwrap(), Fulfilled::Issued(3));

    let licences = licences_of(selling.pool(), purchase).await;
    assert_eq!(licences.len(), 3);
    let (customer_id, _, _) = purchase_row(selling.pool(), purchase).await;
    let customer_id = customer_id.expect("the purchase names its customer");
    for licence in &licences {
        assert_eq!(licence, &(Some(customer_id), Some(PRICE_CENTS), Some("EUR".into()), false, true));
    }
    assert_eq!(customer(selling.pool(), customer_id).await, ("Ana Pérez".into(), Some("ana@example.com".into())));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_returning_buyer_is_the_same_customer_whatever_the_case(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let first = selling.start(1).await;
    let second = selling.start(1).await;
    selling.pay(first, "ana@example.com").await.unwrap();
    selling.pay(second, "ANA@Example.COM").await.unwrap();
    let customers: i64 = sqlx::query_scalar("SELECT count(*) FROM customers").fetch_one(selling.pool()).await.unwrap();
    assert_eq!(customers, 1);
    assert_eq!(purchase_row(selling.pool(), first).await.0, purchase_row(selling.pool(), second).await.0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_payment_reported_twice_issues_once(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(2).await;
    assert_eq!(selling.pay(purchase, "ana@example.com").await.unwrap(), Fulfilled::Issued(2));
    assert_eq!(selling.pay(purchase, "ana@example.com").await.unwrap(), Fulfilled::AlreadyPaid);
    assert_eq!(licences_of(selling.pool(), purchase).await.len(), 2);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_product_made_inactive_after_checkout_still_gets_its_keys(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(1).await;
    assert!(selling.edit_product(serde_json::json!({ "is_active": false })).await.status.is_success());
    assert_eq!(selling.pay(purchase, "ana@example.com").await.unwrap(), Fulfilled::Issued(1));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_product_deleted_after_checkout_leaves_the_purchase_paid_without_keys(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(1).await;
    let path = format!("/api/admin/products/{}", selling.product());
    assert!(selling.licensing.admin.call(Method::DELETE, &path, None).await.status.is_success());
    assert_eq!(selling.pay(purchase, "ana@example.com").await.unwrap(), Fulfilled::ProductGone);
    let (customer, paid, _) = purchase_row(selling.pool(), purchase).await;
    assert!(paid && customer.is_some(), "the payment is recorded, so it can be refunded");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_checkout_that_ended_is_still_fulfilled_when_paid(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(1).await;
    let state = &selling.licensing.admin.fixture.state;
    assert!(purchases::end(state, purchase).await.unwrap());
    assert_eq!(selling.pay(purchase, "ana@example.com").await.unwrap(), Fulfilled::Issued(1));
    assert!(purchase_row(selling.pool(), purchase).await.1, "paid");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn ending_leaves_a_paid_purchase_alone_and_refuses_an_unknown_one(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let state = &selling.licensing.admin.fixture.state;
    let purchase = selling.start(1).await;
    selling.pay(purchase, "ana@example.com").await.unwrap();
    assert!(!purchases::end(state, purchase).await.unwrap());
    let (_, paid, ended) = purchase_row(selling.pool(), purchase).await;
    assert!(paid && !ended);
    let unknown = purchases::end(state, Uuid::now_v7()).await.unwrap_err();
    assert_eq!(unknown.code(), "purchase_unknown");
    assert_eq!(selling.pay(Uuid::now_v7(), "ana@example.com").await.unwrap_err().code(), "purchase_unknown");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn another_provider_cannot_report_a_purchase_paid(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(1).await;
    let state = &selling.licensing.admin.fixture.state;
    let foreign = clavren::purchases::Paid { provider: "other", ..paid(purchase, "ana@example.com") };
    assert_eq!(purchases::fulfil(state, foreign).await.unwrap_err().code(), "internal_error");
    assert_eq!(licences_of(selling.pool(), purchase).await.len(), 0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_server_audits_the_payment_and_each_key(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(2).await;
    selling.pay(purchase, "ana@example.com").await.unwrap();
    let entries: Vec<(String, Option<Uuid>, Option<String>, Value)> = sqlx::query_as(
        "SELECT action, admin_user_id, host(ip_address), metadata FROM audit_logs
         WHERE action IN ('purchase.paid', 'licence.issued') AND admin_user_id IS NULL ORDER BY action, id",
    )
    .fetch_all(selling.pool())
    .await
    .unwrap();
    let actions: Vec<&str> = entries.iter().map(|(action, ..)| action.as_str()).collect();
    assert_eq!(actions, ["licence.issued", "licence.issued", "purchase.paid"]);
    assert!(
        entries.iter().all(|(_, admin, ip, _)| admin.is_none() && ip.is_none()),
        "system work: no admin, no address"
    );
    assert_eq!(entries[0].3["purchase"], purchase.to_string());
    assert_eq!((entries[2].3["quantity"].as_i64(), entries[2].3["licences"].as_i64()), (Some(2), Some(2)));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_purchase_outlives_its_licences_and_its_customer(pool: PgPool) {
    let selling = Selling::new(pool).await;
    let purchase = selling.start(1).await;
    selling.pay(purchase, "ana@example.com").await.unwrap();
    let customer = purchase_row(selling.pool(), purchase).await.0.unwrap();
    let admin = &selling.licensing.admin;
    assert!(admin.call(Method::DELETE, &format!("/api/admin/customers/{customer}"), None).await.status.is_success());
    assert_eq!(purchase_row(selling.pool(), purchase).await, (None, true, false));
    let licence: Uuid = sqlx::query_scalar("SELECT id FROM licenses WHERE purchase_id = $1")
        .bind(purchase)
        .fetch_one(selling.pool())
        .await
        .unwrap();
    assert!(admin.call(Method::DELETE, &format!("/api/admin/licences/{licence}"), None).await.status.is_success());
    assert_eq!(purchase_row(selling.pool(), purchase).await, (None, true, false), "the payment record stays");
}
