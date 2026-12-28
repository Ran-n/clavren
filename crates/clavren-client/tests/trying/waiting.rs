/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:13.741497
+ Revised: 	2026/12/28 14:23:41.356609
*/

//! A licence application or a purchase sent during a trial: the application keeps running, and is
//! told how it went.

use clavren_client::{Applicant, Applied, Bought};

use serde_json::json;

use super::fake_server::{Decision, Sale, Scripted};
use super::*;

fn applicant() -> Applicant {
    Applicant { name: "Ana".into(), email: "ana@example.com".into(), message: None }
}

#[test]
fn an_application_waits_while_the_trial_runs_and_its_key_ends_it() {
    let computer = Computer::with_trial(HOUR);
    let client = computer.start();
    client.check().unwrap();
    assert_eq!(client.apply(&applicant()).unwrap(), Applied::Sent);
    assert_eq!(client.status(), trial(HOUR, HOUR));
    assert_eq!(client.waiting(), Some(Outcome::ApplicationPending));
    assert_eq!(client.check().unwrap(), trial(HOUR, HOUR));

    *computer.server.decision.lock().unwrap() = Decision::Rejected(Some("Not now"));
    assert!(client.check().unwrap().may_run(), "a rejection doesn't stop the trial");
    assert_eq!(client.waiting(), Some(Outcome::ApplicationRejected { reason: Some("Not now".into()) }));
    client.dismiss_application().unwrap();
    assert_eq!(client.waiting(), None);

    *computer.server.decision.lock().unwrap() = Decision::Approved;
    assert_eq!(client.apply(&applicant()).unwrap(), Applied::Sent);
    assert!(client.check().unwrap().is_licensed());
}

#[test]
fn a_purchase_waits_while_the_trial_runs_without_asking_about_the_trial_each_time() {
    let computer = Computer::with_trial(HOUR);
    let client = computer.start();
    client.check().unwrap();
    assert!(matches!(client.buy(1).unwrap(), Bought::Started { .. }));
    for _ in 0..5 {
        assert_eq!(client.check().unwrap(), trial(HOUR, HOUR));
    }
    assert_eq!(client.waiting(), Some(Outcome::PurchasePending));
    assert_eq!(computer.server.trials.lock().unwrap().reported.len(), 1);
    *computer.server.sale.lock().unwrap() = Sale::Paid(1);
    assert!(client.check().unwrap().is_licensed());
}

/// Regression: the running trial hid how these ended, which is said only once.
#[test]
fn a_purchase_or_key_that_came_to_nothing_is_told_without_stopping_the_trial() {
    let computer = Computer::with_trial(HOUR);
    let client = computer.start();
    client.check().unwrap();
    client.buy(1).unwrap();
    *computer.server.sale.lock().unwrap() = Sale::Ended;
    assert_eq!(client.check().unwrap(), Outcome::PurchaseEnded);
    assert_eq!((client.status(), client.waiting()), (trial(HOUR, HOUR), None));

    client.apply(&applicant()).unwrap();
    *computer.server.decision.lock().unwrap() = Decision::Approved;
    let taken = json!({ "error": "already_activated", "message": "no", "server_time": computer.clock.now() });
    computer.server.script("/activations", Scripted::Answer(409, taken));
    assert_eq!(client.check().unwrap(), Outcome::AlreadyActivatedElsewhere);
    assert_eq!(client.status(), trial(HOUR, HOUR));
}

/// Regression: another copy saving its trial's count made this one lose what it was saving: the
/// server had the application, and nobody its secret.
#[test]
fn what_one_copy_sends_is_kept_while_another_counts_its_trial() {
    let computer = Computer::with_trial(HOUR);
    computer.start().check().unwrap();
    let (one, two) = (computer.start(), computer.start());
    two.count_trial(MINUTE).unwrap();
    assert_eq!(one.apply(&applicant()).unwrap(), Applied::Sent);
    let used = computer.start();
    assert_eq!(used.waiting(), Some(Outcome::ApplicationPending));
    assert_eq!(used.status(), trial(58 * MINUTE, HOUR), "the minute counted and the one charged ahead");

    two.count_trial(MINUTE).unwrap();
    two.count_trial(MINUTE).unwrap();
    one.dismiss_application().unwrap();
    two.count_trial(MINUTE).unwrap();
    two.count_trial(MINUTE).unwrap();
    assert!(matches!(one.buy(1).unwrap(), Bought::Started { .. }));
    two.count_trial(MINUTE).unwrap();
    two.count_trial(MINUTE).unwrap();
    assert!(one.check().unwrap().may_run(), "and asking how it went is saved too");
    assert_eq!(computer.start().waiting(), Some(Outcome::PurchasePending));
    two.count_trial(MINUTE).unwrap();
    two.count_trial(MINUTE).unwrap();
    assert!(one.activate(KEY).unwrap().is_licensed());
    assert!(computer.start().status().is_licensed());
}

/// Regression: a purchase started twice at once (a double click) kept only the second one's secret,
/// so a buyer who paid in the first checkout never got their keys.
#[test]
fn a_purchase_or_application_that_another_one_overtook_is_not_kept() {
    let computer = Computer::with_trial(HOUR);
    let client = Arc::new(computer.start());
    client.check().unwrap();
    let again = client.clone();
    computer.server.during_the_next_purchase(move || assert!(matches!(again.buy(1), Ok(Bought::Started { .. }))));
    assert_eq!(client.buy(1).unwrap(), Bought::AlreadyPending, "its checkout is never shown");
    assert_eq!(client.waiting(), Some(Outcome::PurchasePending));
    assert_eq!(computer.server.purchases.lock().unwrap().len(), 2);
}

/// Regression: `check` said the trial had ended, and never why the application was rejected.
#[test]
fn a_rejection_shows_once_the_trial_is_over() {
    let computer = Computer::with_trial(10 * MINUTE);
    let client = computer.start();
    client.check().unwrap();
    client.apply(&applicant()).unwrap();
    *computer.server.decision.lock().unwrap() = Decision::Rejected(Some("Not now"));
    client.check().unwrap();
    run(&client, 10);
    let rejected = Outcome::ApplicationRejected { reason: Some("Not now".into()) };
    assert_eq!((client.status(), client.check().unwrap()), (rejected.clone(), rejected));
}

#[test]
fn when_the_trial_ends_what_waits_shows() {
    let computer = Computer::with_trial(10 * MINUTE);
    let client = computer.start();
    client.check().unwrap();
    client.apply(&applicant()).unwrap();
    run(&client, 10);
    assert_eq!(client.status(), Outcome::ApplicationPending);
    client.dismiss_application().unwrap();
    assert_eq!(client.status(), Outcome::TrialEnded);
}
