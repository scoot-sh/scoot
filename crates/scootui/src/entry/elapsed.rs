//! Milliseconds since an event on the caller's clock, a `u32` that wraps.

/// How far before an event a frame's stamp may fall and still read as
/// "not started yet": two clocks read out of order, or a stamp taken
/// before the event was handled, are milliseconds apart; 5 s is ample.
pub(super) const SKEW_MS: u32 = 5_000;

/// Milliseconds from `at` to `now`, the clock wrapping. A difference
/// within [`SKEW_MS`] of a whole wrap is `now` just before `at` and reads
/// 0 (not started), never a 49.7-day gap that would end a countdown or
/// stall an attempt at once. Any other difference is the real one, so a
/// frame after weeks with none (the outputs asleep) sees its fades and
/// countdowns over. Whatever must stay over once over (a settled fade, a
/// stalled attempt, an ended lockout) latches it against the next wrap.
///
/// Stamp events and frames from one clock: a frame more than `SKEW_MS`
/// before its event reads as a gap of weeks. With no frame at all for a
/// whole wrap (about 49.7 days), what was still running when the frames
/// stopped reads from wherever the wrapped clock lands, so a fade, shake
/// or lockout can replay once; nothing spins or wedges.
pub(super) fn elapsed_ms(now: u32, at: u32) -> u32 {
    let elapsed = now.wrapping_sub(at);
    if elapsed > u32::MAX - SKEW_MS {
        0
    } else {
        elapsed
    }
}
