/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 17:30:06.019025
+ Revised: 	2026/12/24 17:30:06.019025
*/

//! The signature on Stripe's reports: `Stripe-Signature: t=<seconds>,v1=<hex>,…`, where `v1` is
//! the HMAC-SHA-256 (Stripe's choice) of `<t>.<body>` with the endpoint's secret. While a secret
//! is being replaced there is one `v1` per secret; other entries aren't covered by it and are
//! ignored. Steps: <https://docs.stripe.com/webhooks#verify-manually>.

use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

/// How far the signature's time may be from the server's: an old report can't be sent again.
const TOLERANCE_SECONDS: i64 = 300;

/// Whether `header` proves that Stripe sent `body`; the error says why not, for the log.
pub fn verify(secret: &str, header: &str, body: &[u8], now: DateTime<Utc>) -> Result<(), &'static str> {
    let entries = || header.split(',').filter_map(|entry| entry.trim().split_once('='));
    let time = entries().find_map(|(name, value)| (name == "t").then_some(value)).ok_or("it has no time")?;
    let expected = sign(secret, time, body)?;
    let matches = entries()
        .filter(|(name, _)| *name == "v1")
        .any(|(_, signature)| bool::from(expected.as_bytes().ct_eq(signature.as_bytes())));
    if !matches {
        return Err("no signature matches");
    }
    let signed_at: i64 = time.parse().map_err(|_| "its time isn't a number")?;
    if now.timestamp().abs_diff(signed_at) > TOLERANCE_SECONDS.unsigned_abs() {
        return Err("it was signed too long ago (or a clock is wrong)");
    }
    Ok(())
}

/// The signature, in lowercase hexadecimal, of `body` signed at `time`.
fn sign(secret: &str, time: &str, body: &[u8]) -> Result<String, &'static str> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(|_| "the secret can't be used")?;
    mac.update(time.as_bytes());
    mac.update(b".");
    mac.update(body);
    Ok(mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::{sign, verify};

    const SECRET: &str = "whsec_test";
    const BODY: &[u8] = br#"{"id":"evt_1"}"#;
    const TIME: i64 = 1_798_765_432;

    fn at(offset: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(TIME + offset, 0).unwrap()
    }

    fn signature() -> String {
        sign(SECRET, &TIME.to_string(), BODY).unwrap()
    }

    #[test]
    fn the_signature_is_the_one_other_tools_make() {
        // printf '1798765432.{"id":"evt_1"}' | openssl dgst -sha256 -hmac whsec_test
        assert_eq!(signature(), "51c7c18311f7b5dd9892e78d46e9e0b165479beb1c96fc16aeb60fd1bd076463");
    }

    #[test]
    fn a_signed_body_is_accepted_for_five_minutes_either_way() {
        let header = format!("t={TIME},v1={}", signature());
        for offset in [-300, 0, 300] {
            assert_eq!(verify(SECRET, &header, BODY, at(offset)), Ok(()), "{offset}");
        }
        for offset in [-301, 301] {
            assert!(verify(SECRET, &header, BODY, at(offset)).is_err(), "{offset}");
        }
    }

    #[test]
    fn one_matching_signature_among_others_is_enough() {
        let header = format!("t={TIME}, v1=00ff, v0=beef, v1={}, payload=a25aefc6", signature());
        assert_eq!(verify(SECRET, &header, BODY, at(0)), Ok(()));
    }

    #[test]
    fn anything_else_is_refused() {
        let good = signature();
        let refused = [
            String::new(),
            "nonsense".into(),
            format!("v1={good}"),
            format!("t={TIME}"),
            format!("t={TIME},v1="),
            format!("t={TIME},v0={good}"),
            format!("t={},v1={good}", TIME + 1),
        ];
        for header in refused {
            assert!(verify(SECRET, &header, BODY, at(0)).is_err(), "{header}");
        }
        let header = format!("t={TIME},v1={good}");
        assert!(verify("whsec_other", &header, BODY, at(0)).is_err());
        assert!(verify(SECRET, &header, br#"{"id":"evt_2"}"#, at(0)).is_err());
        let wordy = format!("t=soon,v1={}", sign(SECRET, "soon", BODY).unwrap());
        assert_eq!(verify(SECRET, &wordy, BODY, at(0)), Err("its time isn't a number"));
    }
}
