// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 10:48:05.852392
//+ Revised: 	2026/11/23 10:48:18.551079
// -----------------------------------------------------------------------------

//! The state: the time seen, states saved by older versions, and secrets kept out of `Debug`.

use super::*;

#[test]
fn the_latest_time_seen_only_moves_forward() {
    let mut state = State::default();
    let (early, late) = (DateTime::from_timestamp(100, 0).unwrap(), DateTime::from_timestamp(200, 0).unwrap());
    state.saw(late);
    state.saw(early);
    assert_eq!(state.latest_seen, Some(late));
}

#[test]
fn small_steps_back_add_up() {
    let mut state = State::default();
    let at = |seconds| DateTime::from_timestamp(seconds, 0).unwrap();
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
        started_at: DateTime::from_timestamp(100, 0).unwrap(),
        last_check: None,
    };
    let state = State {
        device_key: Some("secret-key".into()),
        token: Some("secret-token".into()),
        application: Some(application),
        purchase: Some(purchase),
        purchased_keys: vec!["BRN-SECRET-KEY".into()],
        ..State::default()
    };
    let printed = format!("{state:?}");
    for secret in ["secret-key", "secret-token", "secret-ask", "secret-buy", "BRN-SECRET-KEY"] {
        assert!(!printed.contains(secret), "{printed}");
    }
    let rejected = Application::Rejected { reason: Some("Only for schools".into()) };
    assert!(format!("{rejected:?}").contains("Only for schools"), "a reason is no secret");
}
