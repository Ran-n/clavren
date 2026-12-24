// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:48.882806
//+ Revised: 	2026/11/22 00:10:48.882806
// -----------------------------------------------------------------------------

//! The library's events reach a `tracing` subscriber, under one target per module, and never
//! carry the licence key.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

#[allow(dead_code)] // this binary uses only the plain server
#[path = "fake_server/mod.rs"]
mod fake_server;

use std::io::Write;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeDelta};
use clavren_client::clock::{Clock, ManualClock};
use clavren_client::store::MemoryStore;
use clavren_client::{Client, Config};
use fake_server::{FakeServer, Mode, PRODUCT};
use tracing_subscriber::fmt::MakeWriter;

const KEY: &str = "BRN-79YN-44XQ-W025-377Z";

/// Everything the subscriber wrote, shared with the test.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Captured;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[test]
fn a_refused_check_is_an_event_of_its_module_without_the_key() {
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        let clock = Arc::new(ManualClock::new(DateTime::from_timestamp(1_800_000_000, 0).unwrap()));
        let server = FakeServer::new(clock.clone());
        let config = Config::new(PRODUCT, FakeServer::trusted_keys(), "2.0.0");
        let client =
            Client::new(config, Box::new(MemoryStore::default()), Box::new(server.clone()), Box::new(clock.clone()));
        assert!(client.activate(KEY).unwrap().is_licensed());
        server.set_mode(Mode::Refuse("licence_revoked", 403));
        clock.set(clock.now() + TimeDelta::days(1));
        client.check().unwrap();
    });
    let text = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let refused: Vec<&str> =
        text.lines().filter(|line| line.contains("the licence server refused the licence")).collect();
    assert_eq!(refused.len(), 1, "{text}");
    assert!(refused[0].contains(" WARN ") && refused[0].contains("clavren_client::online"), "{text}");
    assert!(text.contains("clavren_client::activating") && text.contains("licence activated"), "{text}");
    assert!(!text.contains(KEY) && !text.contains(&KEY.replace('-', "")), "no event carries the key: {text}");
}
