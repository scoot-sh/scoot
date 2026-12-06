//! One password attempt's timing, on the caller's clock: the brief's busy
//! state and the order of a failure (`lab/src/scene/auth/demo.ts` keeps
//! the same timing in the lab).
//!
//! - Enter: the field goes [`Checking`](PasswordFieldState::Checking) at
//!   once (its ring turns `dim`: the press registered).
//! - At [`BUSY_DELAY_MS`] with no answer the busy line shows ([`Busy::Spinning`]:
//!   the spinner, "Unlocking…"); at [`BUSY_STOP_MS`] it stops
//!   ([`Busy::Stalled`]: the static arc, "Still checking…").
//! - Once shown, the busy state stays at least [`BUSY_MIN_MS`]: a refusal
//!   that arrives sooner waits for it, then the field fails and shakes. A
//!   quick answer (before the delay) lands at once, and an acceptance
//!   always does (the lock goes at once).
//!
//! [`Attempt::observe`], fed every frame, gives the field's state and the
//! milliseconds since it began (for [`FieldView`](super::FieldView)), the
//! busy phase (for the message line), an answer that landed, and when the
//! next change is due: the busy line's start and stop and a held answer's
//! landing. The spinner's own frames and the shake's are the
//! [`FieldClock`](super::FieldClock)'s wakes. Once an attempt has failed,
//! stalled or locked out, nothing wakes, however long it stays.
//!
//! Times are milliseconds on any clock the caller keeps, as a `u32` that
//! wraps. Nothing here reads a clock or allocates.

use super::elapsed::elapsed_ms;
use super::field::PasswordFieldState;
use crate::surface::auth::{BUSY_DELAY_MS, BUSY_MIN_MS, BUSY_STOP_MS, SHAKE};

/// What PAM said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The password was right: unlock (or start the session) at once.
    Accepted,
    /// It was refused: the field fails, shakes and says so.
    Refused,
    /// Refused, and too many times: the field locks out.
    ///
    /// For a typed username, only the greeter's own uniform backoff (the
    /// brief's §1.5) may give this, never PAM or pam_faillock: a lockout
    /// that only a real account gets confirms the account exists.
    LockedOut,
}

/// Where a busy attempt stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    /// Before [`BUSY_DELAY_MS`]: only the ring says it is checking.
    Waiting,
    /// The spinner and the busy line ("Unlocking…", "Signing in…").
    Spinning,
    /// Past [`BUSY_STOP_MS`]: the static arc and "Still checking…".
    Stalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    /// No attempt in flight: the field is the caller's (idle or typing).
    #[default]
    Ready,
    /// Waiting on PAM since `since`; `stalled` once past the stop, so a
    /// clock that wraps never restarts the spinner.
    Checking { since: u32, stalled: bool },
    /// PAM answered, but the busy state has not shown its minimum: the
    /// answer lands `left` after `at`.
    Held {
        since: u32,
        stalled: bool,
        answer: Answer,
        at: u32,
        left: u32,
    },
    /// Refused since `since`; `settled` once the shake is over.
    Failed { since: u32, settled: bool },
    /// Locked out since `since`.
    Locked { since: u32 },
}

/// One frame from [`Attempt::observe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttemptFrame {
    /// The field's state ([`FieldView::state`](super::FieldView::state)),
    /// or `None` with no attempt in flight (the caller's idle or typing).
    pub state: Option<PasswordFieldState>,
    /// Milliseconds since that state began
    /// ([`FieldView::elapsed_ms`](super::FieldView::elapsed_ms)).
    pub elapsed_ms: u32,
    /// While checking: where the busy state stands.
    pub busy: Option<Busy>,
    /// An answer that landed on this frame (reported once).
    pub landed: Option<Answer>,
    /// `Some(ms)`: the attempt next changes in `ms`. `None`: not until the
    /// next event.
    pub wake_ms: Option<u32>,
}

/// One password attempt's state, from Enter to PAM's answer and the
/// failure after it. Keep one per field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Attempt {
    phase: Phase,
    /// An answer landed, not yet reported.
    landed: Option<Answer>,
}

impl Attempt {
    pub fn new() -> Self {
        Self::default()
    }

    /// Enter at `now`: checking from now on. `false` (and no change) while
    /// an attempt is already in flight or the field is locked out.
    pub fn submit(&mut self, now: u32) -> bool {
        match self.phase {
            Phase::Checking { .. } | Phase::Held { .. } | Phase::Locked { .. } => false,
            Phase::Ready | Phase::Failed { .. } => {
                self.phase = Phase::Checking {
                    since: now,
                    stalled: false,
                };
                self.landed = None;
                true
            }
        }
    }

    /// PAM's `answer` at `now`. An acceptance, or any answer before the
    /// busy state showed, lands at once; a refusal or a lockout after it
    /// showed waits until it has shown [`BUSY_MIN_MS`]. Ignored with no
    /// attempt in flight.
    pub fn answer(&mut self, now: u32, answer: Answer) {
        let (since, stalled) = match self.phase {
            Phase::Checking { since, stalled } => (since, stalled),
            _ => return,
        };
        let elapsed = if stalled {
            u32::MAX
        } else {
            elapsed_ms(now, since)
        };
        let shown_until = BUSY_DELAY_MS + BUSY_MIN_MS;
        if answer == Answer::Accepted || elapsed < BUSY_DELAY_MS || elapsed >= shown_until {
            self.land(now, answer);
        } else {
            self.phase = Phase::Held {
                since,
                stalled,
                answer,
                at: now,
                left: shown_until - elapsed,
            };
        }
    }

    fn land(&mut self, now: u32, answer: Answer) {
        self.phase = match answer {
            Answer::Accepted => Phase::Ready,
            Answer::Refused => Phase::Failed {
                since: now,
                settled: false,
            },
            Answer::LockedOut => Phase::Locked { since: now },
        };
        self.landed = Some(answer);
    }

    /// Back to the caller's field: the first key after a failure, the end
    /// of a lockout, or an attempt abandoned.
    pub fn clear(&mut self) {
        self.phase = Phase::Ready;
        self.landed = None;
    }

    /// Records the frame at `now`: lands a held answer that is due, and
    /// says what the field shows and when the attempt next changes.
    pub fn observe(&mut self, now: u32) -> AttemptFrame {
        if let Phase::Held {
            answer, at, left, ..
        } = self.phase
        {
            let waited = elapsed_ms(now, at);
            if waited >= left {
                // It landed when it was due, so the shake starts there.
                self.land(now.wrapping_sub(waited - left), answer);
            }
        }
        let landed = self.landed.take();
        let checking = |since: u32, stalled: &mut bool| {
            let elapsed = elapsed_ms(now, since);
            if elapsed >= BUSY_STOP_MS {
                *stalled = true;
            }
            let elapsed = if *stalled {
                elapsed.max(BUSY_STOP_MS)
            } else {
                elapsed
            };
            let (busy, next) = if elapsed < BUSY_DELAY_MS {
                (Busy::Waiting, Some(BUSY_DELAY_MS - elapsed))
            } else if elapsed < BUSY_STOP_MS {
                (Busy::Spinning, Some(BUSY_STOP_MS - elapsed))
            } else {
                (Busy::Stalled, None)
            };
            (elapsed, busy, next)
        };
        match &mut self.phase {
            Phase::Ready => AttemptFrame {
                state: None,
                elapsed_ms: 0,
                busy: None,
                landed,
                wake_ms: None,
            },
            Phase::Checking { since, stalled } => {
                let (elapsed, busy, next) = checking(*since, stalled);
                AttemptFrame {
                    state: Some(PasswordFieldState::Checking),
                    elapsed_ms: elapsed,
                    busy: Some(busy),
                    landed,
                    wake_ms: next,
                }
            }
            Phase::Held {
                since,
                stalled,
                at,
                left,
                ..
            } => {
                let (elapsed, busy, next) = checking(*since, stalled);
                let due = left.saturating_sub(elapsed_ms(now, *at));
                AttemptFrame {
                    state: Some(PasswordFieldState::Checking),
                    elapsed_ms: elapsed,
                    busy: Some(busy),
                    landed,
                    wake_ms: Some(next.map_or(due, |n| n.min(due))),
                }
            }
            Phase::Failed { since, settled } => {
                let elapsed = elapsed_ms(now, *since);
                if elapsed >= SHAKE.ms {
                    *settled = true;
                }
                AttemptFrame {
                    state: Some(PasswordFieldState::Failed),
                    elapsed_ms: if *settled {
                        elapsed.max(SHAKE.ms)
                    } else {
                        elapsed
                    },
                    busy: None,
                    landed,
                    wake_ms: None,
                }
            }
            Phase::Locked { since } => AttemptFrame {
                state: Some(PasswordFieldState::Lockout),
                elapsed_ms: elapsed_ms(now, *since),
                busy: None,
                landed,
                wake_ms: None,
            },
        }
    }
}
