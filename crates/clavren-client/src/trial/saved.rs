/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 12:07:35.985472
+ Revised: 	2026/12/28 14:23:41.011725
*/

//! What is saved of the trial.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::config::Config;

/// The time this computer used of the product's trial.
#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trial {
    /// Whether the product had a trial when the server was last asked.
    pub offered: bool,
    /// 32 random bytes, base64url, that tell the server this installation started the trial: made
    /// and saved before it is first asked.
    pub installation: String,
    /// The computer it started on, as [`crate::Config::trial_computer`] named it: that name stays,
    /// whatever Windows says later.
    pub computer: String,
    /// The computer's other name then ([`crate::Config::trial_fallback`]).
    pub fallback: Option<String>,
    /// The last grant.
    pub grant: Option<String>,
    /// The time the application was open.
    pub used_seconds: i64,
    /// The time charged ahead when this was saved: used, as far as the next start knows, unless
    /// the application stopped in order and gave it back.
    pub ahead_seconds: i64,
    /// The time used as the server last counted it.
    pub reported_seconds: i64,
    pub last_check: Option<Timestamp>,
}

/// Never prints the installation's code.
impl std::fmt::Debug for Trial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Trial")
            .field("offered", &self.offered)
            .field("used_seconds", &self.used_seconds)
            .field("ahead_seconds", &self.ahead_seconds)
            .field("reported_seconds", &self.reported_seconds)
            .field("last_check", &self.last_check)
            .finish()
    }
}

impl Trial {
    /// Whether it was started on the computer `config` runs on: one of its two names is enough,
    /// because Windows may fail to give the better one, or give another after a change in the
    /// firmware. A state file copied to another computer has neither.
    pub fn is_for(&self, config: &Config) -> bool {
        let now = [&config.trial_computer, &config.trial_fallback];
        now.into_iter().flatten().any(|name| *name == self.computer || Some(name) == self.fallback.as_ref())
    }

    /// After a start: what was charged ahead and never given back was used.
    pub fn settle(&mut self) {
        self.used_seconds = self.used_seconds.saturating_add(self.ahead_seconds.max(0));
        self.ahead_seconds = 0;
    }
}
