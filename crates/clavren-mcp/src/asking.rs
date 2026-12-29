/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:12:10.844192
+ Revised: 	2026/12/29 12:42:54.385729
*/

//! What every tool does: ask the connected server, off the protocol's thread, and tell a failure in
//! words. Also the lookups several tools share.

use rmcp::handler::server::wrapper::Json;
use serde::Deserialize;
use uuid::Uuid;

use crate::api::{Api, ApiFailure, Query};
use crate::connection;
use crate::outputs::Page;

/// Runs `ask` against the connected server, off the protocol's thread. The connection is read each
/// time, so a `login` made meanwhile counts at once.
pub async fn asked<T: Send + 'static>(
    tool: &'static str,
    ask: impl FnOnce(&Api) -> Result<T, ApiFailure> + Send + 'static,
) -> Result<Json<T>, String> {
    let answered = tokio::task::spawn_blocking(move || ask(&Api::new(connection::load()?)?)).await;
    answered.map_err(|error| error.to_string())?.map(Json).map_err(|failure| {
        tracing::warn!(tool, failure = failure.kind(), "tool failed");
        failure.to_string()
    })
}

/// [`asked`], for personal data: with a token that may not see it the server would leave it out, which
/// reads as if there were none, so that is refused in words first.
pub async fn asked_personal<T: Send + 'static>(
    tool: &'static str,
    ask: impl FnOnce(&Api) -> Result<T, ApiFailure> + Send + 'static,
) -> Result<Json<T>, String> {
    asked(tool, |api| if api.token()?.reads_personal_data { ask(api) } else { Err(ApiFailure::PersonalDataRefused) })
        .await
}

/// [`asked`], for a change: a token that only reads is told so in words first.
pub async fn asked_to_change<T: Send + 'static>(
    tool: &'static str,
    explanation: String,
    ask: impl FnOnce(&Api) -> Result<T, ApiFailure> + Send + 'static,
) -> Result<Json<T>, String> {
    asked(tool, move |api| {
        if explanation.trim().is_empty() {
            return Err(ApiFailure::BadInput(
                "explanation is empty: it tells the user, who approves this, what will change".into(),
            ));
        }
        if api.token()?.makes_changes { ask(api) } else { Err(ApiFailure::OnlyReads) }
    })
    .await
}

/// `query`, with these related records whole instead of as IDs.
pub fn expanding(mut query: Query, fields: &str) -> Query {
    query.push(("expand", fields.to_string()));
    query
}

pub fn optional_product(api: &Api, product: Option<&str>) -> Result<Option<Uuid>, ApiFailure> {
    product.map(|product| product_id(api, product)).transpose()
}

/// The ID of the product with this code or ID.
pub fn product_id(api: &Api, product: &str) -> Result<Uuid, ApiFailure> {
    #[derive(Deserialize)]
    struct Coded {
        id: Uuid,
        code: String,
    }
    let wanted = product.trim();
    if let Ok(id) = wanted.parse() {
        return Ok(id);
    }
    let mut query: Query = vec![("limit", "100".into())];
    loop {
        let page: Page<Coded> = api.get("/products", &query)?;
        if let Some(found) = page.items.iter().find(|found| found.code.eq_ignore_ascii_case(wanted)) {
            return Ok(found.id);
        }
        let Some(next) = page.next_cursor else {
            return Err(ApiFailure::BadInput(format!(
                "no product has the code `{wanted}`; list_products has them all"
            )));
        };
        query = vec![("limit", "100".into()), ("after", next)];
    }
}
