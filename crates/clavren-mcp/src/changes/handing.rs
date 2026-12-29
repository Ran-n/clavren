/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:20.019381
+ Revised: 	2026/12/29 12:43:20.019381
*/

//! The tools that give a licence key out: to the user, or into the chat when they ask for that.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::{tool, tool_router};
use serde::Deserialize;
use serde_json::json;
use ureq::http::Method;

use super::asks_the_user;
use super::inputs::licences::{Handing, KeyShown, KeysAsked};
use super::inputs::parse_ids;
use super::named::MOST_LOOKED_UP;
use super::outputs::{HandedOver, KeyInChat};
use crate::api::{Api, ApiFailure};
use crate::asking::asked_to_change;
use crate::inputs::parse_id;
use crate::keys::{self, Destination};
use crate::tools::Clavren;

#[tool_router(router = keys_router, vis = "pub(super)")]
impl Clavren {
    #[tool(
        description = "Give the user the keys of licences that exist, on their clipboard or in a file. You never see them; the audit log records it. A file of several is a CSV with the customers' names.",
        annotations(title = "Hand over licence keys", read_only_hint = false, destructive_hint = false, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn keys_hand_over(&self, Parameters(request): Parameters<KeysAsked>) -> Result<Json<HandedOver>, String> {
        asked_to_change("keys_hand_over", request.explanation, move |api| {
            let ids = parse_ids(&request.licences)?;
            let Handing { keys_to, as_message } = request.handing;
            let to = keys_to.unwrap_or(Destination::usual(ids.len()));
            if to == Destination::File && !as_message {
                let csv = api.send_for_text(Method::POST, "/licences/export", &json!({ "ids": ids }))?;
                return Ok(HandedOver { without_key: without_key(&csv)?, keys: keys::hand_over(&csv, to, "csv") });
            }
            if ids.len() > MOST_LOOKED_UP {
                return Err(ApiFailure::BadInput(format!(
                    "at most {MOST_LOOKED_UP} at a time this way; a file without messages takes 1000"
                )));
            }
            let texts =
                ids.iter().map(|id| key_text(api, &id.to_string(), as_message)).collect::<Result<Vec<_>, _>>()?;
            let between = if as_message { "\r\n\r\n" } else { "\r\n" };
            Ok(HandedOver { without_key: vec![], keys: keys::hand_over(&texts.join(between), to, "txt") })
        })
        .await
    }

    #[tool(
        description = "Show one licence's key here in the chat, where it stays and is sent to the AI's provider. Only when the user asked to see it in the chat; otherwise use keys_hand_over.",
        annotations(title = "Show a licence key in the chat", read_only_hint = false, destructive_hint = false, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn keys_show_in_chat(&self, Parameters(request): Parameters<KeyShown>) -> Result<Json<KeyInChat>, String> {
        asked_to_change("keys_show_in_chat", request.explanation, move |api| {
            let licence = parse_id(&request.licence)?.to_string();
            Ok(KeyInChat { text: key_text(api, &licence, request.as_message)? })
        })
        .await
    }
}

/// A licence's key, or the product's message with it.
fn key_text(api: &Api, licence: &str, as_message: bool) -> Result<String, ApiFailure> {
    #[derive(Deserialize)]
    struct Key {
        key: String,
    }
    #[derive(Deserialize)]
    struct Message {
        message: String,
    }
    let path = |what: &str| format!("/licences/{licence}/{what}");
    if as_message {
        api.send(Method::POST, &path("message"), &json!({})).map(|Message { message }| message)
    } else {
        api.send(Method::POST, &path("reveal"), &json!({})).map(|Key { key }| key)
    }
}

/// The licences whose key is missing in the server's export.
fn without_key(export: &str) -> Result<Vec<String>, ApiFailure> {
    #[derive(Deserialize)]
    struct Row {
        licence_id: String,
        key: String,
    }
    let rows = csv::Reader::from_reader(export.as_bytes()).into_deserialize().collect::<Result<Vec<Row>, _>>();
    // the parser's own message can quote a cell
    let rows = rows.map_err(|_| ApiFailure::Unreadable("the export isn't the CSV expected".into()))?;
    Ok(rows.into_iter().filter(|row| row.key.is_empty()).map(|row| row.licence_id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revoked_licence_is_told_apart_in_an_export() {
        let export = "licence_id,customer_name,key,state\r\n1,\"López, Ana\",,revoked\r\n2,Bo,AB-1,unused\r\n";
        assert_eq!(without_key(export).unwrap(), ["1"]);
        assert!(without_key("a,b\r\nAna,2\r\n").is_err_and(|failure| !failure.to_string().contains("Ana")));
    }
}
