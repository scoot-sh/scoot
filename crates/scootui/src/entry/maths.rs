//! The maths the password field and the auth controls share, so a spinner
//! or a ring can never draw differently on the field and on a button: the
//! busy spinner's frame step, and a rect grown for a ring layer or a
//! damage box.

use crate::region::Rect;
use crate::surface::auth::{SPINNER_FPS, SPINNER_REV_MS};

/// The spinner's frames per turn: [`SPINNER_FPS`] over [`SPINNER_REV_MS`].
pub(super) fn spinner_frames() -> u32 {
    (SPINNER_REV_MS * SPINNER_FPS).div_ceil(1000).max(1)
}

/// The spinner's turn, in degrees, `spun_ms` after it started turning:
/// stepped at [`SPINNER_FPS`], one turn per [`SPINNER_REV_MS`]. When it
/// starts (the field's delay, a button's press) and when it stops are
/// the caller's.
pub(super) fn spun_turn(spun_ms: u32) -> f32 {
    let frames = u64::from(spinner_frames());
    let frame = (u64::from(spun_ms) * frames / u64::from(SPINNER_REV_MS)) % frames;
    frame as f32 * 360.0 / frames as f32
}

/// `rect` grown by `by` on every side (saturating at the canvas origin).
pub(super) fn grow(rect: Rect, by: u32) -> Rect {
    grown(rect, (by, by, by, by))
}

/// `rect` grown per side by `(left, top, right, bottom)`, saturating at
/// the canvas origin and at the end of `u32`.
pub(super) fn grown(rect: Rect, (l, t, r, b): (u32, u32, u32, u32)) -> Rect {
    let x = rect.x.saturating_sub(l);
    let y = rect.y.saturating_sub(t);
    Rect {
        x,
        y,
        width: rect.x.saturating_add(rect.width).saturating_add(r) - x,
        height: rect.y.saturating_add(rect.height).saturating_add(b) - y,
    }
}
