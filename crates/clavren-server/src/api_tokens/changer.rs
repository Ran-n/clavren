/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 11:09:44.491455
+ Revised: 	2026/12/29 12:42:59.975764
*/

//! Who may change something: a signed-in admin, or an API token made to. An endpoint opens to such
//! tokens by taking a [`Changer`] instead of an [`Admin`]. The admin's account (password, codes,
//! devices, tokens) and the server's updates never do, so a token that leaks can't lock the admin
//! out, make itself another or replace the program.

use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;

use super::reader;
use crate::admin_auth::guard::Admin;
use crate::audit::Actor;
use crate::http::AppState;
use crate::http::client_ip::ClientIp;
use crate::http::error::ApiError;

/// The admin the change is made as. The audit log names the token too, when there is one.
pub struct Changer(pub Admin);

impl FromRequestParts<AppState> for Changer {
    type Rejection = ApiError;

    /// A request with an `Authorization` header is judged by it alone, never by a cookie beside it.
    /// It needs no CSRF token: no browser adds that header by itself.
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        if !parts.headers.contains_key(header::AUTHORIZATION) {
            return Ok(Self(Admin::from_request_parts(parts, state).await?));
        }
        let found = reader::token_of(parts, state).await?;
        if !found.token.makes_changes {
            return Err(ApiError::token_refused());
        }
        let ClientIp(ip) = ClientIp::from_request_parts(parts, state).await?;
        let actor = Actor::admin(found.admin_user_id, ip, state.clock.now()).through(found.token.id);
        Ok(Self(Admin { id: found.admin_user_id, actor, username: found.username }))
    }
}
