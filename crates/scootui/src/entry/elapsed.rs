//! Milliseconds since an event on the caller's clock, a `u32` that wraps.

/// Milliseconds from `at` to `now`. The clock wraps, so a difference past
/// `i32::MAX` (about 24.8 days) is read as `now` before `at`: a frame
/// stamped a little earlier than the event it follows. That is 0, not
/// started yet, never a huge elapsed time that would end a countdown or
/// stall an attempt at once. Whatever must stay over once over (a settled
/// fade, a stalled attempt, an ended lockout) latches it.
pub(super) fn elapsed_ms(now: u32, at: u32) -> u32 {
    let elapsed = now.wrapping_sub(at);
    if elapsed > i32::MAX as u32 {
        0
    } else {
        elapsed
    }
}
