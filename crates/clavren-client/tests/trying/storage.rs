/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:13.449704
+ Revised: 	2026/12/28 14:23:41.312687
*/

//! What is saved of a trial, and what a program ended by force, a second copy or a disk that
//! can't be written do to the count.

use std::sync::atomic::AtomicBool;

use clavren_client::store::{SecretStore, StoreError};

use super::*;

#[test]
fn ending_the_program_by_force_gains_nothing() {
    let computer = Computer::with_trial(HOUR);
    computer.start().check().unwrap();
    for started in 1..=5 {
        let client = computer.start();
        client.count_trial(Duration::ZERO).unwrap(); // as the checker does when it starts counting
        drop(client); // killed before its first minute
        assert_eq!(computer.start().status(), trial((60 - started) * MINUTE, HOUR));
    }
}

/// Regression guard: every customer's saved licence must still be read by a version with trials.
#[test]
fn a_state_saved_before_trials_keeps_its_licence() {
    let computer = Computer::with_trial(HOUR);
    assert!(computer.start().activate(KEY).unwrap().is_licensed());
    let mut saved: serde_json::Value = serde_json::from_slice(&computer.store.load().unwrap().unwrap()).unwrap();
    assert!(saved.as_object_mut().unwrap().remove("trial").is_some());
    assert_eq!(saved.as_object_mut().unwrap().remove("had_licence"), Some(true.into()));
    computer.store.save(&serde_json::to_vec(&saved).unwrap()).unwrap();
    let client = computer.start();
    assert!(client.status().is_licensed());
    computer.server.set_mode(Mode::Refuse("activation_revoked", 403));
    assert_eq!(client.check().unwrap(), Outcome::Revoked);
    computer.server.set_mode(Mode::Normal);
    client.buy(1).unwrap(); // sets the refusal aside
    client.dismiss_purchase().unwrap();
    assert_eq!(computer.start().status(), Outcome::NeedsActivation, "no trial after a licence");
}

#[test]
fn two_copies_running_at_once_both_count() {
    let computer = Computer::with_trial(HOUR);
    computer.start().check().unwrap();
    let (one, two) = (computer.start(), computer.start());
    one.count_trial(MINUTE).unwrap();
    two.count_trial(MINUTE).unwrap();
    assert_eq!(two.status(), trial(58 * MINUTE, HOUR));
}

/// A disk with no room left, and what it held.
struct Full(Option<Vec<u8>>);

impl SecretStore for Full {
    fn load(&self) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.0.clone())
    }

    fn save(&self, _: &[u8]) -> Result<(), StoreError> {
        Err(StoreError::Corrupt)
    }
}

/// A file someone write-protects for a while.
struct Protected {
    store: Arc<MemoryStore>,
    refuses: AtomicBool,
}

impl SecretStore for Protected {
    fn load(&self) -> Result<Option<Vec<u8>>, StoreError> {
        self.store.load()
    }

    fn save(&self, plain: &[u8]) -> Result<(), StoreError> {
        if self.refuses.load(Ordering::SeqCst) { Err(StoreError::Corrupt) } else { self.store.save(plain) }
    }
}

#[test]
fn a_disk_that_cannot_be_written_does_not_make_the_trial_endless() {
    let computer = Computer::with_trial(HOUR);
    computer.start().check().unwrap();
    let saved = computer.store.load().unwrap().unwrap();
    let client = Client::new(
        computer.config(),
        Box::new(Full(Some(saved))),
        Box::new(computer.server.clone()),
        Box::new(computer.clock.clone()),
    );
    for _ in 0..4 {
        assert!(client.count_trial(MINUTE).is_err());
        assert!(client.status().may_run(), "another program may be holding the file for a moment");
    }
    assert!(client.count_trial(MINUTE).is_err());
    assert_eq!(client.status(), Outcome::TrialNotStarted);
    assert!(matches!(client.check(), Err(Temporary::Storage(_))), "online it is no different");
    assert_eq!(client.status(), Outcome::TrialNotStarted);
}

/// Regression: with the file write-protected, every start had the whole trial again.
#[test]
fn a_trial_stops_while_its_time_cannot_be_saved_and_goes_on_after() {
    let computer = Computer::with_trial(HOUR);
    computer.start().check().unwrap();
    let store = Arc::new(Protected { store: computer.store.clone(), refuses: AtomicBool::new(true) });
    let client = Arc::new(Client::new(
        computer.config(),
        Box::new(store.clone()),
        Box::new(computer.server.clone()),
        Box::new(computer.clock.clone()),
    ));
    let (tell, told) = std::sync::mpsc::channel();
    let checks = clavren_client::Background::spawn(client.clone(), move |outcome| tell.send(outcome).unwrap()).unwrap();
    assert_eq!(told.recv_timeout(Duration::from_secs(20)).unwrap(), Outcome::TrialNotStarted);
    store.refuses.store(false, Ordering::SeqCst);
    assert!(client.check().unwrap().may_run());
    checks.stop();
}

#[test]
fn a_trial_that_cannot_be_saved_is_never_asked_for() {
    let computer = Computer::with_trial(HOUR);
    let client = Client::new(
        computer.config(),
        Box::new(Full(None)),
        Box::new(computer.server.clone()),
        Box::new(computer.clock.clone()),
    );
    assert!(matches!(client.check(), Err(Temporary::Storage(_))));
    assert_eq!(client.status(), Outcome::TrialNotStarted);
    assert_eq!(computer.calls(), 0, "the server would charge this computer a trial it can't keep");
}
