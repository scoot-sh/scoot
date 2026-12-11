//! When the locker is ready: the compositor has confirmed the lock
//! (`locked`, so every output is blanked) and every output has shown a
//! frame of the lock screen, or [`READY_GRACE`] has passed since `locked`.
//!
//! "Shown" is `wp_presentation_feedback.presented` for a committed frame
//! where the compositor offers `wp_presentation`, else the first frame
//! callback after one (`output.rs`). The grace is what keeps an output
//! that never presents (powered off, a buffer it could not get memory
//! for) from holding the signal back for good: `locked` alone already
//! guarantees nothing of the desktop is on screen, so past the grace the
//! signal goes out and says which outputs had not shown the lock screen.

use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// How long after `locked` the signal waits for every output's frame.
/// Short beside the Nix wrapper's 5 s bound, and long beside a first frame
/// (tens of milliseconds, a few hundred for a 4K blurred backdrop on CPU).
pub const READY_GRACE: Duration = Duration::from_secs(2);

/// Whether to signal now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Not yet; check again at this instant (or on the next event).
    Wait(Option<Instant>),
    /// Locked, and every output has shown the lock screen.
    Shown,
    /// Locked, and the grace is over with some output not shown.
    Grace,
}

/// The decision, from when `locked` arrived (if it has), whether every
/// output has shown a frame, and the time now.
pub fn verdict(locked_at: Option<Instant>, all_shown: bool, now: Instant) -> Verdict {
    let Some(at) = locked_at else {
        return Verdict::Wait(None);
    };
    if all_shown {
        return Verdict::Shown;
    }
    match at.checked_add(READY_GRACE) {
        Some(due) if now < due => Verdict::Wait(Some(due)),
        _ => Verdict::Grace,
    }
}
