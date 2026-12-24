// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:48.803973
//+ Revised: 	2026/11/22 00:10:48.803973
// -----------------------------------------------------------------------------

//! An application that only has a `log` logger still receives the library's events (through
//! `tracing`'s `log` feature). A test binary of its own: the `log` logger is process-wide, and a
//! `tracing` subscriber anywhere in the process would take the events instead.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

#[allow(dead_code)] // this binary uses only the plain server
#[path = "fake_server/mod.rs"]
mod fake_server;

use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeDelta};
use clavren_client::clock::{Clock, ManualClock};
use clavren_client::store::MemoryStore;
use clavren_client::{Client, Config};
use fake_server::{FakeServer, Mode, PRODUCT};

const KEY: &str = "BRN-79YN-44XQ-W025-377Z";

/// `(level, target, message)` of every record.
static RECORDS: Mutex<Vec<(log::Level, String, String)>> = Mutex::new(Vec::new());

struct Recorder;

impl log::Log for Recorder {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &log::Record<'_>) {
        RECORDS.lock().unwrap().push((record.level(), record.target().to_string(), record.args().to_string()));
    }
    fn flush(&self) {}
}

#[test]
fn a_log_logger_receives_the_refused_check() {
    log::set_logger(&Recorder).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let clock = Arc::new(ManualClock::new(DateTime::from_timestamp(1_800_000_000, 0).unwrap()));
    let server = FakeServer::new(clock.clone());
    let config = Config::new(PRODUCT, FakeServer::trusted_keys(), "2.0.0");
    let client =
        Client::new(config, Box::new(MemoryStore::default()), Box::new(server.clone()), Box::new(clock.clone()));
    assert!(client.activate(KEY).unwrap().is_licensed());
    server.set_mode(Mode::Refuse("licence_revoked", 403));
    clock.set(clock.now() + TimeDelta::days(1));
    client.check().unwrap();
    let records = RECORDS.lock().unwrap();
    let refused: Vec<_> =
        records.iter().filter(|(_, _, message)| message.contains("the licence server refused the licence")).collect();
    assert_eq!(refused.len(), 1, "{records:?}");
    assert_eq!((refused[0].0, refused[0].1.as_str()), (log::Level::Warn, "clavren_client::online"));
    assert!(records.iter().all(|(_, _, message)| !message.contains(KEY)), "no record carries the key");
}
