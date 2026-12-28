/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:41:39.579404
+ Revised: 	2026/12/28 14:23:41.459332
*/

//! The messages of trials: an application without a key reports the running time it used and gets
//! its trial, signed.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// `POST /api/v1/trials`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrialRequest {
    /// The product code.
    pub product: String,
    /// The computer, as [`crate::trial::computer_hash`] names it (32 bytes).
    pub computer: String,
    /// 32 random bytes the application made and saved before it first asked. The server trusts
    /// the count of the installation that started the trial; any other on the same computer (its
    /// data was deleted, or another account's) finds the trial used up.
    pub installation: String,
    /// The running time this installation counted, in seconds.
    #[serde(default)]
    pub used_seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialResponse {
    /// Signed: see [`crate::trial::GrantClaims`]. The figures below repeat it, for people.
    pub grant: String,
    pub used_seconds: i64,
    pub limit_seconds: i64,
    pub server_time: Timestamp,
}
