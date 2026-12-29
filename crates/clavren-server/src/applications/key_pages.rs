/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 18:02:24.823446
+ Revised: 	2026/12/29 17:38:20.566771
*/

//! What the public pages show of the products: the front page's list, and one product's key page.
//! Reads only, with no secrets, so neither has a rate limit.

use axum::Json;
use axum::extract::{Path, State};
use clavren_protocol::wire::{KeyPageResponse, ListedProduct, ProductListResponse};

use crate::http::AppState;
use crate::http::client_ip::ClientIp;
use crate::http::error::ApiError;
use crate::http::public::refused;
use crate::money::Price;
use crate::products::{self, Product, logo};
use crate::wire_time::to_wire;

/// Whether buyers can pay for `product`'s keys now: it sells online and a provider takes cards.
fn sells_now(state: &AppState, product: &Product) -> bool {
    product.sells_online && state.payments.for_method("card").is_some()
}

/// The products someone can get a key for by themselves, by name: applying or buying.
pub(super) async fn list(State(state): State<AppState>) -> Result<Json<ProductListResponse>, ApiError> {
    let now = state.clock.now();
    let products = products::repository::accepting_or_selling(&state.pool)
        .await
        .map_err(|error| ApiError::from(error).at(now))?
        .into_iter()
        .filter(|product| product.accepts_applications || sells_now(&state, product))
        .map(|product| ListedProduct {
            logo_url: logo::public_url(&product),
            price: product.price.price().as_ref().map(Price::to_wire),
            code: product.code,
            name: product.name,
            description: product.description,
        })
        .collect();
    Ok(Json(ProductListResponse { products, server_time: to_wire(now) }))
}

/// A product's key page: how to get a key, and whether it takes applications. Unknown and
/// inactive products get the same 404, as keys never tell products apart.
pub(super) async fn key_page(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(code): Path<String>,
) -> Result<Json<KeyPageResponse>, ApiError> {
    let now = state.clock.now();
    let answer = async {
        let product = products::repository::find_active_by_code(&state.pool, &code)
            .await?
            .ok_or_else(ApiError::product_not_found)?;
        Ok(Json(KeyPageResponse {
            sells_online: sells_now(&state, &product),
            logo_url: logo::public_url(&product),
            price: product.price.price().as_ref().map(Price::to_wire),
            code: product.code,
            name: product.name,
            description: product.description,
            key_instructions: product.key_instructions,
            key_instructions_gl: product.key_instructions_gl,
            key_instructions_es: product.key_instructions_es,
            website_url: product.website_url,
            trial_minutes: product.trial_minutes,
            accepts_applications: product.accepts_applications,
            server_time: to_wire(now),
        }))
    };
    answer.await.map_err(|error| refused(error, "key page", ip, now))
}
