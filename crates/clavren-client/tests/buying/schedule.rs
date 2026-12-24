// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 10:48:18.802080
//+ Revised: 	2026/11/23 10:48:18.802080
// -----------------------------------------------------------------------------

//! How often a waiting purchase is asked about: at once, every minute for the first 30 minutes
//! (the buyer is likely paying), then every 15 minutes, as an application.

use clavren_client::{PURCHASE_CHECK_INTERVAL, PURCHASE_FAST_CHECKS};

use super::*;

const MINUTE: Duration = Duration::from_secs(60);

#[test]
fn a_purchase_is_asked_about_every_minute_at_first() {
    let computer = Computer::new();
    let client = computer.bought(1);
    assert_eq!(client.time_until_due(), Duration::ZERO);
    assert_eq!(client.check().unwrap(), Outcome::PurchasePending);
    assert_eq!((client.time_until_due(), PURCHASE_CHECK_INTERVAL), (MINUTE, MINUTE));
    computer.advance(TimeDelta::seconds(59));
    assert!(!client.needs_check());
    computer.advance(TimeDelta::seconds(1));
    assert!(client.needs_check());
    assert_eq!(computer.start().time_until_due(), Duration::ZERO, "the last question was saved too");
}

#[test]
fn after_30_minutes_a_purchase_is_asked_about_as_an_application() {
    let computer = Computer::new();
    let client = computer.bought(1);
    computer.advance(PURCHASE_FAST_CHECKS - TimeDelta::minutes(1));
    assert_eq!(client.check().unwrap(), Outcome::PurchasePending);
    assert_eq!(client.time_until_due(), MINUTE, "still within the first 30 minutes");
    computer.advance(TimeDelta::minutes(1));
    assert_eq!(client.check().unwrap(), Outcome::PurchasePending);
    assert_eq!(client.time_until_due(), 15 * MINUTE);
    let restarted = computer.start();
    assert_eq!(restarted.time_until_due(), 15 * MINUTE, "the start time was saved, so the pace holds");
}
