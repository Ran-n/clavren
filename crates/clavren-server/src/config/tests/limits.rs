// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.434185
//+ Revised: 	2026/11/22 00:10:49.434185
// -----------------------------------------------------------------------------

//! Durations and limits: whole numbers above zero, and the ten-year ceiling on lengths of time.

use super::*;

#[test]
fn durations_and_limits_must_be_whole_numbers_above_zero() {
    for (name, value) in [
        (SESSION_IDLE_HOURS_VAR, "0"),
        (SESSION_MAX_DAYS_VAR, "-1"),
        (LOGIN_MAX_FAILURES_VAR, "five"),
        (LOGIN_WINDOW_MINUTES_VAR, "1.5"),
        (TOKEN_DAYS_VAR, "0"),
        (TOKEN_DAYS_VAR, "1"),
        (SIGNING_KEY_VERSION_VAR, "v2"),
    ] {
        assert_invalid(with(&[(name, value)]), name);
    }
}

/// Regression: any length of time was accepted, and adding a huge one to today panicked the
/// request that made a session or a token.
#[test]
fn lengths_of_time_stop_at_ten_years() {
    for (name, longest) in [
        (SESSION_IDLE_HOURS_VAR, "87600"),
        (SESSION_MAX_DAYS_VAR, "3650"),
        (LOGIN_WINDOW_MINUTES_VAR, "5256000"),
        (TOKEN_DAYS_VAR, "3650"),
    ] {
        assert!(with(&[(name, longest)]).is_ok(), "{name}={longest}");
        let longer: &'static str = (longest.parse::<u64>().unwrap() + 1).to_string().leak();
        assert_invalid(with(&[(name, longer)]), name);
    }
    assert_invalid(with(&[(TOKEN_DAYS_VAR, "18446744073709551615")]), TOKEN_DAYS_VAR);
}
