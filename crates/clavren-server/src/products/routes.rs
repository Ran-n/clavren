/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:16.129982
+ Revised: 	2026/12/29 12:43:04.278108
*/

//! `/api/admin/products`: list, create, read, edit, and delete products (with their licences), and
//! what deleting one would take with it.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;

use axum::Json;
use axum::routing::get;
use serde::Deserialize;
use serde_json::json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::create;
use super::repository::{self, CODE_CONSTRAINT};
use super::{Product, ProductChanges, Usage};
use crate::api_tokens::changer::Changer;
use crate::api_tokens::reader::Reader;
use crate::audit::{self, AuditAction, AuditEntry};
use crate::database::violates_unique;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{ApiJson, ApiPath, ApiQuery};
use crate::http::pagination::{Page, PageParams, fetch_count};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/products", get(list).post(create::create))
        .route("/products/{id}", get(read).patch(edit).delete(remove))
        .route("/products/{id}/usage", get(usage))
        .merge(super::logo::routes())
}

/// The page fields are spelled out: `#[serde(flatten)]` breaks numbers in query strings.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListParams {
    active: Option<bool>,
    limit: Option<u32>,
    after: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    _reader: Reader,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Json<Page<Product>>, ApiError> {
    let page = PageParams { limit: params.limit, after: params.after };
    let (limit, cursor) = (page.limit()?, page.cursor_by_key()?);
    let rows = repository::page(&state.pool, params.active, cursor.as_ref(), fetch_count(limit)).await?;
    Ok(Json(Page::from_rows(rows, limit, repository::cursor_after)))
}

async fn read(
    State(state): State<AppState>,
    _reader: Reader,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<Product>, ApiError> {
    repository::find(&state.pool, id).await?.map(Json).ok_or_else(ApiError::not_found)
}

async fn edit(
    State(state): State<AppState>,
    Changer(admin): Changer,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(changes): ApiJson<ProductChanges>,
) -> Result<Json<Product>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let current = repository::find_for_update(&mut transaction, id).await?.ok_or_else(ApiError::not_found)?;
    let (product, fields) = changes.apply(current.clone(), admin.actor.at)?;
    if fields.is_empty() {
        return Ok(Json(product));
    }
    ensure_payments_for(&state, &current, &product)?;
    ensure_code_may_change(&mut transaction, id, &current, &product).await?;
    repository::update(&mut *transaction, &product).await.map_err(code_taken)?;
    let entry =
        AuditEntry::by(&admin.actor, AuditAction::ProductUpdated, id).with_metadata(json!({ "fields": fields }));
    audit::record(&mut *transaction, entry).await?;
    transaction.commit().await?;
    tracing::info!(product = %product.code, admin = %admin.username, ?fields, "product updated");
    if fields.contains(&"price") {
        tracing::info!(target: "clavren::products", product = %product.id, "product price changed");
    }
    Ok(Json(product))
}

/// Selling online can be turned on only with a payment provider to take the money. A product
/// already selling may keep selling (and be edited) after its provider was removed: the public
/// endpoint refuses it anyway.
fn ensure_payments_for(state: &AppState, current: &Product, product: &Product) -> Result<(), ApiError> {
    if product.sells_online && !current.sells_online && state.payments.is_empty() {
        return Err(ApiError::conflict("payments_unavailable", "no payment provider is configured"));
    }
    Ok(())
}

/// The code can't change once the product has licences or trials: every copy in use carries it, and
/// under another code every trial would start anew.
async fn ensure_code_may_change(
    transaction: &mut Transaction<'_, Postgres>,
    id: Uuid,
    current: &Product,
    product: &Product,
) -> Result<(), ApiError> {
    if product.code == current.code {
        return Ok(());
    }
    let licensed = repository::usage(&mut **transaction, id).await?.licences > 0;
    if licensed || repository::has_trials(&mut **transaction, id).await? {
        return Err(ApiError::conflict(
            "product_code_locked",
            "the code can't change once the product has licences or trials: every copy in use carries it",
        ));
    }
    Ok(())
}

async fn usage(
    State(state): State<AppState>,
    _reader: Reader,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<Usage>, ApiError> {
    repository::find(&state.pool, id).await?.ok_or_else(ApiError::not_found)?;
    Ok(Json(repository::usage(&state.pool, id).await?))
}

async fn remove(
    State(state): State<AppState>,
    Changer(admin): Changer,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let product = repository::find_for_update(&mut transaction, id).await?.ok_or_else(ApiError::not_found)?;
    let deleted = super::delete_with_licences(&mut transaction, &admin.actor, &product).await?;
    transaction.commit().await?;
    tracing::info!(
        product = %product.code,
        licences = deleted.deleted,
        in_use = deleted.in_use,
        admin = %admin.username,
        "product deleted"
    );
    Ok(StatusCode::NO_CONTENT)
}

pub(super) fn code_taken(error: sqlx::Error) -> ApiError {
    if violates_unique(&error, CODE_CONSTRAINT) { super::code_taken_error() } else { error.into() }
}
