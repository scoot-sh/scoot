//! The headless frame grid: under `--headless`, frames start on a fixed
//! 60 Hz grid instead of 16 ms after the previous frame finished.
//!
//! The frame timer (`headless::frame_tick`) used to re-arm with
//! `ToDuration(FRAME_INTERVAL)`, which calloop measures from the moment the
//! tick *returns*. A moving screen therefore redrew every 16 ms plus that
//! frame's own render and capture time: about 45 frames a second for a
//! 1080p pixman frame, and never quite 60. A screen recorder could not get
//! 60 distinct frames a second out of it however fast it read them.
//!
//! On the grid, frame `k` is due at `epoch + k/60 s` (an exact rational, so
//! 60 frames are exactly one second). A tick re-arms for the first boundary
//! strictly after the moment it finished: a slow frame skips the boundaries
//! it ran over, never queues them, and never schedules one in the past, so
//! a GPU-free session that cannot keep up drops to 30 or 20 frames a second
//! rather than rendering back to back.
//!
//! Each tick also records the boundary it is drawing for, and a screen
//! capture served on that tick is stamped with it (`presentation_time`)
//! rather than with the moment its copy finished. Consecutive captured
//! frames are then exactly 1/60 s apart whatever each one cost to render,
//! which is what lets `scoot record` place every frame in its own slot.
//!
//! Headless only. `--tty` paces by vblank and `--nested` by the host, and
//! both keep the old re-arm: [`FrameGrid::for_backend`] gives them no grid,
//! and [`rearm`] without one is exactly the old `ToDuration`. The test
//! harnesses build their `State` without `compositor::run` and so run
//! without a grid too.

use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::TimeoutAction;

use super::headless::FRAME_INTERVAL;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod wiring_tests;

/// Frames per second on the grid.
const RATE: u128 = 60;
const NANOS_PER_SEC: u128 = 1_000_000_000;

/// The 60 Hz grid one headless session draws on.
#[derive(Clone, Copy, Debug)]
pub struct FrameGrid {
    /// Boundary 0.
    epoch: Instant,
    /// Boundary 0 on the system monotonic clock, as captures report it.
    epoch_mono: Duration,
    /// The boundary the current (or last) tick drew for.
    current: u64,
}

impl FrameGrid {
    pub fn new(epoch: Instant, epoch_mono: Duration) -> Self {
        Self {
            epoch,
            epoch_mono,
            current: 0,
        }
    }

    /// The grid for a backend: headless only, `None` under `--tty` or
    /// `--nested`. `epoch` and `epoch_mono` are the same moment on the two
    /// clocks.
    pub fn for_backend(
        tty: bool,
        nested: bool,
        epoch: Instant,
        epoch_mono: Duration,
    ) -> Option<Self> {
        (!tty && !nested).then(|| Self::new(epoch, epoch_mono))
    }

    /// The first boundary strictly after `now`: never `now` itself, so a
    /// tick that ends on a boundary still leaves the loop a frame's rest.
    pub fn next_after(&self, now: Instant) -> Instant {
        if now < self.epoch {
            return self.epoch;
        }
        self.epoch + offset(index_at(now.duration_since(self.epoch)) + 1)
    }

    /// Notes that a tick started at `now`: it draws for the latest boundary
    /// at or before `now`.
    pub fn begin_tick(&mut self, now: Instant) {
        self.current = index_at(now.saturating_duration_since(self.epoch));
    }

    /// The current tick's boundary on the system monotonic clock.
    pub fn presented(&self) -> Duration {
        self.epoch_mono + offset(self.current)
    }
}

/// The boundary at or before `elapsed` past the epoch.
fn index_at(elapsed: Duration) -> u64 {
    // u128 nanoseconds: 2^64 ns is 584 years, so this cannot overflow and
    // the quotient fits a u64 for any session that has run less than that.
    let index = (elapsed.as_nanos() * RATE / NANOS_PER_SEC) as u64;
    // `offset` rounds down, so a boundary can sit a fraction of a
    // nanosecond before the exact rational: count it as reached.
    if offset(index + 1) <= elapsed {
        index + 1
    } else {
        index
    }
}

/// Boundary `index`'s distance from the epoch: `index / 60` s, rounded
/// down to the nanosecond, so boundaries never drift from the exact grid.
fn offset(index: u64) -> Duration {
    let nanos = u128::from(index) * NANOS_PER_SEC / RATE;
    Duration::new(
        (nanos / NANOS_PER_SEC) as u64,
        (nanos % NANOS_PER_SEC) as u32,
    )
}

/// How the frame timer re-arms after a tick that finished at `now`: on the
/// grid's next boundary when there is one, else the fixed delay every
/// backend used before (`--tty` and `--nested` still do).
pub fn rearm(grid: Option<&FrameGrid>, now: Instant) -> TimeoutAction {
    match grid {
        Some(grid) => TimeoutAction::ToInstant(grid.next_after(now)),
        None => TimeoutAction::ToDuration(FRAME_INTERVAL),
    }
}

/// When an idle frame timer's first tick is due once something asks for a
/// frame at `now`: the grid's next boundary, else the fixed delay.
pub fn first_deadline(grid: Option<&FrameGrid>, now: Instant) -> Instant {
    match grid {
        Some(grid) => grid.next_after(now),
        None => now + FRAME_INTERVAL,
    }
}

/// The `presentation_time` of a capture served on this tick: the grid
/// boundary the frame was drawn for, or `clock_now` with no grid.
pub fn capture_stamp(grid: Option<&FrameGrid>, clock_now: Duration) -> Duration {
    grid.map_or(clock_now, FrameGrid::presented)
}
