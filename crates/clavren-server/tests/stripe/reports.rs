/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:06.266479
+ Revised: 	2026/12/28 14:23:39.292594
*/

//! What Stripe reports: a payment issues the keys, whenever it comes; refunds and lost disputes
//! revoke them; anything unsigned is refused, and anything that isn't Clavren's is let through.

use super::*;

fn charge(purchase: Uuid, amount: i64, refunded: i64) -> Value {
    json!({ "id": "ch_1", "object": "charge", "payment_intent": payment_of(purchase), "amount": amount,
        "amount_refunded": refunded, "currency": "eur", "metadata": { "purchase": purchase } })
}

fn dispute(purchase: Uuid, status: &str) -> Value {
    json!({ "id": "du_1", "object": "dispute", "charge": "ch_1", "payment_intent": payment_of(purchase),
        "status": status, "metadata": {} })
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_paid_checkout_issues_the_keys_once(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let (purchase, secret) = shop.bought(2).await;
    assert_eq!(shop.status(&secret).await["status"], "pending");
    for _ in 0..2 {
        assert_eq!(shop.pay(purchase).await, StatusCode::OK);
    }
    let status = shop.status(&secret).await;
    assert_eq!((status["status"].as_str(), status["keys"].as_array().unwrap().len()), (Some("paid"), 2));
    let customers: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT name, email FROM customers").fetch_all(shop.pool()).await.unwrap();
    assert_eq!(customers, [("Ana Pérez".to_string(), Some("ana@example.com".to_string()))]);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_slow_payment_issues_the_keys_when_the_money_is_in(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let (purchase, secret) = shop.bought(1).await;
    let completed = shop.report("checkout.session.completed", session(purchase, "unpaid")).await;
    assert_eq!(completed, (StatusCode::OK, json!({ "received": true })));
    assert_eq!(shop.status(&secret).await["status"], "pending");
    shop.report("checkout.session.async_payment_succeeded", session(purchase, "paid")).await;
    assert_eq!(shop.status(&secret).await["status"], "paid");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_expired_checkout_or_a_failed_payment_ends_the_purchase(pool: PgPool) {
    let shop = Shop::new(pool).await;
    for kind in ["checkout.session.expired", "checkout.session.async_payment_failed"] {
        let (purchase, secret) = shop.bought(1).await;
        assert_eq!(shop.report(kind, session(purchase, "unpaid")).await.0, StatusCode::OK);
        assert_eq!(shop.status(&secret).await["status"], "ended", "{kind}");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn only_a_full_refund_revokes_the_keys(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let (purchase, secret) = shop.bought(2).await;
    shop.pay(purchase).await;
    // paid in another currency: 43.21 for the 39.98 euros, all but a cent of it refunded
    assert_eq!(shop.report("charge.refunded", charge(purchase, 4321, 4320)).await.0, StatusCode::OK);
    assert_eq!(shop.status(&secret).await["status"], "paid");
    let refunded: i64 =
        sqlx::query_scalar("SELECT refunded_amount FROM purchases").fetch_one(shop.pool()).await.unwrap();
    assert_eq!(refunded, 3997);
    assert_eq!(shop.report("charge.refunded", charge(purchase, 4321, 4321)).await.0, StatusCode::OK);
    assert_eq!(shop.status(&secret).await["status"], "refunded");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_refund_reported_before_its_payment_is_sent_again(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let (purchase, secret) = shop.bought(1).await;
    let (status, body) = shop.report("charge.refunded", charge(purchase, PRICE, PRICE)).await;
    assert_eq!((status, body["error"].as_str()), (StatusCode::CONFLICT, Some("purchase_not_paid")));
    shop.pay(purchase).await;
    assert_eq!(shop.report("charge.refunded", charge(purchase, PRICE, PRICE)).await.0, StatusCode::OK);
    assert_eq!(shop.status(&secret).await["status"], "refunded");
}

/// Seen in Stripe's sandbox: the dispute came five seconds before the payment.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_dispute_reported_before_its_payment_is_sent_again(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let (purchase, secret) = shop.bought(1).await;
    let (status, body) = shop.report("charge.dispute.created", dispute(purchase, "needs_response")).await;
    assert_eq!((status, body["error"].as_str()), (StatusCode::CONFLICT, Some("purchase_not_paid")));
    shop.pay(purchase).await;
    assert_eq!(shop.report("charge.dispute.created", dispute(purchase, "needs_response")).await.0, StatusCode::OK);
    let open: bool =
        sqlx::query_scalar("SELECT disputed_at IS NOT NULL FROM purchases").fetch_one(shop.pool()).await.unwrap();
    assert_eq!((open, shop.status(&secret).await["status"].as_str()), (true, Some("paid")));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_dispute_of_a_payment_that_isnt_clavrens_is_taken_after_an_hour(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let stranger = dispute(Uuid::now_v7(), "lost");
    let now = shop.licensing.now().timestamp();
    for (age, expected) in [(3_599, StatusCode::CONFLICT), (3_600, StatusCode::OK)] {
        let answer = shop.report_of("charge.dispute.closed", stranger.clone(), now - age).await;
        assert_eq!(answer.0, expected, "{age} seconds old");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn only_a_lost_dispute_revokes_the_keys(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let (purchase, secret) = shop.bought(1).await;
    shop.pay(purchase).await;
    let steps = [
        ("charge.dispute.created", "warning_needs_response", false, "paid"),
        ("charge.dispute.updated", "needs_response", true, "paid"),
        ("charge.dispute.updated", "under_review", true, "paid"),
        ("charge.dispute.closed", "won", false, "paid"),
        ("charge.dispute.created", "needs_response", true, "paid"),
        ("charge.dispute.closed", "lost", true, "refunded"),
    ];
    let mut at = shop.licensing.now().timestamp() - 60;
    for (kind, status, disputed, expected) in steps {
        at += 1;
        assert_eq!(shop.report_of(kind, dispute(purchase, status), at).await.0, StatusCode::OK);
        let open: bool =
            sqlx::query_scalar("SELECT disputed_at IS NOT NULL FROM purchases").fetch_one(shop.pool()).await.unwrap();
        assert_eq!((open, shop.status(&secret).await["status"].as_str()), (disputed, Some(expected)), "{status}");
    }
}

/// Regression: an update Stripe sent again after the dispute was won opened it again, for good.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_update_from_before_a_dispute_was_won_doesnt_open_it_again(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let (purchase, _) = shop.bought(1).await;
    shop.pay(purchase).await;
    let now = shop.licensing.now().timestamp();
    let steps = [
        ("needs_response", now - 90, true),
        ("won", now - 30, false),
        ("under_review", now - 60, false),
        ("needs_response", now, true), // another dispute
    ];
    for (status, at, disputed) in steps {
        assert_eq!(shop.report_of("charge.dispute.updated", dispute(purchase, status), at).await.0, StatusCode::OK);
        let open: bool =
            sqlx::query_scalar("SELECT disputed_at IS NOT NULL FROM purchases").fetch_one(shop.pool()).await.unwrap();
        assert_eq!(open, disputed, "{status}");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn reports_that_arent_clavrens_are_taken_and_change_nothing(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let (_, secret) = shop.bought(1).await;
    let stranger = Uuid::now_v7();
    let mut nameless = session(stranger, "paid");
    nameless["client_reference_id"] = json!("order-7");
    let mut unnamed_charge = charge(stranger, PRICE, PRICE);
    unnamed_charge["metadata"] = json!({});
    let mut old_charge = charge(stranger, PRICE, PRICE);
    old_charge["payment_intent"] = Value::Null;
    let reports = [
        ("checkout.session.completed", session(stranger, "paid")),
        ("checkout.session.completed", nameless),
        ("checkout.session.expired", session(stranger, "unpaid")),
        ("charge.refunded", charge(stranger, PRICE, PRICE)),
        ("charge.refunded", unnamed_charge),
        ("charge.refunded", old_charge),
        ("customer.created", json!({ "id": "cus_1" })),
    ];
    for (kind, object) in reports {
        assert_eq!(shop.report(kind, object).await, (StatusCode::OK, json!({ "received": true })), "{kind}");
    }
    assert_eq!(shop.status(&secret).await["status"], "pending");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_unsigned_old_or_unreadable_report_is_refused_and_never_logged(pool: PgPool) {
    let (logs, _guard) = common::capture_logs();
    let shop = Shop::new(pool).await;
    let (purchase, secret) = shop.bought(1).await;
    let now = shop.licensing.now().timestamp();
    let paid = |at: i64| {
        json!({ "type": "checkout.session.completed", "created": at, "data": { "object": session(purchase, "paid") } })
            .to_string()
    };
    let refused = [
        (paid(now), String::new()),
        (paid(now), format!("t={now},v1={}", "0".repeat(64))),
        (paid(now), format!("t={},v1={}", now - 301, sign(&format!("{}.{}", now - 301, paid(now))))),
        ("not json".into(), format!("t={now},v1={}", sign(&format!("{now}.not json")))),
        ("x".repeat(300 * 1024), String::new()),
    ];
    for (body, signature) in refused {
        let (status, answer) = shop.deliver(body, &signature).await;
        assert_eq!((status, answer["error"].as_str()), (StatusCode::BAD_REQUEST, Some("invalid_request")));
    }
    let broken = shop.report("checkout.session.completed", json!({ "id": 7 })).await;
    assert_eq!(broken.0, StatusCode::BAD_REQUEST);
    assert_eq!(shop.status(&secret).await["status"], "pending");
    let logged = logs.text();
    assert!(!logged.contains("ana@example.com") && !logged.contains(WEBHOOK_SECRET), "{logged}");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn without_stripes_keys_there_is_nothing_at_its_address(pool: PgPool) {
    let licensing = Licensing::new(pool).await;
    let call = Call::new(Method::POST, "/api/v1/payments/stripe").json(json!({}));
    assert_eq!(call.send(licensing.app()).await.status, StatusCode::NOT_FOUND);
}
