// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/14 11:36:31.986016
//+ Revised: 	2026/11/23 10:48:16.305122
// -----------------------------------------------------------------------------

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
    let now = DateTime::parse_from_rfc3339("2026-11-23T10:00:00Z").unwrap().with_timezone(&Utc);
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
