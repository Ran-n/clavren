// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 04:54:11.161065
//+ Revised: 	2026/11/23 10:48:12.825526
// -----------------------------------------------------------------------------

//! Client library for Breren applications: activates a licence key, keeps the device key in a file
//! only this Windows account can read (DPAPI; other systems plug in their own
//! [`store::Protector`]), validates the cached activation token offline and renews
//! it in the background, sends licence applications and activates their key once approved, buys
//! keys (the buyer pays on the provider's page) and activates the first once paid, and reports a typed outcome the application turns into its own messages. See `docs/spec.md`, section 5, and `docs/client-integration.md`.
//!
//! ```no_run
//! # #[cfg(windows)] {
//! use std::sync::Arc;
//! use clavren_client::{Background, Client, Config, Outcome, trusted_keys};
//!
//! let keys = trusted_keys(&[("v1", "<public key from clavren-admin show-public-key>")]).unwrap();
//! let config = Config::new("avalio-lite", keys, env!("CARGO_PKG_VERSION"));
//! let client = Arc::new(Client::for_windows(config, "https://licences.example.com", "Breren"));
//! match client.status() {
//!     Outcome::Licensed { .. } => { /* run */ }
//!     Outcome::NeedsActivation => {
//!         /* ask for a key (client.activate), client.apply(&applicant), or client.buy(1) and open
//!            its checkout_url in the browser */
//!     }
//!     Outcome::ApplicationPending => { /* say it waits; the checker activates it once approved */ }
//!     Outcome::PurchasePending => { /* say it waits for the payment; the checker activates it */ }
//!     _ => { /* show the matching message */ }
//! }
//! let checks = Background::spawn(client.clone(), |outcome| { /* tell the UI thread */ }).unwrap();
//! # }
//! ```

mod activating;
mod application_status;
mod applying;
mod background;
mod buying;
mod checking;
mod client;
pub mod clock;
mod config;
#[cfg(windows)]
mod dpapi;
mod due;
mod online;
mod outcome;
mod persist;
mod purchase_status;
mod state;
pub mod store;
pub mod transport;

use clavren_protocol::encoding;
use clavren_protocol::token::TrustedKeys;
use ed25519_dalek::VerifyingKey;

pub use applying::Applicant;
pub use background::{BACKOFF, Background};
pub use buying::MAX_KEYS;
pub use client::{Client, ROLLBACK_TOLERANCE};
pub use config::Config;
#[cfg(windows)]
pub use dpapi::Dpapi;
pub use due::{PURCHASE_CHECK_INTERVAL, PURCHASE_FAST_CHECKS};
pub use outcome::{Applied, Bought, Outcome, Temporary};

/// The trusted token keys from `(kid, base64url public key)` pairs, as `clavren-admin
/// show-public-key` prints them. `None` if a key is malformed.
pub fn trusted_keys(keys: &[(&str, &str)]) -> Option<TrustedKeys> {
    keys.iter()
        .map(|(kid, key)| {
            let bytes = encoding::decode_array::<32>(key)?;
            Some((kid.to_string(), VerifyingKey::from_bytes(&bytes).ok()?))
        })
        .collect()
}

#[cfg(windows)]
impl Client {
    /// The usual setup on Windows: state in `%APPDATA%\<vendor>\<product>\licence.dat` (the
    /// temporary folder when `APPDATA` isn't set), protected with DPAPI for the current user, and
    /// HTTPS to `server_url`.
    pub fn for_windows(config: Config, server_url: &str, vendor: &str) -> Self {
        let base = std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
        let path = base.join(vendor).join(&config.product).join("licence.dat");
        let store = store::FileStore::new(path, Box::new(Dpapi::new(&config.product)));
        Self::new(
            config,
            Box::new(store),
            Box::new(transport::HttpTransport::new(server_url)),
            Box::new(clock::SystemClock),
        )
    }
}
