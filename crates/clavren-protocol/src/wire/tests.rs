/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 11:36:31.986016
+ Revised: 	2026/12/28 14:23:37.111525
*/

use super::*;

#[test]
fn codes_read_back_as_written() {
    for code in [
        ErrorCode::InvalidKey,
        ErrorCode::AlreadyActivated,
        ErrorCode::LicenceRevoked,
        ErrorCode::LicenceExpired,
        ErrorCode::ProductUnavailable,
        ErrorCode::ActivationRevoked,
        ErrorCode::ChallengeInvalid,
        ErrorCode::ApplicationPending,
        ErrorCode::ApplicationUnknown,
        ErrorCode::HumanCheckFailed,
        ErrorCode::PurchaseUnknown,
        ErrorCode::PaymentsUnavailable,
        ErrorCode::TrialUnavailable,
        ErrorCode::RateLimited,
        ErrorCode::InvalidRequest,
        ErrorCode::InternalError,
    ] {
        assert_eq!(ErrorCode::parse(code.as_str()), Some(code));
        assert_eq!(serde_json::to_value(code).unwrap(), code.as_str());
    }
    assert_eq!(ErrorCode::parse("teapot"), None);
}

#[test]
fn a_purchase_request_defaults_to_one_key_by_card() {
    let request: PurchaseRequest = serde_json::from_value(serde_json::json!({ "product": "avalio" })).unwrap();
    assert_eq!((request.quantity, request.method.as_str()), (1, "card"));
    let written = serde_json::to_value(&request).unwrap();
    assert_eq!(serde_json::from_value::<PurchaseRequest>(written).unwrap(), request);
    let unknown_field = serde_json::json!({ "product": "avalio", "coupon": "free" });
    assert!(serde_json::from_value::<PurchaseRequest>(unknown_field).is_err());
}

#[test]
fn a_purchase_status_reads_back_as_written() {
    let now = "2026-11-23T10:00:00Z".parse::<Timestamp>().unwrap();
    let response = PurchaseStatusResponse {
        purchase: Uuid::nil(),
        product: None,
        status: PurchaseStatus::Paid,
        quantity: 2,
        unit_price: PurchasePrice { amount: 1999, currency: "EUR".into() },
        created_at: now,
        paid_at: Some(now),
        keys: vec!["AAAA-BBBB".into()],
        server_time: now,
    };
    let written = serde_json::to_value(&response).unwrap();
    assert_eq!(written["status"], "paid");
    assert_eq!(written["product"], serde_json::Value::Null);
    assert_eq!(serde_json::from_value::<PurchaseStatusResponse>(written).unwrap(), response);
}

#[test]
fn a_purchase_status_from_a_newer_server_reads_as_unknown() {
    for (text, status) in [
        ("pending", PurchaseStatus::Pending),
        ("paid", PurchaseStatus::Paid),
        ("ended", PurchaseStatus::Ended),
        ("refunded", PurchaseStatus::Refunded),
        ("charged_back", PurchaseStatus::Unknown),
    ] {
        assert_eq!(serde_json::from_value::<PurchaseStatus>(serde_json::json!(text)).unwrap(), status, "{text}");
    }
}

/// Servers built with chrono write 0, 3, 6 or 9 fractional digits.
#[test]
fn answers_written_with_chrono_are_read() {
    let base = "2026-11-23T10:00:00Z".parse::<Timestamp>().unwrap().as_second();
    for (fraction, nanoseconds) in
        [("", 0), (".120", 120_000_000), (".123450", 123_450_000), (".123456700", 123_456_700)]
    {
        let time = format!("2026-11-23T10:00:00{fraction}Z");
        let answer: CheckResponse = serde_json::from_value(serde_json::json!({
            "token": "t", "token_expires_at": time, "licence_expires_at": time, "server_time": time,
        }))
        .unwrap();
        let at = Timestamp::new(base, nanoseconds).unwrap();
        assert_eq!(
            (answer.token_expires_at, answer.licence_expires_at, answer.server_time),
            (at, Some(at), at),
            "{time}"
        );
    }
}

#[test]
fn times_are_written_in_utc_with_a_z() {
    let at: Timestamp = "2026-11-23T11:00:00.5+01:00".parse().unwrap();
    let error = ErrorResponse { error: "e".into(), message: "m".into(), server_time: Some(at) };
    assert_eq!(serde_json::to_value(error).unwrap()["server_time"], "2026-11-23T10:00:00.5Z");
}

/// A licence "until 9999-12-31", from a server built with chrono, must not fail the whole answer.
#[test]
fn a_licence_end_past_the_calendar_is_read_as_its_last_time() {
    let time = "2026-11-23T10:00:00Z";
    let answer: ActivationResponse = serde_json::from_value(serde_json::json!({
        "activation": Uuid::nil(), "token": "t", "token_expires_at": time,
        "licence_expires_at": "9999-12-31T23:59:59Z", "server_time": time,
    }))
    .unwrap();
    assert_eq!(answer.licence_expires_at, Some(Timestamp::MAX));
}
