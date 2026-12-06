//! Locking before the screens go dark: with `[lock] idle_timeout` on, the
//! last lit output's power-off waits for the lock.
//!
//! An idle daemon's usual order is "lock, then switch the screens off", but
//! scoot's own idle lock and a daemon's power-off are independent, so the
//! power-off can arrive first. Switching the screens off at once and
//! locking a moment later leaves a window where a mouse nudge wakes an
//! unlocked desktop -- or, with no locker installed, no lock at all. So a
//! power-off that would leave every output dark runs the lock command and
//! is *held*: the output keeps its power and keeps drawing (so the lock
//! screen can confirm on it), and the protocol and IPC see it as still on.
//! The held power-off goes ahead, whichever comes first, when:
//!
//! - the lock is accepted ([`State::note_session_locked`]): the screens go
//!   dark locked, and dark counts as blank for the lock's confirmation;
//! - the locker exits without locking (the `SIGCHLD` sweep,
//!   [`State::note_locker_reaped`]);
//! - [`STARTING_GRACE`] passes: a locker that hangs must not keep the
//!   screens lit forever.
//!
//! The last two switch the screens off unlocked, as before, with a warning.
//! So the hold is only as good as `[lock] command` being the locker itself:
//! a launcher that exits at once (`loginctl lock-session`) ends it at the
//! next sweep.
//! A command that cannot start holds nothing. Switching a held output back
//! on cancels its hold. Nothing here blocks the event loop: the hold is a
//! list and one timer.
//!
//! Only the *last* lit output is held: switching off one monitor of several
//! is not leaving the machine. Holding is off with idle locking off, and
//! while the session is locked, abandoned locks included.

use scoot_core::OutputId;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use super::STARTING_GRACE;
use crate::compositor::State;

impl State {
    /// `set_output_powered(id, false)` asks here first. `true` means the
    /// power-off is held for the lock (or already was); `false` means go
    /// ahead now.
    pub(in crate::compositor) fn hold_dark_for_lock(&mut self, id: OutputId) -> bool {
        if self.lock_command.dark_wait.contains(&id) {
            return true;
        }
        if self.lock_command.settings.idle_timeout.is_zero()
            || self.session_lock.is_locked()
            || self.output_power.is_off(id)
        {
            return false;
        }
        let wait = &self.lock_command.dark_wait;
        let power = &self.output_power;
        let last_lit = self
            .outputs
            .iter_with_ids()
            .all(|(other, _)| other == id || power.is_off(other) || wait.contains(&other));
        if !last_lit {
            return false;
        }
        tracing::info!(
            output = id.0,
            "the last lit output is switching off; locking first"
        );
        if let Err(error) = self.run_lock_command() {
            tracing::warn!(%error, "could not lock before the screens go dark; switching them off unlocked");
            return false;
        }
        if self.lock_command.dark_timer.is_none() {
            match self
                .loop_handle
                .insert_source(Timer::from_duration(STARTING_GRACE), dark_wait_timeout)
            {
                Ok(token) => self.lock_command.dark_timer = Some(token),
                Err(error) => {
                    // No timer, no bound on the hold: go dark now.
                    tracing::error!(%error, "could not arm the lock-before-dark timer");
                    return false;
                }
            }
        }
        self.lock_command.dark_wait.push(id);
        true
    }

    /// Output `id` is switching on: a power-off held for it is dropped.
    pub(in crate::compositor) fn cancel_dark_for(&mut self, id: OutputId) {
        let wait = &mut self.lock_command.dark_wait;
        if !wait.contains(&id) {
            return;
        }
        wait.retain(|&held| held != id);
        if wait.is_empty()
            && let Some(token) = self.lock_command.dark_timer.take()
        {
            self.loop_handle.remove(token);
        }
    }

    /// The `SIGCHLD` sweep ran: if a power-off is held and the locker it
    /// waits for is gone without locking, the screens go dark now.
    pub(in crate::compositor) fn note_locker_reaped(&mut self) {
        if self.lock_command.dark_wait.is_empty() {
            return;
        }
        let locker_alive = self
            .lock_command
            .starting
            .is_some_and(|(pid, _)| self.spawned_children.contains(&pid));
        if !locker_alive {
            tracing::warn!(
                "the lock command exited without locking; switching the screens off unlocked"
            );
            self.release_dark("the locker exited");
        }
    }

    /// Lets every held power-off go ahead, for `why`.
    pub(super) fn release_dark(&mut self, why: &str) {
        if self.lock_command.dark_wait.is_empty() {
            return;
        }
        if let Some(token) = self.lock_command.dark_timer.take() {
            self.loop_handle.remove(token);
        }
        tracing::info!(reason = why, "switching off the outputs held for the lock");
        let held = std::mem::take(&mut self.lock_command.dark_wait);
        for id in held {
            // An output unplugged meanwhile has nothing left to switch off.
            if self.outputs.get(id).is_some() {
                self.power_output(id, false);
            }
        }
    }
}

/// [`STARTING_GRACE`] passed with a power-off still held.
pub(super) fn dark_wait_timeout(
    _: std::time::Instant,
    _: &mut (),
    state: &mut State,
) -> TimeoutAction {
    state.lock_command.dark_timer = None;
    tracing::warn!(
        grace = ?STARTING_GRACE,
        "the lock command did not lock in time; switching the screens off unlocked"
    );
    state.release_dark("the lock did not land in time");
    TimeoutAction::Drop
}
