/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:17.000102
+ Revised: 	2026/12/24 18:33:20.465421
*/

//! The embedded pages: their files, the public ones at the top and the dashboard under `/admin`, the
//! dashboard's old addresses, security and cache headers, and API paths that stay JSON errors.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod common;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use clavren::dashboard::ASSETS;
use common::api::client;
use common::{test_app, test_state};
use sqlx::PgPool;
use tower::ServiceExt;

struct Answer {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: Vec<u8>,
}

async fn send(app: &Router, method: Method, path: &str) -> Answer {
    let request = Request::builder().method(method).uri(path).body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    Answer { status: parts.status, headers: parts.headers, body: to_bytes(body, 8 << 20).await.unwrap().to_vec() }
}

fn app(pool: PgPool) -> Router {
    test_app(test_state(pool).0, client())
}

fn header(answer: &Answer, name: header::HeaderName) -> &str {
    answer.headers.get(name).map(|value| value.to_str().unwrap()).unwrap_or_default()
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn every_path_under_admin_gets_the_dashboard(pool: PgPool) {
    let app = app(pool);
    let root = send(&app, Method::GET, "/admin").await;
    let built = ASSETS.iter().any(|(path, _)| *path == "index.html");
    assert_eq!(root.status, if built { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE });
    assert_eq!(header(&root, header::CONTENT_TYPE), "text/html; charset=utf-8");
    assert!(header(&root, header::CONTENT_SECURITY_POLICY).contains("frame-ancestors 'none'"));
    assert_eq!(header(&root, header::X_FRAME_OPTIONS), "DENY");
    assert_eq!(header(&root, header::CACHE_CONTROL), "no-cache", "a new build must show at once");

    for page in ["/admin/", "/admin/licences", "/admin/licences/0190a3c2-0000-7000-8000-000000000000", "/admin/account"]
    {
        let answer = send(&app, Method::GET, page).await;
        assert_eq!((answer.status, &answer.body), (root.status, &root.body), "{page}");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn built_files_are_served_and_cached_for_good(pool: PgPool) {
    let app = app(pool);
    for (path, bytes) in ASSETS.iter().filter(|(path, _)| path.starts_with("assets/")) {
        let answer = send(&app, Method::GET, &format!("/{path}")).await;
        assert_eq!(answer.status, StatusCode::OK, "{path}");
        assert_eq!(&answer.body, bytes, "{path}");
        assert_eq!(header(&answer, header::CACHE_CONTROL), "public, max-age=31536000, immutable");
        assert_eq!(header(&answer, header::X_CONTENT_TYPE_OPTIONS), "nosniff");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn missing_files_and_api_paths_are_not_pages(pool: PgPool) {
    let app = app(pool);
    for path in ["/assets/missing-1234.js", "/admin/assets/missing-1234.js"] {
        assert_eq!(send(&app, Method::GET, path).await.status, StatusCode::NOT_FOUND, "{path}");
    }
    for path in ["/api/admin/nothing", "/api/v1/nothing", "/api", "/health/secrets"] {
        let answer = send(&app, Method::GET, path).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{path}");
        let body: serde_json::Value = serde_json::from_slice(&answer.body).unwrap();
        assert_eq!(body["error"], "not_found", "{path}");
    }
    assert_eq!(send(&app, Method::POST, "/licences").await.status, StatusCode::METHOD_NOT_ALLOWED);
}

/// Regression: an API address asked with a method it doesn't take answered 405 with an empty body,
/// not the documented error shape.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_api_address_asked_the_wrong_way_is_a_json_error(pool: PgPool) {
    let app = app(pool);
    let wrong = [
        (Method::GET, "/api/v1/activations"),
        (Method::DELETE, "/api/v1/applications/form"),
        (Method::PUT, "/api/admin/licences"),
        (Method::PUT, "/api/admin/session"),
    ];
    for (method, path) in wrong {
        let answer = send(&app, method.clone(), path).await;
        assert_eq!(answer.status, StatusCode::METHOD_NOT_ALLOWED, "{method} {path}");
        let body: serde_json::Value = serde_json::from_slice(&answer.body).unwrap();
        assert_eq!(body["error"], "method_not_allowed", "{method} {path}");
        assert_eq!(header(&answer, header::CACHE_CONTROL), "no-store", "{method} {path}");
    }
}

/// Regression: the 0.4.0 release left the dashboard's `package.json` at 0.3.0. The dashboard and
/// its lockfile carry the server's version.
#[test]
fn the_dashboard_carries_the_server_version() {
    let read = |file: &str| -> serde_json::Value {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/admin/").to_owned() + file;
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let (package, lock) = (read("package.json"), read("package-lock.json"));
    assert_eq!(package["version"], env!("CARGO_PKG_VERSION"), "package.json");
    assert_eq!(lock["version"], env!("CARGO_PKG_VERSION"), "package-lock.json");
    assert_eq!(lock["packages"][""]["version"], env!("CARGO_PKG_VERSION"), "package-lock.json root package");
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_application_form_is_its_own_page_and_may_run_turnstile(pool: PgPool) {
    let app = app(pool);
    let built = ASSETS.iter().any(|(path, _)| *path == "apply.html");
    let form = send(&app, Method::GET, "/apply").await;
    assert_eq!(form.status, if built { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE });
    if built {
        let page = ASSETS.iter().find(|(path, _)| *path == "apply.html").map(|(_, bytes)| *bytes).unwrap();
        assert_eq!(form.body, page, "not the dashboard");
        let policy = header(&form, header::CONTENT_SECURITY_POLICY);
        assert!(policy.contains("script-src 'self' https://challenges.cloudflare.com"), "{policy}");
        assert!(policy.contains("frame-src https://challenges.cloudflare.com"), "{policy}");
        assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
        assert_eq!(header(&form, header::REFERRER_POLICY), "no-referrer", "the status link's secret stays put");
        let dashboard = send(&app, Method::GET, "/admin").await;
        assert!(!header(&dashboard, header::CONTENT_SECURITY_POLICY).contains("cloudflare"), "only the form runs it");
    }
    for path in ["/", "/apply/", "/apply/status", "/apply.html", "/buy", "/buy/status"] {
        let answer = send(&app, Method::GET, path).await;
        assert_eq!((answer.status, &answer.body), (form.status, &form.body), "{path}");
    }
}

/// The dashboard was at the top until 0.8.0: links and bookmarks from then still lead there.
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn the_dashboards_old_addresses_lead_to_admin(pool: PgPool) {
    let app = app(pool);
    for (old, new) in [
        ("/licences", "/admin/licences"),
        ("/licences?state=unused&not_test=true", "/admin/licences?state=unused&not_test=true"),
        ("/licences/0190a3c2-0000-7000-8000-000000000000", "/admin/licences/0190a3c2-0000-7000-8000-000000000000"),
        ("/customers", "/admin/customers"),
        ("/products", "/admin/products"),
        ("/activations", "/admin/activations"),
        ("/applications", "/admin/applications"),
        ("/purchases", "/admin/purchases"),
        ("/audit", "/admin/audit"),
        ("/account", "/admin/account"),
        ("/index.html", "/admin/"),
        ("//licences//example.com", "/admin/licences//example.com"),
    ] {
        let answer = send(&app, Method::GET, old).await;
        assert_eq!(answer.status, StatusCode::PERMANENT_REDIRECT, "{old}");
        assert_eq!(header(&answer, header::LOCATION), new, "{old}");
    }
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn an_address_with_no_page_is_a_404_the_public_pages_explain(pool: PgPool) {
    let app = app(pool);
    let front = send(&app, Method::GET, "/").await;
    let built = ASSETS.iter().any(|(path, _)| *path == "apply.html");
    for path in ["/nothing", "/administrator", "/licencesx", "/applying", "/apply/nothing", "/buy/nothing"] {
        let answer = send(&app, Method::GET, path).await;
        assert_eq!(answer.status, if built { StatusCode::NOT_FOUND } else { front.status }, "{path}");
        assert_eq!(answer.body, front.body, "{path}");
    }
}

/// The About card shows Breren's original logo, copied unchanged from the Breren site; its two
/// single-theme copies change only the colours in `<style>`, never a shape.
#[test]
fn the_about_logo_is_the_original_and_its_copies_change_only_colours() {
    let public = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/admin/public");
    let original = std::fs::read(public.join("breren-logo.svg")).unwrap();
    assert_eq!(
        blake3::hash(&original).to_hex().as_str(),
        "b3f8fe54797789c8e5057ea1e8b459537d0143c5e5118ed09fae1890fd013341",
        "breren-logo.svg was edited: copy the original from the Breren site instead"
    );
    let without_style = |text: &str| -> String {
        let (before, rest) = text.split_once("<style>").unwrap();
        format!("{before}{}", rest.split_once("</style>").unwrap().1)
    };
    let shapes = without_style(&String::from_utf8(original).unwrap());
    for (copy, colours) in [("breren-logo-light.svg", "#33302e"), ("breren-logo-dark.svg", "#b0a696")] {
        let text = std::fs::read_to_string(public.join(copy)).unwrap();
        assert_eq!(without_style(&text), shapes, "{copy} changed a shape");
        assert!(text.contains(colours) && !text.contains("prefers-color-scheme"), "{copy}: one palette only");
    }
}
