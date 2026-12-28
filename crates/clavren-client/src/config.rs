/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/14 11:48:57.716892
+ Revised: 	2026/12/28 14:23:36.188911
*/

//! What an application tells the client about itself and its licence server.

use crate::machine::{installation_id, is_virtual_machine, machine_id};
use clavren_protocol::token::TrustedKeys;
use clavren_protocol::trial::computer_hash;
use std::time::Duration;

pub struct Config {
    /// The product code, as in Clavren.
    pub product: String,
    /// The token-signing public keys this build trusts (`clavren-admin show-public-key`).
    pub trusted_keys: TrustedKeys,
    pub app_version: String,
    /// Shown to the administrator, e.g. the computer's name.
    pub device_name: String,
    pub platform: String,
    /// Check online once this long has passed since the last successful check.
    pub check_interval: Duration,
    /// While a licence application waits, ask how it went this often.
    pub application_check_interval: Duration,
    /// This computer's name for the trial ([`clavren_protocol::trial::computer_hash`]); `None`, as
    /// [`Self::new`] leaves it: the application has no trial and sends nothing without a key.
    pub trial_computer: Option<String>,
    /// The same computer's other name, from an ID that is always there but lasts less: a trial
    /// goes on while either is the same.
    pub trial_fallback: Option<String>,
}

impl Config {
    /// Checks daily (every 15 minutes while an application waits); names the device after the
    /// computer.
    pub fn new(product: &str, trusted_keys: TrustedKeys, app_version: &str) -> Self {
        Self {
            // as Clavren keeps it: tokens and the trial are checked against it
            product: product.trim().to_ascii_lowercase(),
            trusted_keys,
            app_version: app_version.to_string(),
            device_name: std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "computer".into()),
            platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            check_interval: Duration::from_secs(24 * 3600),
            application_check_interval: Duration::from_secs(15 * 60),
            trial_computer: None,
            trial_fallback: None,
        }
    }

    /// Lets the application run without a key for the product's trial (set on the dashboard),
    /// starting by itself the first time it reaches the server. It needs [`crate::Background`]
    /// running, which counts the time. A virtual machine ([`crate::is_virtual_machine`]) and a
    /// computer whose machine ID can't be read get no trial: they need a key, as without this.
    pub fn with_trial(self) -> Self {
        if is_virtual_machine() {
            tracing::warn!("this is a virtual machine: no trial");
            return self;
        }
        match machine_id() {
            Ok(id) => {
                let fallback = installation_id().map(|id| computer_hash(&self.product, &id));
                Self { trial_fallback: fallback, ..self.with_trial_on(&id) }
            }
            Err(error) => {
                tracing::error!(%error, "this computer's machine ID can't be read: no trial");
                self
            }
        }
    }

    /// [`Self::with_trial`] on the computer called `machine_id`: for tests, and for systems whose
    /// machine ID this library can't read.
    pub fn with_trial_on(mut self, machine_id: &str) -> Self {
        self.trial_computer = Some(computer_hash(&self.product, machine_id));
        self
    }
}
