/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.863098
+ Revised: 	2026/12/29 00:48:09.247113
*/

//! What a token sees: everything but personal data, and that too when it was made to.

use super::*;
use crate::common::applying::Applying;
use crate::common::device::Device;
use crate::common::licensing::PRODUCT;

/// What only a token made for personal data may see, wherever it is.
const PERSONAL: [&str; 6] = ["López", "ana@example.com", "Dear seller", "Ana's PC", "Ana asked twice", "Ana got two"];

/// A server with Ana everywhere she can be: as a customer, an applicant, in the notes, in a
/// revocation's and a rejection's reason, and in her computer's name. Returns the paths that read it.
async fn with_ana(applying: &Applying) -> Vec<String> {
    let licensing = &applying.licensing;
    let ana = json!({ "name": "Ana López", "email": "ana@example.com" });
    let (licence, key) = licensing.issue(json!({ "customer": ana, "internal_notes": "Ana's PC is slow" })).await;
    let mut device = Device::new(1);
    device.name = "Ana's PC".into();
    assert_eq!(device.activate(licensing.app(), PRODUCT, &key).await.status, StatusCode::CREATED);
    let (revoked, _) = licensing.issue(json!({})).await;
    let path = format!("/api/admin/licences/{revoked}/revoke");
    assert_eq!(licensing.admin_post(&path, json!({ "reason": "Ana got two" })).await.status, StatusCode::OK);
    let (approved, _) = applying.applied(json!({ "message": "Dear seller" })).await;
    let customer = licensing.licence(&licence).await["customer"].clone();
    let approval = applying.approve(&approved, json!({ "customer": customer, "internal_notes": "Ana's PC" })).await;
    assert_eq!(approval.status, StatusCode::OK, "{:?}", approval.body);
    let (rejected, _) = applying.applied(json!({})).await;
    assert_eq!(applying.reject(&rejected, json!({ "reason": "Ana asked twice" })).await.status, StatusCode::OK);
    sqlx::query(
        "INSERT INTO purchases (id, product_id, customer_id, quantity, unit_amount, currency, method, provider, secret_hash, payment_ref, created_at, paid_at)
         VALUES (gen_random_uuid(), $1::uuid, $2::uuid, 1, 1999, 'EUR', 'card', 'fake', decode(repeat('01', 32), 'hex'), 'pi_1', now(), now())",
    )
    .bind(&licensing.product_id)
    .bind(customer.as_str())
    .execute(applying.admin().pool())
    .await
    .unwrap();
    let licence_fields = "expand=product,active_activation";
    let nested = "expand=licence.product,licence.active_activation";
    vec![
        "/api/admin/overview".into(),
        "/api/admin/products".into(),
        format!("/api/admin/products/{}", licensing.product_id),
        format!("/api/admin/licences?{licence_fields}"),
        format!("/api/admin/licences/{licence}?{licence_fields}"),
        format!("/api/admin/licences/{revoked}"),
        format!("/api/admin/activations?{nested}"),
        format!("/api/admin/applications?{nested}"),
        format!("/api/admin/applications/{approved}?{nested}"),
        format!("/api/admin/applications/{rejected}"),
        "/api/admin/purchases?expand=product".into(),
    ]
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn personal_data_shows_only_to_a_token_made_for_it(pool: PgPool) {
    let applying = Applying::new(pool).await;
    let paths = with_ana(&applying).await;
    let (fixture, browser) = (&applying.admin().fixture, &applying.admin().browser);
    let (_, plain) = made(fixture, browser, false).await;
    let (_, trusted) = made(fixture, browser, true).await;

    let mut seen = String::new();
    for path in &paths {
        let reply = read(&fixture.app, &plain, path).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}: {:?}", reply.body);
        assert_ne!(reply.body["data"], json!([]), "{path} is empty, so it proves nothing");
        for personal in PERSONAL {
            assert!(!reply.text.contains(personal), "{path} shows {personal}");
        }
        let full = read(&fixture.app, &trusted, path).await;
        assert_eq!(full.body, applying.admin().get(path).await.body, "{path}: as the admin sees it");
        seen.push_str(&full.text);
    }
    seen.push_str(&read(&fixture.app, &trusted, "/api/admin/customers").await.text);
    for personal in PERSONAL {
        assert!(seen.contains(personal), "{personal} is nowhere, so the test proves nothing");
    }
    let licences = read(&fixture.app, &plain, "/api/admin/licences?expand=active_activation").await.body;
    let in_use = licences["data"].as_array().unwrap().iter().find(|licence| licence["state"] == "redeemed").unwrap();
    assert!(in_use["customer"].is_string() && in_use["internal_notes"].is_null());
    assert_eq!(in_use["active_activation"]["platform"], "windows-x86_64");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn without_personal_data_nobody_can_be_searched_for_or_expanded(pool: PgPool) {
    let applying = Applying::new(pool).await;
    let (fixture, browser) = (&applying.admin().fixture, &applying.admin().browser);
    let (_, plain) = made(fixture, browser, false).await;
    let (_, trusted) = made(fixture, browser, true).await;
    for path in [
        "/api/admin/customers",
        "/api/admin/customers/01900000-0000-7000-8000-000000000001",
        "/api/admin/licences?q=ana",
        "/api/admin/licences?not_q=ana",
        "/api/admin/licences?expand=customer",
        "/api/admin/licences/01900000-0000-7000-8000-000000000001?expand=customer",
        "/api/admin/activations?q=ana",
        "/api/admin/activations?expand=licence.customer",
        "/api/admin/applications?q=ana",
        "/api/admin/applications?expand=licence.customer",
        "/api/admin/applications/01900000-0000-7000-8000-000000000001?expand=licence.customer",
        "/api/admin/purchases?q=ana",
        "/api/admin/purchases?expand=customer",
        "/api/admin/purchases/01900000-0000-7000-8000-000000000001?expand=customer",
    ] {
        let reply = read(&fixture.app, &plain, path).await;
        assert_eq!((reply.status, reply.error()), (StatusCode::FORBIDDEN, "personal_data_refused"), "{path}");
        assert_ne!(read(&fixture.app, &trusted, path).await.status, StatusCode::FORBIDDEN, "{path}");
    }
}
