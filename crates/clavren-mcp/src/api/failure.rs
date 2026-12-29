/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:19.943988
+ Revised: 	2026/12/29 12:43:19.943988
*/

//! What went wrong with a request, in words Claude can act on.

use serde::Deserialize;

use crate::connection::ConnectionError;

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
    #[error(
        "this API token only reads. Only a token made with \"May make changes\" ticked can change something, on a server of \
         version 0.12.0 or newer; the user decides that on the dashboard's Account page"
    )]
    OnlyReads,
    #[error(
        "the connection failed, so the change may or may not have been made ({0}). Look with the reading tools before \
         trying again: a second try could do it twice"
    )]
    Uncertain(String),
    #[error(
        "the change was made, but the server's answer can't be read: this program and the server may be of different \
         versions ({0}). Never repeat it; look with the reading tools instead"
    )]
    MadeButUnread(String),
    #[error("the Clavren server refused it: {message} ({code})")]
    Refused { code: String, message: String },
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
            Self::OnlyReads => "token only reads",
            Self::Uncertain(_) => "uncertain",
            Self::MadeButUnread(_) => "made, but the answer is unreadable",
            Self::Refused { .. } => "refused",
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
pub struct Refusal {
    error: String,
    message: String,
}

/// `failure`, of a change that was sent: a server or a proxy that gave up may have done so after it was
/// made.
pub fn sent(failure: ApiFailure) -> ApiFailure {
    match failure {
        ApiFailure::Server { status: status @ (408 | 500..), code } => {
            ApiFailure::Uncertain(format!("{status} {code}"))
        }
        other => other,
    }
}

pub fn refused(status: u16, refusal: Refusal) -> ApiFailure {
    match (status, refusal.error.as_str()) {
        (_, "token_refused") => ApiFailure::TokenRefused,
        (_, "personal_data_refused") => ApiFailure::PersonalDataRefused,
        // a server that knows no tokens only sees that no session came
        (401, _) => ApiFailure::ServerTooOld,
        (_, "not_found" | "purchase_unknown") => ApiFailure::NotFound,
        (_, "invalid_request") => ApiFailure::BadInput(refusal.message),
        (409, code) if !code.is_empty() => ApiFailure::Refused { code: code.into(), message: refusal.message },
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
            (409, "product_code_taken", "refused it: limit must"),
            (500, "internal_error", "500 internal_error"),
            (302, "", "302 no Clavren error"),
        ] {
            let told = refused(status, refusal(code)).to_string();
            assert!(told.contains(part), "{status} {code}: {told}");
        }
    }

    #[test]
    fn a_change_the_server_gave_up_on_may_have_been_made() {
        for (status, code) in [(408, "request_timeout"), (500, "internal_error"), (502, ""), (504, "")] {
            let told = sent(refused(status, refusal(code))).to_string();
            assert!(told.contains("may or may not have been made") && told.contains(&status.to_string()), "{told}");
        }
        for (status, code) in [(404, "not_found"), (409, "product_code_taken"), (302, "")] {
            assert!(!matches!(sent(refused(status, refusal(code))), ApiFailure::Uncertain(_)), "{status}");
        }
    }
}
