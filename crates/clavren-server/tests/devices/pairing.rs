/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.996234
+ Revised: 	2026/12/28 22:40:18.468009
*/

//! Invites and pairing: what making an invite asks for, that a code pairs one device once, and
//! which requests are refused without spending it.

use clavren::admin_cli::Command;
use serde_json::json;

use super::*;
use crate::common::admin::{PASSWORD, run_cli};
use crate::common::pairing::{PrivateKey, encode, invite, invite_code, pair, pair_body, paired};

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_invite_shows_its_code_address_and_qr_code_and_stores_only_a_hash(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let reply = invite(&fixture, &browser, PASSWORD, &fixture.code()).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    assert_eq!(reply.body.as_object().unwrap().len(), 4);
    assert_eq!(reply.body["address"], "https://licences.example.com");
    assert!(reply.body["qr_svg"].as_str().unwrap().contains("<svg"));
    let code = reply.body["code"].as_str().unwrap();
    assert_eq!(code.replace('-', "").len(), 26, "128 bits in Base32");

    let dump: String = sqlx::query_scalar("SELECT to_jsonb(i)::text FROM admin_device_invites i")
        .fetch_one(fixture.pool())
        .await
        .unwrap();
    assert!(!dump.contains(code) && !dump.contains(&code.replace('-', "")), "{dump}");
    assert_eq!(device_audit(fixture.pool()).await, [("device.invited".to_string(), None, json!({}))]);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_invite_asks_for_a_session_its_csrf_token_the_password_and_a_code(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let body = json!({ "password": PASSWORD, "code": fixture.code() });
    let path = "/api/admin/devices/invites";
    let reply = Call::new(Method::POST, path).json(body.clone()).send(&fixture.app).await;
    assert_refused(&reply, "unauthorized", "no session");
    let reply = Call::new(Method::POST, path).signed_in(&browser).csrf("").json(body).send(&fixture.app).await;
    assert_eq!((reply.status, reply.error()), (StatusCode::FORBIDDEN, "csrf_failed"));

    assert_refused(&invite(&fixture, &browser, "a guess", &fixture.code()).await, "invalid_credentials", "password");
    assert_refused(&invite(&fixture, &browser, PASSWORD, "000000").await, "invalid_credentials", "code");
    assert_eq!(count(fixture.pool(), "SELECT count(*) FROM admin_device_invites").await, 0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_code_pairs_one_device_however_it_is_typed(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let code = invite_code(&fixture, &browser).await;
    let typed = code.to_lowercase().replace('-', " ");
    let reply = pair(&fixture.app, pair_body(&typed, &PrivateKey::es256())).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    assert_eq!(reply.body["username"], "ada");
    let token = reply.body["alert_token"].as_str().unwrap();
    assert_eq!(token.len(), 43, "32 bytes in base64url");
    let dump: String =
        sqlx::query_scalar("SELECT to_jsonb(d)::text FROM admin_devices d").fetch_one(fixture.pool()).await.unwrap();
    assert!(!dump.contains(token), "{dump}");

    let again = pair(&fixture.app, pair_body(&code, &PrivateKey::es256())).await;
    assert_refused(&again, "invite_invalid", "used");
    let device = reply.body["device"].as_str().unwrap().to_string();
    let audited = device_audit(fixture.pool()).await;
    let pairing = ("device.paired".to_string(), Some(device), json!({ "name": "Pixel 7", "platform": "android" }));
    assert_eq!(audited[1], pairing);
    assert_eq!(refusals(fixture.pool()).await, [(None, "invite".to_string())]);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn wrong_expired_and_replaced_codes_get_one_answer(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let replaced = invite_code(&fixture, &browser).await;
    let expired = invite_code(&fixture, &browser).await;
    assert_eq!(count(fixture.pool(), "SELECT count(*) FROM admin_device_invites").await, 1, "one live invite");
    // the clock already moved 30 seconds on
    fixture.clock.advance(10 * MINUTE - Duration::from_secs(30));
    let key = PrivateKey::es256();
    let mut messages = Vec::new();
    for (what, code) in [
        ("not a code", "hello"),
        ("never made", "00000-00000-00000-00000-00000-0"),
        ("replaced", replaced.as_str()),
        ("expired", expired.as_str()),
    ] {
        let reply = pair(&fixture.app, pair_body(code, &key)).await;
        assert_refused(&reply, "invite_invalid", what);
        messages.push(reply.text);
    }
    messages.dedup();
    assert_eq!(messages.len(), 1, "{messages:?}");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_code_works_until_its_last_second(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let code = invite_code(&fixture, &browser).await;
    fixture.clock.advance(10 * MINUTE - Duration::from_secs(31));
    let reply = pair(&fixture.app, pair_body(&code, &PrivateKey::rs256())).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
}

/// A request that can't be right says so, spends neither the code nor an attempt, and the app can
/// send it again.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_malformed_request_is_refused_and_spends_nothing(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let code = invite_code(&fixture, &browser).await;
    let key = PrivateKey::es256();
    let big = encode(include_bytes!("../device_keys/rsa-3072.spki"));
    let small = encode(include_bytes!("../device_keys/rsa-1024.spki"));
    let curve = encode(include_bytes!("../device_keys/p384.spki"));
    let rsa = PrivateKey::rs256().public();
    for (what, field, value) in [
        ("an unknown algorithm", "algorithm", json!("ed25519")),
        ("the other algorithm", "algorithm", json!("rs256")),
        ("another kind of key", "public_key", json!(rsa)),
        ("a P-384 key", "public_key", json!(curve)),
        ("not base64url", "public_key", json!("!!")),
        ("an empty name", "name", json!("  ")),
        ("a long name", "name", json!("x".repeat(101))),
        ("a platform in words", "platform", json!("Android 16")),
        ("no code", "code", json!(null)),
    ] {
        let mut body = pair_body(&code, &key);
        body[field] = value;
        let reply = pair(&fixture.app, body).await;
        assert_eq!((reply.status, reply.error()), (StatusCode::BAD_REQUEST, "invalid_request"), "{what}");
    }
    for spki in [big, small] {
        let mut body = pair_body(&code, &PrivateKey::rs256());
        body["public_key"] = json!(spki);
        assert_eq!(pair(&fixture.app, body).await.error(), "invalid_request", "an RSA key of another size");
    }
    let reply = pair(&fixture.app, pair_body(&code, &key)).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
}

/// Guessing codes is limited with the password sign-in: one count for the address.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn wrong_codes_count_towards_the_sign_in_limit(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let code = invite_code(&fixture, &browser).await;
    let key = PrivateKey::es256();
    for _ in 0..5 {
        assert_refused(&pair(&fixture.app, pair_body("hello", &key)).await, "invite_invalid", "wrong");
    }
    let reply = pair(&fixture.app, pair_body(&code, &key)).await;
    assert_eq!((reply.status, reply.error()), (StatusCode::TOO_MANY_REQUESTS, "rate_limited"));
    let password = common::api::login(&fixture.app, "ada", PASSWORD, &fixture.code()).await;
    assert_eq!(password.status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_code_sent_twice_at_once_pairs_one_device(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let code = invite_code(&fixture, &browser).await;
    let (first, second) = tokio::join!(
        pair(&fixture.app, pair_body(&code, &PrivateKey::es256())),
        pair(&fixture.app, pair_body(&code, &PrivateKey::es256())),
    );
    let mut answers = [first.status, second.status];
    answers.sort();
    assert_eq!(answers, [StatusCode::CREATED, StatusCode::UNAUTHORIZED]);
    assert_eq!(count(fixture.pool(), "SELECT count(*) FROM admin_devices").await, 1);
}

/// A device can't bring in others: that takes the password, at a password sign-in.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_devices_session_changes_no_way_to_sign_in(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let session = device.sign_in(&fixture.app).await;
    let code = fixture.code();
    let both = json!({ "password": PASSWORD, "code": code });
    let new_password = json!({ "current_password": PASSWORD, "new_password": "another long password" });
    let authenticator = json!({ "password": PASSWORD, "secret": "A".repeat(32), "code": code });
    for (method, path, body) in [
        (Method::POST, "devices/invites", both.clone()),
        (Method::POST, "account/recovery-codes", both),
        (Method::POST, "account/password", new_password),
        (Method::POST, "account/totp/secret", json!({})),
        (Method::PUT, "account/totp", authenticator),
    ] {
        let path = format!("/api/admin/{path}");
        let reply = Call::new(method, &path).signed_in(&session).json(body).send(&fixture.app).await;
        assert_eq!((reply.status, reply.error()), (StatusCode::FORBIDDEN, "password_session_required"), "{path}");
    }
}

/// Regression: a reset that ended while the password was being checked left the invite behind.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_admin_disabled_meanwhile_gets_no_invite(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let mut disabling = fixture.pool().begin().await.unwrap();
    sqlx::query("UPDATE admin_users SET disabled_at = now()").execute(&mut *disabling).await.unwrap();
    let code = fixture.code();
    let disable = async {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await; // the invite waits for the row by now
        disabling.commit().await.unwrap();
    };
    let (reply, ()) = tokio::join!(invite(&fixture, &browser, PASSWORD, &code), disable);
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{:?}", reply.body);
    assert_eq!(count(fixture.pool(), "SELECT count(*) FROM admin_device_invites").await, 0);
}

/// Disabling or resetting an admin takes their open invite too, so nothing pairs afterwards.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_disabled_admins_invite_pairs_nothing(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let code = invite_code(&fixture, &browser).await;
    for command in [Command::DisableAdmin { username: "ada".into() }, Command::EnableAdmin { username: "ada".into() }] {
        run_cli(fixture.pool(), &fixture.clock, command, "ada", vec![]).await.0.unwrap();
        let reply = pair(&fixture.app, pair_body(&code, &PrivateKey::es256())).await;
        assert_refused(&reply, "invite_invalid", "disabled, then enabled again");
    }
}
