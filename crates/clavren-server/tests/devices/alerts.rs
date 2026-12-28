/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.910091
+ Revised: 	2026/12/29 00:30:06.961374
*/

//! The alerts: what they count, and that their token and an admin's session never stand in for each
//! other.

use axum::http::header;
use clavren::customers::Buyer;
use clavren::purchases::{self, DisputeOutcome, Paid};
use serde_json::json;

use super::*;
use crate::common::capture_logs;
use crate::common::pairing::{HOST, PairedDevice, PrivateKey, invite_code, open, paired, paired_with};
use crate::common::paying::{PROVIDER, Selling};

const PATH: &str = "/api/admin/devices/alerts";

async fn selling_with_device(pool: PgPool) -> (Selling, PairedDevice) {
    let selling = Selling::new(pool).await;
    let admin = &selling.licensing.admin;
    let device = paired(&admin.fixture, &admin.browser, PrivateKey::es256()).await;
    (selling, device)
}

async fn read(fixture: &Fixture, device: &PairedDevice) -> Value {
    let reply = Call::new(Method::GET, PATH).bearer(&device.alert_token).send(&fixture.app).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    reply.body
}

/// A purchase the provider reports paid now.
async fn sale(selling: &Selling) -> uuid::Uuid {
    let purchase = selling.start(1).await;
    let paid = Paid {
        purchase,
        provider: PROVIDER,
        payment_ref: format!("pi_{}", purchase.simple()),
        buyer: Buyer { name: "Ana Pérez".into(), email: "ana@example.com".into() },
        paid_at: selling.licensing.now(),
    };
    purchases::fulfil(&selling.licensing.admin.fixture.state, paid).await.unwrap();
    purchase
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn with_nothing_waiting_every_count_is_0_and_every_time_null(pool: PgPool) {
    let (selling, device) = selling_with_device(pool).await;
    sqlx::query("INSERT INTO backup_runs (finished_at, archive_name, size_bytes) VALUES ($1, 'a.tar', 1)")
        .bind(selling.licensing.now())
        .execute(selling.pool())
        .await
        .unwrap();
    let expected = json!({
        "pending_applications": 0, "newest_application_at": null,
        "paid_purchases_24h": 0, "newest_paid_at": null,
        "open_disputes": 0, "newest_dispute_at": null,
        "backup_overdue": false, "new_version": null,
    });
    assert_eq!(read(&selling.licensing.admin.fixture, &device).await, expected);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_alerts_count_what_waits_and_give_the_newest_time(pool: PgPool) {
    let (selling, device) = selling_with_device(pool).await;
    let fixture = &selling.licensing.admin.fixture;
    selling.edit_product(json!({ "accepts_applications": true })).await;
    let apply = json!({ "product": "avalio-lite", "name": "Ana López", "email": "ana@example.com" });
    let applied = Call::new(Method::POST, "/api/v1/applications").json(apply).send(&fixture.app).await;
    assert_eq!(applied.status, StatusCode::CREATED, "{:?}", applied.body);
    let (applied_at, first) = (selling.licensing.now(), sale(&selling).await);
    fixture.clock.advance(MINUTE);
    let second_at = selling.licensing.now();
    let second = sale(&selling).await;
    selling.dispute(first, DisputeOutcome::Opened).await.unwrap();
    selling.dispute(second, DisputeOutcome::Opened).await.unwrap();
    selling.dispute(second, DisputeOutcome::Lost).await.unwrap();

    let alerts = read(fixture, &device).await;
    assert_eq!((&alerts["pending_applications"], &alerts["newest_application_at"]), (&json!(1), &json!(applied_at)));
    assert_eq!((&alerts["paid_purchases_24h"], &alerts["newest_paid_at"]), (&json!(2), &json!(second_at)));
    assert_eq!((&alerts["open_disputes"], &alerts["newest_dispute_at"]), (&json!(1), &json!(second_at)));
    assert_eq!(alerts["backup_overdue"], true, "there is no backup at all");
    assert!(!alerts.to_string().contains("Ana"), "never a name");

    let id = applied.body["application"].as_str().unwrap();
    selling.licensing.admin_post(&format!("/api/admin/applications/{id}/reject"), json!({})).await;
    fixture.clock.advance(24 * 60 * MINUTE);
    let alerts = read(fixture, &device).await;
    assert_eq!((&alerts["pending_applications"], &alerts["newest_application_at"]), (&json!(0), &json!(null)));
    assert_eq!((&alerts["paid_purchases_24h"], &alerts["newest_paid_at"]), (&json!(0), &json!(null)), "a day later");
    assert_eq!(alerts["open_disputes"], 1, "until it is won or lost");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_newer_release_is_named_and_an_unreadable_check_hides_nothing_else(pool: PgPool) {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = common::test_settings();
    settings.updates.dir = folder.path().to_path_buf();
    settings.updates.status = folder.path().join("status.json");
    settings.updates.installer = folder.path().join("clavren-update.sh");
    let fixture = Fixture::with_settings(pool, settings).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let latest = json!({
        "checked_at": "2027-01-15T08:00:00Z", "version": "999.0.0", "release_url": null, "published_at": null,
        "installable": false, "backup_drive_mounted": false, "error": null,
    });
    std::fs::write(folder.path().join("latest.json"), latest.to_string()).unwrap();
    assert_eq!(read(&fixture, &device).await["new_version"], "999.0.0");

    std::fs::write(folder.path().join("latest.json"), "{ not json").unwrap();
    let (logs, _guard) = capture_logs();
    let alerts = read(&fixture, &device).await;
    assert_eq!((&alerts["new_version"], &alerts["backup_overdue"]), (&json!(null), &json!(true)));
    assert!(logs.text().contains("latest.json"), "{}", logs.text());
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_alert_token_opens_the_alerts_and_nothing_else(pool: PgPool) {
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let device = paired(&fixture, &browser, PrivateKey::es256()).await;
    let token = device.alert_token.as_str();
    for (path, code) in [
        ("/api/admin/session", "unauthorized"),
        ("/api/admin/devices", "unauthorized"),
        // these take API tokens, which this isn't
        ("/api/admin/overview", "token_refused"),
        ("/api/admin/licences", "token_refused"),
    ] {
        let as_bearer = Call::new(Method::GET, path).bearer(token).send(&fixture.app).await;
        assert_refused(&as_bearer, code, path);
        let as_cookie = Browser { cookie: token.to_string(), csrf: String::new() };
        let reply = Call::new(Method::GET, path).signed_in(&as_cookie).send(&fixture.app).await;
        assert_refused(&reply, "unauthorized", path);
    }

    let session = device.sign_in(&fixture.app).await;
    for signed_in in [&browser, &session] {
        let by_cookie = Call::new(Method::GET, PATH).signed_in(signed_in).send(&fixture.app).await;
        assert_refused(&by_cookie, "device_refused", "a session's cookie");
        let by_bearer = Call::new(Method::GET, PATH).bearer(&signed_in.cookie).send(&fixture.app).await;
        assert_refused(&by_bearer, "device_refused", "a session's token");
    }
    assert_refused(&Call::new(Method::GET, PATH).bearer("").send(&fixture.app).await, "device_refused", "empty");
    assert_eq!(
        read(&fixture, &device).await["pending_applications"],
        0,
        "refusals don't count towards the sign-in limit"
    );
}

/// The tokens, codes, challenges and signatures never reach the log.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn no_secret_is_logged(pool: PgPool) {
    let (logs, _guard) = capture_logs();
    let fixture = Fixture::new(pool).await;
    let browser = fixture.sign_in().await;
    let code = invite_code(&fixture, &browser).await;
    let device = paired_with(&fixture.app, &code, PrivateKey::es256()).await;
    let challenge = device.challenge(&fixture.app).await;
    let signature = device.key.sign(&device.text(HOST, &challenge));
    let reply = open(&fixture.app, &device.id, &challenge, &signature).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let (cookie, csrf) = (reply.session_cookie().unwrap(), reply.body["csrf_token"].as_str().unwrap());
    read(&fixture, &device).await;
    let text = logs.text();
    assert!(text.contains("device paired") && text.contains("signed in with a device"), "{text}");
    // sqlx's own trace lines name statements, never their values
    for secret in [&device.alert_token, &cookie, csrf, &code, &challenge, &signature] {
        assert!(!text.contains(secret));
    }
}
