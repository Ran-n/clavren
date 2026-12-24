// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 01:27:34.874005
//+ Revised: 	2026/11/23 10:48:20.970522
// -----------------------------------------------------------------------------

use chrono::{TimeZone, Utc};
use uuid::Uuid;

use super::{Purchase, State};

fn purchase() -> Purchase {
    Purchase {
        id: Uuid::nil(),
        product_id: Some(Uuid::nil()),
        quantity: 2,
        unit_amount: 1999,
        currency: "EUR".into(),
        method: "card".into(),
        provider: "test".into(),
        checkout_ref: None,
        payment_ref: None,
        customer_id: None,
        created_at: Utc.with_ymd_and_hms(2026, 11, 23, 10, 0, 0).unwrap(),
        paid_at: None,
        ended_at: None,
        keys_collected_at: None,
        refunded_amount: 0,
        refunded_at: None,
        disputed_at: None,
        dispute_lost_at: None,
    }
}

#[test]
fn the_state_follows_the_times() {
    let later = Utc.with_ymd_and_hms(2026, 11, 23, 11, 0, 0).unwrap();
    assert_eq!(purchase().state(), State::Pending);
    assert_eq!(Purchase { ended_at: Some(later), ..purchase() }.state(), State::Ended);
    assert_eq!(Purchase { paid_at: Some(later), ..purchase() }.state(), State::Paid);
    let paid_after_ending = Purchase { paid_at: Some(later), ended_at: Some(later), ..purchase() };
    assert_eq!(paid_after_ending.state(), State::Paid, "the payment wins");
}

#[test]
fn the_unit_price_is_the_agreed_one() {
    let price = purchase().unit_price();
    assert_eq!((price.amount, price.currency.as_str()), (1999, "EUR"));
}

#[test]
fn the_money_is_returned_by_a_full_refund_or_a_lost_dispute() {
    let at = Some(Utc.with_ymd_and_hms(2026, 11, 24, 10, 0, 0).unwrap());
    let paid = Purchase { paid_at: at, ..purchase() };
    assert_eq!(paid.total_amount(), 3998);
    assert!(!paid.money_returned());
    assert!(!Purchase { refunded_amount: 3997, refunded_at: at, ..paid.clone() }.money_returned(), "partly");
    assert!(Purchase { refunded_amount: 3998, refunded_at: at, ..paid.clone() }.money_returned());
    assert!(!Purchase { disputed_at: at, ..paid.clone() }.money_returned(), "a dispute still open");
    assert!(Purchase { disputed_at: at, dispute_lost_at: at, ..paid }.money_returned());
}
