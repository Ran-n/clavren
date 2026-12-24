/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 18:05:40.299676
+ Revised: 	2026/12/24 18:33:21.679148
*/

//! A product's logo and website: set, replaced, removed, refused, and the logo served so that
//! nothing in it can run.

use super::*;

const LOGO: &str =
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#2f54d6"/></svg>"##;
const SCRIPTED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;

async fn put_logo(admin: &Admin, id: &str, svg: &str) -> common::api::Reply {
    admin.call(Method::PUT, &format!("/api/admin/products/{id}/logo"), Some(json!({ "svg": svg }))).await
}

fn public_logo(code: &str) -> String {
    format!("/api/v1/applications/products/{code}/logo")
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_logo_is_added_replaced_and_removed(pool: PgPool) {
    let admin = Admin::new(pool).await;
    let product = create(&admin, "avalio-lite", "Avalio Lite").await;
    let id = id_of(&product);
    let path = format!("/api/admin/products/{id}/logo");
    assert_eq!(product["has_logo"], false);
    assert_eq!(admin.get(&path).await.status, StatusCode::NOT_FOUND);

    for svg in [LOGO, SCRIPTED] {
        let saved = put_logo(&admin, &id, svg).await;
        assert_eq!((saved.status, &saved.body["has_logo"]), (StatusCode::OK, &json!(true)), "{:?}", saved.body);
        assert!(!saved.text.contains("<svg"), "the picture has its own address");
        assert_eq!(admin.get(&path).await.text, svg);
    }
    let product_path = format!("/api/admin/products/{id}");
    let renamed = admin.call(Method::PATCH, &product_path, Some(json!({ "name": "Avalio" }))).await;
    assert_eq!(renamed.body["has_logo"], true, "other edits keep it");

    for _ in 0..2 {
        let removed = admin.call(Method::DELETE, &path, None).await;
        assert_eq!((removed.status, &removed.body["has_logo"]), (StatusCode::OK, &json!(false)));
    }
    assert_eq!(admin.get(&path).await.status, StatusCode::NOT_FOUND);
    let changes: Vec<Value> =
        audit(&admin).await.into_iter().filter(|(action, ..)| action == "product.updated").map(|(.., m)| m).collect();
    let logo = json!({ "fields": ["logo"] });
    assert_eq!(
        changes,
        [logo.clone(), logo.clone(), json!({ "fields": ["name"] }), logo],
        "removing twice counts once"
    );
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_file_that_is_no_svg_is_refused(pool: PgPool) {
    let admin = Admin::new(pool).await;
    let id = id_of(&create(&admin, "avalio-lite", "Avalio Lite").await);
    let huge = LOGO.replace("viewBox", &format!("id=\"{}\" viewBox", "x".repeat(64 * 1024)));
    for bad in ["", "not a picture", "<html></html>", huge.as_str()] {
        let refused = put_logo(&admin, &id, bad).await;
        assert_eq!((refused.status, refused.error()), (StatusCode::BAD_REQUEST, "invalid_request"));
    }
    let unknown = put_logo(&admin, "0190a3c2-0000-7000-8000-000000000000", LOGO).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(admin.get(&format!("/api/admin/products/{id}")).await.body["has_logo"], false);
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn changing_or_seeing_a_logo_here_needs_a_session(pool: PgPool) {
    let admin = Admin::new(pool).await;
    let id = id_of(&create(&admin, "avalio-lite", "Avalio Lite").await);
    let path = format!("/api/admin/products/{id}/logo");
    for method in [Method::GET, Method::PUT, Method::DELETE] {
        let anonymous = Call::new(method, &path).json(json!({ "svg": LOGO })).send(&admin.fixture.app).await;
        assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    }
    for method in [Method::PUT, Method::DELETE] {
        let call = Call::new(method, &path).signed_in(&admin.browser).csrf("wrong").json(json!({ "svg": LOGO }));
        assert_eq!(call.send(&admin.fixture.app).await.error(), "csrf_failed");
    }
}

/// An SVG can carry scripts. The pages show it in an `<img>`, which never runs them; opened by
/// itself, the answer's policy stops them.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_logo_with_a_script_is_served_so_it_cannot_run(pool: PgPool) {
    let admin = Admin::new(pool).await;
    let id = id_of(&create(&admin, "avalio-lite", "Avalio Lite").await);
    put_logo(&admin, &id, SCRIPTED).await;
    let public = Call::new(Method::GET, &public_logo("avalio-lite")).send(&admin.fixture.app).await;
    let private = admin.get(&format!("/api/admin/products/{id}/logo")).await;
    for logo in [&public, &private] {
        assert_eq!((logo.status, logo.text.as_str()), (StatusCode::OK, SCRIPTED));
        assert_eq!(logo.headers[header::CONTENT_TYPE], "image/svg+xml");
        assert_eq!(logo.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        let policy = logo.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
        assert_eq!(policy, "default-src 'none'; style-src 'unsafe-inline'; sandbox", "no scripts, nothing loaded");
    }
    assert_eq!(public.headers[header::CACHE_CONTROL], "public, max-age=86400");
    assert_eq!(private.headers[header::CACHE_CONTROL], "no-store");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_public_logo_is_only_an_active_products(pool: PgPool) {
    let admin = Admin::new(pool).await;
    let id = id_of(&create(&admin, "avalio-lite", "Avalio Lite").await);
    create(&admin, "plain", "No logo").await;
    put_logo(&admin, &id, LOGO).await;
    admin.call(Method::PATCH, &format!("/api/admin/products/{id}"), Some(json!({ "is_active": false }))).await;
    for code in ["avalio-lite", "plain", "unknown"] {
        let missing = Call::new(Method::GET, &public_logo(code)).send(&admin.fixture.app).await;
        assert_eq!((missing.status, missing.error()), (StatusCode::NOT_FOUND, "not_found"), "{code}");
        assert!(missing.body["server_time"].is_string(), "as every public answer");
    }
    let wrong = Call::new(Method::POST, &public_logo("avalio-lite")).send(&admin.fixture.app).await;
    assert_eq!(wrong.error(), "method_not_allowed");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_website_is_a_whole_https_address(pool: PgPool) {
    let admin = Admin::new(pool).await;
    let product = create(&admin, "avalio-lite", "Avalio Lite").await;
    assert_eq!(product["website_url"], Value::Null);
    let path = format!("/api/admin/products/{}", id_of(&product));
    let patch = |value: Value| admin.call(Method::PATCH, &path, Some(json!({ "website_url": value })));
    let site = "https://example.com/avalio-lite/";
    let set = patch(json!(format!(" {site} "))).await;
    assert_eq!((set.status, &set.body["website_url"]), (StatusCode::OK, &json!(site)));
    let long = format!("https://example.com/{}", "x".repeat(500));
    for bad in
        ["http://example.com", "javascript:alert(1)", "example.com", "https://", "https:///x", "https://a b.com", &long]
    {
        let refused = patch(json!(bad)).await;
        assert_eq!((refused.status, refused.error()), (StatusCode::BAD_REQUEST, "invalid_request"), "{bad}");
    }
    assert_eq!(admin.get(&path).await.body["website_url"], site);
    assert_eq!(patch(json!("https://cañón.example/")).await.body["website_url"], "https://cañón.example/");
    assert_eq!(patch(Value::Null).await.body["website_url"], Value::Null);
    let created =
        admin.create("/api/admin/products", json!({ "name": "B", "website_url": site, "test_licence": false })).await;
    assert_eq!(created["website_url"], site);
}
