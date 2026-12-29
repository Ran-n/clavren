/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.024132
+ Revised: 	2026/12/29 05:26:34.721396
*/

//! A device's sessions: how long they last beside a password's, and that they end with the device.

use clavren::admin_cli::Command;
use clavren::maintenance;
use serde_json::json;

use super::*;
use crate::common::admin::{PASSWORD, run_cli, smooth_enrolment};
use crate::common::pairing::{PrivateKey, invite_code, paired};

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_devices_session_ends_after_15_minutes_unused_and_a_passwords_goes_on(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let session = device.sign_in(&fixture.app).await;
    fixture.clock.advance(15 * MINUTE - Duration::from_secs(1));
    assert_eq!(whoami(&fixture, &session).await, StatusCode::OK);
    fixture.clock.advance(15 * MINUTE);
    assert_eq!(whoami(&fixture, &session).await, StatusCode::UNAUTHORIZED);
    assert_eq!(whoami(&fixture, &browser).await, StatusCode::OK);

    let cleaned = maintenance::run_once(&fixture.state).await.unwrap();
    assert_eq!(cleaned.sessions, 1, "only the device's, by its own idle time");
    assert_eq!(whoami(&fixture, &browser).await, StatusCode::OK);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn use_keeps_a_devices_session_for_12_hours_at_most(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let session = device.sign_in(&fixture.app).await;
    for visit in 1..72 {
        fixture.clock.advance(10 * MINUTE);
        assert_eq!(whoami(&fixture, &session).await, StatusCode::OK, "visit {visit}");
    }
    fixture.clock.advance(10 * MINUTE);
    assert_eq!(whoami(&fixture, &session).await, StatusCode::UNAUTHORIZED);
}

/// Removed, disabled or reset: the sessions, the key and the alert token stop working at once.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn everything_of_a_device_ends_with_it(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    for how in ["removed", "disabled", "reset"] {
        // a reset gives other credentials, so it comes last
        let browser = fixture.sign_in().await;
        let device = paired(&fixture, &browser, PrivateKey::es256()).await;
        let session = device.sign_in(&fixture.app).await;
        let given = device.challenge(&fixture.app).await;
        let ada = || "ada".to_string();
        match how {
            "removed" => {
                let path = format!("/api/admin/devices/{}", device.id);
                let reply = Call::new(Method::DELETE, &path).signed_in(&browser).send(&fixture.app).await;
                assert_eq!(reply.status, StatusCode::NO_CONTENT);
            }
            "disabled" => {
                for command in [Command::DisableAdmin { username: ada() }, Command::EnableAdmin { username: ada() }] {
                    run_cli(fixture.pool(), &fixture.clock, command, "ada", vec![]).await.0.unwrap();
                }
            }
            _ => {
                let command = Command::ResetPassword { username: ada() };
                run_cli(fixture.pool(), &fixture.clock, command, "ada", smooth_enrolment(PASSWORD)).await.0.unwrap();
            }
        }
        assert_eq!(whoami(&fixture, &session).await, StatusCode::UNAUTHORIZED, "{how}");
        assert_refused(&device.answer(&fixture.app, &given).await, "device_refused", how);
        let alerts = Call::new(Method::GET, "/api/admin/devices/alerts").bearer(&device.alert_token);
        assert_refused(&alerts.send(&fixture.app).await, "device_refused", how);
        let mut removed =
            device_audit(fixture.pool()).await.into_iter().filter(|(action, _, _)| action == "device.removed");
        assert_eq!(removed.next_back().unwrap().1.as_deref(), Some(device.id.as_str()), "{how}");
    }
}

/// Signing out everywhere else, or a new password, ends the sessions and keeps the device.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_new_password_ends_the_sessions_and_keeps_the_device(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let session = device.sign_in(&fixture.app).await;
    let body = json!({ "current_password": PASSWORD, "new_password": "an even better passphrase" });
    let path = "/api/admin/account/password";
    let reply = Call::new(Method::POST, path).signed_in(&browser).json(body).send(&fixture.app).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{:?}", reply.body);
    assert_eq!(whoami(&fixture, &session).await, StatusCode::UNAUTHORIZED);
    assert_eq!(whoami(&fixture, &device.sign_in(&fixture.app).await).await, StatusCode::OK);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn invites_and_challenges_nobody_used_are_cleaned_up(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    invite_code(&fixture, &browser).await;
    device.challenge(&fixture.app).await;
    fixture.clock.advance(3 * MINUTE);
    assert_eq!(maintenance::run_once(&fixture.state).await.unwrap().device_codes, 1, "the challenge");
    fixture.clock.advance(7 * MINUTE);
    device.challenge(&fixture.app).await;
    assert_eq!(maintenance::run_once(&fixture.state).await.unwrap().device_codes, 1, "the invite");
    assert_eq!(count(fixture.pool(), "SELECT count(*) FROM admin_device_challenges").await, 1, "still good");
}
