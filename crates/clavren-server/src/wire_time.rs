/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 12:04:59.018245
+ Revised: 	2026/12/24 12:04:59.018245
*/

//! Times on their way into the protocol types. The server works with chrono, as sqlx does; what
//! it shares with its clients ([`clavren_protocol::wire`]) uses jiff.

use chrono::{DateTime, Utc};
use clavren_protocol::time;
use jiff::{SignedDuration, Timestamp};

/// `at` as the protocol types carry it. A time past the year 9999, which PostgreSQL and chrono
/// hold but jiff doesn't, becomes the last one jiff does.
pub fn to_wire(at: DateTime<Utc>) -> Timestamp {
    // chrono counts fractions up from the second before, on both sides of 1970, in under 2
    // seconds of nanoseconds (a leap second), so they always fit an i32
    time::from_unix(SignedDuration::new(at.timestamp(), at.timestamp_subsec_nanos().cast_signed()))
}

#[cfg(test)]
mod tests;
