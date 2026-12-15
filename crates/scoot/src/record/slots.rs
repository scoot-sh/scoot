//! Which captured frame fills each 1/60 s of the recording.
//!
//! The output is a constant 60 frames a second of compositor time. Slot `s`
//! covers `[t0 + s/60, t0 + (s+1)/60)`, where `t0` sits half a slot before
//! the first frame's stamp, so frames drawn on the headless grid (stamped
//! exactly on its boundaries, see `compositor::frame_grid`) land in the
//! middle of their slots and render-time jitter of up to 8 ms either way
//! cannot push one into a neighbour's.
//!
//! A slot shows the newest frame stamped in it or before it. The frame held
//! for the newest slot is written for every earlier slot still open when a
//! frame for a later one arrives, and on the clock for every slot that
//! closed with nothing newer: a slot closes one slot after it ends, so a
//! frame delivered a little after its boundary still makes its own slot.
//! A still screen therefore repeats its frame in real time rather than in
//! one burst, and a missed frame shows as a repeat, never as lost time.

use std::time::Duration;

#[cfg(test)]
mod tests;

/// The slots a recording filled: those that showed a frame for the first
/// time, and those that repeated the one before. This is the plan; the
/// summary counts what the writer actually got to the reader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub fresh: u64,
    pub repeated: u64,
    /// Frames that came one to three slots late in the middle of motion
    /// (the frame before also came within four slots of its own
    /// predecessor): the stutter of a capture or compositor that fell
    /// behind. A longer gap is a still screen, and a change that follows
    /// a still screen is not counted, so two separate changes close
    /// together are not a hitch.
    pub hitches: u64,
}

/// The longest gap between two frames, in slots, still counted as a hitch.
const HITCH_MAX_GAP: u64 = 4;

/// One slot: 1/60 s, as an exact rational in nanoseconds.
const RATE: u128 = 60;
const NANOS_PER_SEC: u128 = 1_000_000_000;

/// The slot bookkeeping of one recording. Plain integers, no allocation.
#[derive(Debug, Default)]
pub struct Slots {
    /// Where slot 0 starts: half a slot before the first frame's stamp.
    t0: Option<Duration>,
    /// The slot of the held frame, once there is one.
    held: Option<u64>,
    /// Whether the held frame has been written at least once.
    held_written: bool,
    /// The first slot not yet written.
    next: u64,
    /// How many slots the held frame came after the one before it.
    last_gap: Option<u64>,
    stats: Stats,
}

impl Slots {
    /// A frame stamped `stamp` arrived: how many times to write the frame
    /// held so far before holding this one instead.
    pub fn arrive(&mut self, stamp: Duration) -> u64 {
        let t0 = *self
            .t0
            .get_or_insert_with(|| stamp.saturating_sub(start(1) / 2));
        // A frame for a slot already written shows in the first open one.
        let slot = slot_at(stamp.saturating_sub(t0)).max(self.next);
        match self.held {
            Some(held) if slot <= held => {
                // The same slot again: the newer frame replaces the held one.
                self.held_written = false;
                0
            }
            Some(held) => {
                let gap = slot - held;
                let moving = self.last_gap.is_some_and(|last| last <= HITCH_MAX_GAP);
                if moving && (2..=HITCH_MAX_GAP).contains(&gap) {
                    self.stats.hitches += 1;
                }
                self.last_gap = Some(gap);
                let count = slot - self.next;
                self.emit(count);
                self.held = Some(slot);
                self.held_written = false;
                count
            }
            None => {
                self.held = Some(slot);
                self.held_written = false;
                0
            }
        }
    }

    /// At `now` (system monotonic): how many slots closed with nothing
    /// newer, each to be filled with the held frame.
    pub fn tick(&mut self, now: Duration) -> u64 {
        let (Some(t0), Some(_)) = (self.t0, self.held) else {
            return 0;
        };
        // Slot `s` closes at `t0 + (s + 2) / 60`: one slot after it ends.
        let elapsed = now.saturating_sub(t0);
        let closed = slot_at(elapsed).saturating_sub(1);
        let count = closed.saturating_sub(self.next);
        self.emit(count);
        count
    }

    /// When the oldest open slot closes, if a frame is held.
    pub fn next_deadline(&self) -> Option<Duration> {
        let t0 = self.t0?;
        self.held?;
        Some(t0 + start(self.next + 2))
    }

    /// The recording ends: how many times to write the held frame (once, if
    /// its slot was never written).
    pub fn finish(&mut self) -> u64 {
        match self.held {
            Some(held) if self.next <= held => {
                self.emit(1);
                1
            }
            _ => 0,
        }
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Counts `count` writes of the held frame and moves past their slots.
    fn emit(&mut self, count: u64) {
        if count == 0 {
            return;
        }
        if self.held_written {
            self.stats.repeated += count;
        } else {
            self.stats.fresh += 1;
            self.stats.repeated += count - 1;
            self.held_written = true;
        }
        self.next += count;
    }
}

/// The slot `elapsed` past `t0` falls in.
fn slot_at(elapsed: Duration) -> u64 {
    let index = (elapsed.as_nanos() * RATE / NANOS_PER_SEC) as u64;
    if start(index + 1) <= elapsed {
        index + 1
    } else {
        index
    }
}

/// Where slot `index` starts, past `t0`.
fn start(index: u64) -> Duration {
    let nanos = u128::from(index) * NANOS_PER_SEC / RATE;
    Duration::new(
        (nanos / NANOS_PER_SEC) as u64,
        (nanos % NANOS_PER_SEC) as u32,
    )
}
