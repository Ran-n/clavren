/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 12:05:22.946817
+ Revised: 	2026/12/24 12:16:50.552184
*/

//! Tokens and answers the client must not trust.

use clavren_protocol::token;
use ed25519_dalek::SigningKey;

use super::*;

/// Regression: a 200 answer without the fields Clavren sends (a proxy's page) wiped the saved
/// licence.
#[test]
fn an_answer_that_isnt_from_clavren_changes_nothing() {
    let computer = Computer::new();
    computer.server.set_mode(Mode::Garbage);
    assert_eq!(computer.start().activate(KEY).unwrap(), Outcome::Unreachable);
    assert_eq!(computer.start().status(), Outcome::NeedsActivation);

    computer.server.set_mode(Mode::Normal);
    let client = computer.activated();
    computer.advance(days(1));
    computer.server.set_mode(Mode::Garbage);
    assert!(matches!(client.check(), Err(Temporary::Server(_))));
    assert!(computer.start().status().is_licensed(), "the saved token is kept");
    assert!(client.needs_check(), "and the check is still due");
}

/// Regression: a token the client can't verify was stored anyway, which left the background
/// checker asking again at once, in a loop.
#[test]
fn a_token_the_client_cannot_verify_is_never_stored() {
    let computer = Computer::new();
    let client = computer.activated();
    let saved = computer.store.load().unwrap().unwrap();
    computer.advance(days(1));
    computer.server.set_mode(Mode::UntrustedToken);
    assert!(matches!(client.check(), Err(Temporary::Server(message)) if message.contains("can't be used")));
    assert_eq!(computer.store.load().unwrap().unwrap(), saved);
    assert!(client.status().is_licensed());

    let fresh = Computer::new();
    fresh.server.set_mode(Mode::UntrustedToken);
    assert_eq!(fresh.start().activate(KEY).unwrap(), Outcome::NeedsCheck, "activated, but not runnable yet");
    fresh.server.set_mode(Mode::Normal);
    assert!(fresh.start().check().unwrap().is_licensed());
}

#[test]
fn a_token_from_another_device_is_not_trusted() {
    let computer = Computer::new();
    computer.activated();
    let mut saved: serde_json::Value = serde_json::from_slice(&computer.store.load().unwrap().unwrap()).unwrap();
    saved["device_key"] = serde_json::json!(clavren_protocol::encoding::encode(&[9; 32]));
    computer.store.save(&serde_json::to_vec(&saved).unwrap()).unwrap();
    assert_eq!(computer.start().status(), Outcome::NeedsCheck);
}

#[test]
fn a_token_for_another_activation_is_not_trusted() {
    let computer = Computer::new();
    computer.activated();
    let mut saved: serde_json::Value = serde_json::from_slice(&computer.store.load().unwrap().unwrap()).unwrap();
    saved["activation"] = serde_json::json!(uuid::Uuid::from_u128(99));
    computer.store.save(&serde_json::to_vec(&saved).unwrap()).unwrap();
    assert_eq!(computer.start().status(), Outcome::NeedsCheck);
}

/// An activated computer whose saved state `edit` changed.
fn with_saved_state(edit: impl FnOnce(&mut serde_json::Value)) -> Computer {
    let computer = Computer::new();
    computer.activated();
    let mut saved = serde_json::from_slice(&computer.store.load().unwrap().unwrap()).unwrap();
    edit(&mut saved);
    computer.store.save(&serde_json::to_vec(&saved).unwrap()).unwrap();
    computer
}

#[test]
fn a_token_whose_times_are_past_the_calendar_still_runs() {
    // 9999-12-31T23:59:59Z, hours past the last time jiff holds, and as far as a claim goes
    for end in [253_402_300_799, i64::MAX] {
        let computer = with_saved_state(|saved| {
            let mut claims = token::unverified_claims(saved["token"].as_str().unwrap()).unwrap();
            (claims.lic_exp, claims.exp) = (Some(end), end);
            saved["token"] = token::sign(&claims, "v1", &SigningKey::from_bytes(&[42; 32])).into();
        });
        let last = Timestamp::MAX;
        assert_eq!(
            computer.start().status(),
            Outcome::Licensed { licence_expires_at: Some(last), offline_until: last, test: false }
        );
        computer.server.set_mode(Mode::Refuse("licence_expired", 403));
        assert_eq!(computer.start().check().unwrap(), Outcome::Expired { at: Some(last) });
        assert_eq!(computer.start().status(), Outcome::Expired { at: Some(last) }, "and it reads back");
    }
}

#[test]
fn a_damaged_clock_offset_counts_as_none() {
    for offset in [i64::MIN, -400_000_000_000, 400_000_000_000, i64::MAX] {
        let computer = with_saved_state(|saved| saved["clock_offset_seconds"] = offset.into());
        assert!(computer.start().status().is_licensed(), "{offset}");
    }
}

#[test]
fn a_clock_at_either_end_of_the_calendar_never_panics() {
    for time in [Timestamp::MIN, Timestamp::MAX] {
        // the server's clock stays right
        let computer = Computer::with_clock_behind(SignedDuration::ZERO);
        let client = computer.activated();
        computer.clock.set(time);
        assert_eq!(client.status(), Outcome::NeedsCheck, "{time}");
        assert!(client.needs_check(), "{time}");
        client.save_time_seen().unwrap();
        assert!(client.check().unwrap().is_licensed(), "{time}");
        client.time_until_due();
    }
}
