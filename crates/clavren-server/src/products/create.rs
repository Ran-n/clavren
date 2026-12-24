// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.990504
//+ Revised: 	2026/11/22 00:10:49.990504
// -----------------------------------------------------------------------------

//! `POST /api/admin/products`: creating a product, under the code typed or a made one, and
//! optionally issuing its test licence in the same transaction.

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use serde::Serialize;
use serde_json::json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::repository;
use super::routes::code_taken;
use super::{NewProduct, Product, automatic_code};
use crate::admin_auth::guard::Admin;
use crate::audit::{self, AuditAction, AuditEntry};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::ApiJson;
use crate::licences;

/// A test licence issued with a new product, with its key.
#[derive(Serialize)]
struct TestLicence {
    id: Uuid,
    key: String,
}

#[derive(Serialize)]
struct Created {
    #[serde(flatten)]
    product: Product,
    test_licence: Option<TestLicence>,
}

pub(super) async fn create(
    State(state): State<AppState>,
    admin: Admin,
    ApiJson(request): ApiJson<NewProduct>,
) -> Result<impl IntoResponse, ApiError> {
    request.check_name()?;
    let (product, automatic_code, test_licence) = store_new(&state, &admin, request).await?;
    tracing::info!(
        product = %product.code,
        automatic_code,
        test_licence = test_licence.is_some(),
        admin = %admin.username,
        "product created"
    );
    // the answer can carry a key, which is never cached
    let headers = [(header::CACHE_CONTROL, "no-store")];
    Ok((StatusCode::CREATED, headers, Json(Created { product, test_licence })))
}

/// Stores the new product (its creation audited) and, when asked, its test licence, in one
/// transaction. Also returns whether the code was made automatically.
async fn store_new(
    state: &AppState,
    admin: &Admin,
    request: NewProduct,
) -> Result<(Product, bool, Option<TestLicence>), ApiError> {
    let with_test_licence = request.test_licence;
    let mut transaction = state.pool.begin().await?;
    let (code, automatic_code) = match request.typed_code() {
        Some(code) => (code.to_string(), false),
        None => (automatic_code::choose(&mut transaction, &request.name).await?, true),
    };
    let default_offline_days = state.settings.licensing.new_product_offline_days();
    let product = request.into_product(Uuid::now_v7(), admin.actor.at, &code, default_offline_days)?;
    // Two products made with the same code at once: the second gets the conflict; saving again
    // picks the next suffix.
    repository::insert(&mut *transaction, &product).await.map_err(code_taken)?;
    let entry = AuditEntry::by(&admin.actor, AuditAction::ProductCreated, product.id);
    let entry = if automatic_code { entry.with_metadata(json!({ "automatic_code": true })) } else { entry };
    audit::record(&mut *transaction, entry).await?;
    let test_licence =
        if with_test_licence { Some(test_licence_for(state, &mut transaction, admin, &product).await?) } else { None };
    transaction.commit().await?;
    Ok((product, automatic_code, test_licence))
}

/// The test licence issued with the new product, with its key (shown once).
async fn test_licence_for(
    state: &AppState,
    transaction: &mut Transaction<'_, Postgres>,
    admin: &Admin,
    product: &Product,
) -> Result<TestLicence, ApiError> {
    let (id, key) = licences::issue_test_licence(state, transaction, &admin.actor, product).await?;
    Ok(TestLicence { id, key: key.formatted() })
}
