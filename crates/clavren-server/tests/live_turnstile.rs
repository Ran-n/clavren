// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:51.015298
//+ Revised: 	2026/11/22 00:10:51.015298
// -----------------------------------------------------------------------------

//! The web form's human check against Cloudflare's real Turnstile service, with the test keys
//! Cloudflare publishes (https://developers.cloudflare.com/turnstile/troubleshooting/testing/):
//! a change in Cloudflare's answer format would otherwise go unseen, since every other test uses
//! a local fake. Only with `cargo test --features live`; offline, it says so and passes.

#![cfg(feature = "live")]
#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

use std::net::{IpAddr, Ipv4Addr};

use clavren::applications::human_check::{HumanCheck, Turnstile};
use clavren::config::{DEFAULT_TURNSTILE_VERIFY_URL, TurnstileSettings};

const ALWAYS_PASSES_SITE: &str = "1x00000000000000000000AA";
const ALWAYS_PASSES_SECRET: &str = "1x0000000000000000000000000000000AA";
const ALWAYS_FAILS_SECRET: &str = "2x0000000000000000000000000000000AA";
/// What Cloudflare's test widgets hand the page.
const DUMMY_ANSWER: &str = "XXXX.DUMMY.TOKEN.XXXX";
const CLIENT: IpAddr = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7));

fn turnstile(secret: &str) -> Turnstile {
    Turnstile::new(TurnstileSettings {
        site_key: ALWAYS_PASSES_SITE.into(),
        secret: secret.into(),
        verify_url: DEFAULT_TURNSTILE_VERIFY_URL.into(),
    })
}

/// `None` when Cloudflare couldn't be reached at all: there is nothing to test offline.
async fn verdict(secret: &str) -> Option<bool> {
    match turnstile(secret).verify(DUMMY_ANSWER, CLIENT).await {
        Ok(verdict) => Some(verdict),
        Err(reason) if is_offline(&reason) => {
            eprintln!("skipped: offline ({reason})");
            None
        }
        Err(reason) => panic!("Turnstile couldn't decide: {reason}"),
    }
}

fn is_offline(reason: &str) -> bool {
    let reason = reason.to_ascii_lowercase();
    ["dns", "resolve", "lookup", "connect", "timed out", "timeout", "network"].iter().any(|word| reason.contains(word))
}

#[tokio::test]
async fn the_always_passing_test_secret_accepts() {
    if let Some(verdict) = verdict(ALWAYS_PASSES_SECRET).await {
        assert!(verdict, "Cloudflare's always-passing test secret refused the dummy answer");
    }
}

#[tokio::test]
async fn the_always_failing_test_secret_refuses_as_the_form_does() {
    if let Some(verdict) = verdict(ALWAYS_FAILS_SECRET).await {
        assert!(!verdict, "Cloudflare's always-failing test secret accepted the dummy answer");
    }
}
