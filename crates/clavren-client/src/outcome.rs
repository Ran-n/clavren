/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/03 04:54:11.545654
+ Revised: 	2026/12/28 14:23:36.425439
*/

//! What the application is told about its licence, about sending a licence application, and
//! about starting a purchase. It
//! shows its own (translated) message for each; the only text meant for users is the reason an
//! administrator gave for rejecting an application.

use std::time::Duration;

use jiff::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The licence is valid. `offline_until` is when the cached token runs out without a check;
    /// an application may warn when it is under 5 days away. `test` is a test licence (for trying
    /// the application, not a sale): an application may say so, or limit what it does.
    Licensed { licence_expires_at: Option<Timestamp>, offline_until: Timestamp, test: bool },
    /// No licence on this computer yet: ask for a key.
    NeedsActivation,
    /// The key is malformed, unknown, or for another product: ask again.
    InvalidKey,
    /// The key is in use on another computer: show how to ask for a reset.
    AlreadyActivatedElsewhere,
    /// The licence was revoked, or this computer was reset: lock, show the support contact.
    Revoked,
    /// The licence has expired (at `at`, when known): lock, show the support contact.
    Expired { at: Option<Timestamp> },
    /// The product was withdrawn: lock.
    ProductUnavailable,
    /// The cached token ran out (the product's offline days without a check) or the clock was set
    /// back: ask to connect.
    NeedsCheck,
    /// Too many attempts: wait this long.
    RateLimited { retry_after: Duration },
    /// The licence server couldn't be reached (activating needs it): try again later.
    Unreachable,
    /// A licence application from this computer waits for the administrator. The background
    /// checker asks every 15 minutes and activates the key once it is approved. The application
    /// may also offer to type a key instead.
    ApplicationPending,
    /// The licence application was rejected, or its licence withdrawn since; `reason` is the
    /// administrator's, written for the applicant. Show it, then ask for a key or offer to apply
    /// again ([`crate::Client::dismiss_application`] goes back to asking for a key).
    ApplicationRejected { reason: Option<String> },
    /// A purchase from this computer waits for its payment. The background checker asks every
    /// minute for 30 minutes, then at the application interval, and activates the first key once
    /// it is paid ([`crate::Client::purchased_keys`] then gives every key).
    PurchasePending,
    /// The purchase ended unpaid, or the money went back (a refund or a lost dispute): it was
    /// forgotten. Told once; [`crate::Client::status`] then says [`Outcome::NeedsActivation`].
    PurchaseEnded,
    /// No key, but the product's trial is running: the application runs. `remaining` is the
    /// running time left of `limit`, counted while the application is open and updated every
    /// minute; warn when it is at most [`crate::TRIAL_WARNING`].
    Trial { remaining: Duration, limit: Duration },
    /// The product may have a trial, but this computer couldn't ask yet: ask to connect to start
    /// it, or for a key. Also while the trial's time can't be saved (the disk is full, the file is
    /// write-protected): [`crate::Client::check`] then fails with [`Temporary::Storage`].
    TrialNotStarted,
    /// The trial is used up: save, lock, and ask for a key.
    TrialEnded,
}

/// What came of sending a licence application ([`crate::Client::apply`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// Sent: [`crate::Client::status`] says [`Outcome::ApplicationPending`] until it is decided.
    Sent,
    /// This address already has an application waiting for this product (sent from another
    /// computer, or from the web form).
    AlreadyPending,
    /// The name or address was refused: empty, too long, or not an address.
    InvalidDetails,
    /// The product takes no applications (now).
    ProductUnavailable,
    /// This computer already runs on a valid licence: nothing was sent.
    AlreadyLicensed,
    /// A purchase from this computer waits for its payment: nothing was sent
    /// ([`crate::Client::dismiss_purchase`] sets it aside).
    PurchasePending,
    /// Too many attempts from this network: wait this long.
    RateLimited { retry_after: Duration },
    /// The licence server couldn't be reached: try again later.
    Unreachable,
}

/// What came of starting a purchase ([`crate::Client::buy`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bought {
    /// Started: open `checkout_url` in the default browser, where the buyer pays.
    /// [`crate::Client::status`] says [`Outcome::PurchasePending`] until it is paid or ends.
    Started { checkout_url: String },
    /// Not 1 to 10 keys.
    InvalidQuantity,
    /// The product isn't sold online (now).
    ProductUnavailable,
    /// The licence server takes no payments now: try again later, or offer the key page.
    PaymentsUnavailable,
    /// This computer already runs on a valid licence: nothing was bought.
    AlreadyLicensed,
    /// A purchase from this computer already waits for its payment.
    AlreadyPending,
    /// A licence application from this computer waits for the administrator.
    ApplicationPending,
    /// Too many attempts from this network: wait this long.
    RateLimited { retry_after: Duration },
    /// The licence server couldn't be reached: try again later.
    Unreachable,
}

impl Outcome {
    /// Whether the application may run: on a licence, or on its trial.
    pub fn may_run(&self) -> bool {
        matches!(self, Self::Licensed { .. } | Self::Trial { .. })
    }

    /// Whether this says how something ended, rather than how the licence stands: during a trial
    /// it comes once, and [`crate::Client::status`] never repeats it.
    pub(crate) fn is_told_once(&self) -> bool {
        matches!(
            self,
            Self::PurchaseEnded
                | Self::InvalidKey
                | Self::AlreadyActivatedElsewhere
                | Self::Revoked
                | Self::Expired { .. }
                | Self::ProductUnavailable
        )
    }

    /// Whether this computer holds a valid licence. An application with a trial asks
    /// [`Self::may_run`] to decide whether to run.
    pub fn is_licensed(&self) -> bool {
        matches!(self, Self::Licensed { .. })
    }
}

/// Why the last online check couldn't decide anything. While the cached token is valid, these
/// change nothing; the background checker retries with backoff.
#[derive(Debug, thiserror::Error)]
pub enum Temporary {
    #[error("the licence server couldn't be reached: {0}")]
    Unreachable(String),
    #[error("the licence server asked to wait {0:?}")]
    RateLimited(Duration),
    #[error("the licence server answered unexpectedly: {0}")]
    Server(String),
    #[error("the licence state couldn't be saved: {0}")]
    Storage(#[from] crate::store::StoreError),
}
