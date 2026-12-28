/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.237048
+ Revised: 	2026/12/29 00:48:08.592689
*/

//! Asking the Clavren server: `GET` with the token, and what went wrong in words Claude can act on.
//! It has no way to send anything but a `GET`.

use std::time::Duration;

use clavren_client::transport::secure_or_local;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use ureq::tls::{RootCerts, TlsConfig};

use crate::connection::{Connection, ConnectionError};

const TIMEOUT: Duration = Duration::from_secs(20);
const USER_AGENT: &str = concat!("clavren-mcp/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, thiserror::Error)]
pub enum ApiFailure {
    #[error(transparent)]
    Connection(#[from] ConnectionError),
    #[error("the server's address must start with https://")]
    Insecure,
    #[error("the Clavren server can't be reached: {0}")]
    Unreachable(String),
    #[error(
        "the Clavren server refused the API token: it was revoked, or belongs to another server. The user has to make a \
         new one on the dashboard's Account page and run `clavren-mcp login` again"
    )]
    TokenRefused,
    #[error("the Clavren server takes no API tokens: it is older than 0.11.0 and has to be updated first")]
    ServerTooOld,
    #[error(
        "this API token may not see personal data. Only a token made with \"May see personal data\" ticked can; the user \
         decides that on the dashboard's Account page"
    )]
    PersonalDataRefused,
    #[error("there is nothing with that ID")]
    NotFound,
    #[error("{0}")]
    BadInput(String),
    #[error("the Clavren server answered with an error ({status} {code})")]
    Server { status: u16, code: String },
    #[error(
        "the Clavren server's answer can't be read: this program and the server may be of different versions ({0})"
    )]
    Unreadable(String),
}

impl ApiFailure {
    /// What kind of failure, for the log: the message can hold what was asked, such as someone's name.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Connection(_) => "connection",
            Self::Insecure => "insecure address",
            Self::Unreachable(_) => "unreachable",
            Self::TokenRefused => "token refused",
            Self::ServerTooOld => "server too old",
            Self::PersonalDataRefused => "personal data refused",
            Self::NotFound => "not found",
            Self::BadInput(_) => "bad input",
            Self::Server { .. } => "server error",
            Self::Unreadable(_) => "unreadable answer",
        }
    }
}

/// The server's error body.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Refusal {
    error: String,
    message: String,
}

/// The token as the server knows it.
#[derive(Deserialize)]
pub struct TokenInUse {
    pub name: String,
    pub reads_personal_data: bool,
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
        let server = &self.connection.server;
        let mut response = self
            .agent
            .get(format!("{server}/api/admin{path}?{query}"))
            .header("authorization", format!("Bearer {}", self.connection.token))
            .call()
            .map_err(|error| ApiFailure::Unreachable(error.to_string()))?;
        let status = response.status().as_u16();
        tracing::info!(path, status, "asked the server");
        let text = response.body_mut().read_to_string().map_err(|error| ApiFailure::Unreachable(error.to_string()))?;
        if status != 200 {
            return Err(refused(status, serde_json::from_str(&text).unwrap_or_default()));
        }
        // serde's own message can quote the value it stumbled on, which may be someone's name
        serde_json::from_str(&text).map_err(|error| ApiFailure::Unreadable(format!("at character {}", error.column())))
    }
}

fn refused(status: u16, refusal: Refusal) -> ApiFailure {
    match (status, refusal.error.as_str()) {
        (_, "token_refused") => ApiFailure::TokenRefused,
        (_, "personal_data_refused") => ApiFailure::PersonalDataRefused,
        // a server that knows no tokens only sees that no session came
        (401, _) => ApiFailure::ServerTooOld,
        (_, "not_found" | "purchase_unknown") => ApiFailure::NotFound,
        (_, "invalid_request") => ApiFailure::BadInput(refusal.message),
        (_, "") => ApiFailure::Server { status, code: "no Clavren error".into() },
        _ => ApiFailure::Server { status, code: refusal.error },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(error: &str) -> Refusal {
        Refusal { error: error.into(), message: "limit must be between 1 and 100".into() }
    }

    #[test]
    fn each_refusal_says_what_to_do() {
        for (status, code, part) in [
            (401, "token_refused", "make a new one"),
            (401, "unauthorized", "older than 0.11.0"),
            (403, "personal_data_refused", "may not see personal data"),
            (404, "not_found", "nothing with that ID"),
            (400, "invalid_request", "limit must be between"),
            (500, "internal_error", "500 internal_error"),
            (302, "", "302 no Clavren error"),
        ] {
            let told = refused(status, refusal(code)).to_string();
            assert!(told.contains(part), "{status} {code}: {told}");
        }
    }

    #[test]
    fn the_token_is_never_sent_unencrypted() {
        let connection = |server: &str| Connection { server: server.into(), token: "t".into() };
        assert!(matches!(Api::new(connection("http://licences.example.com")), Err(ApiFailure::Insecure)));
        assert!(Api::new(connection("https://licences.example.com")).is_ok());
        assert!(Api::new(connection("http://127.0.0.1:8080")).is_ok());
    }
}
