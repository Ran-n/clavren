/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:41:41.273508
+ Revised: 	2026/12/28 14:23:41.645175
*/

//! Trials: a computer without a key gets its whole trial, signed, and reports its running time;
//! only the installation that started it is believed, and for any other it is over; products without
//! a trial, their applications and their licences go on as before.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

#[path = "../common/mod.rs"]
mod common;

use axum::http::{Method, StatusCode, header};
use clavren_protocol::encoding;
use clavren_protocol::trial::verify_grant;
use common::api::{Call, Reply};
use common::device::{Device, trusted_keys};
use common::licensing::{Licensing, PRODUCT};
use serde_json::{Value, json};
use sqlx::PgPool;

const HOUR: i64 = 3600;

fn computer(seed: u8) -> String {
    encoding::encode(&[seed; 32])
}

async fn set(licensing: &Licensing, changes: Value) {
    let path = format!("/api/admin/products/{}", licensing.product_id);
    let reply = licensing.admin.call(Method::PATCH, &path, Some(changes)).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
}

/// A product with a trial of `minutes`.
async fn trying(pool: PgPool, minutes: i32) -> Licensing {
    let licensing = Licensing::new(pool).await;
    set(&licensing, json!({ "trial_minutes": minutes })).await;
    licensing
}

/// The computer `seed` reports `used` seconds from its installation `installation`.
async fn ask_from(licensing: &Licensing, seed: u8, installation: u8, used: i64) -> Reply {
    let installation = encoding::encode(&[installation; 32]);
    let body =
        json!({ "product": PRODUCT, "computer": computer(seed), "installation": installation, "used_seconds": used });
    Call::new(Method::POST, "/api/v1/trials").json(body).send(licensing.app()).await
}

async fn ask(licensing: &Licensing, seed: u8, used: i64) -> Reply {
    ask_from(licensing, seed, 1, used).await
}

/// The time used and the limit, once the grant's signature checks out as the client checks it.
fn figures(reply: &Reply, seed: u8) -> (i64, i64) {
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let grant = reply.body["grant"].as_str().unwrap();
    let claims = verify_grant(grant, &trusted_keys(), PRODUCT, &computer(seed)).unwrap();
    assert_eq!(reply.body["used_seconds"], claims.used);
    assert_eq!(reply.body["limit_seconds"], claims.limit);
    (claims.used, claims.limit)
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_computer_gets_the_whole_trial_and_reports_its_time(pool: PgPool) {
    let licensing = trying(pool, 60).await;
    let first = ask(&licensing, 1, 0).await;
    assert_eq!(first.headers[header::CACHE_CONTROL], "no-store");
    let keys: Vec<&str> = first.body.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["grant", "limit_seconds", "server_time", "used_seconds"]);
    assert_eq!(figures(&first, 1), (0, HOUR));
    for (reported, counted) in [(-50, 0), (900, 900), (5, 900), (i64::MAX, HOUR)] {
        assert_eq!(figures(&ask(&licensing, 1, reported).await, 1), (counted, HOUR), "{reported}");
    }
    assert_eq!(figures(&ask(&licensing, 2, 0).await, 2), (0, HOUR), "another computer has its own trial");
}

/// Also when the first answer got lost: asking again is the same installation.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn for_another_installation_the_trial_is_over_and_the_first_keeps_its_own(pool: PgPool) {
    let licensing = trying(pool, 60).await;
    ask(&licensing, 1, 0).await;
    assert_eq!(figures(&ask(&licensing, 1, 0).await, 1), (0, HOUR), "the first, asking again");
    ask(&licensing, 1, 900).await;
    assert_eq!(figures(&ask_from(&licensing, 1, 2, 0).await, 1), (HOUR, HOUR));
    assert_eq!(figures(&ask(&licensing, 1, 1000).await, 1), (1000, HOUR));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_changed_trial_length_applies_the_next_time_a_computer_asks(pool: PgPool) {
    let licensing = trying(pool, 60).await;
    ask(&licensing, 1, 0).await;
    set(&licensing, json!({ "trial_minutes": 10 })).await;
    assert_eq!(figures(&ask(&licensing, 1, 900).await, 1), (900, 600), "over");
    set(&licensing, json!({ "trial_minutes": 120 })).await;
    assert_eq!(figures(&ask(&licensing, 1, 900).await, 1), (900, 2 * HOUR), "it goes on");
    set(&licensing, json!({ "trial_minutes": 180 })).await;
    assert_eq!(figures(&ask_from(&licensing, 1, 2, 0).await, 1), (3 * HOUR, 3 * HOUR), "the first still uses it");
    assert_eq!(figures(&ask(&licensing, 1, 1000).await, 1), (1000, 3 * HOUR), "and goes on");
    set(&licensing, json!({ "trial_minutes": null })).await;
    let refused = ask(&licensing, 1, 1000).await;
    assert_eq!((refused.status, refused.error()), (StatusCode::FORBIDDEN, "trial_unavailable"));
}

/// The computers' codes are made with the product code: under another, every trial would start anew.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_product_someone_tried_keeps_its_code(pool: PgPool) {
    let licensing = trying(pool, 60).await;
    ask(&licensing, 1, 0).await;
    let path = format!("/api/admin/products/{}", licensing.product_id);
    let refused = licensing.admin.call(Method::PATCH, &path, Some(json!({ "code": "renamed" }))).await;
    assert_eq!((refused.status, refused.error()), (StatusCode::CONFLICT, "product_code_locked"));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn products_without_a_trial_refuse_and_store_nothing(pool: PgPool) {
    let licensing = Licensing::new(pool).await;
    assert_eq!(ask(&licensing, 1, 0).await.error(), "trial_unavailable");
    set(&licensing, json!({ "trial_minutes": 60, "is_active": false })).await;
    assert_eq!(ask(&licensing, 1, 0).await.error(), "product_unavailable");
    for body in [
        json!({ "product": PRODUCT, "computer": "AAAA", "installation": computer(1) }),
        json!({ "product": PRODUCT, "computer": computer(1) }),
        json!({ "product": PRODUCT, "computer": computer(1), "installation": computer(1), "name": "PC" }),
    ] {
        let refused = Call::new(Method::POST, "/api/v1/trials").json(body).send(licensing.app()).await;
        assert_eq!((refused.status, refused.error()), (StatusCode::BAD_REQUEST, "invalid_request"));
        assert!(refused.body["server_time"].is_string());
    }
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM trials").fetch_one(licensing.admin.pool()).await.unwrap();
    assert_eq!(rows, 0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_key_still_activates_after_a_trial_and_deleting_the_product_forgets_it(pool: PgPool) {
    let licensing = trying(pool, 1).await;
    figures(&ask(&licensing, 1, 0).await, 1);
    let (_, key) = licensing.issue(json!({})).await;
    let activated = Device::new(1).activate(licensing.app(), PRODUCT, &key).await;
    assert_eq!(activated.status, StatusCode::CREATED);
    let path = format!("/api/admin/products/{}", licensing.product_id);
    let deleted = licensing.admin.call(Method::DELETE, &path, None).await;
    assert!(deleted.status.is_success(), "{:?}", deleted.body);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM trials").fetch_one(licensing.admin.pool()).await.unwrap();
    assert_eq!(rows, 0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn one_address_starts_a_classroom_of_trials_an_hour_and_no_more(pool: PgPool) {
    let licensing = trying(pool, 60).await;
    for seed in 1..=40 {
        figures(&ask(&licensing, seed, 0).await, seed);
    }
    let refused = ask(&licensing, 41, 0).await;
    assert_eq!((refused.status, refused.error()), (StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    assert_eq!(figures(&ask(&licensing, 1, 900).await, 1), (900, HOUR));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn two_first_requests_at_once_make_one_trial(pool: PgPool) {
    let licensing = trying(pool, 60).await;
    let (one, two) = tokio::join!(ask(&licensing, 1, 0), ask(&licensing, 1, 0));
    figures(&one, 1);
    figures(&two, 1);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM trials").fetch_one(licensing.admin.pool()).await.unwrap();
    assert_eq!(rows, 1);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_key_page_says_how_long_the_trial_lasts(pool: PgPool) {
    let licensing = Licensing::new(pool).await;
    let path = format!("/api/v1/applications/products/{PRODUCT}");
    let page = Call::new(Method::GET, &path).send(licensing.app()).await;
    assert_eq!(page.body["trial_minutes"], Value::Null);
    set(&licensing, json!({ "trial_minutes": 90 })).await;
    let page = Call::new(Method::GET, &path).send(licensing.app()).await;
    assert_eq!(page.body["trial_minutes"], 90);
}
