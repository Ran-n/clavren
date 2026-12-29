/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:20.056295
+ Revised: 	2026/12/29 12:43:20.056295
*/

//! The tools that change licences and the computers they are used on.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::{tool, tool_router};
use serde_json::json;
use ureq::http::Method;

use super::inputs::One;
use super::inputs::licences::{LicencesEdit, NewLicences};
use super::named::{LicencesNamed, Revocation};
use super::outputs::{Deleted, Done, Edited, Issued, Revoked, WithKeys};
use super::{asks_the_user, done};
use crate::asking::{asked_to_change, product_id};
use crate::inputs::parse_id;
use crate::keys::{self, Destination};
use crate::tools::Clavren;

#[tool_router(router = licences_router, vis = "pub(super)")]
impl Clavren {
    #[tool(
        description = "Issue licences for a product, for a customer (existing or new) or nobody in particular. The keys go to the user's clipboard or a file, never into the answer. If the keys couldn't be handed over the licences still exist: use keys_hand_over, never issue again.",
        annotations(title = "Issue licences", read_only_hint = false, destructive_hint = false, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_issue_licences(
        &self,
        Parameters(request): Parameters<NewLicences>,
    ) -> Result<Json<Issued>, String> {
        asked_to_change("change_issue_licences", request.explanation.clone(), |api| {
            request.holder.check(api)?;
            let product = product_id(api, &request.product)?;
            let (to, as_message) = (request.handing.keys_to, request.handing.as_message);
            let made: WithKeys = api.send(Method::POST, "/licences", &request.body(product)?)?;
            let bare = || made.licences.iter().map(|made| made.key.as_str()).collect::<Vec<_>>().join("\r\n");
            let text = made.message.clone().filter(|_| as_message).unwrap_or_else(bare);
            let to = to.unwrap_or(Destination::usual(made.licences.len()));
            Ok(Issued {
                keys: keys::hand_over(&text, to, "txt"),
                licences: made.licences.into_iter().map(|made| made.id).collect(),
                customer: made.customer.map(|customer| customer.id),
            })
        })
        .await
    }

    #[tool(
        description = "Change licences: their customer, when they end, notes, price, or why they were revoked. All of them change, or none.",
        annotations(title = "Change licences", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_edit_licences(
        &self,
        Parameters(request): Parameters<LicencesEdit>,
    ) -> Result<Json<Edited>, String> {
        asked_to_change("change_edit_licences", request.explanation.clone(), |api| {
            request.holder.check(api)?;
            api.send(Method::POST, "/licences/bulk/edit", &request.body()?)
        })
        .await
    }

    #[tool(
        description = "Revoke licences for good: their keys are deleted, and computers using them lock at their next check. It can't be undone. To let a customer change computers, use change_free_licence instead.",
        annotations(title = "Revoke licences", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_revoke_licences(
        &self,
        Parameters(request): Parameters<Revocation>,
    ) -> Result<Json<Revoked>, String> {
        asked_to_change("change_revoke_licences", request.licences.explanation.clone(), move |api| {
            let body = request.licences.checked(api)?.set("reason", request.reason).body();
            api.send(Method::POST, "/licences/bulk/revoke", &body)
        })
        .await
    }

    #[tool(
        description = "Free a licence from the computer it is in use on, so the same key works on another. The old computer (every one, for a test licence) locks at its next check. To free only one computer, use change_end_activation.",
        annotations(title = "Free a licence for another computer", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_free_licence(&self, Parameters(request): Parameters<One>) -> Result<Json<Done>, String> {
        asked_to_change("change_free_licence", request.explanation, move |api| {
            done(api, Method::POST, &format!("/licences/{}/reset", parse_id(&request.id)?), &json!({}))
        })
        .await
    }

    #[tool(
        description = "Delete licences with their keys and activations: computers using them lock at their next check, and nothing is left to look at. It can't be undone; change_revoke_licences keeps the record.",
        annotations(title = "Delete licences", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_delete_licences(
        &self,
        Parameters(request): Parameters<LicencesNamed>,
    ) -> Result<Json<Deleted>, String> {
        asked_to_change("change_delete_licences", request.explanation.clone(), move |api| {
            api.send(Method::POST, "/licences/bulk/delete", &request.checked(api)?.body())
        })
        .await
    }

    #[tool(
        description = "End one computer's use of a licence, by the activation's ID. It locks at its next check, and the key works on another computer.",
        annotations(title = "End a computer's activation", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_end_activation(&self, Parameters(request): Parameters<One>) -> Result<Json<Done>, String> {
        asked_to_change("change_end_activation", request.explanation, move |api| {
            done(api, Method::POST, &format!("/activations/{}/revoke", parse_id(&request.id)?), &json!({}))
        })
        .await
    }
}
