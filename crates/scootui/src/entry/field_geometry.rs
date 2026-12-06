//! The password field's layout in device pixels (the lab's `G`) and the
//! rectangles each kind of change repaints: a state change, one edit, a
//! tween's frame.

use super::field::{MaskState, RowShare};
use crate::region::Rect;
use crate::surface::auth::{
    CARET, DOT, DOT_STEP, FIELD_HEIGHT, FIELD_HEIGHT_COMPACT, FIELD_WIDTH, FIELD_WIDTH_COMPACT,
    LABEL_GAP, LABEL_LINE, LAYOUT_CHIP, MESSAGE_GAP, MESSAGE_LINE, REVEAL_LIFT, RING,
    RING_WIDTH_HIGH_CONTRAST, SHAKE, SLOT_GLYPH,
};

pub(super) const NO_DAMAGE: Rect = Rect {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};
/// The furthest the look's spring carries a tween past its target (the
/// baked table peaks under 1.095): the lift's reach.
const OVERSHOOT: f32 = 1.1;

/// The field's layout in device pixels at `scale`: the lab's `G`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldGeometry {
    pub width: u32,
    pub height: u32,
    /// Where the first dot (and the placeholder) starts.
    pub lead: u32,
    /// The trailing slot's inset from the right edge.
    pub trail: u32,
    pub dot: u32,
    pub step: u32,
    pub slot: u32,
    /// Where the dots end.
    pub right: u32,
    /// How many dots fit before they scroll.
    pub fit: u32,
    pub caret_h: u32,
    /// The label's band above the field (its line and the gap under it),
    /// or 0 with no label.
    label: u32,
    /// The row's lines the caller's message takes before the field's own
    /// (0 to 2).
    skip: u32,
    pub(super) scale: f32,
}

impl FieldGeometry {
    /// The geometry at `scale` (device pixels per logical, times the text
    /// scale; clamped to 1..=4), compact or not, with room for a layout
    /// chip or not, and no label.
    pub fn new(scale: f32, compact: bool, has_layout: bool) -> Self {
        let scale = if scale.is_finite() {
            scale.clamp(1.0, 4.0)
        } else {
            1.0
        };
        let px = |n: u32| (n as f32 * scale).round() as u32;
        let height = px(if compact {
            FIELD_HEIGHT_COMPACT
        } else {
            FIELD_HEIGHT
        });
        let width = px(if compact {
            FIELD_WIDTH_COMPACT
        } else {
            FIELD_WIDTH
        });
        let lead = (height as f32 * 0.42).round() as u32;
        let trail = (height as f32 * 0.34).round() as u32;
        let (dot, step, slot) = (px(DOT), px(DOT_STEP), px(SLOT_GLYPH));
        let chip = if has_layout {
            px(LAYOUT_CHIP + 8 + 4)
        } else {
            0
        };
        let right = width
            .saturating_sub(trail)
            .saturating_sub(slot)
            .saturating_sub(chip)
            .saturating_sub(px(14));
        let room = right.saturating_sub(lead).saturating_sub(dot);
        let fit = (room / step.max(1)).saturating_add(1).max(1);
        Self {
            width,
            height,
            lead,
            trail,
            dot,
            step,
            slot,
            right,
            fit,
            caret_h: (height as f32 * 0.42).round() as u32,
            label: 0,
            skip: 0,
            scale,
        }
    }

    /// This geometry with the prompt's label above the field, or without.
    pub fn with_label(mut self, label: bool) -> Self {
        self.label = if label {
            self.px(LABEL_GAP) + self.px(LABEL_LINE)
        } else {
            0
        };
        self
    }

    /// This geometry with `row`'s share of the row under the field: the
    /// field's own lines after a message read first.
    pub fn with_row(mut self, row: RowShare) -> Self {
        self.skip = match row {
            RowShare::First(lines) => u32::from(lines.min(2)),
            RowShare::None | RowShare::Last => 0,
        };
        self
    }

    pub(super) fn px(&self, n: u32) -> u32 {
        (n as f32 * self.scale).round() as u32
    }

    pub(super) fn scale(&self) -> f32 {
        self.scale
    }

    /// The highest the field rises: its lift, and the spring's overshoot
    /// past it.
    fn lift_reach(&self) -> u32 {
        (self.px(REVEAL_LIFT) as f32 * OVERSHOOT).ceil() as u32
    }

    /// The dots drawn for `chars`: `(shown, x0, overflow)`, `x0` from the
    /// field's left edge.
    pub(super) fn dots(&self, chars: usize) -> (u32, u32, bool) {
        let fit = self.fit as usize;
        if chars <= fit {
            return (chars as u32, self.lead, false);
        }
        // The newest `fit + 2` (never more than there are), the oldest
        // fading out at the lead; never one starting left of the field (it
        // would sit wholly in the fade's transparent part, and `x0` stays
        // unsigned).
        let room = self.right.saturating_sub(self.dot) / self.step.max(1) + 1;
        let shown = (self.fit + 2)
            .min(room)
            .min(chars.min(u32::MAX as usize) as u32);
        let x0 = self
            .right
            .saturating_sub(self.dot)
            .saturating_sub((shown - 1).saturating_mul(self.step));
        (shown, x0, true)
    }

    /// The caret's x from the field's left edge, `caret` characters into
    /// `chars`: 5 px after the last dot at the end (the lab's), centered
    /// in the gap between two dots mid-text, 5 px before the first at the
    /// start. Past the fit the caret is clamped to the dots shown, and
    /// never left of where it sits in an empty field.
    pub(super) fn caret_x(&self, chars: usize, caret: usize) -> u32 {
        let (shown, x0, _) = self.dots(chars);
        if shown == 0 {
            return self.lead.saturating_sub(self.px(5));
        }
        let first = chars.saturating_sub(shown as usize);
        // At most `shown`, so the narrowing cannot truncate.
        let at = caret.saturating_sub(first).min(shown as usize) as u32;
        let x = if at == shown {
            x0 + (shown - 1) * self.step + self.dot + self.px(5)
        } else if at == 0 {
            x0.saturating_sub(self.px(5))
        } else {
            let gap = self.step.saturating_sub(self.dot);
            (x0 + at * self.step).saturating_sub((gap + self.px(CARET)) / 2)
        };
        x.max(self.lead.saturating_sub(self.px(5)))
    }

    /// How far past the field's box anything it draws reaches, per side
    /// `(left, top, right, bottom)`: the ring and halo, the contact
    /// shadow, the lift and the shake.
    pub(super) fn reach(&self) -> (u32, u32, u32, u32) {
        let ring = RING.offset + RING_WIDTH_HIGH_CONTRAST.max(RING.width) + RING.halo;
        let ring = self.px(ring);
        let (sx, top, bottom) = (self.px(8), self.px(6), self.px(10));
        let shake = self.px(SHAKE.amplitude);
        let side = ring.max(sx).saturating_add(shake);
        (
            side,
            ring.max(top).saturating_add(self.lift_reach()),
            side,
            ring.max(bottom),
        )
    }

    /// What a state change (or focus, Caps Lock, layout, the spinner's
    /// turn, a shake frame, a tween's frame) repaints, for the field whose
    /// resting top-left is `(x, y)`: the field, its ring, shadow, lift and
    /// shake, the label above it (when there is one) and the row under it.
    pub fn state_damage(&self, x: u32, y: u32) -> Rect {
        let (l, t, r, b) = self.reach();
        let field = Rect {
            x: x.saturating_sub(l),
            y: y.saturating_sub(t),
            width: self.width.saturating_add(l).saturating_add(r),
            height: self.height.saturating_add(t).saturating_add(b),
        };
        let mut damage = union(field, self.row_rect(x, y));
        if self.label > 0 {
            damage = union(damage, self.label_rect(x, y));
        }
        damage
    }

    /// The field's inside, lifted or not, for the field whose resting
    /// top-left is `(x, y)`: what an edit that moves more than one dot
    /// repaints, and any edit of an echoed prompt.
    pub fn interior(&self, x: u32, y: u32) -> Rect {
        let lift = self.lift_reach();
        Rect {
            x,
            y: y.saturating_sub(lift),
            width: self.width,
            height: self.height.saturating_add(lift),
        }
    }

    /// The trailing slot (the chip and the glyph), lifted or not: what
    /// the spinner's turn and ⇪'s fade repaint.
    pub(super) fn trailing(&self, x: u32, y: u32) -> Rect {
        let inside = self.interior(x, y);
        Rect {
            x: x.saturating_add(self.right),
            width: self.width.saturating_sub(self.right),
            ..inside
        }
    }

    /// The label's line above the field whose resting top-left is
    /// `(x, y)` (the label neither lifts nor shakes).
    pub(super) fn label_rect(&self, x: u32, y: u32) -> Rect {
        let line = self.px(LABEL_LINE);
        Rect {
            x,
            y: y.saturating_sub(self.label),
            width: self.width,
            height: line,
        }
    }

    /// The row under the field: the field's own two lines (Caps Lock,
    /// the hint), after the lines a message read first takes.
    pub(super) fn row_rect(&self, x: u32, y: u32) -> Rect {
        Rect {
            x,
            y: self.row_top(y),
            width: self.width,
            height: self.px(MESSAGE_LINE).saturating_mul(2 + self.skip),
        }
    }

    /// The row's first line's top, for the field resting at `y`.
    pub fn row_top(&self, y: u32) -> u32 {
        y.saturating_add(self.height)
            .saturating_add(self.px(MESSAGE_GAP))
    }

    /// The field's own first row line's top: after a message read first.
    pub(super) fn own_row_top(&self, y: u32) -> u32 {
        self.row_top(y)
            .saturating_add(self.px(MESSAGE_LINE).saturating_mul(self.skip))
    }

    /// The dots from `from` to the end of `chars`, at full size, lifted
    /// or not: what a dot scaling in repaints. The interior once the mask
    /// scrolls.
    pub(super) fn dots_rect(&self, x: u32, y: u32, from: usize, chars: usize) -> Rect {
        if chars > self.fit as usize || from >= chars {
            return if from >= chars {
                NO_DAMAGE
            } else {
                self.interior(x, y)
            };
        }
        let lift = self.lift_reach();
        // Both at most the fit, so the narrowing cannot truncate.
        let left = self.lead + from as u32 * self.step;
        let right = self.lead + (chars as u32 - 1) * self.step + self.dot;
        let half = self.dot.div_ceil(2) + 1;
        let cy = y.saturating_add(self.height / 2);
        let top = cy.saturating_sub(lift).saturating_sub(half);
        // A dot at full size is the box of its diameter from a whole
        // pixel (`draw_disc`), so the dots' columns are exact.
        Rect {
            x: x.saturating_add(left),
            y: top,
            width: right - left,
            height: cy.saturating_add(half) - top,
        }
    }

    /// What one edit repaints, from `before` to `after`, for a field
    /// (active, lifted or not, and unshaken: typing clears a failure,
    /// which is a state change) whose resting top-left is `(x, y)`.
    ///
    /// One character typed or erased, or the caret moved, with no
    /// selection either side, repaints the dot at the mask's end (the dots
    /// are identical, so an edit anywhere adds or drops the last one) and
    /// the caret's old and new places. Anything else (a paste, Ctrl+U, a
    /// select-all or the edit replacing it, the first key, the last erase,
    /// a mask that scrolls, any edit of an echoed prompt) repaints the
    /// field's [`interior`](Self::interior). A tween the edit starts (the
    /// new dot scaling in) is the clock's damage, frame by frame.
    ///
    /// The rectangle's position encodes the password's length (within the
    /// fit) and the caret: never log or send it.
    pub fn keystroke_damage(&self, x: u32, y: u32, before: MaskState, after: MaskState) -> Rect {
        if before == after {
            return NO_DAMAGE;
        }
        let interior = self.interior(x, y);
        let (b, a) = (before.chars, after.chars);
        if before.is_echo()
            || after.is_echo()
            || before.selected
            || after.selected
            || b.abs_diff(a) > 1
            || b == 0
            || a == 0
            || b.max(a) > self.fit as usize
        {
            return interior;
        }
        let lift = self.lift_reach();
        let lifted = y.saturating_sub(lift);
        let (old, new) = (self.caret_x(b, before.caret), self.caret_x(a, after.caret));
        let caret = self.px(CARET);
        let mut from = old.min(new);
        let mut to = old.max(new) + caret;
        if b != a {
            // At most the fit, so the narrowing cannot truncate.
            let dot_x = self.lead + b.min(a) as u32 * self.step;
            from = from.min(dot_x);
            to = to.max(dot_x + self.dot);
        }
        // A pixel of slack each side for the caret's and the dot's edges.
        let from = from.saturating_sub(1);
        let to = to + 1;
        let cy = self.height / 2;
        let half = (self.caret_h.max(self.dot)).div_ceil(2) + 1;
        Rect {
            x: x.saturating_add(from),
            y: lifted.saturating_add(cy.saturating_sub(half)),
            width: to - from,
            // Down to the unlifted field too: under reduced motion it
            // does not lift.
            height: half * 2 + lift,
        }
    }
}

/// The smallest rectangle holding `a` and `b` (an empty one holds
/// nothing).
pub(super) fn union(a: Rect, b: Rect) -> Rect {
    if a.width == 0 || a.height == 0 {
        return b;
    }
    if b.width == 0 || b.height == 0 {
        return a;
    }
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    let right = a.x.saturating_add(a.width).max(b.x.saturating_add(b.width));
    let bottom =
        a.y.saturating_add(a.height)
            .max(b.y.saturating_add(b.height));
    Rect {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}
