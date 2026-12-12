//! The attempt policy: what the field is doing, how many wrong passwords
//! in a row, and the backoff after them. Pure: time is passed in, so the
//! whole schedule is a unit test.
//!
//! ## States
//!
//! The names match scootui's shared input components:
//!
//! - `disabled`: the compositor has not confirmed the lock yet (`locked`
//!   has not arrived). Nothing is accepted: a check that succeeded before
//!   the lock was confirmed could not legally unlock it anyway
//!   (`unlock_and_destroy` before `locked` is a protocol error).
//! - `idle`: empty field. `typing`: something typed.
//! - `checking`: a check is in flight. The progress line shows only after
//!   [`PROGRESS_DELAY`], so a fast check does not flash it.
//! - `failed`: the last check said no; the message line says why.
//! - `lockout`: too many wrong passwords in a row; Enter is ignored until
//!   the countdown ends. Then the field is back at rest (`idle`, or
//!   `typing` with what was typed meanwhile) and [`Policy::lockout_over`]
//!   holds until the next key or Enter: the message row says "You can try
//!   again now." in that time.
//!
//! ## Backoff
//!
//! The first [`FREE_ATTEMPTS`] wrong passwords in a row cost nothing
//! extra (PAM's own `pam_faildelay` still applies to each). From then on
//! each one starts a lockout of 2 s, 4 s, 8 s, … capped at [`MAX_BACKOFF`].
//! A success ends the process, so the counter never needs resetting.
//!
//! Typing stays allowed during a lockout: the lockout limits how fast
//! passwords can be *tried*, not typed, and swallowing keys the user
//! cannot see being dropped would only make the next attempt wrong.
//!
//! The counter is this process's: restarting the locker resets it. The
//! system-wide limit is PAM's own (`pam_faillock`), which counts across
//! every service and survives restarts.

use std::time::{Duration, Instant};

/// Wrong passwords in a row before backoff starts.
pub const FREE_ATTEMPTS: u32 = 3;
/// The first lockout.
pub const BASE_BACKOFF: Duration = Duration::from_secs(2);
/// The longest lockout.
pub const MAX_BACKOFF: Duration = Duration::from_secs(30);
/// How long a check runs before the progress line shows.
pub const PROGRESS_DELAY: Duration = Duration::from_millis(300);
/// How long a check runs before the progress line says it is slow.
pub const SLOW_DELAY: Duration = Duration::from_secs(10);

/// How long the running check has taken, as the screen says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Under [`PROGRESS_DELAY`]: nothing shown yet.
    Quiet,
    /// "Unlocking…".
    Working,
    /// Past [`SLOW_DELAY`]: "Still checking…".
    Slow,
}

/// The field's state, as the screen draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiState {
    Disabled,
    Idle,
    Typing,
    Checking {
        progress: Progress,
    },
    /// `failures`: wrong passwords in a row (0 for a system failure).
    Failed {
        failures: u32,
    },
    /// `seconds`: whole seconds left, rounded up (at least 1).
    Lockout {
        seconds: u32,
        failures: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Disabled,
    Ready,
    Checking { since: Instant },
    Failed { since: Instant },
    Lockout { until: Instant },
}

/// The policy's state.
#[derive(Debug, Clone)]
pub struct Policy {
    phase: Phase,
    /// When the latest lockout ends (or ended): the idle clear counts from
    /// here, so typing done during a lockout is not wiped before Enter is
    /// allowed again.
    lockout_end: Option<Instant>,
    /// Wrong passwords in a row.
    failures: u32,
    /// A lockout ended and no key or Enter has come since.
    over: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self::new()
    }
}

/// The lockout after the `failures`-th wrong password in a row: none for
/// the first [`FREE_ATTEMPTS`], then doubling from [`BASE_BACKOFF`] up to
/// [`MAX_BACKOFF`].
pub fn backoff(failures: u32) -> Option<Duration> {
    if failures < FREE_ATTEMPTS {
        return None;
    }
    let doublings = (failures - FREE_ATTEMPTS).min(16);
    let wait = BASE_BACKOFF.saturating_mul(1u32 << doublings);
    Some(wait.min(MAX_BACKOFF))
}

impl Policy {
    /// Disabled until the lock is confirmed.
    pub fn new() -> Self {
        Self {
            phase: Phase::Disabled,
            lockout_end: None,
            failures: 0,
            over: false,
        }
    }

    /// The compositor confirmed the lock (`locked`): input is accepted.
    pub fn locked(&mut self) {
        if self.phase == Phase::Disabled {
            self.phase = Phase::Ready;
        }
    }

    /// Wrong passwords in a row.
    pub fn failures(&self) -> u32 {
        self.failures
    }

    /// Whether keys may edit the field: not while disabled or checking
    /// (the secret has already been handed over and wiped; anything typed
    /// now would be a new attempt nobody can see).
    pub fn accepts_typing(&self) -> bool {
        !matches!(self.phase, Phase::Disabled | Phase::Checking { .. })
    }

    /// Whether Enter may start a check now, with a non-empty field.
    pub fn may_submit(&mut self, now: Instant, empty: bool) -> bool {
        self.tick(now);
        !empty && matches!(self.phase, Phase::Ready | Phase::Failed { .. })
    }

    /// A check started.
    pub fn submitted(&mut self, now: Instant) {
        self.phase = Phase::Checking { since: now };
        self.over = false;
    }

    /// A key edited the field (or cleared it).
    pub fn edited(&mut self) {
        self.over = false;
    }

    /// A lockout has ended (at `now`, or before) and no key or Enter has
    /// come since: the message row says the user can try again.
    pub fn lockout_over(&self, now: Instant) -> bool {
        match self.phase {
            Phase::Lockout { until } => now >= until,
            _ => self.over,
        }
    }

    /// The check said no. `wrong_password` counts it against the backoff.
    pub fn rejected(&mut self, now: Instant, wrong_password: bool) {
        if wrong_password {
            self.failures = self.failures.saturating_add(1);
        }
        self.phase = match backoff(self.failures).filter(|_| wrong_password) {
            Some(wait) => {
                let until = now.checked_add(wait).unwrap_or(now);
                self.lockout_end = Some(until);
                Phase::Lockout { until }
            }
            None => Phase::Failed { since: now },
        };
    }

    /// Move a finished lockout back to rest.
    pub fn tick(&mut self, now: Instant) {
        if let Phase::Lockout { until } = self.phase
            && now >= until
        {
            self.phase = Phase::Ready;
            self.over = true;
        }
    }

    /// When a half-typed password last typed at `last_key` is wiped:
    /// `idle` after the later of that key and the latest lockout's end.
    /// During a lockout that is always after the lockout, so its typing
    /// survives until Enter is allowed again, and the count restarts there.
    pub fn idle_clear_at(&self, last_key: Instant, idle: Duration) -> Option<Instant> {
        let from = match self.lockout_end {
            Some(end) => last_key.max(end),
            None => last_key,
        };
        from.checked_add(idle)
    }

    /// The state to draw, given whether the field is empty.
    pub fn ui_state(&self, now: Instant, empty: bool) -> UiState {
        match self.phase {
            Phase::Disabled => UiState::Disabled,
            Phase::Checking { since } => {
                let taken = now.saturating_duration_since(since);
                UiState::Checking {
                    progress: if taken >= SLOW_DELAY {
                        Progress::Slow
                    } else if taken >= PROGRESS_DELAY {
                        Progress::Working
                    } else {
                        Progress::Quiet
                    },
                }
            }
            Phase::Lockout { until } if now < until => {
                let left = until - now;
                let seconds = left.as_secs() + u64::from(left.subsec_nanos() > 0);
                UiState::Lockout {
                    seconds: u32::try_from(seconds.max(1)).unwrap_or(u32::MAX),
                    failures: self.failures,
                }
            }
            Phase::Failed { .. } if empty => UiState::Failed {
                failures: self.failures,
            },
            _ if empty => UiState::Idle,
            _ => UiState::Typing,
        }
    }

    /// How long the field has been in its current timed state, in ms
    /// (saturating): since Enter while checking (the spinner's delay and
    /// turn), since the answer once failed (the shake). 0 otherwise.
    pub fn elapsed_ms(&self, now: Instant) -> u32 {
        match self.phase {
            Phase::Checking { since } | Phase::Failed { since } => {
                let taken = now.saturating_duration_since(since).as_millis();
                u32::try_from(taken).unwrap_or(u32::MAX)
            }
            _ => 0,
        }
    }

    /// When the drawn state next changes on its own: the progress line
    /// appearing, or the lockout countdown's next whole second. `None`
    /// when nothing is pending (the clock keeps its own deadline).
    pub fn next_deadline(&self, now: Instant) -> Option<Instant> {
        match self.phase {
            Phase::Checking { since } => [PROGRESS_DELAY, SLOW_DELAY]
                .into_iter()
                .filter_map(|delay| since.checked_add(delay))
                .find(|at| *at > now),
            Phase::Lockout { until } if until > now => {
                // The countdown shows whole seconds rounded up, so it
                // changes when the time left crosses a whole second.
                let left = until - now;
                let frac = Duration::from_nanos(u64::from(left.subsec_nanos()));
                let step = if frac.is_zero() {
                    Duration::from_secs(1)
                } else {
                    frac
                };
                now.checked_add(step)
            }
            _ => None,
        }
    }
}
