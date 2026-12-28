/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:12.409162
+ Revised: 	2026/12/28 14:23:41.121116
*/

//! What the fake server says about trials, by the real server's rules.

#![allow(dead_code)] // only the trial tests have trials

use std::collections::HashMap;

use clavren_protocol::trial::{GrantClaims, sign_grant};

use super::*;

#[derive(Default)]
pub struct Trials {
    /// The product's trial in seconds; `None`: it has none.
    pub limit: Option<i64>,
    /// The installation that holds the trial, the time used and granted, by computer.
    pub computers: HashMap<String, (String, i64, i64)>,
    /// What each request reported.
    pub reported: Vec<i64>,
    /// Grants signed with a key the client doesn't trust.
    pub untrusted: bool,
    /// The next answers get lost on the way, after the server did its part.
    pub answers_lost: bool,
}

impl FakeServer {
    pub(super) fn trial_answer(&self, body: &Value, now: Timestamp) -> Result<Answer, String> {
        let mut trials = self.trials.lock().unwrap();
        let (computer, used) = (body["computer"].as_str().unwrap().to_string(), body["used_seconds"].as_i64().unwrap());
        assert_eq!(body["product"], PRODUCT);
        trials.reported.push(used);
        let Some(limit) = trials.limit else {
            return Ok(answer(403, json!({ "error": "trial_unavailable", "message": "no", "server_time": now })));
        };
        let installation = body["installation"].as_str().unwrap().to_string();
        assert_eq!(encoding::decode(&installation).unwrap().len(), 32);
        let (holder, known, granted) =
            trials.computers.entry(computer.clone()).or_insert_with(|| (installation.clone(), 0, limit)).clone();
        let used = if holder == installation {
            known.max(used.clamp(0, granted))
        } else if known >= granted && granted < limit {
            granted
        } else {
            granted.max(limit)
        };
        if holder == installation || used < limit {
            trials.computers.insert(computer.clone(), (installation, used, granted.max(limit)));
        }
        if trials.answers_lost {
            return Err("the connection was cut".into());
        }
        let claims = GrantClaims {
            iss: "https://licences.example.com".into(),
            aud: PRODUCT.into(),
            cmp: computer,
            used,
            limit,
            iat: now.as_second(),
            jti: Uuid::from_u128(9),
        };
        let key = if trials.untrusted { SigningKey::from_bytes(&[7; 32]) } else { self.signing.clone() };
        let body = json!({
            "grant": sign_grant(&claims, "v1", &key),
            "used_seconds": used,
            "limit_seconds": limit,
            "server_time": now,
        });
        Ok(answer(200, body))
    }
}
