/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 10:48:18.802080
+ Revised: 	2026/12/28 14:23:36.690481
*/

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
    computer.advance(SignedDuration::from_secs(59));
    assert!(!client.needs_check());
    computer.advance(SignedDuration::from_secs(1));
    assert!(client.needs_check());
    assert_eq!(computer.start().time_until_due(), Duration::ZERO, "the last question was saved too");
}

#[test]
fn after_30_minutes_a_purchase_is_asked_about_as_an_application() {
    let computer = Computer::new();
    let client = computer.bought(1);
    computer.advance(PURCHASE_FAST_CHECKS - SignedDuration::from_mins(1));
    assert_eq!(client.check().unwrap(), Outcome::PurchasePending);
    assert_eq!(client.time_until_due(), MINUTE, "still within the first 30 minutes");
    computer.advance(SignedDuration::from_mins(1));
    assert_eq!(client.check().unwrap(), Outcome::PurchasePending);
    assert_eq!(client.time_until_due(), 15 * MINUTE);
    let restarted = computer.start();
    assert_eq!(restarted.time_until_due(), 15 * MINUTE, "the start time was saved, so the pace holds");
}

/// Regression: the checker slept up to 10 minutes before it first asked, with the buyer waiting.
#[test]
fn a_running_checker_asks_about_a_new_purchase_at_once() {
    let computer = Computer::new();
    let client = Arc::new(computer.start());
    let (tell, told) = mpsc::channel();
    let checks = Background::spawn(client.clone(), move |outcome| tell.send(outcome).unwrap()).unwrap();
    std::thread::sleep(Duration::from_millis(200)); // asleep, with nothing to check
    computer.sell(Sale::Paid(1));
    assert!(matches!(client.buy(1).unwrap(), Bought::Started { .. }));
    assert!(told.recv_timeout(Duration::from_secs(10)).unwrap().is_licensed());
    checks.stop();
}
