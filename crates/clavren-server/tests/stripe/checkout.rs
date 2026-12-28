/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:06.144775
+ Revised: 	2026/12/28 14:23:39.251040
*/

//! Opening Stripe's checkout page, and what the buyer gets when Stripe can't or mustn't open one.

use super::*;

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_purchase_opens_stripes_page_with_stripe_as_the_seller(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let reply = shop.buy(3).await;
    assert_eq!(reply.status, StatusCode::CREATED);
    assert_eq!(reply.body["checkout_url"], "https://checkout.stripe.com/c/pay/cs_test_1");

    let asked = shop.stripe.asked.lock().unwrap();
    let [(headers, form)] = asked.as_slice() else { panic!("asked {} times", asked.len()) };
    let purchase = reply.body["purchase"].as_str().unwrap();
    assert_eq!(headers["authorization"], format!("Bearer {SECRET_KEY}"));
    assert_eq!(headers["idempotency-key"], purchase);
    assert_eq!(headers["stripe-version"], clavren::payments::stripe::API_VERSION);
    let back = format!("https://licences.example.com/buy/status?purchase={purchase}");
    let expected = [
        ("mode", "payment"),
        ("managed_payments[enabled]", "true"),
        ("client_reference_id", purchase),
        ("payment_intent_data[metadata][purchase]", purchase),
        ("line_items[0][quantity]", "3"),
        ("line_items[0][price_data][currency]", "eur"),
        ("line_items[0][price_data][unit_amount]", "1999"),
        ("line_items[0][price_data][tax_behavior]", "inclusive"),
        ("line_items[0][price_data][product_data][name]", "Avalio Lite"),
        ("line_items[0][price_data][product_data][tax_code]", "txcd_10202000"),
        ("line_items[0][price_data][product_data][metadata][code]", PRODUCT),
        ("success_url", back.as_str()),
        ("cancel_url", back.as_str()),
    ];
    // exactly these: Managed Payments refuses a request with parameters it doesn't take
    let expected: HashMap<String, String> =
        expected.into_iter().map(|(name, value)| (name.into(), value.into())).collect();
    assert_eq!(form, &expected);
}

/// The buyer hears that payments are unavailable, and the purchase ends.
async fn opens_nothing(shop: &Shop) {
    let reply = shop.buy(1).await;
    assert_eq!((reply.status, reply.error()), (StatusCode::SERVICE_UNAVAILABLE, "payments_unavailable"));
    let open: i64 = sqlx::query_scalar("SELECT count(*) FROM purchases WHERE ended_at IS NULL")
        .fetch_one(shop.pool())
        .await
        .unwrap();
    assert_eq!(open, 0);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_page_without_stripe_as_the_seller_is_never_used(pool: PgPool) {
    let shop = Shop::new(pool).await;
    for managed in [json!(null), json!({ "enabled": false })] {
        let session = json!({ "id": "cs_1", "url": "https://checkout.stripe.com/x", "managed_payments": managed });
        shop.stripe.answers(StatusCode::OK, session);
        opens_nothing(&shop).await;
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_refusal_or_a_strange_answer_opens_nothing_and_leaks_nothing(pool: PgPool) {
    let (logs, _guard) = common::capture_logs();
    let shop = Shop::new(pool).await;
    let refusal = json!({ "error": { "type": "invalid_request_error", "message": "Invalid API Key provided" } });
    let answers = [
        (StatusCode::UNAUTHORIZED, refusal.to_string()),
        (StatusCode::BAD_GATEWAY, "<html>busy</html>".into()),
        (StatusCode::OK, "<html>busy</html>".into()),
        (StatusCode::OK, json!({ "id": "cs_1", "url": null, "managed_payments": { "enabled": true } }).to_string()),
    ];
    for (status, body) in answers {
        shop.stripe.answers(status, body);
        opens_nothing(&shop).await;
    }
    let logged = logs.text();
    assert!(logged.contains("HTTP 401 (check CLAVREN_STRIPE_SECRET_KEY): Invalid API Key provided"), "{logged}");
    assert!(logged.contains("HTTP 502: no reason given"), "{logged}");
    assert!(!logged.contains(SECRET_KEY) && !logged.contains(WEBHOOK_SECRET));
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_stripe_that_cant_be_reached_opens_nothing(pool: PgPool) {
    let mut shop = Shop::new(pool).await;
    let fixture = &mut shop.licensing.admin.fixture;
    let unreachable = stripe_settings("http://127.0.0.1:9");
    let payments = clavren::payments::Payments::from_settings(&unreachable.payments);
    fixture.app = common::test_app(fixture.state.clone().with_payments(payments), common::api::client());
    opens_nothing(&shop).await;
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_currency_stripe_counts_otherwise_isnt_sold(pool: PgPool) {
    let shop = Shop::new(pool).await;
    let path = format!("/api/admin/products/{}", shop.licensing.product_id);
    for currency in ["ISK", "MGA", "UGX"] {
        let price = json!({ "price": { "amount": 3000, "currency": currency } });
        assert!(shop.licensing.admin.call(Method::PATCH, &path, Some(price)).await.status.is_success());
        opens_nothing(&shop).await;
    }
    assert!(shop.stripe.asked.lock().unwrap().is_empty());
}
