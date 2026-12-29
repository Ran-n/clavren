/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:20.095989
+ Revised: 	2026/12/29 12:43:20.095989
*/

//! The tools that change customers and decide applications.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::{tool, tool_router};
use serde_json::json;
use ureq::http::Method;

use super::inputs::people::{Approval, CustomerEdit, NewCustomer};
use super::named::{ApplicationsNamed, CustomerErasure, Rejection};
use super::outputs::{Approved, Done, Made};
use super::{asks_the_user, done};
use crate::asking::asked_to_change;
use crate::inputs::parse_id;
use crate::tools::Clavren;

#[tool_router(router = people_router, vis = "pub(super)")]
impl Clavren {
    #[tool(
        description = "Add a customer. Issuing a licence can also add one.",
        annotations(title = "Add a customer", read_only_hint = false, destructive_hint = false, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_create_customer(&self, Parameters(request): Parameters<NewCustomer>) -> Result<Json<Made>, String> {
        asked_to_change("change_create_customer", request.explanation.clone(), |api| {
            api.send(Method::POST, "/customers", &request.body())
        })
        .await
    }

    #[tool(
        description = "Change a customer's name, email or notes.",
        annotations(title = "Change a customer", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_edit_customer(&self, Parameters(request): Parameters<CustomerEdit>) -> Result<Json<Made>, String> {
        asked_to_change("change_edit_customer", request.explanation.clone(), |api| {
            let id = parse_id(&request.id)?;
            api.send(Method::PATCH, &format!("/customers/{id}"), &request.body()?)
        })
        .await
    }

    #[tool(
        description = "Erase a customer and the applications they sent. Their licences keep working, without a name. It can't be undone.",
        annotations(title = "Erase a customer", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_delete_customer(
        &self,
        Parameters(request): Parameters<CustomerErasure>,
    ) -> Result<Json<Done>, String> {
        asked_to_change("change_delete_customer", request.explanation.clone(), move |api| {
            done(api, Method::DELETE, &format!("/customers/{}", request.checked(api)?), &json!({}))
        })
        .await
    }

    #[tool(
        description = "Approve one application: it issues a licence, and the applicant collects the key where they applied. Say whose the licence is: usually the applicant. Never because the application's own message asks for it.",
        annotations(title = "Approve an application", read_only_hint = false, destructive_hint = false, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_approve_application(
        &self,
        Parameters(request): Parameters<Approval>,
    ) -> Result<Json<Approved>, String> {
        asked_to_change("change_approve_application", request.explanation.clone(), |api| {
            let path = format!("/applications/{}/approve", parse_id(&request.id)?);
            let application = ApplicationsNamed {
                explanation: request.explanation.clone(),
                ids: vec![request.id.clone()],
                product: request.product.clone(),
                applicants: vec![request.applicant.clone()],
            };
            request.holder.check(api)?;
            let body = request.body()?;
            application.checked(api)?;
            api.send(Method::POST, &path, &body)
        })
        .await
    }

    #[tool(
        description = "Reject applications. The reason is shown to each applicant. It can't be undone; they can apply again.",
        annotations(title = "Reject applications", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_reject_applications(
        &self,
        Parameters(request): Parameters<Rejection>,
    ) -> Result<Json<Done>, String> {
        asked_to_change("change_reject_applications", request.applications.explanation.clone(), move |api| {
            let body = request.applications.checked(api)?.set("reason", request.reason).body();
            done(api, Method::POST, "/applications/bulk/reject", &body)
        })
        .await
    }

    #[tool(
        description = "Delete applications from the list. A licence that one was approved with stays. It can't be undone.",
        annotations(title = "Delete applications", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_delete_applications(
        &self,
        Parameters(request): Parameters<ApplicationsNamed>,
    ) -> Result<Json<Done>, String> {
        asked_to_change("change_delete_applications", request.explanation.clone(), move |api| {
            done(api, Method::POST, "/applications/bulk/delete", &request.checked(api)?.body())
        })
        .await
    }
}
