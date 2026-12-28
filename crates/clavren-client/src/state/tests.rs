/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 10:48:05.852392
+ Revised: 	2026/12/28 14:23:36.607736
*/

//! The state: the time seen, states saved by older versions, and secrets kept out of `Debug`.

use super::*;

#[test]
fn the_latest_time_seen_only_moves_forward() {
    let mut state = State::default();
    let (early, late) = (Timestamp::from_second(100).unwrap(), Timestamp::from_second(200).unwrap());
    state.saw(late);
    state.saw(early);
    assert_eq!(state.latest_seen, Some(late));
}

#[test]
fn small_steps_back_add_up() {
    let mut state = State::default();
    let at = |seconds| Timestamp::from_second(seconds).unwrap();
    state.saw(at(10_000));
    state.saw(at(9_000));
    state.saw(at(9_500));
    state.saw(at(8_800));
    assert_eq!(state.rewound_seconds, 1_000 + 700);
    assert_eq!(state.latest_seen, Some(at(10_000)));
    assert_eq!(state.rewound_by(at(8_000)), 1_700 + 800);
    assert_eq!(state.rewound_by(at(9_000)), 1_700, "moving forward adds nothing");
}

#[test]
fn state_saved_before_applications_existed_still_loads() {
    let state: State = serde_json::from_str(
        r#"{"device_key":null,"activation":null,"token":null,"latest_seen":null,"last_check":null,"refusal":null}"#,
    )
    .unwrap();
    assert_eq!(state.application, None);
    assert_eq!((state.purchase.clone(), state.purchased_keys.len()), (None, 0));
}

#[test]
fn state_saved_before_purchases_existed_still_loads() {
    let state: State = serde_json::from_str(
        r#"{"device_key":null,"activation":null,"token":null,"latest_seen":null,"last_check":null,"refusal":null,
            "application":{"status":"rejected","reason":null}}"#,
    )
    .unwrap();
    assert_eq!(state.application, Some(Application::Rejected { reason: None }));
    assert_eq!((state.purchase.clone(), state.purchased_keys.len()), (None, 0));
}

#[test]
fn debug_output_hides_secrets() {
    let application = Application::Pending { id: Uuid::nil(), secret: "secret-ask".into(), last_check: None };
    let purchase = Purchase {
        id: Uuid::nil(),
        secret: "secret-buy".into(),
        started_at: Timestamp::from_second(100).unwrap(),
        last_check: None,
    };
    let state = State {
        device_key: Some("secret-key".into()),
        token: Some("secret-token".into()),
        application: Some(application),
        purchase: Some(purchase),
        purchased_keys: vec!["BRN-SECRET-KEY".into()],
        trial: None,
        ..State::default()
    };
    let printed = format!("{state:?}");
    for secret in ["secret-key", "secret-token", "secret-ask", "secret-buy", "BRN-SECRET-KEY"] {
        assert!(!printed.contains(secret), "{printed}");
    }
    let rejected = Application::Rejected { reason: Some("Only for schools".into()) };
    assert!(format!("{rejected:?}").contains("Only for schools"), "a reason is no secret");
}

/// State files outlive the version that wrote them: chrono wrote 0, 3, 6 or 9 fractional digits.
#[test]
fn state_saved_with_chrono_still_loads() {
    let state: State = serde_json::from_str(
        r#"{"device_key":null,"activation":null,"token":null,
            "latest_seen":"2026-11-23T10:00:00.123456700Z","last_seen":"2026-11-23T10:00:00.123450Z",
            "rewound_seconds":0,"clock_offset_seconds":-2,"last_check":"2026-11-23T10:00:00.120Z",
            "refusal":{"expired":{"at":"2026-11-23T10:00:00Z"}},
            "application":{"status":"pending","id":"00000000-0000-0000-0000-000000000005","secret":"ask",
                           "last_check":"2026-11-23T10:00:00.500Z"},
            "purchase":{"id":"00000000-0000-0000-0000-000000000006","secret":"buy",
                        "started_at":"2026-11-23T10:00:00.000001Z","last_check":null},
            "purchased_keys":[]}"#,
    )
    .unwrap();
    let at = |nanoseconds| Some(Timestamp::new(1_795_428_000, nanoseconds).unwrap());
    assert_eq!((state.latest_seen, state.last_seen), (at(123_456_700), at(123_450_000)));
    assert_eq!((state.last_check, state.refusal), (at(120_000_000), Some(Refusal::Expired { at: at(0) })));
    let Some(Application::Pending { last_check, .. }) = &state.application else { panic!("{state:?}") };
    assert_eq!(*last_check, at(500_000_000));
    assert_eq!(state.purchase.as_ref().map(|purchase| purchase.started_at), at(1_000));
    let written = serde_json::to_vec(&state).unwrap();
    assert!(serde_json::from_slice::<State>(&written).unwrap() == state);
}

#[test]
fn an_expiry_past_the_calendar_still_loads() {
    let refusal: Refusal = serde_json::from_str(r#"{"expired":{"at":"9999-12-31T23:59:59Z"}}"#).unwrap();
    assert_eq!(refusal, Refusal::Expired { at: Some(Timestamp::MAX) });
}
