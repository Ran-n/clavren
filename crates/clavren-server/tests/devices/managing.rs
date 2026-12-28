/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.967502
+ Revised: 	2026/12/28 15:17:10.967502
*/

//! Listing, renaming and removing devices: an admin's own, and nobody else's.

use serde_json::json;
use uuid::Uuid;

use super::*;
use crate::common::admin::{PASSWORD, seed_admin};
use crate::common::api::sign_in;
use crate::common::pairing::{PrivateKey, paired};

async fn list(fixture: &Fixture, browser: &Browser) -> Vec<Value> {
    let reply = Call::new(Method::GET, "/api/admin/devices").signed_in(browser).send(&fixture.app).await;
    assert_eq!(reply.status, StatusCode::OK);
    reply.body["data"].as_array().unwrap().clone()
}

async fn rename(fixture: &Fixture, browser: &Browser, id: &str, body: Value) -> Reply {
    let path = format!("/api/admin/devices/{id}");
    Call::new(Method::PATCH, &path).signed_in(browser).json(body).send(&fixture.app).await
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_list_shows_when_each_was_used_and_which_is_asking(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    assert!(list(&fixture, &browser).await.is_empty());
    let phone = paired(&fixture, &browser, PrivateKey::es256()).await;
    let computer = paired(&fixture, &browser, PrivateKey::rs256()).await;
    let session = computer.sign_in(&fixture.app).await;

    let devices = list(&fixture, &browser).await;
    let ids: Vec<&str> = devices.iter().map(|device| device["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [&phone.id, &computer.id]);
    let fields: Vec<&String> = devices[0].as_object().unwrap().keys().collect();
    assert_eq!(fields, ["created_at", "current", "id", "last_used_at", "name", "platform"]);
    assert_eq!((&devices[0]["name"], &devices[0]["platform"]), (&json!("Pixel 7"), &json!("android")));
    assert!(devices[0]["last_used_at"].is_null() && devices[1]["last_used_at"].is_string());
    let current = |devices: &[Value]| devices.iter().map(|device| device["current"] == true).collect::<Vec<_>>();
    assert_eq!(current(&devices), [false, false], "a browser is no device");
    assert_eq!(current(&list(&fixture, &session).await), [false, true]);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_device_is_renamed_and_the_same_name_changes_nothing(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    for _ in 0..2 {
        let reply = rename(&fixture, &browser, &device.id, json!({ "name": " Work phone " })).await;
        assert_eq!((reply.status, &reply.body["name"]), (StatusCode::OK, &json!("Work phone")));
        assert_eq!(reply.body["id"], device.id.as_str());
    }
    assert_eq!(list(&fixture, &browser).await[0]["name"], "Work phone");
    let audited = device_audit(fixture.pool()).await;
    let renamed: Vec<_> = audited.iter().filter(|(action, _, _)| action == "device.renamed").collect();
    assert_eq!(renamed.len(), 1);
    assert_eq!(renamed[0].2, json!({ "from": "Pixel 7", "to": "Work phone" }));
    for body in [json!({ "name": "" }), json!({ "name": "x".repeat(101) }), json!({ "name": "x", "platform": "y" })] {
        assert_eq!(rename(&fixture, &browser, &device.id, body).await.error(), "invalid_request");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn another_admins_devices_are_not_there(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let other = seed_admin(fixture.pool(), &fixture.clock, "alice").await;
    let alice = sign_in(&fixture.app, "alice", PASSWORD, &other.code_now(&fixture.clock)).await;
    assert!(list(&fixture, &alice).await.is_empty());
    for id in [device.id.clone(), Uuid::now_v7().to_string(), "nonsense".to_string()] {
        assert_eq!(rename(&fixture, &alice, &id, json!({ "name": "Mine" })).await.status, StatusCode::NOT_FOUND);
        let path = format!("/api/admin/devices/{id}");
        let reply = Call::new(Method::DELETE, &path).signed_in(&alice).send(&fixture.app).await;
        assert_eq!((reply.status, reply.error()), (StatusCode::NOT_FOUND, "not_found"));
    }
    assert_eq!(list(&fixture, &browser).await[0]["name"], "Pixel 7");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn managing_needs_a_session_and_its_csrf_token(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let path = format!("/api/admin/devices/{}", device.id);
    assert_refused(&Call::new(Method::GET, "/api/admin/devices").send(&fixture.app).await, "unauthorized", "list");
    for method in [Method::PATCH, Method::DELETE] {
        let call = || Call::new(method.clone(), &path).json(json!({ "name": "x" }));
        assert_refused(&call().send(&fixture.app).await, "unauthorized", "no session");
        let reply = call().signed_in(&browser).csrf("").send(&fixture.app).await;
        assert_eq!((reply.status, reply.error()), (StatusCode::FORBIDDEN, "csrf_failed"));
    }
    assert_eq!(list(&fixture, &browser).await.len(), 1);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_device_can_remove_itself(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let session = device.sign_in(&fixture.app).await;
    let path = format!("/api/admin/devices/{}", device.id);
    let reply = Call::new(Method::DELETE, &path).signed_in(&session).send(&fixture.app).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(whoami(&fixture, &session).await, StatusCode::UNAUTHORIZED);
    assert!(list(&fixture, &browser).await.is_empty());
}
