/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.787235
+ Revised: 	2026/12/29 12:43:04.708981
*/

//! Making, listing and revoking tokens, and what ends them.

use clavren::admin_cli::Command;
use uuid::Uuid;

use super::*;
use crate::common::admin::{run_cli, seed_admin, smooth_enrolment};
use crate::common::api::sign_in;
use crate::common::capture_logs;
use crate::common::pairing::{PrivateKey, paired};

const CURRENT: &str = "/api/admin/tokens/current";

async fn list(fixture: &Fixture, browser: &Browser) -> Vec<Value> {
    let reply = Call::new(Method::GET, "/api/admin/tokens").signed_in(browser).send(&fixture.app).await;
    assert_eq!(reply.status, StatusCode::OK);
    reply.body["data"].as_array().unwrap().clone()
}

async fn revoke(fixture: &Fixture, browser: &Browser, id: &str) -> Reply {
    let path = format!("/api/admin/tokens/{id}");
    Call::new(Method::DELETE, &path).signed_in(browser).send(&fixture.app).await
}

async fn token_audit(pool: &PgPool) -> Vec<(String, Option<String>, Value)> {
    sqlx::query_as(
        "SELECT action, entity_id::text, metadata FROM audit_logs WHERE action LIKE 'api_token.%' ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_token_is_shown_once_and_only_its_hash_is_kept(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let (logs, _guard) = capture_logs();
    let (id, secret) = made(&fixture, &browser, false).await;
    assert!(secret.starts_with("clavren_read_") && secret.len() == 56, "{} characters", secret.len());

    let current = read(&fixture.app, &secret, CURRENT).await;
    assert_eq!((current.status, &current.body["name"]), (StatusCode::OK, &json!("Claude")));
    let listed = list(&fixture, &browser).await;
    let fields: Vec<&String> = listed[0].as_object().unwrap().keys().collect();
    assert_eq!(fields, ["created_at", "id", "last_used_at", "makes_changes", "name", "reads_personal_data"]);
    assert_eq!((&listed[0]["id"], &listed[0]["reads_personal_data"]), (&json!(id), &json!(false)));

    let stored: Vec<u8> =
        sqlx::query_scalar("SELECT token_hash FROM admin_api_tokens").fetch_one(fixture.pool()).await.unwrap();
    assert_eq!(stored, blake3::hash(secret.as_bytes()).as_bytes());
    let metadata = json!({ "name": "Claude", "reads_personal_data": false, "makes_changes": false });
    assert_eq!(token_audit(fixture.pool()).await, [("api_token.created".into(), Some(id), metadata)]);
    assert!(logs.text().contains("API token made") && !logs.text().contains(&secret[13..]));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn making_one_needs_the_password_a_code_and_a_name(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    for wrong in [json!({ "password": "wrong" }), json!({ "code": "000000" })] {
        let reply = make(&fixture, &browser, wrong).await;
        assert_eq!((reply.status, reply.error()), (StatusCode::UNAUTHORIZED, "invalid_credentials"));
    }
    for wrong in [json!({ "name": " " }), json!({ "name": "x".repeat(101) }), json!({ "makes_changes": true })] {
        assert_eq!(make(&fixture, &browser, wrong).await.error(), "invalid_request");
    }
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let session = device.sign_in(&fixture.app).await;
    let reply = make(&fixture, &session, json!({})).await;
    assert_eq!((reply.status, reply.error()), (StatusCode::FORBIDDEN, "password_session_required"));
    assert!(list(&fixture, &browser).await.is_empty() && token_audit(fixture.pool()).await.is_empty());
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_revoked_token_opens_nothing_and_another_admins_is_not_there(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let (id, secret) = made(&fixture, &browser, false).await;
    let (kept, other) = made(&fixture, &browser, false).await;
    let seeded = seed_admin(fixture.pool(), &fixture.clock, "alice").await;
    let alice = sign_in(&fixture.app, "alice", PASSWORD, &seeded.code_now(&fixture.clock)).await;
    assert!(list(&fixture, &alice).await.is_empty());
    for (who, id) in [(&alice, id.clone()), (&browser, Uuid::now_v7().to_string())] {
        assert_eq!(revoke(&fixture, who, &id).await.status, StatusCode::NOT_FOUND);
    }
    assert_eq!(read(&fixture.app, &secret, CURRENT).await.status, StatusCode::OK);

    assert_eq!(revoke(&fixture, &browser, &id).await.status, StatusCode::NO_CONTENT);
    assert_token_refused(&read(&fixture.app, &secret, CURRENT).await, "revoked");
    assert_eq!(read(&fixture.app, &other, CURRENT).await.status, StatusCode::OK);
    assert_eq!(list(&fixture, &browser).await[0]["id"], json!(kept));
    let last = token_audit(fixture.pool()).await.pop().unwrap();
    assert_eq!(last, ("api_token.revoked".into(), Some(id), json!({ "name": "Claude" })));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn disabling_or_resetting_the_admin_revokes_their_tokens(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let ada = || "ada".to_string();
    for how in ["disabled", "reset"] {
        let browser = fixture.sign_in().await;
        let (id, secret) = made(&fixture, &browser, true).await;
        let commands = if how == "disabled" {
            vec![
                (Command::DisableAdmin { username: ada() }, vec![]),
                (Command::EnableAdmin { username: ada() }, vec![]),
            ]
        } else {
            vec![(Command::ResetPassword { username: ada() }, smooth_enrolment(PASSWORD))]
        };
        for (command, answers) in commands {
            run_cli(fixture.pool(), &fixture.clock, command, "ada", answers).await.0.unwrap();
        }
        assert_token_refused(&read(&fixture.app, &secret, CURRENT).await, how);
        let last = token_audit(fixture.pool()).await.pop().unwrap();
        assert_eq!((last.0.as_str(), last.1), ("api_token.revoked", Some(id)), "{how}");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_last_use_is_kept_to_the_minute(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let (_, secret) = made(&fixture, &browser, false).await;
    let last_use = async || list(&fixture, &browser).await[0]["last_used_at"].clone();
    assert!(last_use().await.is_null());
    read(&fixture.app, &secret, CURRENT).await;
    let first = last_use().await;
    assert!(first.is_string());
    fixture.clock.advance(std::time::Duration::from_secs(59));
    read(&fixture.app, &secret, CURRENT).await;
    assert_eq!(last_use().await, first);
    fixture.clock.advance(std::time::Duration::from_secs(2));
    read(&fixture.app, &secret, CURRENT).await;
    assert_ne!(last_use().await, first);
}
