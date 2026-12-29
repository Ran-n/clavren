/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.658613
+ Revised: 	2026/12/29 12:43:00.552147
*/

//! Who may read: a signed-in admin, who sees everything, or an API token, which sees personal data
//! only when it was made to. An endpoint opens to tokens by taking a [`Reader`] instead of an
//! [`Admin`]; it then asks the reader before it searches by, expands or shows personal data.

use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use chrono::{DateTime, TimeDelta, Utc};

use super::repository::{self, ApiToken, FoundToken};
use crate::admin_auth::guard::Admin;
use crate::admin_auth::sessions::{TOUCH_INTERVAL_SECONDS, token_hash};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::expand::Expand;

pub struct Reader {
    pub at: DateTime<Utc>,
    sees_personal_data: bool,
}

impl Reader {
    /// `view` as this reader may see it: `without` removes the personal data for one that may not.
    pub fn show<T>(&self, view: T, without: impl FnOnce(T) -> T) -> T {
        if self.sees_personal_data { view } else { without(view) }
    }

    /// Refuses a reader that may not see personal data.
    pub fn require_personal_data(&self) -> Result<(), ApiError> {
        if self.sees_personal_data { Ok(()) } else { Err(ApiError::personal_data_refused()) }
    }

    /// Refuses a search by text to a reader that may not see what it searches: whether a name is
    /// found says that it is there.
    pub fn check_search(&self, texts: &[&Option<String>]) -> Result<(), ApiError> {
        if texts.iter().any(|text| text.is_some()) { self.require_personal_data() } else { Ok(()) }
    }

    /// Refuses expanding a customer to a reader that may not see them.
    pub fn check_expand(&self, expand: &Expand) -> Result<(), ApiError> {
        if expand.has("customer") || expand.nested("licence").has("customer") {
            self.require_personal_data()
        } else {
            Ok(())
        }
    }
}

impl FromRequestParts<AppState> for Reader {
    type Rejection = ApiError;

    /// A request with an `Authorization` header is judged by it alone, never by a cookie beside it.
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        if parts.headers.contains_key(header::AUTHORIZATION) {
            let TokenInUse(token) = TokenInUse::from_request_parts(parts, state).await?;
            return Ok(Self { at: state.clock.now(), sees_personal_data: token.reads_personal_data });
        }
        let admin = Admin::from_request_parts(parts, state).await?;
        Ok(Self { at: admin.actor.at, sees_personal_data: true })
    }
}

/// The API token a request carries, when it is good.
pub struct TokenInUse(pub ApiToken);

impl FromRequestParts<AppState> for TokenInUse {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        // a reader changes nothing, whatever endpoint takes one by mistake
        if !parts.method.is_safe() {
            return Err(ApiError::token_refused());
        }
        Ok(Self(token_of(parts, state).await?.token))
    }
}

/// The good token a request carries, and whose it is; notes its use.
pub(super) async fn token_of(parts: &Parts, state: &AppState) -> Result<FoundToken, ApiError> {
    let text = bearer(parts).ok_or_else(ApiError::token_refused)?;
    let found = repository::find_by_hash(&state.pool, &token_hash(text)).await?.ok_or_else(ApiError::token_refused)?;
    let (token, now) = (&found.token, state.clock.now());
    if token.last_used_at.is_none_or(|used| now - used > TimeDelta::seconds(TOUCH_INTERVAL_SECONDS)) {
        repository::record_use(&state.pool, token.id, now).await?;
    }
    Ok(found)
}

/// The token of an `Authorization: Bearer` header.
pub fn bearer(parts: &Parts) -> Option<&str> {
    let (scheme, token) = parts.headers.get(header::AUTHORIZATION)?.to_str().ok()?.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}
