// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.512788
//+ Revised: 	2026/11/22 00:10:49.512788
// -----------------------------------------------------------------------------

//! The address the server listens on, and the public URL: its shape and its scheme.

use super::*;

#[test]
fn an_invalid_listen_address_is_rejected() {
    assert_invalid(with(&[(LISTEN_VAR, "localhost")]), LISTEN_VAR);
}

#[test]
fn the_public_url_loses_its_trailing_slash() {
    let config = with(&[(PUBLIC_URL_VAR, "https://licences.example.com/")]).unwrap();
    assert_eq!(config.public_url, "https://licences.example.com");
}

#[test]
fn plain_http_is_only_allowed_for_localhost_and_turns_secure_cookies_off() {
    let local = with(&[(PUBLIC_URL_VAR, "http://localhost:8080")]).unwrap();
    assert!(!local.admin.secure_cookies);
    assert!(with(&[(PUBLIC_URL_VAR, "http://127.0.0.1")]).is_ok());
    assert_invalid(with(&[(PUBLIC_URL_VAR, "http://licences.example.com")]), PUBLIC_URL_VAR);
}

#[test]
fn the_public_url_must_be_scheme_and_host_only() {
    for value in ["licences.example.com", "https://", "https://example.com/path", "ftp://example.com"] {
        assert_invalid(with(&[(PUBLIC_URL_VAR, value)]), PUBLIC_URL_VAR);
    }
}
