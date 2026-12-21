//! What the bar says when something the user asked for fails (a binding,
//! a popup, a module's hook, a popup's row, a tooltip): at most one line a
//! second of each kind, with a count of the ones held back.
//!
//! **Each kind has its own budget.** One shared budget let a fast kind
//! hide a slow one: a scroll binding failing on every notch kept a click's
//! failed popup (or a low-battery hook that cannot run) from ever being
//! named, and the next line's "(N more since)" counted failures of another
//! kind. A [`Throttle`] is 24 bytes and a failure line allocates nothing.

use std::fmt;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// The shortest time between two failure lines of one kind on stderr: a
/// binding that cannot run (a missing program) under a scroll would
/// otherwise write a line per action.
const WARN_EVERY: Duration = Duration::from_secs(1);

/// What a failure line is about. Each has its own [`Throttle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// A binding on a module: a click or a scroll (`State::fire`).
    Action,
    /// A popup that a click asked for and that could not open.
    #[cfg(feature = "popup")]
    Popup,
    /// A popup or toast that could not be drawn (no buffer to be had): its
    /// own budget, so a toast failing on every volume key never hides a
    /// click's popup that could not open.
    #[cfg(feature = "popup")]
    Draw,
    /// A module's own hook (the battery's low-battery command, the power
    /// module's confirmed row), taken by the loop.
    Hook,
    /// A row of an open popup.
    #[cfg(feature = "popup")]
    Activation,
    /// A tooltip that could not show.
    #[cfg(feature = "popup")]
    Tooltip,
}

/// One budget per [`Failure`], a field each: a new kind does not compile
/// until [`Warned::budget`] names its field, and there is no index to
/// get wrong.
#[derive(Debug, Default)]
pub struct Warned {
    action: Throttle,
    hook: Throttle,
    #[cfg(feature = "popup")]
    popup: Throttle,
    #[cfg(feature = "popup")]
    draw: Throttle,
    #[cfg(feature = "popup")]
    activation: Throttle,
    #[cfg(feature = "popup")]
    tooltip: Throttle,
}

impl Warned {
    /// Whether a failure of `kind` at `now` may be said, and how many of
    /// that kind were held back since its last line.
    pub(crate) fn allow(&mut self, kind: Failure, now: Instant) -> Option<Held> {
        self.budget(kind).allow(now).map(Held)
    }

    fn budget(&mut self, kind: Failure) -> &mut Throttle {
        match kind {
            Failure::Action => &mut self.action,
            Failure::Hook => &mut self.hook,
            #[cfg(feature = "popup")]
            Failure::Popup => &mut self.popup,
            #[cfg(feature = "popup")]
            Failure::Draw => &mut self.draw,
            #[cfg(feature = "popup")]
            Failure::Activation => &mut self.activation,
            #[cfg(feature = "popup")]
            Failure::Tooltip => &mut self.tooltip,
        }
    }
}

/// Rate-limits one kind of failure line.
#[derive(Debug, Default)]
struct Throttle {
    last: Option<Instant>,
    /// Failures not said since the last line.
    held: u32,
}

impl Throttle {
    /// Whether a failure at `now` may be said; a failure that may not is
    /// counted and reported with the next line that may.
    fn allow(&mut self, now: Instant) -> Option<u32> {
        if let Some(last) = self.last
            && now.saturating_duration_since(last) < WARN_EVERY
        {
            self.held = self.held.saturating_add(1);
            return None;
        }
        self.last = Some(now);
        Some(std::mem::take(&mut self.held))
    }
}

/// The failures held back since the last line, written at its end as
/// ` (N more since)`, or as nothing when there were none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held(pub u32);

impl fmt::Display for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 > 0 {
            write!(f, " ({} more since)", self.0)
        } else {
            Ok(())
        }
    }
}
