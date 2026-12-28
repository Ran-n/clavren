/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 19:43:36.580530
+ Revised: 	2026/12/28 22:41:22.382870
*/

//! A signed-in admin changing their own password, recovery codes and authenticator app.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

#[path = "../common/mod.rs"]
mod common;
mod second_factor;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use clavren::admin_auth::totp;
use clavren::clock::Clock;
use common::admin::PASSWORD;
use common::api::{Browser, Call, Fixture, Reply, login};
use serde_json::{Value, json};
use sqlx::PgPool;

const NEW_PASSWORD: &str = "an even better passphrase";

async fn post(fixture: &Fixture, browser: &Browser, path: &str, body: Value) -> Reply {
    Call::new(Method::POST, path).signed_in(browser).json(body).send(&fixture.app).await
}

async fn change_password(fixture: &Fixture, browser: &Browser, current: &str, new: &str) -> Reply {
    post(fixture, browser, "/api/admin/account/password", json!({ "current_password": current, "new_password": new }))
        .await
}

async fn audited(fixture: &Fixture, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = $1")
        .bind(action)
        .fetch_one(fixture.pool())
        .await
        .unwrap()
}

async fn whoami(fixture: &Fixture, browser: &Browser) -> StatusCode {
    Call::new(Method::GET, "/api/admin/session").signed_in(browser).send(&fixture.app).await.status
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_new_password_replaces_the_old_and_signs_out_other_sessions(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let laptop = fixture.sign_in().await;
    let phone = fixture.sign_in().await;

    let reply = change_password(&fixture, &laptop, PASSWORD, NEW_PASSWORD).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{:?}", reply.body);
    assert_eq!(whoami(&fixture, &laptop).await, StatusCode::OK);
    assert_eq!(whoami(&fixture, &phone).await, StatusCode::UNAUTHORIZED);

    assert_eq!(login(&fixture.app, "ada", PASSWORD, &fixture.code()).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(login(&fixture.app, "ada", NEW_PASSWORD, &fixture.code()).await.status, StatusCode::OK);
    assert_eq!(audited(&fixture, "admin.password_changed").await, 1);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_weak_new_password_is_refused_and_nothing_changes(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let reply = change_password(&fixture, &browser, PASSWORD, "too short").await;
    assert_eq!((reply.status, reply.error()), (StatusCode::UNPROCESSABLE_ENTITY, "weak_password"));
    assert_eq!(login(&fixture.app, "ada", PASSWORD, &fixture.code()).await.status, StatusCode::OK);
}

/// A stolen session must not become a way to guess the password: wrong guesses count towards
/// the same limit as failed logins.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn wrong_current_passwords_count_towards_the_login_limit(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    for _ in 0..5 {
        let reply = change_password(&fixture, &browser, "a guessed password", NEW_PASSWORD).await;
        assert_eq!((reply.status, reply.error()), (StatusCode::UNAUTHORIZED, "invalid_credentials"));
    }
    let reply = change_password(&fixture, &browser, PASSWORD, NEW_PASSWORD).await;
    assert_eq!(reply.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(login(&fixture.app, "ada", PASSWORD, &fixture.code()).await.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(whoami(&fixture, &browser).await, StatusCode::OK, "the session itself stays valid");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn account_changes_need_the_csrf_token(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let body = json!({ "current_password": PASSWORD, "new_password": NEW_PASSWORD });
    let reply = Call::new(Method::POST, "/api/admin/account/password")
        .signed_in(&browser)
        .csrf("")
        .json(body)
        .send(&fixture.app)
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    let reply =
        Call::new(Method::POST, "/api/admin/account/totp/secret").signed_in(&browser).csrf("").send(&fixture.app).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}

/// Regression: a reset or disable that ended while the password was being checked was outlived.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_admin_disabled_meanwhile_gets_nothing(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    fixture.clock.advance(Duration::from_secs(30));
    let code = fixture.code();
    let mut disabling = fixture.pool().begin().await.unwrap();
    sqlx::query("UPDATE admin_users SET disabled_at = now()").execute(&mut *disabling).await.unwrap();
    let disable = async {
        tokio::time::sleep(Duration::from_secs(1)).await; // both wait for the row by now
        disabling.commit().await.unwrap();
    };
    let (changed, signed_in, ()) = tokio::join!(
        change_password(&fixture, &browser, PASSWORD, NEW_PASSWORD),
        login(&fixture.app, "ada", PASSWORD, &code),
        disable
    );
    assert_eq!((changed.status, signed_in.status), (StatusCode::UNAUTHORIZED, StatusCode::UNAUTHORIZED));
    let sessions = "SELECT count(*) FROM admin_sessions";
    assert_eq!(sqlx::query_scalar::<_, i64>(sessions).fetch_one(fixture.pool()).await.unwrap(), 1);
    assert_eq!(audited(&fixture, "admin.password_changed").await, 0);
}
