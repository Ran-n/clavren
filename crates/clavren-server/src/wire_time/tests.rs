/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 12:04:59.468213
+ Revised: 	2026/12/24 12:04:59.468213
*/

use super::*;

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

/// Clients built before jiff read the server's answers with chrono, and jiff writes no trailing
/// zeros where chrono wrote 3, 6 or 9 digits.
#[test]
fn what_the_server_sends_reads_the_same_in_chrono() {
    for (text, sent) in [
        ("2026-11-23T10:00:00Z", "2026-11-23T10:00:00Z"),
        ("2026-11-23T10:00:00.120Z", "2026-11-23T10:00:00.12Z"),
        ("2026-11-23T10:00:00.123456Z", "2026-11-23T10:00:00.123456Z"),
        ("2026-11-23T10:00:00.123450Z", "2026-11-23T10:00:00.12345Z"),
        ("2026-11-23T10:00:00.123456789Z", "2026-11-23T10:00:00.123456789Z"),
        ("1969-12-31T23:59:59.500Z", "1969-12-31T23:59:59.5Z"),
    ] {
        let written = serde_json::to_string(&to_wire(at(text))).unwrap();
        assert_eq!(written, format!("\"{sent}\""));
        assert_eq!(serde_json::from_str::<DateTime<Utc>>(&written).unwrap(), at(text), "{written}");
    }
}

/// The other way round: answers of servers built before jiff, and the state files of such clients.
#[test]
fn what_chrono_writes_reads_the_same_in_jiff() {
    for nanoseconds in [0, 120_000_000, 123_450_000, 123_456_700] {
        let time = DateTime::from_timestamp(1_800_000_000, nanoseconds).unwrap();
        let written = serde_json::to_string(&time).unwrap();
        assert_eq!(serde_json::from_str::<Timestamp>(&written).unwrap(), to_wire(time), "{written}");
    }
}

#[test]
fn a_time_jiff_cant_hold_becomes_its_last_one() {
    assert_eq!(to_wire(at("9999-12-31T23:59:59Z")), Timestamp::MAX);
    assert_eq!(to_wire(DateTime::<Utc>::MAX_UTC), Timestamp::MAX);
    assert_eq!(to_wire(DateTime::<Utc>::MIN_UTC), Timestamp::MIN);
}

#[test]
fn a_leap_second_is_the_second_after() {
    assert_eq!(to_wire(at("2016-12-31T23:59:60Z")).to_string(), "2017-01-01T00:00:00Z");
}
