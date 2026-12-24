/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 14:53:29.378030
+ Revised: 	2026/12/24 17:30:04.007037
*/

//! Server configuration, read from `CLAVREN_*` environment variables (on the Pi, from
//! `/etc/clavren/clavren.env`). Every value is validated here, so a bad setting stops the server
//! at startup with a message naming the variable, never later.

mod groups;
mod parse;
mod payments;
mod settings;
#[cfg(test)]
mod tests;
mod vars;

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

use sqlx::postgres::PgConnectOptions;

use settings::*;

pub use payments::{DEFAULT_STRIPE_API_URL, PaymentSettings, StripeSettings};
pub use settings::{
    AdminAuthSettings, ApplicationSettings, DEFAULT_TURNSTILE_VERIFY_URL, LicensingSettings, ProxySettings,
    TurnstileSettings, UpdateSettings,
};
pub use vars::*;

/// The folder under the data directory the update scripts and the server share.
pub const UPDATES_FOLDER: &str = "updates";

#[derive(Clone)]
pub struct Config {
    pub database: PgConnectOptions,
    pub listen_address: SocketAddr,
    pub data_dir: PathBuf,
    /// The address applications and the dashboard use, without a trailing slash; tokens carry it
    /// as their issuer.
    pub public_url: String,
    pub proxies: ProxySettings,
    pub admin: AdminAuthSettings,
    pub licensing: LicensingSettings,
    pub updates: UpdateSettings,
    pub applications: ApplicationSettings,
    pub payments: PaymentSettings,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("{0} is not set")]
    Missing(&'static str),
    #[error("{name} is not valid: {reason}")]
    Invalid { name: &'static str, reason: String },
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads the configuration through `lookup`, so tests don't depend on the process environment.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let read = |name: &'static str| lookup(name).filter(|value| !value.trim().is_empty());
        let required = |name: &'static str| read(name).ok_or(ConfigError::Missing(name));
        let database = parse::database_url(DATABASE_URL_VAR, &required(DATABASE_URL_VAR)?)?;
        let public_url = parse::public_url(PUBLIC_URL_VAR, &required(PUBLIC_URL_VAR)?)?;
        let data_dir = PathBuf::from(read(DATA_DIR_VAR).unwrap_or_else(|| DEFAULT_DATA_DIR.into()));
        let listen_address = groups::listening(&read)?;
        let updates = groups::updates(&read, &data_dir)?;
        let proxies = groups::proxies(&read)?;
        let admin = groups::admin_auth(&read, &public_url)?;
        let licensing = groups::licensing(&read)?;
        let applications = groups::applications(&read)?;
        let payments = payments::payments(&read)?;
        Ok(Self {
            database,
            listen_address,
            data_dir,
            public_url,
            proxies,
            admin,
            licensing,
            updates,
            applications,
            payments,
        })
    }
}

/// The database URL can hold a password, so it is never printed.
impl fmt::Debug for Config {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Config")
            .field("database", &"<redacted>")
            .field("listen_address", &self.listen_address)
            .field("data_dir", &self.data_dir)
            .field("public_url", &self.public_url)
            .field("proxies", &self.proxies)
            .field("admin", &self.admin)
            .field("licensing", &self.licensing)
            .field("updates", &self.updates)
            .field("applications", &self.applications)
            .field("payments", &self.payments)
            .finish()
    }
}
