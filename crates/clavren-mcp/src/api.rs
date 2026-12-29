/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.237048
+ Revised: 	2026/12/29 12:42:53.215678
*/

//! Asking the Clavren server and sending it changes, with the token, and what went wrong in words
//! Claude can act on.

use std::time::Duration;

use clavren_client::transport::secure_or_local;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use ureq::Body;
use ureq::http::{Method, Request, Response};
use ureq::tls::{RootCerts, TlsConfig};

use crate::connection::Connection;

mod failure;
pub use failure::ApiFailure;
use failure::{refused, sent};

const TIMEOUT: Duration = Duration::from_secs(20);
const USER_AGENT: &str = concat!("clavren-mcp/", env!("CARGO_PKG_VERSION"));

/// The token as the server knows it.
#[derive(Deserialize)]
pub struct TokenInUse {
    pub name: String,
    pub reads_personal_data: bool,
    /// Servers before 0.12.0 don't say: their tokens only read.
    #[serde(default)]
    pub makes_changes: bool,
}

/// What a request asks for, after `?`.
pub type Query = Vec<(&'static str, String)>;

pub struct Api {
    agent: ureq::Agent,
    connection: Connection,
}

impl Api {
    pub fn new(connection: Connection) -> Result<Self, ApiFailure> {
        // the token would cross the network readable
        if !secure_or_local(&connection.server) {
            return Err(ApiFailure::Insecure);
        }
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
        let mut config = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(TIMEOUT))
            .user_agent(USER_AGENT)
            // the token goes to the address the user gave and nowhere else
            .max_redirects(0)
            .http_status_as_error(false);
        if !connection.server.to_ascii_lowercase().starts_with("https:") {
            // plain http is only for this computer: a proxy of the environment's would read the token
            config = config.proxy(None);
        }
        Ok(Self { agent: config.build().into(), connection })
    }

    /// The token this program holds, and so whether it works.
    pub fn token(&self) -> Result<TokenInUse, ApiFailure> {
        // the address itself is unknown to a server without API tokens
        self.get("/tokens/current", &vec![]).map_err(|failure| match failure {
            ApiFailure::NotFound => ApiFailure::ServerTooOld,
            other => other,
        })
    }

    /// `path` under `/api/admin`, read as a `T`. The path and the status are logged, never the query
    /// or the answer.
    pub fn get<T: DeserializeOwned>(&self, path: &str, query: &Query) -> Result<T, ApiFailure> {
        let query = form_urlencoded::Serializer::new(String::new()).extend_pairs(query).finish();
        let request = self.request(Method::GET, &format!("{path}?{query}")).body(()).map_err(unreachable)?;
        let response = self.agent.run(request).map_err(unreachable)?;
        read(&answer(path, response, ApiFailure::Unreachable)?)
    }

    /// Sends a change, and reads the answer as a `T`.
    pub fn send<T: DeserializeOwned>(&self, method: Method, path: &str, body: &Value) -> Result<T, ApiFailure> {
        read_made(&self.send_for_text(method, path, body)?)
    }

    /// Sends a change whose answer isn't JSON, or says nothing. The path and the status are logged,
    /// never the body or the answer, which can hold a licence key.
    pub fn send_for_text(&self, method: Method, path: &str, body: &Value) -> Result<String, ApiFailure> {
        let request = self
            .request(method, path)
            .header("content-type", "application/json")
            .body(body.to_string())
            .map_err(unreachable)?;
        let response = self.agent.run(request).map_err(|error| ApiFailure::Uncertain(error.to_string()))?;
        answer(path, response, ApiFailure::Uncertain).map_err(sent)
    }

    /// `path` is under `/api/admin`.
    fn request(&self, method: Method, path: &str) -> ureq::http::request::Builder {
        let Connection { server, token } = &self.connection;
        Request::builder()
            .method(method)
            .uri(format!("{server}/api/admin{path}"))
            .header("authorization", format!("Bearer {token}"))
    }
}

fn unreachable(error: impl std::fmt::Display) -> ApiFailure {
    ApiFailure::Unreachable(error.to_string())
}

/// The text of a good answer; `cut_off` says what a connection that broke meanwhile means.
fn answer(
    path: &str,
    mut response: Response<Body>,
    cut_off: impl Fn(String) -> ApiFailure,
) -> Result<String, ApiFailure> {
    let status = response.status();
    tracing::info!(path, status = status.as_u16(), "asked the server");
    let text = response.body_mut().read_to_string().map_err(|error| cut_off(error.to_string()))?;
    if status.is_success() {
        Ok(text)
    } else {
        Err(refused(status.as_u16(), serde_json::from_str(&text).unwrap_or_default()))
    }
}

/// serde's own message can quote the value it stumbled on, which may be someone's name.
fn read<T: DeserializeOwned>(text: &str) -> Result<T, ApiFailure> {
    serde_json::from_str(text).map_err(|error| ApiFailure::Unreadable(format!("at character {}", error.column())))
}

/// [`read`], for the answer to a change that went well: unreadable or not, the change was made.
fn read_made<T: DeserializeOwned>(text: &str) -> Result<T, ApiFailure> {
    read(text).map_err(|failure| match failure {
        ApiFailure::Unreadable(why) => ApiFailure::MadeButUnread(why),
        other => other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_whose_answer_is_unreadable_was_made() {
        let told = read_made::<TokenInUse>("{\"licence\": \"Ana\"}").err().unwrap().to_string();
        assert!(
            told.contains("the change was made") && told.contains("Never repeat") && !told.contains("Ana"),
            "{told}"
        );
    }

    #[test]
    fn the_token_is_never_sent_unencrypted() {
        let connection = |server: &str| Connection { server: server.into(), token: "t".into() };
        assert!(matches!(Api::new(connection("http://licences.example.com")), Err(ApiFailure::Insecure)));
        assert!(Api::new(connection("https://licences.example.com")).is_ok());
        assert!(Api::new(connection("http://127.0.0.1:8080")).is_ok());
    }
}
