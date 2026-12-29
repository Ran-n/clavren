/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.052656
+ Revised: 	2026/12/29 05:26:34.750742
*/

//! Signing in with a device's key: what is accepted, and that every refusal is one answer.

use axum::http::header;
use serde_json::json;
use uuid::Uuid;

use super::*;
use crate::common::admin::PASSWORD;
use crate::common::pairing::{HOST, PairedDevice, PrivateKey, challenge, open, paired};

async fn device(pool: PgPool) -> (Fixture, PairedDevice) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    (fixture, device)
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn both_kinds_of_key_sign_in_like_a_password(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    for key in [PrivateKey::es256(), PrivateKey::rs256()] {
        let device = paired(&fixture, &browser, key).await;
        let reply = device.try_sign_in(&fixture.app).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
        assert_eq!(reply.body.as_object().unwrap().len(), 3);
        assert_eq!(reply.body["admin"], json!({ "id": fixture.admin.id, "username": "ada" }));
        assert!(reply.body["expires_at"].is_string());
        let cookie = reply.headers[header::SET_COOKIE].to_str().unwrap();
        assert!(cookie.ends_with("; Path=/; Max-Age=43200; HttpOnly; SameSite=Strict; Secure"), "{cookie}");

        let session = Browser {
            cookie: reply.session_cookie().unwrap(),
            csrf: reply.body["csrf_token"].as_str().unwrap().to_string(),
        };
        let body = json!({ "name": "Avalio Lite", "code": format!("app-{}", device.key.algorithm()) });
        let made =
            Call::new(Method::POST, "/api/admin/products").signed_in(&session).json(body).send(&fixture.app).await;
        assert_eq!(made.status, StatusCode::CREATED, "full rights: {:?}", made.body);
        let metadata: Value =
            sqlx::query_scalar("SELECT metadata FROM audit_logs WHERE action = 'admin.login' ORDER BY id DESC LIMIT 1")
                .fetch_one(fixture.pool())
                .await
                .unwrap();
        assert_eq!(metadata, json!({ "device": device.id }));
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_signature_over_anything_else_is_refused(pool: PgPool) {
    let (fixture, device) = device(pool).await;
    let app = &fixture.app;
    let other = PrivateKey::es256();
    let rsa = PrivateKey::rs256();
    for what in ["a fake server", "another challenge", "another purpose", "another key", "another kind", "nothing"] {
        let given = device.challenge(app).await;
        let right = device.text(HOST, &given);
        let signature = match what {
            "a fake server" => device.key.sign(&device.text("licences.example.net", &given)),
            "another challenge" => device.key.sign(&device.text(HOST, "AAAA")),
            "another purpose" => device.key.sign(&right.replace("device-v1", "device-v2")),
            "another key" => other.sign(&right),
            "another kind" => rsa.sign(&right),
            _ => String::new(),
        };
        assert_refused(&open(app, &device.id, &given, &signature).await, "device_refused", what);
        fixture.clock.advance(5 * MINUTE); // under the limit
    }
    let audited = refusals(fixture.pool()).await;
    assert_eq!(audited, vec![(Some(device.id.clone()), "signature".to_string()); 6]);
}

/// The host is the server's own: a request that names another one changes nothing.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_challenge_works_once_for_two_minutes_and_for_its_device(pool: PgPool) {
    let (fixture, first) = device(pool).await;
    let app = &fixture.app;
    let browser = fixture.sign_in().await;
    let second = paired(&fixture, &browser, PrivateKey::es256()).await;

    let used = first.challenge(app).await;
    assert_eq!(first.answer(app, &used).await.status, StatusCode::OK);
    assert_refused(&first.answer(app, &used).await, "device_refused", "used");

    let burnt = first.challenge(app).await;
    assert_refused(&open(app, &first.id, &burnt, "AAAA").await, "device_refused", "a bad signature");
    assert_refused(&first.answer(app, &burnt).await, "device_refused", "spent by the bad signature");

    let others = second.challenge(app).await;
    assert_refused(&first.answer(app, &others).await, "device_refused", "another device's");
    assert_eq!(second.answer(app, &others).await.status, StatusCode::OK, "and the other can still use it");

    let late = first.challenge(app).await;
    fixture.clock.advance(2 * MINUTE);
    assert_refused(&first.answer(app, &late).await, "device_refused", "expired");
    let in_time = first.challenge(app).await;
    fixture.clock.advance(2 * MINUTE - Duration::from_secs(1));
    fixture.state.login_failures.clear("ip:198.51.100.10");
    assert_eq!(first.answer(app, &in_time).await.status, StatusCode::OK);
}

/// An unknown device gets a challenge like any other, stored like any other; only signing in with
/// it fails, with the same answer as everything else, and the made-up ID isn't recorded.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_unknown_device_gets_a_challenge_too(pool: PgPool) {
    let (fixture, device) = device(pool).await;
    let unknown = Uuid::now_v7().to_string();
    let (known, made_up) = (challenge(&fixture.app, &device.id).await, challenge(&fixture.app, &unknown).await);
    assert_eq!((known.status, made_up.status), (StatusCode::CREATED, StatusCode::CREATED));
    let fields = |reply: &Reply| reply.body.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(fields(&known), ["challenge", "expires_at"]);
    assert_eq!(fields(&known), fields(&made_up));
    assert_eq!(known.body["expires_at"], made_up.body["expires_at"]);
    let length = |reply: &Reply| reply.body["challenge"].as_str().unwrap().len();
    assert_eq!((length(&known), length(&made_up)), (43, 43));
    assert_eq!(count(fixture.pool(), "SELECT count(*) FROM admin_device_challenges").await, 2);

    let given = made_up.body["challenge"].as_str().unwrap();
    let text = device.text(HOST, given).replace(&device.id, &unknown);
    let refused = open(&fixture.app, &unknown, given, &device.key.sign(&text)).await;
    assert_refused(&refused, "device_refused", "unknown");
    let wrong = open(&fixture.app, &device.id, given, "AAAA").await;
    assert_eq!(refused.text, wrong.text, "one answer for every refusal");
    let recorded = refusals(fixture.pool()).await;
    assert_eq!(recorded[0], (None, "unknown_device".to_string()));
    assert_eq!(recorded[1], (Some(device.id), "challenge".to_string()));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn refused_sign_ins_count_towards_the_sign_in_limit_and_good_ones_dont(pool: PgPool) {
    let (fixture, device) = device(pool).await;
    for _ in 0..8 {
        device.sign_in(&fixture.app).await;
    }
    for _ in 0..5 {
        assert_refused(&open(&fixture.app, &device.id, "AAAA", "AAAA").await, "device_refused", "refused");
    }
    let reply = device.try_sign_in(&fixture.app).await;
    assert_eq!((reply.status, reply.error()), (StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    assert!(reply.headers.contains_key(header::RETRY_AFTER));
    let password = common::api::login(&fixture.app, "ada", PASSWORD, &fixture.code()).await;
    assert_eq!(password.status, StatusCode::TOO_MANY_REQUESTS);
}

/// Known and unknown devices use up the same allowance, so the limit doesn't tell them apart.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn challenges_have_a_limit_of_their_own(pool: PgPool) {
    let (fixture, device) = device(pool).await;
    for asked in 0..60 {
        let id = if asked % 2 == 0 { device.id.clone() } else { Uuid::now_v7().to_string() };
        assert_eq!(challenge(&fixture.app, &id).await.status, StatusCode::CREATED);
    }
    for id in [device.id.clone(), Uuid::now_v7().to_string()] {
        assert_eq!(challenge(&fixture.app, &id).await.status, StatusCode::TOO_MANY_REQUESTS);
    }
    fixture.clock.advance(60 * MINUTE);
    device.sign_in(&fixture.app).await;
}
