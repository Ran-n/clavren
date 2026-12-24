// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:48.623901
//+ Revised: 	2026/11/22 00:10:48.623901
// -----------------------------------------------------------------------------

//! The checker thread: one round after another, each checking when a check is due and not
//! backing off, until the checker is stopped.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::{BACKOFF, LONGEST_SLEEP, Retry, save_time_seen};
use crate::client::Client;
use crate::outcome::Outcome;

/// The checker thread's loop and what it remembers between rounds.
pub(super) struct Checker<F> {
    client: Arc<Client>,
    on_change: F,
    reported: Outcome,
    retry: Retry,
}

impl<F: Fn(Outcome)> Checker<F> {
    pub(super) fn new(client: Arc<Client>, on_change: F) -> Self {
        let reported = client.status();
        Self { client, on_change, reported, retry: Retry::default() }
    }

    /// Checks whenever one is due until told to stop (or the sender is gone).
    pub(super) fn run(mut self, stopped: &Receiver<()>) {
        loop {
            let wait = self.round();
            save_time_seen(&self.client);
            match stopped.recv_timeout(wait.min(LONGEST_SLEEP)) {
                Err(RecvTimeoutError::Timeout) => continue,
                Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        save_time_seen(&self.client);
        tracing::info!("licence checks stopped");
    }

    /// One round: checks when due and not backing off; returns how long to wait.
    fn round(&mut self) -> Duration {
        if let Some(wait) = self.retry.pending(Instant::now()) {
            return wait;
        }
        if !self.client.needs_check() {
            return self.client.time_until_due();
        }
        match self.client.check() {
            Ok(outcome) => self.checked(outcome),
            Err(problem) => {
                tracing::warn!(%problem, "licence check failed, retrying later");
                self.retry.failed(Instant::now(), &problem)
            }
        }
    }

    fn checked(&mut self, outcome: Outcome) -> Duration {
        self.retry = Retry::default();
        // a renewal moves `offline_until`; only a different kind of outcome is news
        if std::mem::discriminant(&outcome) != std::mem::discriminant(&self.reported) {
            self.reported = outcome.clone();
            if catch_unwind(AssertUnwindSafe(|| (self.on_change)(outcome))).is_err() {
                tracing::error!("the application's licence callback panicked; checks go on");
            }
        }
        // never again at once: a check that answered but left nothing to run on would otherwise
        // ask the server in a tight loop
        let due = self.client.time_until_due();
        if due.is_zero() { self.retry.wait_at_least(Instant::now(), BACKOFF[0]) } else { due }
    }
}
