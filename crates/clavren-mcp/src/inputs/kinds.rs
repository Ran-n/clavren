/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:12:10.293441
+ Revised: 	2026/12/29 00:30:08.712966
*/

//! The fixed values a filter takes, in the server's words.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LicenceState {
    /// Issued and not in use on any computer.
    Unused,
    /// In use on a computer.
    Redeemed,
    Revoked,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Expiry {
    Permanent,
    /// Ends within 30 days.
    Expiring,
    Expired,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LicenceOrder {
    Newest,
    /// The one that ends soonest first.
    Expiry,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ActivationState {
    Active,
    Revoked,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationState {
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PurchaseState {
    /// Started and not paid yet.
    Pending,
    Paid,
    /// Ended without being paid.
    Ended,
}

macro_rules! names {
    ($($kind:ident { $($variant:ident => $name:literal),+ })+) => {
        $(impl $kind {
            /// As the server spells it.
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name),+ }
            }
        })+
    };
}

names! {
    LicenceState { Unused => "unused", Redeemed => "redeemed", Revoked => "revoked" }
    Expiry { Permanent => "permanent", Expiring => "expiring", Expired => "expired" }
    LicenceOrder { Newest => "newest", Expiry => "expiry" }
    ActivationState { Active => "active", Revoked => "revoked" }
    ApplicationState { Pending => "pending", Approved => "approved", Rejected => "rejected" }
    PurchaseState { Pending => "pending", Paid => "paid", Ended => "ended" }
}
