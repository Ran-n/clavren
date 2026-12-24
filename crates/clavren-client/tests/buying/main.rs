// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 10:48:18.623973
//+ Revised: 	2026/11/23 10:48:18.623973
// -----------------------------------------------------------------------------

//! Buying a key from the application: starting a purchase and its checkout page, waiting (across
//! restarts, every minute at first), the first key activated by itself once paid and every key
//! read once, a purchase that ends or is refunded forgotten, every refusal of the starting, and a
//! purchase and an application never waiting together.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

#[path = "../fake_server/mod.rs"]
mod fake_server;
mod refusals;
mod schedule;

use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use chrono::{DateTime, TimeDelta};
use clavren_client::clock::{Clock as _, ManualClock};
use clavren_client::store::MemoryStore;
use clavren_client::{Applicant, Applied, Background, Bought, Client, Config, Outcome, Temporary};
use fake_server::{FakeServer, Mode, PRODUCT, PURCHASE, PURCHASED_KEYS, Sale};

struct Computer {
    clock: Arc<ManualClock>,
    server: Arc<FakeServer>,
    store: Arc<MemoryStore>,
}

impl Computer {
    fn new() -> Self {
        let clock = Arc::new(ManualClock::new(DateTime::from_timestamp(1_800_000_000, 0).unwrap()));
        Self { server: FakeServer::new(clock.clone()), clock, store: Arc::new(MemoryStore::default()) }
    }

    fn start(&self) -> Client {
        let config = Config::new(PRODUCT, FakeServer::trusted_keys(), "2.0.0");
        Client::new(config, Box::new(self.store.clone()), Box::new(self.server.clone()), Box::new(self.clock.clone()))
    }

    fn advance(&self, by: TimeDelta) {
        self.clock.set(self.clock.now() + by);
    }

    fn sell(&self, sale: Sale) {
        *self.server.sale.lock().unwrap() = sale;
    }

    /// A client that started buying `quantity` keys.
    fn bought(&self, quantity: u8) -> Client {
        let client = self.start();
        let checkout_url = format!("https://pay.example/{PURCHASE}");
        assert_eq!(client.buy(quantity).unwrap(), Bought::Started { checkout_url });
        client
    }
}

fn canonical(key: &str) -> String {
    key.replace('-', "")
}

#[test]
fn a_started_purchase_waits_across_restarts() {
    let computer = Computer::new();
    let client = computer.bought(2);
    let sent = computer.server.purchases.lock().unwrap()[0].clone();
    assert_eq!(sent["quantity"], 2);
    assert_eq!(client.status(), Outcome::PurchasePending);
    assert!(client.needs_check(), "asked about at once");
    assert_eq!(client.check().unwrap(), Outcome::PurchasePending);
    assert_eq!(computer.start().status(), Outcome::PurchasePending, "the secret was saved");
}

#[test]
fn a_paid_purchase_activates_its_first_key_and_gives_every_key_once() {
    let computer = Computer::new();
    let client = computer.bought(3);
    assert_eq!(client.check().unwrap(), Outcome::PurchasePending);
    computer.sell(Sale::Paid(3));
    assert!(client.check().unwrap().is_licensed());
    assert_eq!(*computer.server.activated_keys.lock().unwrap(), [canonical(PURCHASED_KEYS[0])]);

    let restarted = computer.start();
    assert!(restarted.status().is_licensed(), "kept across restarts");
    assert_eq!(restarted.time_until_due(), Duration::from_secs(24 * 3600), "a licence's own daily check now");
    assert_eq!(restarted.purchased_keys().unwrap(), PURCHASED_KEYS, "the keys were kept too");
    assert_eq!(restarted.purchased_keys().unwrap(), Vec::<String>::new(), "read once");
    assert_eq!(computer.start().purchased_keys().unwrap(), Vec::<String>::new(), "forgotten on the disk too");
}

#[test]
fn a_purchase_that_ends_or_is_refunded_is_forgotten() {
    for sale in [Sale::Ended, Sale::Refunded, Sale::Unknown] {
        let computer = Computer::new();
        let client = computer.bought(1);
        computer.sell(sale.clone());
        assert_eq!(client.check().unwrap(), Outcome::PurchaseEnded, "{sale:?}");
        assert_eq!(client.status(), Outcome::NeedsActivation, "{sale:?}");
        assert!(!client.needs_check(), "{sale:?}: nothing left to ask");
        assert_eq!(computer.start().status(), Outcome::NeedsActivation, "{sale:?}");
    }
}

#[test]
fn a_purchase_paid_without_keys_or_in_a_newer_state_keeps_waiting() {
    let computer = Computer::new();
    let client = computer.bought(1);
    computer.sell(Sale::Paid(0));
    assert_eq!(client.check().unwrap(), Outcome::PurchasePending, "the seller refunds it, and then it ends");
    computer.sell(Sale::Newer);
    assert!(matches!(client.check(), Err(Temporary::Server(_))));
    assert_eq!(client.status(), Outcome::PurchasePending);
}

#[test]
fn a_purchase_and_an_application_never_wait_together() {
    let computer = Computer::new();
    let client = computer.bought(1);
    let calls = computer.server.calls.load(Ordering::SeqCst);
    let ana = Applicant { name: "Ana López".into(), email: "ana@example.com".into(), message: None };
    assert_eq!(client.apply(&ana).unwrap(), Applied::PurchasePending);
    assert_eq!(client.buy(1).unwrap(), Bought::AlreadyPending, "a second purchase would lose the first one's keys");
    assert_eq!(computer.server.calls.load(Ordering::SeqCst), calls, "nothing was sent");

    client.dismiss_purchase().unwrap();
    assert_eq!(client.status(), Outcome::NeedsActivation);
    assert_eq!(client.apply(&ana).unwrap(), Applied::Sent);
    assert_eq!(client.buy(1).unwrap(), Bought::ApplicationPending);
    assert_eq!(computer.server.purchases.lock().unwrap().len(), 1);
}

#[test]
fn the_background_checker_activates_the_key_once_paid() {
    let computer = Computer::new();
    let client = Arc::new(computer.bought(1));
    computer.sell(Sale::Paid(1));
    let (tell, told) = mpsc::channel();
    let checks = Background::spawn(client.clone(), move |outcome| tell.send(outcome).unwrap()).unwrap();
    let outcome = told.recv_timeout(Duration::from_secs(5)).unwrap();
    checks.stop();
    assert!(outcome.is_licensed(), "{outcome:?}");
    assert_eq!(client.purchased_keys().unwrap(), [PURCHASED_KEYS[0]]);
}

#[test]
fn setting_aside_or_checking_no_purchase_is_fine() {
    let computer = Computer::new();
    let client = computer.start();
    client.dismiss_purchase().unwrap();
    assert_eq!(client.check_purchase().unwrap(), Outcome::NeedsActivation);
    assert_eq!(client.purchased_keys().unwrap(), Vec::<String>::new());
    computer.server.set_mode(Mode::Offline);
    assert_eq!(client.check_purchase().unwrap(), Outcome::NeedsActivation, "nothing to ask, so nothing sent");
}
