// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 04:54:11.617928
//+ Revised: 	2026/11/23 10:48:15.153904
// -----------------------------------------------------------------------------

//! What the client keeps between runs: the device key, the activation, the cached token, the
//! latest and the previous time the system clock showed and how far it was set back in all since
//! the last check (to notice a clock set back, at once or a little at a time), how far it was
//! from the server's at the last answer, when it last checked, a definitive refusal it was
//! given, a licence application it sent (its secret while it waits, the reason once rejected),
//! and a purchase it started (its secret while it waits, then its keys until the application
//! reads them). All of it is stored protected (see [`crate::store`]).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroize;

#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// The Ed25519 private key, base64url.
    pub device_key: Option<String>,
    pub activation: Option<Uuid>,
    pub token: Option<String>,
    /// The latest time the system clock showed (system-clock time, so a wrong clock still works).
    pub latest_seen: Option<DateTime<Utc>>,
    /// The previous time the system clock showed, to add up how far it is set back.
    #[serde(default)]
    pub last_seen: Option<DateTime<Utc>>,
    /// How far the system clock was set back in all since the last successful check, in seconds:
    /// many small steps back count like one big one.
    #[serde(default)]
    pub rewound_seconds: i64,
    /// Server time minus system-clock time at the last successful answer, in seconds. Tokens are
    /// judged by the server's time (the system clock plus this), so a clock set back before a
    /// check doesn't stretch the token past its offline days.
    #[serde(default)]
    pub clock_offset_seconds: i64,
    pub last_check: Option<DateTime<Utc>>,
    /// A definitive answer from the server, kept until a new activation succeeds.
    pub refusal: Option<Refusal>,
    /// A licence application sent from this computer, until its key is activated or the
    /// application set aside.
    #[serde(default)]
    pub application: Option<Application>,
    /// A purchase started from this computer, until it is paid and its key activated, it ends, or
    /// it is set aside.
    #[serde(default)]
    pub purchase: Option<Purchase>,
    /// The keys of paid purchases, until the application reads them.
    #[serde(default)]
    pub purchased_keys: Vec<String>,
}

/// A purchase this computer started, waiting for the payment.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Purchase {
    pub id: Uuid,
    /// Asks how it went.
    pub secret: String,
    pub started_at: DateTime<Utc>,
    pub last_check: Option<DateTime<Utc>>,
}

/// Never prints the secret.
impl std::fmt::Debug for Purchase {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Purchase")
            .field("id", &self.id)
            .field("secret", &"<redacted>")
            .field("started_at", &self.started_at)
            .field("last_check", &self.last_check)
            .finish()
    }
}

/// A licence application this computer sent.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum Application {
    /// Waiting for the administrator: the secret asks how it went.
    Pending { id: Uuid, secret: String, last_check: Option<DateTime<Utc>> },
    /// Turned down (or withdrawn), with the administrator's reason when there is one.
    Rejected { reason: Option<String> },
}

/// Never prints the secret.
impl std::fmt::Debug for Application {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pending { id, last_check, .. } => formatter
                .debug_struct("Pending")
                .field("id", id)
                .field("secret", &"<redacted>")
                .field("last_check", last_check)
                .finish(),
            Self::Rejected { reason } => formatter.debug_struct("Rejected").field("reason", reason).finish(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    Revoked,
    Expired { at: Option<DateTime<Utc>> },
    ProductUnavailable,
}

impl State {
    pub fn saw(&mut self, time: DateTime<Utc>) {
        self.rewound_seconds = self.rewound_seconds.saturating_add(self.step_back(time));
        self.last_seen = Some(time);
        self.latest_seen = Some(self.latest_seen.map_or(time, |latest| latest.max(time)));
    }

    /// How far the clock was set back in all, counting `now`.
    pub fn rewound_by(&self, now: DateTime<Utc>) -> i64 {
        self.rewound_seconds.saturating_add(self.step_back(now))
    }

    /// The seconds `time` is behind the previous time seen (0 when it isn't).
    fn step_back(&self, time: DateTime<Utc>) -> i64 {
        self.last_seen.map_or(0, |last| last.timestamp().saturating_sub(time.timestamp()).max(0))
    }
}

/// Never prints the key or the token.
impl std::fmt::Debug for State {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("State")
            .field("device_key", &self.device_key.as_ref().map(|_| "<redacted>"))
            .field("activation", &self.activation)
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .field("latest_seen", &self.latest_seen)
            .field("last_seen", &self.last_seen)
            .field("rewound_seconds", &self.rewound_seconds)
            .field("clock_offset_seconds", &self.clock_offset_seconds)
            .field("last_check", &self.last_check)
            .field("refusal", &self.refusal)
            .field("application", &self.application)
            .field("purchase", &self.purchase)
            .field("purchased_keys", &self.purchased_keys.len())
            .finish()
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.device_key.zeroize();
        self.token.zeroize();
        if let Some(Application::Pending { secret, .. }) = &mut self.application {
            secret.zeroize();
        }
        if let Some(purchase) = &mut self.purchase {
            purchase.secret.zeroize();
        }
        self.purchased_keys.zeroize();
    }
}

#[cfg(test)]
mod tests;
