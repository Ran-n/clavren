/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 11:09:42.347004
+ Revised: 	2026/12/29 12:42:56.887096
*/

//! The tools that change something on the server (`change_`) or give a licence key out (`keys_`).
//! Every one carries [`asks_the_user`], so Claude Code asks the user before each call, whatever its
//! permission mode or rules allow; and the server only takes them from a token made to change things.
//! The administrator's account and the server's updates have no tool, and the token opens neither.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::MetaObject;
use serde_json::Value;
use ureq::http::Method;

use crate::api::{Api, ApiFailure};
use crate::tools::Clavren;

mod handing;
mod inputs;
mod licences;
mod named;
mod outputs;
mod people;
mod products;

use outputs::Done;

impl Clavren {
    pub(crate) fn changes_router() -> ToolRouter<Self> {
        Self::products_router() + Self::licences_router() + Self::people_router() + Self::keys_router()
    }
}

/// Has Claude Code show its question and wait for the user on every call. A rule that allows the tool
/// doesn't skip it (tried with 2.1.358, in auto mode).
fn asks_the_user() -> MetaObject {
    let mut meta = serde_json::Map::new();
    meta.insert("anthropic/requiresUserInteraction".into(), Value::Bool(true));
    MetaObject(meta)
}

/// Sends a change whose answer has nothing for Claude.
fn done(api: &Api, method: Method, path: &str, body: &Value) -> Result<Done, ApiFailure> {
    api.send_for_text(method, path, body).map(|_| Done { done: true })
}
