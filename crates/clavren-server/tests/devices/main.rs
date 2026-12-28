/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.938848
+ Revised: 	2026/12/28 15:17:10.938848
*/

//! Paired devices, over HTTP: inviting and pairing one, signing in with its key, managing the
//! admin's own, and the alerts a device reads in the background.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod alerts;
#[path = "../common/mod.rs"]
mod common;
mod managing;
mod pairing;
mod sessions;
mod signing_in;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::api::{Browser, Call, Fixture, Reply};
use serde_json::Value;
use sqlx::PgPool;

const MINUTE: Duration = Duration::from_secs(60);

/// `(action, entity, metadata)` of what was audited about devices, oldest first.
async fn device_audit(pool: &PgPool) -> Vec<(String, Option<String>, Value)> {
    sqlx::query_as("SELECT action, entity_id::text, metadata FROM audit_logs WHERE action LIKE 'device.%' ORDER BY id")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Why devices were refused, oldest first.
async fn refusals(pool: &PgPool) -> Vec<(Option<String>, String)> {
    let audited = device_audit(pool).await.into_iter().filter(|(action, _, _)| action == "device.refused");
    audited.map(|(_, device, metadata)| (device, metadata["reason"].as_str().unwrap().to_string())).collect()
}

async fn whoami(fixture: &Fixture, browser: &Browser) -> StatusCode {
    Call::new(Method::GET, "/api/admin/session").signed_in(browser).send(&fixture.app).await.status
}

async fn count(pool: &PgPool, query: &'static str) -> i64 {
    sqlx::query_scalar(query).fetch_one(pool).await.unwrap()
}

fn assert_refused(reply: &Reply, code: &str, what: &str) {
    assert_eq!((reply.status, reply.error()), (StatusCode::UNAUTHORIZED, code), "{what}");
}
