// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.636550
//+ Revised: 	2026/11/22 00:10:49.636550
// -----------------------------------------------------------------------------

//! The proxies whose reports of the client's address are believed, and their header.

use super::*;

#[test]
fn trusting_no_proxy_is_possible() {
    assert!(with(&[(TRUSTED_PROXIES_VAR, "none")]).unwrap().proxies.trusted.is_empty());
}

#[test]
fn invalid_proxy_settings_are_rejected() {
    assert_invalid(with(&[(TRUSTED_PROXIES_VAR, "127.0.0.1, cloudflared")]), TRUSTED_PROXIES_VAR);
    assert_invalid(with(&[(CLIENT_IP_HEADER_VAR, "not a header")]), CLIENT_IP_HEADER_VAR);
}
