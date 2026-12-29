/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.755119
+ Revised: 	2026/12/29 12:43:04.596403
*/

//! API tokens, over HTTP: making and revoking them, which endpoints they open, and what they see
//! there.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod changing;
#[path = "../common/mod.rs"]
mod common;
mod making;
mod opening;
mod reading;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::admin::PASSWORD;
use common::api::{Browser, Call, Fixture, Reply};
use serde_json::{Value, json};
use sqlx::PgPool;

/// `POST /tokens` with the password, the current code and the fields in `extra`; the clock then
/// moves on to the next code.
async fn make(fixture: &Fixture, browser: &Browser, extra: Value) -> Reply {
    let mut body = json!({ "password": PASSWORD, "code": fixture.code(), "name": "Claude" });
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let reply = Call::new(Method::POST, "/api/admin/tokens").signed_in(browser).json(body).send(&fixture.app).await;
    fixture.clock.advance(std::time::Duration::from_secs(30));
    reply
}

/// A new token's ID and text.
async fn made(fixture: &Fixture, browser: &Browser, reads_personal_data: bool) -> (String, String) {
    let reply = make(fixture, browser, json!({ "reads_personal_data": reads_personal_data })).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    let text = |value: &Value| value.as_str().unwrap().to_string();
    (text(&reply.body["token"]["id"]), text(&reply.body["secret"]))
}

/// The text of a new token that may make changes.
async fn made_to_change(fixture: &Fixture, browser: &Browser) -> String {
    let reply = make(fixture, browser, json!({ "reads_personal_data": true, "makes_changes": true })).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    reply.body["secret"].as_str().unwrap().to_string()
}

async fn read(app: &Router, token: &str, path: &str) -> Reply {
    Call::new(Method::GET, path).bearer(token).send(app).await
}

fn assert_token_refused(reply: &Reply, what: &str) {
    assert_eq!((reply.status, reply.error()), (StatusCode::UNAUTHORIZED, "token_refused"), "{what}");
}
