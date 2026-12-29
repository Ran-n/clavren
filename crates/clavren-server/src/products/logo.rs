/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 18:02:24.659220
+ Revised: 	2026/12/29 12:43:04.095054
*/

//! A product's logo: an SVG the administrator uploads, shown on the public pages and the Products
//! page. It stays out of every product answer (`has_logo` says whether there is one) and is served
//! from an address of its own, for `<img>` only: an SVG can carry scripts, which an `<img>` never
//! runs, and the answer's own policy stops them when the address is opened by itself.

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::{Product, repository};
use crate::admin_auth::guard::Admin;
use crate::api_tokens::changer::Changer;
use crate::audit::{self, AuditAction, AuditEntry};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{ApiJson, ApiPath};

pub(super) const MAX_BYTES: usize = 64 * 1024;
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
/// Nothing runs and nothing loads; an SVG's own `<style>` still applies.
const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";
/// The address names the product's last change, so a new logo has a new address.
const PUBLIC_CACHE: &str = "public, max-age=86400";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NewLogo {
    svg: String,
}

/// `/api/admin/products/{id}/logo`: the logo of any product, active or not.
pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/products/{id}/logo", get(read).put(replace).delete(remove))
}

/// The logos the public pages show. Kept apart from the rest of `/api/v1`, which is never cached.
pub fn public_routes() -> Router<AppState> {
    Router::new().route("/applications/products/{code}/logo", get(read_public))
}

/// Where the public pages find `product`'s logo; `None` without one.
pub fn public_url(product: &Product) -> Option<String> {
    let version = product.updated_at.timestamp_micros();
    product.has_logo.then(|| format!("/api/v1/applications/products/{}/logo?v={version}", product.code))
}

async fn read(State(state): State<AppState>, _admin: Admin, ApiPath(id): ApiPath<Uuid>) -> Result<Response, ApiError> {
    repository::logo(&state.pool, id).await?.map(picture).ok_or_else(ApiError::not_found)
}

async fn read_public(State(state): State<AppState>, ApiPath(code): ApiPath<String>) -> Result<Response, ApiError> {
    let now = state.clock.now();
    let found =
        repository::active_logo_by_code(&state.pool, &code).await.map_err(|error| ApiError::from(error).at(now))?;
    let mut response = picture(found.ok_or_else(|| ApiError::not_found().at(now))?);
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(PUBLIC_CACHE));
    Ok(response)
}

async fn replace(
    State(state): State<AppState>,
    Changer(admin): Changer,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(request): ApiJson<NewLogo>,
) -> Result<Json<Product>, ApiError> {
    let svg = checked(&request.svg)?;
    store(&state, &admin, id, Some(svg)).await.map(Json)
}

async fn remove(
    State(state): State<AppState>,
    Changer(admin): Changer,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<Product>, ApiError> {
    store(&state, &admin, id, None).await.map(Json)
}

/// Stores the logo (or none) and returns the product as it is then.
async fn store(state: &AppState, admin: &Admin, id: Uuid, svg: Option<&str>) -> Result<Product, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let product = repository::find_for_update(&mut transaction, id).await?.ok_or_else(ApiError::not_found)?;
    if svg.is_none() && !product.has_logo {
        return Ok(product);
    }
    repository::set_logo(&mut *transaction, id, svg, admin.actor.at).await?;
    let entry =
        AuditEntry::by(&admin.actor, AuditAction::ProductUpdated, id).with_metadata(json!({ "fields": ["logo"] }));
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(product = %product.code, admin = %admin.username, removed = svg.is_none(), "product logo changed");
    Ok(Product { has_logo: svg.is_some(), updated_at: admin.actor.at, ..product })
}

fn picture(svg: String) -> Response {
    let headers = [
        (header::CONTENT_TYPE, "image/svg+xml"),
        (header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    (StatusCode::OK, headers, svg).into_response()
}

/// The SVG, trimmed, when it can be one: its root is `<svg>`, in the SVG namespace (a browser
/// shows nothing without it), up to 64 KiB. Whether it draws anything is checked by the dashboard,
/// which shows it before sending it.
fn checked(value: &str) -> Result<&str, ApiError> {
    let svg = value.trim_start_matches('\u{feff}').trim();
    if svg.len() > MAX_BYTES {
        return Err(ApiError::invalid_request("the logo must be at most 64 KB"));
    }
    if has_svg_root(svg) && svg.contains(SVG_NAMESPACE) && !svg.contains('\0') {
        Ok(svg)
    } else {
        Err(ApiError::invalid_request("the logo must be an SVG file"))
    }
}

/// Whether the first element is `<svg>`, after any XML declaration, comments and doctype.
fn has_svg_root(svg: &str) -> bool {
    let mut rest = svg;
    loop {
        rest = rest.trim_start();
        let end = match rest {
            _ if rest.starts_with("<!--") => "-->",
            _ if rest.starts_with("<?") => "?>",
            _ if rest.starts_with("<!") => ">",
            _ => break,
        };
        let Some((inside, after)) = rest.split_once(end) else { return false };
        // a doctype may declare entities between brackets, each with a `>` of its own
        rest = match rest.split_once(']') {
            Some((_, after_entities)) if end == ">" && inside.contains('[') => {
                let Some((_, after)) = after_entities.split_once('>') else { return false };
                after
            }
            _ => after,
        };
    }
    rest.strip_prefix("<svg").is_some_and(|after| after.starts_with([' ', '\t', '\r', '\n', '>']))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How older Illustrator versions start a file.
    const ILLUSTRATOR: &str = r#"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "svg11.dtd" [
        <!ENTITY ns_svg "http://www.w3.org/2000/svg">
        <!ENTITY ns_xlink "http://www.w3.org/1999/xlink">
    ]>"#;

    #[test]
    fn a_logo_is_an_svg_in_its_namespace() {
        let plain = r#"<svg xmlns="http://www.w3.org/2000/svg"><rect/></svg>"#;
        assert_eq!(checked(&format!("\u{feff} {plain}\n")).unwrap(), plain, "trimmed");
        for before in ["<?xml version=\"1.0\"?>\n", "<!-- a > b -->", "<!DOCTYPE svg>\r\n<!-- x -->", ILLUSTRATOR] {
            assert!(checked(&format!("{before}{plain}")).is_ok(), "{before}");
        }
        for bad in [
            "",
            "hello",
            "<html xmlns=\"http://www.w3.org/2000/svg\"><svg></svg></html>",
            "<svg><rect/></svg>",
            "<svgx xmlns=\"http://www.w3.org/2000/svg\"/>",
            "<!-- http://www.w3.org/2000/svg <svg>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\">\0</svg>",
        ] {
            assert_eq!(checked(bad).unwrap_err().code(), "invalid_request", "{bad}");
        }
    }

    #[test]
    fn a_logo_is_at_most_64_kib() {
        let of = |bytes: usize| {
            let (start, end) = (r#"<svg xmlns="http://www.w3.org/2000/svg">"#, "</svg>");
            format!("{start}{}{end}", " ".repeat(bytes - start.len() - end.len()))
        };
        assert!(checked(&of(MAX_BYTES)).is_ok());
        assert!(checked(&of(MAX_BYTES + 1)).unwrap_err().message().contains("64 KB"));
    }
}
