/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 12:04:58.479316
+ Revised: 	2026/12/24 12:04:58.479316
*/

use super::*;

#[derive(Deserialize)]
struct Read {
    #[serde(default, deserialize_with = "read_optional")]
    at: Option<Timestamp>,
}

fn read(json: &str) -> Result<Option<Timestamp>, serde_json::Error> {
    serde_json::from_str::<Read>(json).map(|read| read.at)
}

#[test]
fn seconds_beyond_the_edges_count_as_the_edge() {
    assert_eq!(from_unix_seconds(1_800_000_000).to_string(), "2027-01-15T08:00:00Z");
    // 9999-12-31T23:59:59Z, a licence end people do choose
    for seconds in [253_402_300_799, i64::MAX] {
        assert_eq!(from_unix_seconds(seconds), Timestamp::MAX);
    }
    assert_eq!(from_unix_seconds(i64::MIN), Timestamp::MIN);
}

#[test]
fn optional_times_are_read_as_usual() {
    assert_eq!(read("{}").unwrap(), None);
    assert_eq!(read(r#"{"at":null}"#).unwrap(), None);
    assert_eq!(read(r#"{"at":"2026-11-23T10:00:00.120Z"}"#).unwrap(), Some("2026-11-23T10:00:00.12Z".parse().unwrap()));
}

#[test]
fn written_times_beyond_the_edges_count_as_the_edge() {
    for (text, edge) in [
        ("9999-12-31T23:59:59Z", Timestamp::MAX),
        ("9999-12-31T23:59:59.999999999Z", Timestamp::MAX),
        ("+10000-01-01T00:00:00Z", Timestamp::MAX),
        ("+262142-12-31T23:59:59Z", Timestamp::MAX),
        ("-9999-01-01T00:00:00Z", Timestamp::MIN),
        ("-262143-01-01T00:00:00Z", Timestamp::MIN),
    ] {
        assert_eq!(read(&format!(r#"{{"at":"{text}"}}"#)).unwrap(), Some(edge), "{text}");
    }
}

#[test]
fn what_is_no_time_stays_an_error() {
    for text in [
        "",
        "soon",
        "9999",
        "9999-",
        "9999-13-01T00:00:00Z",
        "9999-12-31T25:00:00Z",
        "+10000-01-01",
        "x9999-01-01T00:00:00Z",
        "99999999999-01-01T00:00:00Z",
        "2026-02-30T00:00:00Z",
    ] {
        assert!(read(&format!(r#"{{"at":"{text}"}}"#)).is_err(), "{text}");
    }
}
