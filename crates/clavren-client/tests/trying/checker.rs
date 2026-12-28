/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:12.727880
+ Revised: 	2026/12/28 14:23:41.169858
*/

//! The background checker during a trial: it starts it, counts real seconds, tells the
//! application in its last minutes and when it ends, and gives back what it didn't use.

use std::sync::mpsc::{self, Receiver};

use clavren_client::{Background, TRIAL_WARNING};

use super::*;

const PATIENCE: Duration = Duration::from_secs(20);

fn checker(client: &Arc<Client>) -> (Background, Receiver<Outcome>) {
    let (tell, told) = mpsc::channel();
    (Background::spawn(client.clone(), move |outcome| tell.send(outcome).unwrap()).unwrap(), told)
}

#[test]
fn the_checker_starts_the_trial_and_ends_it_on_time() {
    let computer = Computer::with_trial(Duration::from_secs(3));
    let client = Arc::new(computer.start());
    let started = std::time::Instant::now();
    let (checks, told) = checker(&client);
    assert!(matches!(told.recv_timeout(PATIENCE).unwrap(), Outcome::Trial { .. }));
    assert_eq!(told.recv_timeout(PATIENCE).unwrap(), Outcome::TrialEnded);
    assert!(started.elapsed() >= Duration::from_secs(3), "not before its time");
    checks.stop();
}

#[test]
fn the_checker_warns_in_the_last_minutes() {
    let computer = Computer::with_trial(TRIAL_WARNING + Duration::from_secs(2));
    let client = Arc::new(computer.start());
    let (checks, told) = checker(&client);
    let Outcome::Trial { remaining, .. } = told.recv_timeout(PATIENCE).unwrap() else { panic!("no trial") };
    assert!(remaining > TRIAL_WARNING);
    let Outcome::Trial { remaining, .. } = told.recv_timeout(PATIENCE).unwrap() else { panic!("no warning") };
    assert!(remaining <= TRIAL_WARNING);
    checks.stop();
    assert!(told.try_recv().is_err(), "told once");
}

#[test]
fn an_orderly_stop_gives_back_the_minute_charged_ahead() {
    let computer = Computer::with_trial(HOUR);
    let client = Arc::new(computer.start());
    let (checks, told) = checker(&client);
    told.recv_timeout(PATIENCE).unwrap();
    checks.stop();
    let Outcome::Trial { remaining, .. } = computer.start().status() else { panic!("no trial") };
    assert!(remaining > 59 * MINUTE, "{remaining:?}");
}

#[test]
fn a_product_without_a_trial_is_told_as_needing_a_key() {
    let computer = Computer::without_trial();
    let client = Arc::new(computer.start());
    let (checks, told) = checker(&client);
    assert_eq!(told.recv_timeout(PATIENCE).unwrap(), Outcome::NeedsActivation);
    checks.stop();
    assert_eq!(computer.calls(), 1);
}
