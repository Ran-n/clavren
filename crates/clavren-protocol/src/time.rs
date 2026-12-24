/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 12:04:57.958212
+ Revised: 	2026/12/24 12:04:57.958212
*/

//! Times at the edges of what [`Timestamp`] holds (the years -9999 to 9999, less about a day at
//! each end). A licence "until 9999-12-31" ends hours past its last instant, so a time beyond
//! either edge counts as that edge: neither an error nor a panic, and never a licence without end.

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Deserializer, de};

/// The time this long after the Unix epoch, or the nearest one [`Timestamp`] holds.
pub fn from_unix(since_epoch: SignedDuration) -> Timestamp {
    let nearest = if since_epoch.is_negative() { Timestamp::MIN } else { Timestamp::MAX };
    Timestamp::from_duration(since_epoch).unwrap_or(nearest)
}

/// [`from_unix`] for whole seconds, as token claims carry them.
pub fn from_unix_seconds(seconds: i64) -> Timestamp {
    from_unix(SignedDuration::from_secs(seconds))
}

/// Reads an optional RFC 3339 time a person may have chosen (a licence's end), which can lie
/// beyond the edges; for `#[serde(default, deserialize_with = "…")]`.
pub fn read_optional<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Timestamp>, D::Error> {
    let Some(text) = Option::<String>::deserialize(deserializer)? else { return Ok(None) };
    text.parse().or_else(|error| beyond_the_edge(&text).ok_or(error)).map(Some).map_err(de::Error::custom)
}

/// The edge nearest to `text` when it is a well-formed time in a year only too far away, written
/// as chrono does (`9999-12-31T23:59:59Z`, `+10000-01-01T00:00:00Z`).
fn beyond_the_edge(text: &str) -> Option<Timestamp> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (year, rest) = unsigned.split_once('-')?;
    let too_far = year.bytes().all(|byte| byte.is_ascii_digit()) && year.parse::<u32>().ok()? >= 9999;
    // the rest must be a time in its own right, tried in a leap year
    let well_formed = format!("2000-{rest}").parse::<Timestamp>().is_ok();
    (too_far && well_formed).then_some(if negative { Timestamp::MIN } else { Timestamp::MAX })
}

#[cfg(test)]
mod tests;
