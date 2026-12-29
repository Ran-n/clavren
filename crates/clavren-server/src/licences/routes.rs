/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:15.689100
+ Revised: 	2026/12/29 12:43:03.625396
*/

//! `/api/admin/licences`: the list and search, issue, read, reveal and copy message. The changes
//! to one licence (edit, revoke, reset, delete) are in [`super::changes`], the bulk versions and
//! the CSV export in [`super::bulk_routes`].

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::changes;
use super::disclosure::{self, fill_message};
use super::filter::{Expiry, FilterParams, Order};
use super::issue::{self, IssueRequest};
use super::views::{EXPANDABLE, IssueResponse, IssuedLicence, LicenceView, present};
use super::{State as LicenceState, bulk_routes, repository};
use crate::api_tokens::changer::Changer;
use crate::api_tokens::reader::Reader;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::expand::Expand;
use crate::http::extract::{ApiJson, ApiPath, ApiQuery};
use crate::http::pagination::{Cursor, Page, PageParams, fetch_count, wrong_order};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/licences", get(list).post(issue_licences))
        .route("/licences/{id}", get(read).patch(changes::edit).delete(changes::remove))
        .route("/licences/{id}/reveal", post(reveal))
        .route("/licences/{id}/message", post(message))
        .route("/licences/{id}/revoke", post(changes::revoke))
        .route("/licences/{id}/reset", post(changes::reset))
        .merge(bulk_routes::routes())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListParams {
    product: Option<Uuid>,
    customer: Option<Uuid>,
    state: Option<LicenceState>,
    expiry: Option<Expiry>,
    q: Option<String>,
    test: Option<bool>,
    not_product: Option<Uuid>,
    not_customer: Option<Uuid>,
    not_state: Option<LicenceState>,
    not_expiry: Option<Expiry>,
    not_q: Option<String>,
    not_test: Option<bool>,
    #[serde(default)]
    order: Order,
    limit: Option<u32>,
    after: Option<String>,
}

impl ListParams {
    /// The filter the list's fields ask for.
    fn filter(self) -> FilterParams {
        FilterParams {
            product: self.product,
            customer: self.customer,
            state: self.state,
            expiry: self.expiry,
            q: self.q,
            test: self.test,
            not_product: self.not_product,
            not_customer: self.not_customer,
            not_state: self.not_state,
            not_expiry: self.not_expiry,
            not_q: self.not_q,
            not_test: self.not_test,
        }
    }
}

async fn list(
    State(state): State<AppState>,
    reader: Reader,
    expand: Expand,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Json<Page<LicenceView>>, ApiError> {
    expand.check(&EXPANDABLE)?;
    reader.check_expand(&expand)?;
    reader.check_search(&[&params.q, &params.not_q])?;
    let (limit, cursor) = bounds(&params)?;
    let order = params.order;
    let filter = params.filter().into_filter(&state.keys, reader.at);
    let rows = repository::page(&state.pool, &filter, order, cursor.as_ref(), fetch_count(limit)).await?;
    let page = Page::from_rows(rows, limit, repository::cursor_after(order));
    let views = present(&state.pool, page.data, &expand).await?;
    let shown = views.into_iter().map(|view| reader.show(view, LicenceView::without_personal_data)).collect();
    Ok(Json(Page { data: shown, next_cursor: page.next_cursor }))
}

/// The page size and the cursor the request asks for; a cursor from another order is refused.
fn bounds(params: &ListParams) -> Result<(u32, Option<Cursor>), ApiError> {
    let page = PageParams { limit: params.limit, after: params.after.clone() };
    let (limit, cursor) = (page.limit()?, page.cursor()?);
    if cursor.as_ref().is_some_and(|cursor| !repository::cursor_fits(params.order, cursor)) {
        return Err(wrong_order());
    }
    Ok((limit, cursor))
}

async fn issue_licences(
    State(state): State<AppState>,
    Changer(admin): Changer,
    ApiJson(request): ApiJson<IssueRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let issued = issue::issue(&state, &admin.actor, request).await?;
    let ids: Vec<Uuid> = issued.keys.iter().map(|(id, _)| *id).collect();
    let views = present(&state.pool, repository::find_many(&state.pool, &ids).await?, &Expand::default()).await?;
    // In the order issued, the same as the keys in the message. A licence another admin deleted
    // since the commit is left out of both: its key is unknown already.
    let mut views: std::collections::HashMap<Uuid, LicenceView> =
        views.into_iter().map(|view| (view.id, view)).collect();
    let (keys, licences): (Vec<_>, Vec<_>) = issued
        .keys
        .iter()
        .filter_map(|(id, key)| Some((key.clone(), IssuedLicence { licence: views.remove(id)?, key: key.formatted() })))
        .unzip();
    let message = issued.customer.as_ref().map(|customer| fill_message(&issued.product, Some(customer), &keys));
    tracing::info!(count = ids.len(), product = %issued.product.code, admin = %admin.username, "licences issued");
    Ok((StatusCode::CREATED, Json(IssueResponse { licences, customer: issued.customer, message })))
}

async fn read(
    State(state): State<AppState>,
    reader: Reader,
    expand: Expand,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<LicenceView>, ApiError> {
    expand.check(&EXPANDABLE)?;
    reader.check_expand(&expand)?;
    let view = view(&state, id, &expand).await?;
    Ok(Json(reader.show(view, LicenceView::without_personal_data)))
}

async fn reveal(
    State(state): State<AppState>,
    Changer(admin): Changer,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let key = disclosure::reveal(&state, &admin.actor, id).await?;
    Ok(Json(json!({ "key": key.formatted() })))
}

async fn message(
    State(state): State<AppState>,
    Changer(admin): Changer,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let message = disclosure::message(&state, &admin.actor, id).await?;
    Ok(Json(json!({ "message": message })))
}

/// The licence as the response shows it, with the fields `expand` asks for.
pub(super) async fn view(state: &AppState, id: Uuid, expand: &Expand) -> Result<LicenceView, ApiError> {
    let rows = repository::find_many(&state.pool, &[id]).await?;
    present(&state.pool, rows, expand).await?.pop().ok_or_else(ApiError::not_found)
}

/// A one-licence request answers "not found" plainly, without the list of IDs a batch gets.
pub(super) fn single(error: ApiError) -> ApiError {
    if error.code() == "not_found" { ApiError::not_found() } else { error }
}
