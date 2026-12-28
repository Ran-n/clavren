/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:48.623901
+ Revised: 	2026/12/28 14:23:35.945866
*/

//! The checker thread: one round after another, each checking when a check is due and not
//! backing off, until the checker is stopped.

use std::mem::{Discriminant, discriminant};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::{BACKOFF, LONGEST_SLEEP, Retry, Signal, save_time_seen};
use crate::client::Client;
use crate::outcome::Outcome;
use crate::store::StoreError;
use crate::trial::TRIAL_WARNING;

/// The checker thread's loop and what it remembers between rounds.
pub(super) struct Checker<F> {
    client: Arc<Client>,
    on_change: F,
    reported: News,
    retry: Retry,
    /// Since when the trial's running time is still to be counted; `None` while it isn't running.
    counting_since: Option<Instant>,
}

/// What the application was last told: only a different kind of outcome is news (a renewal moves
/// `offline_until`, a minute passes), and, during a trial, something else waiting or the last
/// minutes.
#[derive(PartialEq)]
struct News {
    outcome: Discriminant<Outcome>,
    waiting: Option<Discriminant<Outcome>>,
    ending: bool,
}

impl News {
    fn of(outcome: &Outcome, client: &Client) -> Self {
        let left = if let Outcome::Trial { remaining, .. } = outcome { Some(*remaining) } else { None };
        Self {
            outcome: discriminant(outcome),
            waiting: left.and_then(|_| client.waiting()).map(|waiting| discriminant(&waiting)),
            ending: left.is_some_and(|left| left <= TRIAL_WARNING),
        }
    }
}

impl<F: Fn(Outcome)> Checker<F> {
    pub(super) fn new(client: Arc<Client>, on_change: F) -> Self {
        let reported = News::of(&client.status(), &client);
        let counting_since = client.trial_running().then(Instant::now);
        Self { client, on_change, reported, retry: Retry::default(), counting_since }
    }

    /// Checks whenever one is due until told to stop (or the sender is gone).
    pub(super) fn run(mut self, signals: &Receiver<Signal>) {
        loop {
            self.count(Client::count_trial);
            let wait = self.round();
            self.follow_trial();
            save_time_seen(&self.client);
            let wait = wait.min(LONGEST_SLEEP).min(self.client.until_next_count().unwrap_or(LONGEST_SLEEP));
            match signals.recv_timeout(wait) {
                Err(RecvTimeoutError::Timeout) => continue,
                Ok(Signal::Look) if signals.try_iter().all(|signal| signal == Signal::Look) => self.look_afresh(),
                Ok(_) | Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.count(Client::stop_counting);
        save_time_seen(&self.client);
        tracing::info!("licence checks stopped");
    }

    /// The application did something itself, so it knows how things stand: whatever comes after is
    /// news (a new key revoked as the old one was), and what failed before is no reason to wait.
    fn look_afresh(&mut self) {
        self.retry = Retry::default();
        let status = self.client.status();
        if !matches!(status, Outcome::Trial { .. }) {
            self.reported = News::of(&status, &self.client);
        }
    }

    /// Counts the whole seconds the trial ran since the last count.
    fn count(&mut self, save: fn(&Client, Duration) -> Result<(), StoreError>) {
        let Some(since) = self.counting_since else { return };
        let elapsed = Duration::from_secs(since.elapsed().as_secs());
        self.counting_since = Some(since + elapsed);
        if let Err(error) = save(&self.client, elapsed) {
            tracing::error!(%error, "couldn't save the trial's running time");
        }
    }

    /// Starts or stops counting as the trial does, and tells the application how it goes. Without
    /// a trial there is nothing to follow: only checks bring news.
    fn follow_trial(&mut self) {
        if self.client.until_next_count().is_none() && self.counting_since.is_none() {
            return;
        }
        if self.client.counts_are_lost() {
            // maybe the disk can be written again
            self.counting_since = Some(Instant::now());
            self.count(Client::count_trial);
        }
        if !self.client.trial_running() {
            self.counting_since = None;
        } else if self.counting_since.is_none() {
            self.counting_since = Some(Instant::now());
            // charges the first minute before it runs
            self.count(Client::count_trial);
        }
        self.tell(self.client.status());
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
                if self.client.status() == Outcome::TrialNotStarted {
                    // someone waits in front of it: again in a minute, never in an hour
                    self.retry = Retry::default();
                }
                self.retry.failed(Instant::now(), &problem)
            }
        }
    }

    fn checked(&mut self, outcome: Outcome) -> Duration {
        self.retry = Retry::default();
        let told_once = outcome.is_told_once();
        self.tell(outcome);
        let status = self.client.status();
        if told_once && !status.may_run() {
            // that the trial is over is no news after it; a trial that goes on is told again
            self.reported = News::of(&status, &self.client);
        }
        // never again at once: a check that answered but left nothing to run on would otherwise
        // ask the server in a tight loop
        let due = self.client.time_until_due();
        if due.is_zero() { self.retry.wait_at_least(Instant::now(), BACKOFF[0]) } else { due }
    }

    fn tell(&mut self, outcome: Outcome) {
        let news = News::of(&outcome, &self.client);
        if news == self.reported {
            return;
        }
        self.reported = news;
        if catch_unwind(AssertUnwindSafe(|| (self.on_change)(outcome))).is_err() {
            tracing::error!("the application's licence callback panicked; checks go on");
        }
    }
}
