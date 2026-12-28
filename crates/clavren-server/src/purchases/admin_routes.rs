/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 07:52:06.286083
+ Revised: 	2026/12/29 00:30:06.888676
*/

//! `/api/admin/purchases`: list and search, and read one. Purchases are history: the admin API
//! never edits or deletes them.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use uuid::Uuid;

use super::State as PurchaseState;
use super::listing::{self, Filter};
use super::repository;
use super::views::{EXPANDABLE, PurchaseView, present};
use crate::api_tokens::reader::Reader;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::expand::Expand;
use crate::http::extract::{ApiPath, ApiQuery};
use crate::http::fields::contains_pattern;
use crate::http::pagination::{Cursor, Page, PageParams, fetch_count};

pub fn routes() -> Router<AppState> {
    Router::new().route("/purchases", get(list)).route("/purchases/{id}", get(read))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListParams {
    state: Option<PurchaseState>,
    product: Option<Uuid>,
    /// Part of the customer's name or email.
    q: Option<String>,
    /// `true`: only open disputes and payments owed back.
    #[serde(default)]
    waiting: bool,
    limit: Option<u32>,
    after: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    reader: Reader,
    expand: Expand,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Json<Page<PurchaseView>>, ApiError> {
    expand.check(&EXPANDABLE)?;
    reader.check_expand(&expand)?;
    reader.check_search(&[&params.q])?;
    let page = PageParams { limit: params.limit, after: params.after };
    let (limit, cursor) = (page.limit()?, page.cursor_by_id()?);
    let filter = Filter {
        state: params.state,
        product: params.product,
        pattern: params.q.as_deref().filter(|q| !q.trim().is_empty()).map(contains_pattern),
        waiting: params.waiting,
    };
    let rows = listing::page(&state.pool, &filter, cursor.as_ref(), fetch_count(limit)).await?;
    let page = Page::from_rows(rows, limit, |row| Cursor { key: None, id: row.id });
    let views = present(&state.pool, page.data, &expand).await?;
    Ok(Json(Page { data: views, next_cursor: page.next_cursor }))
}

async fn read(
    State(state): State<AppState>,
    reader: Reader,
    expand: Expand,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<PurchaseView>, ApiError> {
    expand.check(&EXPANDABLE)?;
    reader.check_expand(&expand)?;
    let row = repository::find(&state.pool, id).await?.ok_or_else(ApiError::purchase_unknown)?;
    let mut views = present(&state.pool, vec![row], &expand).await?;
    views.pop().map(Json).ok_or_else(|| ApiError::internal("a purchase read back as nothing"))
}
