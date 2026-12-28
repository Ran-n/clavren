/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:11.575627
+ Revised: 	2026/12/28 14:23:40.933889
*/

//! Counting the time the application is open during its trial. The next minute is always saved as
//! used before it runs, so ending the program by force gains nothing; one that stops in order
//! gets the unused part back. Time is measured by how long the program ran, never by the
//! computer's clock, so changing the clock changes nothing.

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::{TRIAL_WARNING, seconds};
use crate::client::Client;
use crate::outcome::Outcome;
use crate::state::State;
use crate::store::StoreError;

const COUNT_EVERY: Duration = Duration::from_secs(60);
/// The most one count adds: a computer that slept meanwhile didn't run the application.
const LONGEST_COUNT: Duration = Duration::from_secs(2 * 60);
/// A count that couldn't be saved is tried again this soon, in case another program held the file.
const SAVE_AGAIN_AFTER: Duration = Duration::from_secs(2);
/// After this many in a row the trial stops until one is saved.
const MOST_UNSAVED: u32 = 5;

impl Client {
    /// Adds `elapsed` (its whole seconds) to the time used, when the trial is running, and saves
    /// it with the next minute already charged. The background checker does it every minute; an
    /// application without one must. At most two minutes count at once: the computer slept
    /// through the rest. Not for the UI thread: it writes to the disk.
    pub fn count_trial(&self, elapsed: Duration) -> Result<(), StoreError> {
        self.count(elapsed, COUNT_EVERY)
    }

    /// The last count: what was charged ahead and not used is given back.
    pub(crate) fn stop_counting(&self, elapsed: Duration) -> Result<(), StoreError> {
        self.count(elapsed, Duration::ZERO)
    }

    /// Whether the time can't be saved, and so the trial can't run.
    pub(crate) fn counts_are_lost(&self) -> bool {
        self.unsaved_counts.load(Ordering::SeqCst) >= MOST_UNSAVED
    }

    pub(crate) fn count_saved(&self) {
        self.unsaved_counts.store(0, Ordering::SeqCst);
    }

    pub(crate) fn trial_running(&self) -> bool {
        matches!(self.trial_outcome(&self.lock()), Some(Outcome::Trial { .. }))
    }

    /// How long until the count must be looked at again: a minute, or less when the trial warns or
    /// stops sooner. `None` when no trial may run.
    pub(crate) fn until_next_count(&self) -> Option<Duration> {
        let state = self.lock();
        if !self.trial_applies(&state) {
            return None;
        }
        if (1..MOST_UNSAVED).contains(&self.unsaved_counts.load(Ordering::SeqCst)) {
            return Some(SAVE_AGAIN_AFTER);
        }
        let running = state.trial.as_ref().filter(|trial| trial.offered);
        let Some((used, grant)) = running.and_then(|trial| Some((trial.used_seconds, self.grant(trial)?))) else {
            return Some(COUNT_EVERY);
        };
        let warns_at = grant.limit - TRIAL_WARNING.as_secs().cast_signed();
        let next = [grant.limit, warns_at].into_iter().filter(|at| *at > used).min();
        Some(next.map_or(COUNT_EVERY, |at| COUNT_EVERY.min(seconds(at - used))))
    }

    fn count(&self, elapsed: Duration, ahead: Duration) -> Result<(), StoreError> {
        let mut state = self.lock();
        let Some(next) = self.counted(&state, elapsed, ahead) else { return Ok(()) };
        let trial = next.trial.clone();
        let saved = match self.commit(&mut state, next) {
            // another copy of the application counts too: add this copy's time to its count
            Err(StoreError::ChangedElsewhere) => match self.counted(&state, elapsed, ahead) {
                Some(next) => self.commit(&mut state, next),
                None => Ok(()),
            },
            Err(error) => {
                // still used, though the disk doesn't know
                state.trial = trial;
                Err(error)
            }
            Ok(()) => Ok(()),
        };
        match saved {
            Ok(()) => self.count_saved(),
            Err(_) => drop(self.unsaved_counts.fetch_add(1, Ordering::SeqCst)),
        }
        saved
    }

    /// The state with `elapsed` counted; `None` when the trial isn't running or nothing changes.
    fn counted(&self, state: &State, elapsed: Duration, ahead: Duration) -> Option<State> {
        if !matches!(self.trial_saved_as(state), Some(Outcome::Trial { .. })) {
            return None;
        }
        let mut next = state.clone();
        let trial = next.trial.as_mut()?;
        trial.used_seconds += elapsed.min(LONGEST_COUNT).as_secs().cast_signed();
        trial.ahead_seconds = ahead.as_secs().cast_signed();
        // after a save that failed, the disk is behind even when nothing changes
        let unsaved = self.unsaved_counts.load(Ordering::SeqCst) > 0;
        (unsaved || next != *state).then_some(next)
    }
}
