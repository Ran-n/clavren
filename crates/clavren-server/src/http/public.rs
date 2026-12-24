// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 03:17:40.970020
//+ Revised: 	2026/11/23 10:48:19.127068
// -----------------------------------------------------------------------------

//! What the public endpoints people use without a licence (applications, purchases) share: one
//! request counted per client address, and refusals logged without what the person sent.

use std::net::IpAddr;

use chrono::{DateTime, Utc};
use clavren_protocol::wire::ErrorCode;

use super::client_ip::limit_key;
use super::error::ApiError;
use super::rate_limit::FailureLimiter;

/// Counts the request against `ip`'s allowance; `rate_limited` once it is used up.
pub fn limit(limiter: &FailureLimiter, ip: IpAddr, now: DateTime<Utc>) -> Result<(), ApiError> {
    limiter.hit(&limit_key(ip), now).map_err(ApiError::rate_limited)
}

/// Logs a refusal (never a secret, a name, an email or a key) and adds the server's time.
/// Internal errors are logged where they happen.
pub fn refused(error: ApiError, what: &str, ip: IpAddr, now: DateTime<Utc>) -> ApiError {
    if error.code() != ErrorCode::InternalError.as_str() {
        tracing::warn!(%ip, code = error.code(), "{what} refused");
    }
    error.at(now)
}
