/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 11:09:44.199542
+ Revised: 	2026/12/29 12:42:57.762072
*/

//! What the tools that change something answer. As in [`crate::outputs`], each type names what reaches
//! Claude: no licence key but [`KeyInChat`]'s, and nobody's name.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::keys::Handed;
use crate::outputs::Product;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Made {
    /// The new record's ID.
    pub id: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreatedProduct {
    #[serde(flatten)]
    pub product: Product,
    /// Its test licence, whose key `keys_hand_over` gives the user.
    pub test_licence: Option<Made>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Done {
    pub done: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Issued {
    /// The new licences' IDs.
    pub licences: Vec<String>,
    /// The ID of the customer they are for.
    pub customer: Option<String>,
    pub keys: Handed,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Edited {
    /// How many licences changed; one that was so already isn't counted.
    pub updated: i64,
    /// Test licences a price left as they were.
    pub kept_test: i64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Revoked {
    pub revoked: i64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Deleted {
    pub deleted: i64,
    /// How many of them were in use on a computer.
    pub in_use: i64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Approved {
    pub id: String,
    /// The ID of the licence issued. The applicant collects its key where they applied.
    pub licence: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct HandedOver {
    pub keys: Handed,
    /// The licences there is no key of: revoking them deleted it. Tell the user.
    pub without_key: Vec<String>,
}

/// The one answer with a key in it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct KeyInChat {
    pub text: String,
}

/// The server's answer to issuing. It isn't `Serialize`, so it can't become a tool's answer.
#[derive(Deserialize)]
pub struct WithKeys {
    pub licences: Vec<WithKey>,
    pub customer: Option<Made>,
    pub message: Option<String>,
}

#[derive(Deserialize)]
pub struct WithKey {
    pub id: String,
    pub key: String,
}
