/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 11:41:11.408357
+ Revised: 	2026/12/28 14:23:41.218861
*/

//! Who holds the trial: the installation that started it, on the computer it started on, online or
//! not. Deleted data, a second installation and a copied file gain nothing.

use super::*;

#[test]
fn it_starts_online_and_then_runs_offline_to_its_end() {
    let computer = Computer::with_trial(2 * HOUR);
    computer.server.set_mode(Mode::Offline);
    let client = computer.start();
    assert!(matches!(client.check(), Err(Temporary::Unreachable(_))));
    assert_eq!(client.status(), Outcome::TrialNotStarted, "starting needs the internet");
    computer.server.set_mode(Mode::Normal);
    client.check().unwrap();

    computer.server.set_mode(Mode::Offline);
    for _ in 0..119 {
        client.count_trial(MINUTE).unwrap();
    }
    assert!(matches!(client.check(), Err(Temporary::Unreachable(_))));
    assert_eq!(client.status(), trial(MINUTE, 2 * HOUR), "a failed report changes nothing");
    client.count_trial(MINUTE).unwrap();
    assert_eq!(client.status(), Outcome::TrialEnded);
    computer.server.set_mode(Mode::Normal);
    assert!(client.needs_check());
    assert_eq!(client.check().unwrap(), Outcome::TrialEnded);
}

#[test]
fn deleting_the_data_ends_the_trial() {
    let mut computer = Computer::with_trial(HOUR);
    let client = computer.start();
    client.check().unwrap();
    run(&client, 5);
    computer.delete_data();
    assert_eq!(computer.start().check().unwrap(), Outcome::TrialEnded);
}

/// Two Windows accounts, or an installed and a portable copy, each with data of its own.
#[test]
fn a_second_installation_gets_nothing_and_takes_nothing_from_the_first() {
    let mut computer = Computer::with_trial(HOUR);
    let first = computer.start();
    first.check().unwrap();
    run(&first, 10);
    computer.delete_data();
    assert_eq!(computer.start().check().unwrap(), Outcome::TrialEnded);
    assert_eq!(first.check().unwrap(), trial(50 * MINUTE, HOUR));
}

/// Regression: the server had started the trial, but the application never heard, and was then
/// taken for one whose data was deleted.
#[test]
fn a_first_answer_lost_on_the_way_loses_nothing() {
    let computer = Computer::with_trial(HOUR);
    computer.server.trials.lock().unwrap().answers_lost = true;
    assert!(matches!(computer.start().check(), Err(Temporary::Unreachable(_))));
    assert_eq!(computer.start().status(), Outcome::TrialNotStarted);
    computer.server.trials.lock().unwrap().answers_lost = false;
    assert_eq!(computer.start().check().unwrap(), trial(HOUR, HOUR));
}

/// Windows sometimes can't say its better ID, or says another after a change in the firmware.
#[test]
fn a_computer_whose_better_id_changes_goes_on_offline() {
    let computer = Computer::with_trial(HOUR);
    let named = |id: &str, other: &str| {
        let fallback = Some(clavren_protocol::trial::computer_hash(PRODUCT, other));
        Config { trial_fallback: fallback, ..computer.config().with_trial_on(id) }
    };
    computer.client(named("firmware", "windows")).check().unwrap();
    computer.server.set_mode(Mode::Offline);
    for id in ["firmware", "windows", "new firmware"] {
        assert_eq!(computer.client(named(id, "windows")).status(), trial(HOUR, HOUR), "{id}");
    }
    computer.server.set_mode(Mode::Normal);
    let renamed = computer.client(named("new firmware", "windows"));
    run(&renamed, 20);
    assert_eq!(computer.server.trials.lock().unwrap().computers.len(), 1, "still the same computer to the server");
    assert_eq!(computer.client(named("another", "and its windows")).status(), Outcome::TrialNotStarted);
}

#[test]
fn a_trial_belongs_to_one_computer() {
    let computer = Computer::with_trial(HOUR);
    computer.start().check().unwrap();
    let other = Config::new(PRODUCT, FakeServer::trusted_keys(), "2.0.0").with_trial_on("another computer");
    assert_eq!(computer.client(other).status(), Outcome::TrialNotStarted, "a copied file is worth nothing");
}
