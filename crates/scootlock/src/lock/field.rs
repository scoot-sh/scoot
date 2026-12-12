//! The field's motion between frames: the kit's `FieldClock`, advanced
//! once for each frame the card's band paints (`output.rs`), and when the
//! card must be drawn again for it.
//!
//! The clock is observed only where the card is painted, with that
//! output's painter, so the tweens follow the card to another output.
//! Each loop turn [`FieldDrive::begin`] stamps the turn's time and forgets
//! the last turn's answer; a turn that painted the card records its wake,
//! which [`FieldDrive::wake`] turns into the loop's next deadline. A turn
//! that painted no card (a frame still on screen, another output) leaves
//! the deadline as it was.
//!
//! Motion never holds up input or a check: keys are handled, and the
//! check runs on its own thread, whatever the field is drawing; a frame
//! that moves costs one card repaint, as a key does. Nothing here
//! allocates.

use std::time::{Duration, Instant};

use scootui::entry::FieldClock;

#[cfg(test)]
mod tests;

/// The soonest a moving field draws again: a 60 Hz frame. A frame
/// callback that comes sooner draws sooner.
pub const FIELD_FRAME: Duration = Duration::from_millis(16);

/// The field's clock, and what the loop turn's paint asked for.
#[derive(Debug, Default)]
pub struct FieldDrive {
    pub clock: FieldClock,
    /// This turn's time on the clock (ms, wrapping).
    pub now_ms: u32,
    /// What this turn's card paint asked for, if a card was painted:
    /// `Some(None)` at rest.
    observed: Option<Option<u32>>,
}

impl FieldDrive {
    /// A new loop turn at `now_ms`.
    pub fn begin(&mut self, now_ms: u32) {
        self.now_ms = now_ms;
        self.observed = None;
    }

    /// The card was painted this turn, and the field asked to be drawn
    /// again after `wake_ms` (none: at rest).
    pub fn painted(&mut self, wake_ms: Option<u32>) {
        self.observed = Some(wake_ms);
    }

    /// The next deadline for the field after this turn at `now`, given
    /// the deadline it had: unchanged when no card was painted, else the
    /// paint's wake (never sooner than [`FIELD_FRAME`]), or none at rest.
    pub fn wake(&self, now: Instant, before: Option<Instant>) -> Option<Instant> {
        match self.observed {
            None => before,
            Some(wake_ms) => {
                let after = Duration::from_millis(u64::from(wake_ms?)).max(FIELD_FRAME);
                now.checked_add(after)
            }
        }
    }
}
