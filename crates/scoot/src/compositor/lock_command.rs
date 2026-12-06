//! `[lock]`: the screen locker scoot starts itself.
//!
//! scoot enforces a lock (`session_lock.rs`, `ext-session-lock-v1`) but
//! never draws one: a lock client does. This module starts that client,
//! from three triggers:
//!
//! - the `lock` action: a keybinding (`Super+Escape` by default),
//!   `scoot msg lock` or `scoot msg action lock`;
//! - `[lock] idle_timeout`: the seat quiet that many seconds with no idle
//!   inhibitor held;
//! - while `idle_timeout` is on, the last powered output switching off.
//!   That power-off waits until the lock is in place, for at most
//!   [`STARTING_GRACE`], so screens an idle daemon blanks are locked before
//!   anyone wakes them (`dark.rs`).
//!
//! All three run `[lock] command` (default `scootlock`), split on
//! whitespace with no shell, through [`State::spawn_child`]: the session
//! environment every spawn gets, and the `SIGCHLD` reaper
//! (`child_reaper.rs`), so a locker never lingers as a zombie. Starting it
//! never waits on the child: `spawn` returns once `exec` has succeeded or
//! failed.
//!
//! # When the command does not run
//!
//! - **The session is locked by a live locker.** The lock already holds,
//!   and a second locker would only be refused (`finished`). The IPC action
//!   answers `ok`: "make sure the session is locked" succeeded. The
//!   keybinding does not fire: like every bind except VT switches and
//!   flagged spawns, its key goes to the lock screen (`input.rs`).
//!   The exception is an abandoned lock -- the locker died and the screen
//!   is red (`session_lock.rs`). There the bind and the IPC action both run
//!   the command, and the new locker takes the lock over: the recovery
//!   that otherwise needs another VT. Only the configured command runs,
//!   like an `allow_when_locked` spawn; the idle timer never does this.
//! - **A locker scoot started is still starting.** Between the spawn and the
//!   lock being accepted, a second trigger (a double press, the idle timer
//!   racing a keypress) would start a second locker the compositor then
//!   refuses. So the last locker's pid is kept until the lock is accepted,
//!   the child exits, or [`STARTING_GRACE`] passes -- the last so that a
//!   locker which hangs without locking cannot disable locking for the rest
//!   of the session.
//!
//! A command that cannot start (not installed, not on `PATH`) is logged, and
//! the IPC action answers an error; the keybinding and the timer only log. A
//! locker that starts and exits without locking leaves the session
//! unlocked, as it was; `scoot msg lock --wait` reports that as a timeout.
//!
//! # The idle timer
//!
//! One calloop timer, the `cursor_hide.rs` shape, not an
//! `ext-idle-notify` watch on Smithay's `IdleNotifierState`: at the pinned
//! rev, `notify_activity` removes and re-inserts one timer source per watch
//! on every input event (`reinsert_timer`), an allocation per keypress.
//! Here input ([`State::note_idle_lock_activity`], beside the
//! `ext-idle-notify` call in `announce_activity`) writes one `Instant` while
//! the timer is live, and the timer re-arms itself to the pushed deadline
//! when it fires early. A timer source is inserted only on a transition:
//! startup (so a session nobody touches still locks), the first input after
//! a firing, unlock, the last inhibitor going away, or a reload that changes
//! the timeout.
//!
//! - **Inhibitors** (`idle.rs`, `idle-inhibit-unstable-v1`): while one is
//!   held, input arms nothing and a firing locks nothing. When the last one
//!   goes, the quiet period starts over from then, the rule Smithay applies
//!   to `ext-idle-notify` watches.
//! - **Locked:** input arms nothing (typing a password is no reason to lock
//!   again) and a firing locks nothing. Unlock starts the quiet period over.
//! - **A reload** that changes the timeout restarts the quiet period at the
//!   new value, replacing a live timer (a shorter timeout must not wait out
//!   the old one). `0` turns it off.
//! - **The range:** whole seconds up to [`MAX_IDLE_TIMEOUT_SECS`]; a larger
//!   value is clamped with a warning, so no deadline can overflow an
//!   `Instant`.

use std::time::{Duration, Instant};

use serde::Deserialize;
use smithay::reexports::calloop::RegistrationToken;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use scoot_core::OutputId;

use super::State;

mod dark;
#[cfg(test)]
mod tests;

/// The locker `[lock] command` runs when the file names none: scoot's own.
pub(crate) const DEFAULT_COMMAND: &str = "scootlock";

/// The longest `[lock] idle_timeout`, in seconds: one day. Past it the
/// value is clamped with a warning, which keeps every deadline far from
/// `Instant`'s range.
pub(crate) const MAX_IDLE_TIMEOUT_SECS: u64 = 24 * 60 * 60;

/// How long a locker scoot started may take to lock before another trigger
/// starts a second one (see the module doc). scootlock locks in well under
/// a second; a locker still unlocked after this is stuck, not slow.
const STARTING_GRACE: Duration = Duration::from_secs(10);

/// The live `[lock]` settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LockSettings {
    /// The locker's argv. Never empty: an empty `command` falls back to
    /// [`DEFAULT_COMMAND`] at load.
    pub command: Vec<String>,
    /// How long the seat must be quiet before scoot locks. Zero is off.
    pub idle_timeout: Duration,
}

impl Default for LockSettings {
    fn default() -> Self {
        Self {
            command: vec![DEFAULT_COMMAND.to_owned()],
            idle_timeout: Duration::ZERO,
        }
    }
}

/// The `[lock]` table as the file spells it. `idle_timeout` is a raw value
/// so a wrong type warns and falls back for that key alone, rather than
/// failing the whole file (the `[scroll] step` shape).
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct LockFile {
    command: Option<CommandSpec>,
    idle_timeout: Option<toml::Value>,
}

/// `[lock] command` in either spelling: one string split on whitespace
/// (`"swaylock -f"`), or an argv array like `[switcher] command`
/// (`["swaylock", "-f"]`), for an argument with a space in it.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(untagged, expecting = "a command string or an array of strings")]
enum CommandSpec {
    Line(String),
    Argv(Vec<String>),
}

impl LockFile {
    /// The settings this table names, warning about (and falling back from)
    /// an empty command or an unusable timeout.
    pub(crate) fn resolve(self) -> LockSettings {
        let defaults = LockSettings::default();
        let command = match self.command {
            None => defaults.command,
            Some(spec) => {
                let argv: Vec<String> = match spec {
                    CommandSpec::Line(text) => text.split_whitespace().map(str::to_owned).collect(),
                    CommandSpec::Argv(argv) => argv,
                };
                if argv.first().is_none_or(|program| program.trim().is_empty()) {
                    tracing::warn!("[lock] command is empty; using `{DEFAULT_COMMAND}`");
                    defaults.command
                } else {
                    argv
                }
            }
        };
        let idle_timeout = match &self.idle_timeout {
            None => defaults.idle_timeout,
            Some(value) => idle_timeout(value),
        };
        LockSettings {
            command,
            idle_timeout,
        }
    }
}

/// `[lock] idle_timeout` in force: whole non-negative seconds, clamped to
/// [`MAX_IDLE_TIMEOUT_SECS`]. Anything else warns and leaves idle locking
/// off -- there is no other timeout to guess at.
fn idle_timeout(value: &toml::Value) -> Duration {
    let toml::Value::Integer(seconds) = value else {
        tracing::warn!(
            idle_timeout = %value,
            "[lock] idle_timeout must be whole seconds; idle locking stays off"
        );
        return Duration::ZERO;
    };
    let Ok(seconds) = u64::try_from(*seconds) else {
        tracing::warn!(
            idle_timeout = seconds,
            "[lock] idle_timeout cannot be negative; idle locking stays off"
        );
        return Duration::ZERO;
    };
    if seconds > MAX_IDLE_TIMEOUT_SECS {
        tracing::warn!(
            idle_timeout = seconds,
            "[lock] idle_timeout is longer than a day; clamped to {MAX_IDLE_TIMEOUT_SECS}"
        );
        return Duration::from_secs(MAX_IDLE_TIMEOUT_SECS);
    }
    Duration::from_secs(seconds)
}

/// The lock command's runtime state: the settings, the locker still
/// starting, and the idle timer.
#[derive(Debug, Default)]
pub(crate) struct LockCommand {
    pub(crate) settings: LockSettings,
    /// The last locker scoot started and when, until the lock is accepted
    /// (see the module doc).
    starting: Option<(u32, Instant)>,
    /// When the seat will have been quiet for `idle_timeout`. `None` while
    /// nothing is counting: idle locking off, locked, inhibited, or just
    /// fired.
    deadline: Option<Instant>,
    /// The idle timer, while one is inserted. Kept so a reload can replace
    /// it rather than wait out a longer old timeout.
    timer: Option<RegistrationToken>,
    /// Outputs whose power-off waits for the lock, and the timer that ends
    /// the wait (see `dark.rs`). Empty, and no timer, almost always.
    dark_wait: Vec<OutputId>,
    dark_timer: Option<RegistrationToken>,
}

impl State {
    /// Runs `[lock] command` unless the session is locked by a live client
    /// or a locker scoot started is still starting (both `Ok`: the session
    /// is, or is about to be, locked). `Err` names a command that did not
    /// start. A lock whose client died still runs it: the new locker takes
    /// the abandoned lock over (see `session_lock.rs`).
    pub(crate) fn run_lock_command(&mut self) -> Result<(), String> {
        if self.session_lock.is_locked() && !self.session_lock.abandoned() {
            tracing::debug!("lock: the session is already locked");
            return Ok(());
        }
        if let Some((pid, started)) = self.lock_command.starting {
            if self.spawned_children.contains(&pid) && started.elapsed() < STARTING_GRACE {
                tracing::info!(pid, "lock: the locker started last is still starting");
                return Ok(());
            }
            self.lock_command.starting = None;
        }
        let command = self.lock_command.settings.command.clone();
        match self.spawn_child(&command) {
            Some(pid) => {
                self.lock_command.starting = Some((pid, Instant::now()));
                Ok(())
            }
            None => Err(format!(
                "the lock command `{}` did not start (is it installed and on PATH?); \
                 the compositor log has the error",
                command.join(" ")
            )),
        }
    }

    /// A lock was accepted (`SessionLockHandler::lock`): whatever locker was
    /// starting is done, and the quiet period stops counting until unlock.
    /// Also a takeover of an abandoned lock, so the guard never holds the
    /// pid of a locker that has done its job. Any power-off held for this
    /// lock goes ahead now (see `dark.rs`).
    pub(super) fn note_session_locked(&mut self) {
        self.lock_command.starting = None;
        self.lock_command.deadline = None;
        self.release_dark("the session locked");
    }

    /// Input on the seat: pushes the idle deadline out. Hot path (every key,
    /// button, motion and scroll): one compare when idle locking is off;
    /// otherwise two flag reads, a clock read and a store, and no allocation
    /// while the timer is live.
    pub(super) fn note_idle_lock_activity(&mut self) {
        if self.lock_command.settings.idle_timeout.is_zero() {
            return;
        }
        self.count_idle_from(Instant::now());
    }

    /// Starts the quiet period over at `now`: startup, unlock and the last
    /// inhibitor going away. Takes `now` so tests drive a synthetic clock.
    pub(super) fn restart_idle_lock(&mut self, now: Instant) {
        if self.lock_command.settings.idle_timeout.is_zero() {
            return;
        }
        self.count_idle_from(now);
    }

    /// A reload changed `idle_timeout`: drops the live timer, whose firing
    /// time belongs to the old value, and starts the quiet period over at the
    /// new one (or stops it, at zero).
    pub(super) fn retime_idle_lock(&mut self, now: Instant) {
        if let Some(token) = self.lock_command.timer.take() {
            self.loop_handle.remove(token);
        }
        self.lock_command.deadline = None;
        self.restart_idle_lock(now);
    }

    /// The idle timer's firing: re-arms for the rest when input pushed the
    /// deadline, else locks -- unless the session is locked, an inhibitor
    /// is held, or the deadline was dropped meanwhile.
    pub(super) fn note_idle_lock_timeout(&mut self, now: Instant) -> TimeoutAction {
        let deadline = self.lock_command.deadline;
        if let Some(deadline) = deadline
            && now < deadline
        {
            return TimeoutAction::ToDuration(deadline - now);
        }
        self.lock_command.timer = None;
        self.lock_command.deadline = None;
        if deadline.is_some()
            && !self.lock_command.settings.idle_timeout.is_zero()
            && !self.session_lock.is_locked()
            && !self.idle_notifier.is_inhibited()
        {
            tracing::info!(
                timeout = ?self.lock_command.settings.idle_timeout,
                "the seat is idle; running the lock command"
            );
            if let Err(error) = self.run_lock_command() {
                tracing::warn!(%error, "idle lock");
            }
        }
        TimeoutAction::Drop
    }

    /// Sets the deadline `idle_timeout` past `now` and inserts the timer if
    /// none is live -- unless locked or inhibited, where nothing counts.
    fn count_idle_from(&mut self, now: Instant) {
        if self.session_lock.is_locked() || self.idle_notifier.is_inhibited() {
            return;
        }
        let timeout = self.lock_command.settings.idle_timeout;
        self.lock_command.deadline = Some(now + timeout);
        if self.lock_command.timer.is_some() {
            return;
        }
        match self
            .loop_handle
            .insert_source(Timer::from_duration(timeout), idle_lock_timeout)
        {
            Ok(token) => self.lock_command.timer = Some(token),
            Err(error) => {
                // No timer, no firing: drop the deadline so the next input
                // retries the insert rather than trusting a dead one.
                tracing::error!(%error, "could not arm the idle-lock timer");
                self.lock_command.deadline = None;
            }
        }
    }
}

/// The calloop timer's callback: [`State::note_idle_lock_timeout`] at the
/// timer's own firing time.
fn idle_lock_timeout(now: Instant, _: &mut (), state: &mut State) -> TimeoutAction {
    state.note_idle_lock_timeout(now)
}
