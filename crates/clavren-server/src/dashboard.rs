/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:16.251546
+ Revised: 	2026/12/24 18:33:19.804936
*/

//! The admin dashboard and the public pages, embedded in the binary by `build.rs`: their files by
//! path, `apply.html` for the public pages (the front page at `/`, `/apply`, `/buy` and their
//! status pages) and `index.html` for `/admin` and everything under it, so the dashboard's own routes
//! survive a reload. The addresses the dashboard had before it moved under `/admin` redirect there.
//! Unknown paths under `/api` and `/health` stay JSON `not_found` errors.

use axum::body::Body;
use axum::http::{HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Redirect, Response};

use crate::http::error::ApiError;

include!(concat!(env!("OUT_DIR"), "/dashboard_assets.rs"));

const INDEX: &str = "index.html";
const APPLY: &str = "apply.html";
/// Where the dashboard lives.
const ADMIN: &str = "admin";
/// The public pages besides the front page: the key page and application form, an application's
/// status, the buy page and a purchase's status.
const PUBLIC_PAGES: [&str; 4] = ["apply", "apply/status", "buy", "buy/status"];
/// The dashboard's pages that were at the top before it moved under `/admin`. A page added since
/// was never there, so it doesn't belong here.
const MOVED_PAGES: [&str; 8] =
    ["licences", "customers", "products", "activations", "applications", "purchases", "audit", "account"];
/// Only the dashboard's own files: no inline scripts, nothing from elsewhere, no framing. Images
/// may be `data:` URIs (the authenticator QR code).
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
/// The application form also runs Cloudflare Turnstile's script, which shows its check in a frame.
const APPLY_CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self' https://challenges.cloudflare.com; frame-src https://challenges.cloudflare.com; img-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
/// Vite names built files after their content, so they never change under the same name.
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
const NOT_BUILT: &str = "<!doctype html><title>Clavren</title><p>The dashboard isn't built into this binary. Run <code>npm run build</code> in <code>web/admin</code>, then build Clavren again.</p>";

/// The router's fallback: everything no API route matched.
pub async fn serve(method: Method, uri: Uri) -> Response {
    let path = uri.path();
    if is_api(path) {
        return ApiError::not_found().into_response();
    }
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let relative = path.trim_start_matches('/');
    if relative.is_empty() || PUBLIC_PAGES.contains(&relative.trim_end_matches('/')) {
        return public_page(StatusCode::OK);
    }
    if is_under(ADMIN, relative) {
        return if names_a_file(relative) { StatusCode::NOT_FOUND.into_response() } else { dashboard() };
    }
    if let Some(address) = moved_to(relative, uri.query()) {
        return Redirect::permanent(&address).into_response();
    }
    match find(relative) {
        Some(bytes) => file(relative, bytes),
        None if names_a_file(relative) => StatusCode::NOT_FOUND.into_response(),
        None => public_page(StatusCode::NOT_FOUND),
    }
}

/// Whether `relative` is `page` or a path under it.
fn is_under(page: &str, relative: &str) -> bool {
    relative.strip_prefix(page).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Whether the path's last part has a dot, as a file's name does and no page's does.
fn names_a_file(relative: &str) -> bool {
    relative.rsplit('/').next().is_some_and(|name| name.contains('.'))
}

/// Where a page of the dashboard is now, when `relative` is its address from before `/admin`. The
/// query (a table's filters) goes along.
fn moved_to(relative: &str, query: Option<&str>) -> Option<String> {
    let page = match relative {
        INDEX => "",
        _ if MOVED_PAGES.iter().any(|page| is_under(page, relative)) => relative,
        _ => return None,
    };
    let query = query.map(|query| format!("?{query}")).unwrap_or_default();
    Some(format!("/{ADMIN}/{page}{query}"))
}

/// The paths the API owns: nothing in the dashboard answers them.
fn is_api(path: &str) -> bool {
    path.starts_with("/api/") || path == "/api" || path.starts_with("/health")
}

/// The public pages' document, which shows the page the address names; with a 404, that there is
/// none there.
fn public_page(status: StatusCode) -> Response {
    match find(APPLY) {
        Some(bytes) => page(status, bytes, APPLY_CONTENT_SECURITY_POLICY),
        None => not_built(),
    }
}

fn dashboard() -> Response {
    match find(INDEX) {
        Some(bytes) => page(StatusCode::OK, bytes, CONTENT_SECURITY_POLICY),
        None => not_built(),
    }
}

fn not_built() -> Response {
    page(StatusCode::SERVICE_UNAVAILABLE, NOT_BUILT.as_bytes(), CONTENT_SECURITY_POLICY)
}

fn find(path: &str) -> Option<&'static [u8]> {
    ASSETS.iter().find(|(name, _)| *name == path).map(|(_, bytes)| *bytes)
}

fn file(path: &str, bytes: &'static [u8]) -> Response {
    if path == APPLY {
        return page(StatusCode::OK, bytes, APPLY_CONTENT_SECURITY_POLICY);
    }
    let cache = if path.starts_with("assets/") { IMMUTABLE } else { "no-cache" };
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type(path)));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    response
}

/// An HTML page: never cached (it names the current build's files), with the security headers.
fn page(status: StatusCode, bytes: &'static [u8], policy: &'static str) -> Response {
    let mut response = (status, Body::from(bytes)).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(policy));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    response
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("json" | "webmanifest") => "application/json",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_types_follow_the_extension() {
        assert_eq!(content_type("assets/index-3f2a.js"), "text/javascript; charset=utf-8");
        assert_eq!(content_type("assets/index-3f2a.css"), "text/css; charset=utf-8");
        assert_eq!(content_type("favicon.svg"), "image/svg+xml");
        assert_eq!(content_type("icon-192.png"), "image/png");
        assert_eq!(content_type("favicon.ico"), "image/x-icon");
        assert_eq!(content_type("assets/inter.woff2"), "font/woff2");
        assert_eq!(content_type("site.webmanifest"), "application/json");
        assert_eq!(content_type("assets/data.json"), "application/json");
        assert_eq!(content_type("robots.txt"), "text/plain; charset=utf-8");
        assert_eq!(content_type("README"), "application/octet-stream");
    }
}
