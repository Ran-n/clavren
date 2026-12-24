// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 10:48:18.703193
//+ Revised: 	2026/11/23 10:48:18.703193
// -----------------------------------------------------------------------------

//! Purchases that are refused, not started, or left as they were, and paid keys that can't be
//! activated.

use clavren_client::MAX_KEYS;
use serde_json::json;

use super::*;
use crate::fake_server::Scripted;

#[test]
fn every_refusal_of_starting_says_why_and_keeps_nothing() {
    for (code, status, expected) in [
        ("invalid_request", 400, Bought::InvalidQuantity),
        ("product_unavailable", 404, Bought::ProductUnavailable),
        ("payments_unavailable", 503, Bought::PaymentsUnavailable),
        ("rate_limited", 429, Bought::RateLimited { retry_after: Duration::from_secs(120) }),
        ("internal_error", 500, Bought::Unreachable),
    ] {
        let computer = Computer::new();
        computer.server.set_mode(Mode::Refuse(code, status));
        let client = computer.start();
        assert_eq!(client.buy(1).unwrap(), expected, "{code}");
        assert_eq!(client.status(), Outcome::NeedsActivation, "{code}");
    }
    for mode in [Mode::Offline, Mode::Garbage] {
        let computer = Computer::new();
        computer.server.set_mode(mode.clone());
        assert_eq!(computer.start().buy(1).unwrap(), Bought::Unreachable, "{mode:?}");
    }
}

#[test]
fn a_quantity_outside_1_to_10_sends_nothing() {
    let computer = Computer::new();
    let client = computer.start();
    for quantity in [0, MAX_KEYS + 1] {
        assert_eq!(client.buy(quantity).unwrap(), Bought::InvalidQuantity, "{quantity}");
    }
    assert_eq!(computer.server.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn a_licensed_computer_buys_nothing() {
    let computer = Computer::new();
    let client = computer.start();
    assert!(client.activate("BRN-79YN-44XQ-W025-377Z").unwrap().is_licensed());
    let calls = computer.server.calls.load(Ordering::SeqCst);
    assert_eq!(client.buy(1).unwrap(), Bought::AlreadyLicensed);
    assert_eq!(computer.server.calls.load(Ordering::SeqCst), calls, "nothing sent");
}

#[test]
fn a_purchase_replaces_a_revoked_licence() {
    let computer = Computer::new();
    let client = computer.start();
    assert!(client.activate("BRN-79YN-44XQ-W025-377Z").unwrap().is_licensed());
    computer.server.set_mode(Mode::Refuse("licence_revoked", 403));
    computer.advance(TimeDelta::days(1));
    assert_eq!(client.check().unwrap(), Outcome::Revoked);
    computer.server.set_mode(Mode::Normal);
    assert!(matches!(client.buy(1).unwrap(), Bought::Started { .. }));
    assert_eq!(client.status(), Outcome::PurchasePending);
}

#[test]
fn a_purchase_started_without_its_secret_counts_as_not_started() {
    let computer = Computer::new();
    computer.server.script("/api/v1/purchases", Scripted::Answer(201, serde_json::Value::Null));
    let client = computer.start();
    assert_eq!(client.buy(1).unwrap(), Bought::Unreachable);
    assert_eq!(client.status(), Outcome::NeedsActivation, "nothing waits: there is no secret to ask with");
}

#[test]
fn a_question_that_fails_changes_nothing() {
    let computer = Computer::new();
    let client = computer.bought(1);
    computer.server.set_mode(Mode::Offline);
    assert!(matches!(client.check(), Err(Temporary::Unreachable(_))));
    computer.server.set_mode(Mode::Garbage);
    assert!(matches!(client.check(), Err(Temporary::Server(_))));
    computer.server.set_mode(Mode::Refuse("rate_limited", 429));
    assert!(matches!(client.check(), Err(Temporary::RateLimited(_))));
    computer.server.set_mode(Mode::Refuse("internal_error", 500));
    assert!(matches!(client.check(), Err(Temporary::Server(_))));
    assert_eq!(client.status(), Outcome::PurchasePending);
    computer.server.set_mode(Mode::Normal);
    computer.sell(Sale::Paid(1));
    assert!(client.check().unwrap().is_licensed(), "asked again once the server answers");
}

#[test]
fn a_paid_key_that_cannot_be_activated_yet_is_tried_again() {
    let limited = Scripted::Answer(429, json!({ "error": "rate_limited", "message": "no" }));
    for (activating, unreachable) in [(Scripted::Offline, true), (limited, false)] {
        let computer = Computer::new();
        let client = computer.bought(2);
        computer.sell(Sale::Paid(2));
        computer.server.script("/api/v1/activations", activating);
        match client.check() {
            Err(Temporary::Unreachable(_)) => assert!(unreachable),
            Err(Temporary::RateLimited(wait)) => assert_eq!((unreachable, wait), (false, Duration::from_secs(120))),
            other => panic!("{other:?}"),
        }
        assert_eq!(client.status(), Outcome::PurchasePending, "still waiting, so the next check tries again");
        assert_eq!(client.purchased_keys().unwrap(), Vec::<String>::new());
    }
}

#[test]
fn a_paid_key_the_server_refuses_ends_the_purchase_but_keeps_its_keys() {
    let computer = Computer::new();
    let client = computer.bought(2);
    computer.sell(Sale::Paid(2));
    let elsewhere = json!({ "error": "already_activated", "message": "no" });
    computer.server.script("/api/v1/activations", Scripted::Answer(409, elsewhere));
    assert_eq!(client.check().unwrap(), Outcome::AlreadyActivatedElsewhere);
    assert_eq!(client.status(), Outcome::NeedsActivation, "asking again would say the same");
    assert_eq!(client.purchased_keys().unwrap(), &PURCHASED_KEYS[..2], "the buyer paid: the keys are shown");
}

#[test]
fn a_key_typed_while_waiting_stays_and_the_paid_keys_are_still_collected() {
    let computer = Computer::new();
    let client = computer.bought(2);
    assert!(client.activate("BRN-79YN-44XQ-W025-377Z").unwrap().is_licensed());
    assert!(client.needs_check(), "the purchase is still asked about");
    assert!(client.check().unwrap().is_licensed(), "waiting never shows on a licensed computer");
    assert_eq!(client.time_until_due(), Duration::from_secs(15 * 60), "with a licence check each, so not every minute");
    computer.sell(Sale::Paid(2));
    computer.advance(TimeDelta::minutes(15));
    assert!(client.check().unwrap().is_licensed());
    assert_eq!(computer.server.activated_keys.lock().unwrap().len(), 1, "the paid key wasn't activated too");
    assert_eq!(client.time_until_due(), Duration::from_secs(24 * 3600), "only the licence is left to check");
    assert_eq!(client.purchased_keys().unwrap(), &PURCHASED_KEYS[..2]);
}

#[test]
fn a_purchase_that_ends_or_fails_never_touches_a_licence_typed_meanwhile() {
    let failing = Scripted::Answer(500, json!({ "error": "internal_error", "message": "no" }));
    for (sale, scripted) in
        [(Sale::Ended, None), (Sale::Pending, Some(failing)), (Sale::Pending, Some(Scripted::Offline))]
    {
        let computer = Computer::new();
        let client = computer.bought(1);
        assert!(client.activate("BRN-79YN-44XQ-W025-377Z").unwrap().is_licensed());
        computer.sell(sale.clone());
        if let Some(scripted) = scripted {
            computer.server.script("/purchases/status", scripted);
        }
        computer.advance(TimeDelta::days(1));
        assert!(client.check().unwrap().is_licensed(), "{sale:?}");
        assert!(!client.needs_check(), "{sale:?}: a failing question waits its interval too");
    }
}

#[test]
fn keys_nobody_read_yet_survive_the_next_purchase() {
    let computer = Computer::new();
    let client = computer.bought(1);
    computer.sell(Sale::Paid(1));
    assert!(client.check().unwrap().is_licensed());
    computer.server.set_mode(Mode::Refuse("licence_revoked", 403));
    computer.advance(TimeDelta::days(1));
    assert_eq!(client.check().unwrap(), Outcome::Revoked);
    computer.server.set_mode(Mode::Normal);
    assert!(matches!(client.buy(1).unwrap(), Bought::Started { .. }));
    computer.sell(Sale::Paid(2));
    assert!(client.check().unwrap().is_licensed());
    let keys = client.purchased_keys().unwrap();
    assert_eq!(
        keys,
        [PURCHASED_KEYS[0], PURCHASED_KEYS[1], PURCHASED_KEYS[0]],
        "the new ones first, then the unread one"
    );
}
