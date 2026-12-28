/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:12.995285
+ Revised: 	2026/12/28 14:23:41.266070
*/

//! The trial against an in-memory server: it starts by itself, counts only the time the
//! application runs, works offline once started, survives restarts and clock changes, ends (also when
//! its data is deleted), and gives way to a licence. An application that doesn't opt in sends
//! nothing.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod checker;
#[path = "../fake_server/mod.rs"]
mod fake_server;
mod installations;
mod storage;
mod waiting;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use clavren_client::clock::{Clock as _, ManualClock};
use clavren_client::store::MemoryStore;
use clavren_client::{Client, Config, Outcome, Temporary};
use fake_server::{FakeServer, Mode, PRODUCT, days};
use jiff::Timestamp;

const KEY: &str = "BRN-79YN-44XQ-W025-377Z";
const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(3600);

struct Computer {
    clock: Arc<ManualClock>,
    server: Arc<FakeServer>,
    store: Arc<MemoryStore>,
}

impl Computer {
    /// A computer and a product with a trial this long.
    fn with_trial(limit: Duration) -> Self {
        let computer = Self::without_trial();
        computer.set_limit(Some(limit));
        computer
    }

    fn without_trial() -> Self {
        let clock = Arc::new(ManualClock::new(Timestamp::from_second(1_800_000_000).unwrap()));
        Self { server: FakeServer::new(clock.clone()), clock, store: Arc::new(MemoryStore::default()) }
    }

    fn set_limit(&self, limit: Option<Duration>) {
        self.server.trials.lock().unwrap().limit = limit.map(|limit| limit.as_secs().cast_signed());
    }

    fn config(&self) -> Config {
        Config::new(PRODUCT, FakeServer::trusted_keys(), "2.0.0").with_trial_on("this computer")
    }

    fn client(&self, config: Config) -> Client {
        Client::new(config, Box::new(self.store.clone()), Box::new(self.server.clone()), Box::new(self.clock.clone()))
    }

    /// The application starting: a new client on the same saved state.
    fn start(&self) -> Client {
        self.client(self.config())
    }

    /// Someone deletes the application's data.
    fn delete_data(&mut self) {
        self.store = Arc::new(MemoryStore::default());
    }

    fn calls(&self) -> usize {
        self.server.calls.load(Ordering::SeqCst)
    }
}

fn trial(remaining: Duration, limit: Duration) -> Outcome {
    Outcome::Trial { remaining, limit }
}

/// Runs the application for `minutes`, asking the server whenever it is due, as the checker does.
fn run(client: &Client, minutes: u32) {
    for _ in 0..minutes {
        client.count_trial(MINUTE).unwrap();
        if client.needs_check() {
            client.check().unwrap();
        }
    }
}

#[test]
fn an_application_that_does_not_opt_in_sends_nothing() {
    let computer = Computer::with_trial(HOUR);
    let client = computer.client(Config::new(PRODUCT, FakeServer::trusted_keys(), "2.0.0"));
    assert_eq!(client.status(), Outcome::NeedsActivation);
    assert!(!client.needs_check());
    assert_eq!(client.check().unwrap(), Outcome::NeedsActivation);
    client.count_trial(MINUTE).unwrap();
    assert_eq!(computer.calls(), 0);
}

#[test]
fn a_product_without_a_trial_needs_a_key_and_is_asked_again_daily() {
    let computer = Computer::without_trial();
    let client = computer.start();
    assert_eq!(client.status(), Outcome::TrialNotStarted);
    assert_eq!(client.check().unwrap(), Outcome::NeedsActivation);
    assert_eq!(client.status(), Outcome::NeedsActivation);
    assert_eq!(client.time_until_due(), 24 * HOUR);
    computer.set_limit(Some(HOUR));
    computer.clock.set(computer.clock.now() + days(1));
    assert!(client.needs_check(), "the administrator may have given it one since");
    assert_eq!(client.check().unwrap(), trial(HOUR, HOUR));
}

#[test]
fn a_trial_starts_by_itself_runs_and_ends() {
    let computer = Computer::with_trial(2 * HOUR);
    let client = computer.start();
    assert!(client.needs_check());
    let started = client.check().unwrap();
    assert_eq!(started, trial(2 * HOUR, 2 * HOUR));
    assert!(started.may_run() && !started.is_licensed());

    run(&client, 119);
    assert_eq!(client.status(), trial(MINUTE, 2 * HOUR));
    assert!(client.status().may_run());
    run(&client, 1);
    assert_eq!(client.status(), Outcome::TrialEnded);
    assert!(!client.status().may_run());
    assert_eq!(computer.start().status(), Outcome::TrialEnded, "after a restart too");
    let reported = computer.server.trials.lock().unwrap().reported.clone();
    assert_eq!(reported.last(), Some(&7200), "the server knows it is over");
    assert!(reported.len() < 12, "asked every 15 minutes, not every minute: {reported:?}");
    assert_eq!(client.time_until_due(), 24 * HOUR);

    computer.set_limit(Some(3 * HOUR));
    assert_eq!(client.check().unwrap(), trial(HOUR, 3 * HOUR), "a longer trial goes on");
}

#[test]
fn only_time_running_counts_never_the_calendar() {
    let computer = Computer::with_trial(HOUR);
    let client = computer.start();
    client.check().unwrap();
    run(&client, 10);
    for moved in [days(400), days(-800)] {
        computer.clock.set(computer.clock.now() + moved);
        assert_eq!(client.status(), trial(50 * MINUTE, HOUR), "{moved:?}");
        assert!(computer.start().status().may_run(), "{moved:?}");
    }
    client.count_trial(10 * HOUR).unwrap();
    assert_eq!(client.status(), trial(48 * MINUTE, HOUR), "a computer that slept didn't run it");
}

#[test]
fn a_key_ends_the_trial_and_a_refused_licence_never_goes_back_to_it() {
    let computer = Computer::with_trial(HOUR);
    let client = computer.start();
    client.check().unwrap();
    assert_eq!(client.activate("BRN-79YN-44XQ").unwrap(), Outcome::InvalidKey);
    assert!(client.status().may_run(), "a mistyped key changes nothing");
    assert!(client.activate(KEY).unwrap().is_licensed());
    let calls = computer.server.trials.lock().unwrap().reported.len();
    client.count_trial(MINUTE).unwrap();
    client.check().unwrap();
    assert_eq!(computer.server.trials.lock().unwrap().reported.len(), calls, "nothing more about the trial");

    computer.server.set_mode(Mode::Refuse("licence_revoked", 403));
    assert_eq!(client.check().unwrap(), Outcome::Revoked);
    computer.server.set_mode(Mode::Normal);
    client.check().unwrap();
    assert_eq!(client.status(), Outcome::Revoked);
    assert!(!client.needs_check());

    // applying sets the refusal aside, but this computer had its licence: no trial after it
    let ana = clavren_client::Applicant { name: "Ana".into(), email: "ana@example.com".into(), message: None };
    client.apply(&ana).unwrap();
    client.dismiss_application().unwrap();
    assert_eq!(client.status(), Outcome::NeedsActivation);
    assert_eq!(client.check().unwrap(), Outcome::NeedsActivation);
    assert_eq!(computer.start().status(), Outcome::NeedsActivation);
    assert_eq!(computer.server.trials.lock().unwrap().reported.len(), calls);
}

#[test]
fn answers_that_cannot_be_trusted_start_nothing() {
    let computer = Computer::with_trial(HOUR);
    let client = computer.start();
    computer.server.trials.lock().unwrap().untrusted = true;
    assert!(matches!(client.check(), Err(Temporary::Server(_))));
    computer.server.set_mode(Mode::Garbage);
    assert!(matches!(client.check(), Err(Temporary::Server(_))));
    computer.server.set_mode(Mode::Refuse("rate_limited", 429));
    assert!(matches!(client.check(), Err(Temporary::RateLimited(_))));
    computer.server.set_mode(Mode::Refuse("internal_error", 500));
    assert!(matches!(client.check(), Err(Temporary::Server(_))));
    assert_eq!(client.status(), Outcome::TrialNotStarted);
}

#[cfg(windows)]
#[test]
fn with_trial_names_this_computer_by_a_hash() {
    let config = Config::new(PRODUCT, FakeServer::trusted_keys(), "2.0.0").with_trial();
    let hash = config.trial_computer.unwrap();
    assert_eq!(clavren_protocol::encoding::decode(&hash).unwrap().len(), 32);
}
