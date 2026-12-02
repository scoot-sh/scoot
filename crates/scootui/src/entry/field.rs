//! The lock screen's and the greeter's password field, drawn: the lab
//! auth kit's `PasswordField` (with its `CapsIndicator` and `LayoutChip`)
//! in the [`auth`](crate::surface::auth) tokens and the look's colors.
//!
//! - A capsule [`FIELD_WIDTH`] x [`FIELD_HEIGHT`] (the compact pair on a
//!   short output). At rest a quiet frosted fill ([`REST_FILL_PCT`] of the
//!   frosted tint) with a hairline and no ring; active (a key typed, or any
//!   state past [`PasswordFieldState::Idle`]) the full fill, lifted
//!   [`REVEAL_LIFT`], with the contact shadow.
//! - Focused, the crisp ring in place of the hairline: [`RING`]'s 2 px
//!   at a 2 px offset (the field's own fill in the gap) and its 1 px
//!   `background` halo. `urgent` when the attempt failed, `dim` while
//!   checking.
//! - The mask: filled circles ([`DOT`] on a [`DOT_STEP`] step),
//!   left-aligned after the field's lead, one per character of the entry;
//!   past the room they keep the newest, the oldest fading over
//!   [`DOT_FADE`]. A solid `accent` caret after them, never blinking.
//! - The trailing slot: the layout chip (only when the caller has more
//!   than one layout), then one glyph: the spinner (checking, after
//!   [`BUSY_DELAY_MS`], static past [`BUSY_STOP_MS`]), the failure mark,
//!   the padlock (lockout) or ⇪ (Caps Lock, while focused).
//!
//! The animated parts are pure functions of the caller's clock: the
//! spinner's turn of `elapsed_ms` in the state, [`shake_offset`] for the
//! failure. Nothing here keeps time, and nothing loops at idle.
//!
//! [`FieldPainter`] owns the one thing built ahead of the paint (the
//! contact shadow's tables, at construction); [`FieldPainter::paint`]
//! allocates nothing, which the tests pin.

use super::field_glyph::{Glyph, draw_arc, draw_dot, draw_glyph};
use super::password::PasswordEntry;
use super::secret::SecretStore;
use crate::color::Color;
use crate::paint::{Canvas, Shadow, ShadowSpec, Span};
use crate::region::Rect;
use crate::surface::FROSTED;
use crate::surface::auth::{
    BUSY_DELAY_MS, BUSY_STOP_MS, CARET, DOT, DOT_FADE, DOT_STEP, FIELD_HEIGHT,
    FIELD_HEIGHT_COMPACT, FIELD_LIFT, FIELD_WIDTH, FIELD_WIDTH_COMPACT, LAYOUT_CHIP, REST_FILL_PCT,
    REVEAL_LIFT, RING, RING_WIDTH_HIGH_CONTRAST, SHAKE, SLOT_GLYPH, SPINNER_ARC_DEG, SPINNER_FPS,
    SPINNER_REV_MS, SPINNER_STROKE,
};
use crate::text::Text;

const BLACK: Color = Color { r: 0, g: 0, b: 0 };
const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};
const NO_DAMAGE: Rect = Rect {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};
use crate::theme::{StateColors, Theme};

/// What the field is doing: the lab's `FieldState`, by the same names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PasswordFieldState {
    /// At rest until the first key.
    #[default]
    Idle,
    /// Keys typed.
    Typing,
    /// Submitted; waiting on PAM.
    Checking,
    /// PAM refused the last attempt.
    Failed,
    /// Too many failures: quiet and out of the focus chain.
    Lockout,
    /// Not taking input (another prompt owns the screen).
    Disabled,
}

impl PasswordFieldState {
    /// Lockout and disabled are quiet: no ring, no caret, no slot but
    /// their own.
    fn quiet(self) -> bool {
        matches!(self, Self::Lockout | Self::Disabled)
    }
}

/// The colors the field draws with: the look's palette roles (`surface`
/// and the polarity are the look's, beside the bar's [`Theme`]) and the
/// high-contrast setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldStyle {
    pub background: Color,
    pub foreground: Color,
    pub dim: Color,
    pub accent: Color,
    pub urgent: Color,
    /// The look's `surface`, which the field's fill lifts from.
    pub surface: Color,
    /// A dark look: the lit top edge, and a black contact shadow.
    pub dark: bool,
    /// High contrast: a 3 px ring, a near-opaque fill, `dim` as
    /// `foreground`, a stronger hairline and no lit edge.
    pub high_contrast: bool,
}

impl FieldStyle {
    /// The field's colors from `theme`, the look's `surface` and polarity.
    pub fn new(theme: &Theme, surface: Color, dark: bool) -> Self {
        Self {
            background: theme.background,
            foreground: theme.foreground,
            dim: theme.dim,
            accent: theme.accent,
            urgent: theme.urgent,
            surface,
            dark,
            high_contrast: false,
        }
    }

    /// The field's fill as one opaque color: `foreground` lifted over
    /// `surface` by [`FIELD_LIFT`].
    fn fill(&self) -> Color {
        self.surface.mix(self.foreground, FIELD_LIFT)
    }

    /// The fill's alpha over the backdrop: the frosted tint, active or at
    /// rest.
    fn fill_alpha(&self, active: bool) -> u8 {
        if self.high_contrast {
            return 240;
        }
        if active {
            FROSTED.tint
        } else {
            (u32::from(FROSTED.tint) * REST_FILL_PCT / 100) as u8
        }
    }

    fn dim(&self) -> Color {
        if self.high_contrast {
            self.foreground
        } else {
            self.dim
        }
    }
}

/// One frame's worth of what the field shows, from the caller's state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldView<'a> {
    pub state: PasswordFieldState,
    /// Whether the field holds keyboard focus.
    pub focused: bool,
    /// Caps Lock is on (the seat keyboard's modifier state).
    pub caps_lock: bool,
    /// The active layout's short name ("EN"), or `None` when the keymap
    /// has one layout: then no chip is drawn. Bounded to three
    /// characters, uppercased (ASCII).
    pub layout: Option<&'a str>,
    /// What an empty field says ("Password"; "Locked" in a lockout).
    pub placeholder: &'a str,
    /// Milliseconds since the field entered `state`: the spinner's delay
    /// and turn, and the failure shake.
    pub elapsed_ms: u32,
    /// Reduced motion: no lift, no shake, no spinner.
    pub reduced_motion: bool,
    /// The output is compact ([`crate::surface::auth::compact`]).
    pub compact: bool,
}

/// The field's offset `elapsed_ms` into a failure shake, in logical
/// pixels: [`crate::surface::auth::shake_offset`], the lab's
/// `shakeOffset`, and 0 under reduced motion.
pub fn shake_offset(elapsed_ms: u32, reduced_motion: bool) -> f32 {
    if reduced_motion {
        0.0
    } else {
        crate::surface::auth::shake_offset(elapsed_ms)
    }
}

/// The spinner's turn, in degrees, `elapsed_ms` into checking: `None`
/// before [`BUSY_DELAY_MS`] (a quick answer never flashes one), stepped
/// at [`SPINNER_FPS`] (one turn per [`SPINNER_REV_MS`]) until
/// [`BUSY_STOP_MS`], then 0 (the static arc: animation is bounded even
/// when PAM hangs).
pub fn spinner_turn(elapsed_ms: u32) -> Option<f32> {
    if elapsed_ms < BUSY_DELAY_MS {
        return None;
    }
    if elapsed_ms >= BUSY_STOP_MS {
        return Some(0.0);
    }
    let frames = (SPINNER_REV_MS * SPINNER_FPS).div_ceil(1000).max(1);
    let spun = u64::from(elapsed_ms - BUSY_DELAY_MS);
    let frame = (spun * u64::from(frames) / u64::from(SPINNER_REV_MS)) % u64::from(frames);
    Some(frame as f32 * 360.0 / frames as f32)
}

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
    scale: f32,
}

impl FieldGeometry {
    /// The geometry at `scale` (device pixels per logical, times the text
    /// scale; clamped to 1..=4), compact or not, with room for a layout
    /// chip or not.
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
            scale,
        }
    }

    fn px(&self, n: u32) -> u32 {
        (n as f32 * self.scale).round() as u32
    }

    /// The dots drawn for `chars`: `(shown, x0, overflow)`, `x0` from the
    /// field's left edge.
    fn dots(&self, chars: usize) -> (u32, u32, bool) {
        let fit = self.fit as usize;
        if chars <= fit {
            return (chars as u32, self.lead, false);
        }
        // The newest `fit + 2`, the oldest fading out at the lead; never
        // one starting left of the field (it would sit wholly in the
        // fade's transparent part, and `x0` stays unsigned).
        let room = self.right.saturating_sub(self.dot) / self.step.max(1) + 1;
        let shown = (self.fit + 2).min(room);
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
    fn caret_x(&self, chars: usize, caret: usize) -> u32 {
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
    fn reach(&self) -> (u32, u32, u32, u32) {
        let ring = RING.offset + RING_WIDTH_HIGH_CONTRAST.max(RING.width) + RING.halo;
        let ring = self.px(ring);
        let (sx, top, bottom) = (self.px(8), self.px(6), self.px(10));
        let shake = self.px(SHAKE.amplitude);
        let side = ring.max(sx).saturating_add(shake);
        (
            side,
            ring.max(top).saturating_add(self.px(REVEAL_LIFT)),
            side,
            ring.max(bottom),
        )
    }

    /// What a state change (or focus, Caps Lock, layout, the spinner's
    /// turn, a shake frame) repaints, for the field whose resting
    /// top-left is `(x, y)`: the field, its ring, shadow, lift and shake.
    pub fn state_damage(&self, x: u32, y: u32) -> Rect {
        let (l, t, r, b) = self.reach();
        Rect {
            x: x.saturating_sub(l),
            y: y.saturating_sub(t),
            width: self.width.saturating_add(l).saturating_add(r),
            height: self.height.saturating_add(t).saturating_add(b),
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
    /// a mask that scrolls) repaints the field's interior.
    ///
    /// The rectangle's position encodes the password's length (within the
    /// fit) and the caret: never log or send it.
    pub fn keystroke_damage(&self, x: u32, y: u32, before: MaskState, after: MaskState) -> Rect {
        if before == after {
            return NO_DAMAGE;
        }
        let lift = self.px(REVEAL_LIFT);
        let lifted = y.saturating_sub(lift);
        let interior = Rect {
            x,
            y: lifted,
            width: self.width,
            height: self.height + lift,
        };
        let (b, a) = (before.chars, after.chars);
        if before.selected
            || after.selected
            || b.abs_diff(a) > 1
            || b == 0
            || a == 0
            || b.max(a) > self.fit as usize
        {
            return interior;
        }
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

/// What the mask shows of an entry, for [`FieldGeometry::keystroke_damage`]:
/// its character count, the caret's character index and select-all. The
/// mask's own facts, never the secret's bytes.
///
/// The count and the caret are private, as the entry's own `char_len`
/// and `caret_chars` are, and `Debug` prints only select-all and whether
/// the mask is empty (the one fact [`PasswordEntry::is_empty`] gives), so
/// logging one never logs the password's length or the caret.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct MaskState {
    chars: usize,
    caret: usize,
    selected: bool,
}

impl core::fmt::Debug for MaskState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MaskState")
            .field("empty", &(self.chars == 0))
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl MaskState {
    /// A mask of `chars` characters with the caret at `caret`, for tests.
    #[cfg(test)]
    pub(crate) fn new(chars: usize, caret: usize, selected: bool) -> Self {
        Self {
            chars,
            caret: caret.min(chars),
            selected: selected && chars > 0,
        }
    }

    /// The mask `entry` shows now.
    pub fn of<S: SecretStore>(entry: &PasswordEntry<S>) -> Self {
        let chars = entry.char_len();
        Self {
            chars,
            caret: entry.caret_chars().min(chars),
            selected: entry.selected_all() && chars > 0,
        }
    }
}

/// Draws the password field. Build once per look and scale (the shadow's
/// tables), paint every frame.
#[derive(Debug, Clone)]
pub struct FieldPainter {
    style: FieldStyle,
    shadow: Shadow,
    scale: f32,
}

impl FieldPainter {
    /// A painter for `style` at `scale` (see [`FieldGeometry::new`]).
    /// Allocates the contact shadow's tables; [`Self::paint`] does not.
    pub fn new(style: FieldStyle, scale: f32) -> Self {
        let geo = FieldGeometry::new(scale, false, false);
        let compact = FieldGeometry::new(scale, true, false);
        // The lab's contact shadow: 0 2px 8px, black at 25 % on a dark
        // look, `foreground` at 8 % on a light one.
        let mut shadow = Shadow::new(ShadowSpec {
            offset_x: 0,
            offset_y: geo.px(2) as i32,
            blur: geo.px(8),
            alpha: if style.dark { 64 } else { 20 },
        });
        shadow.prepare(
            geo.height / 2,
            [(geo.width, geo.height), (compact.width, compact.height)],
        );
        Self {
            style,
            shadow,
            scale: geo.scale,
        }
    }

    pub fn style(&self) -> &FieldStyle {
        &self.style
    }

    /// The geometry this painter draws `view` with.
    pub fn geometry(&self, view: &FieldView<'_>) -> FieldGeometry {
        FieldGeometry::new(self.scale, view.compact, view.layout.is_some())
    }

    /// Draws the field for `view` and `entry` (its character count and
    /// select-all; never its bytes) with its resting top-left at `(x, y)`,
    /// over what the canvas holds (the blurred backdrop). The canvas must
    /// have room for [`FieldGeometry::state_damage`]; anything past it is
    /// clipped. Allocates nothing once `text` has its glyphs cached.
    pub fn paint<S: SecretStore>(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        entry: &PasswordEntry<S>,
        view: &FieldView<'_>,
        x: u32,
        y: u32,
    ) {
        let s = &self.style;
        let g = self.geometry(view);
        // A field wholly past the canvas draws nothing. This also bounds
        // every coordinate below by the canvas plus one field, so no sum
        // can overflow.
        let (reach_x, reach_y, _, _) = g.reach();
        if x > canvas.width().saturating_add(reach_x) || y > canvas.height().saturating_add(reach_y)
        {
            return;
        }
        let mask = MaskState::of(entry);
        let (chars, selected) = (mask.chars, mask.selected);
        let quiet = view.state.quiet();
        let active = !quiet && (view.state != PasswordFieldState::Idle || chars > 0);
        let ring_on = active
            && (view.focused
                || matches!(
                    view.state,
                    PasswordFieldState::Failed | PasswordFieldState::Checking
                ));

        // Where the field sits this frame: lifted while active, shaken
        // after a failure.
        let lift = if active && !view.reduced_motion {
            g.px(REVEAL_LIFT)
        } else {
            0
        };
        let shake = if view.state == PasswordFieldState::Failed {
            (shake_offset(view.elapsed_ms, view.reduced_motion) * self.scale).round() as i64
        } else {
            0
        };
        let fx = (i64::from(x) + shake).max(0) as u32;
        let fy = y.saturating_sub(lift);
        let field = Rect {
            x: fx,
            y: fy,
            width: g.width,
            height: g.height,
        };
        let radius = g.height / 2;
        let fill = s.fill();

        if active {
            let ink = if s.dark { BLACK } else { s.foreground };
            self.shadow.paint(canvas, field, radius, ink);
        }
        canvas.fill_rounded_gradient(field, radius, fill, fill, s.fill_alpha(active));
        if s.dark && !s.high_contrast {
            canvas.edge_light(field, radius, WHITE, StateColors::HIGHLIGHT);
        }
        if ring_on {
            let tone = match view.state {
                PasswordFieldState::Failed => s.urgent,
                PasswordFieldState::Checking => s.dim(),
                _ => s.accent,
            };
            let width = g.px(if s.high_contrast {
                RING_WIDTH_HIGH_CONTRAST
            } else {
                RING.width
            });
            let (offset, halo) = (g.px(RING.offset), g.px(RING.halo));
            // The gap (the field's own fill), the ring, the halo: each a
            // stroke on the box grown by its outer reach, as the lab's
            // box-shadow spreads.
            let gap = grow(field, offset);
            canvas.stroke_rounded(gap, radius + offset, offset, fill, s.fill_alpha(true));
            let ring = grow(field, offset + width);
            canvas.stroke_rounded(ring, radius + offset + width, width, tone, 255);
            let outer = grow(field, offset + width + halo);
            canvas.stroke_rounded(
                outer,
                radius + offset + width + halo,
                halo,
                s.background,
                RING.halo_alpha,
            );
        } else {
            let hairline = if s.high_contrast {
                77
            } else {
                StateColors::HAIRLINE
            };
            canvas.stroke_rounded(field, radius, 1, s.foreground, hairline);
        }

        // The content: dimmed to 55 % when disabled.
        let content = if view.state == PasswordFieldState::Disabled {
            140
        } else {
            255
        };
        let cy = i64::from(fy) + i64::from(g.height / 2);
        if chars == 0 {
            let em = g.px(if view.compact { 14 } else { 15 }) as f32;
            let alpha = if s.high_contrast { 255 } else { 191 };
            let ink = fill.mix(s.foreground, super::field_glyph::scale(alpha, content));
            let baseline = i64::from(fy) + text.metrics(em).baseline(g.height);
            let clip = Span {
                x: fx + g.lead,
                width: g.right.saturating_sub(g.lead),
            };
            text.draw(
                canvas,
                None,
                view.placeholder,
                em,
                i64::from(fx + g.lead),
                baseline,
                ink,
                clip,
            );
        } else {
            let (shown, x0, overflow) = g.dots(chars);
            if selected {
                let pad = g.px(5);
                let sel = Rect {
                    x: fx + x0.saturating_sub(pad),
                    y: (cy - i64::from(g.dot / 2 + g.px(6))).max(0) as u32,
                    width: (shown - 1) * g.step + g.dot + 2 * pad,
                    height: g.dot + g.px(12),
                };
                canvas.fill_rounded_gradient(sel, pad, s.accent, s.accent, 255);
            }
            let ink = if selected { s.background } else { s.foreground };
            let fade_from = i64::from(fx + g.lead);
            let fade_len = i64::from(g.px(DOT_FADE).max(1));
            let fade = |px: i64| -> u8 {
                if !overflow {
                    return 255;
                }
                ((px - fade_from).clamp(0, fade_len) * 255 / fade_len) as u8
            };
            let top = cy - i64::from(g.dot / 2);
            for i in 0..shown {
                let dx = i64::from(fx + x0 + i * g.step);
                draw_dot(canvas, dx, top, g.dot, ink, content, fade);
            }
        }
        let caret =
            view.focused && !quiet && view.state != PasswordFieldState::Checking && !selected;
        if caret {
            let cx = fx + g.caret_x(chars, mask.caret);
            let top = (cy - i64::from(g.caret_h / 2)).max(0) as u32;
            canvas.fill_rounded_gradient(
                Rect {
                    x: cx,
                    y: top,
                    width: g.px(CARET),
                    height: g.caret_h,
                },
                g.px(1),
                s.accent,
                s.accent,
                255,
            );
        }

        // The trailing slot, right to left: the glyph, then the chip.
        let mut slot_right = fx + g.width - g.trail;
        let glyph_top = cy - i64::from(g.slot / 2);
        let glyph = |at: u32| i64::from(at.saturating_sub(g.slot));
        // The spinner, once its delay is over; until then (and under
        // reduced motion) the slot falls through to ⇪, as the lab's does.
        let spinner = match view.state {
            PasswordFieldState::Checking if !view.reduced_motion => spinner_turn(view.elapsed_ms),
            _ => None,
        };
        let mut drew = true;
        match view.state {
            _ if spinner.is_some() => draw_arc(
                canvas,
                glyph(slot_right),
                glyph_top,
                g.slot,
                g.px(SPINNER_STROKE),
                SPINNER_ARC_DEG,
                spinner.unwrap_or(0.0),
                s.accent,
            ),
            PasswordFieldState::Failed => draw_glyph(
                canvas,
                Glyph::Alert,
                glyph(slot_right),
                glyph_top,
                g.slot,
                s.urgent,
                255,
            ),
            PasswordFieldState::Lockout => draw_glyph(
                canvas,
                Glyph::Lock,
                glyph(slot_right),
                glyph_top,
                g.slot,
                s.dim(),
                255,
            ),
            _ if view.caps_lock && view.focused && !quiet => draw_glyph(
                canvas,
                Glyph::Caps,
                glyph(slot_right),
                glyph_top,
                g.slot,
                s.foreground,
                255,
            ),
            _ => drew = false,
        }
        if drew {
            slot_right = slot_right.saturating_sub(g.slot + g.px(8));
        }
        if let Some(code) = view.layout {
            self.paint_chip(canvas, text, &g, code, fill, slot_right, cy);
        }
    }

    /// The layout chip, its right edge at `right`, centered on `cy`: the
    /// short code uppercased in `foreground` on a hover step of ink over
    /// the field's fill.
    #[allow(clippy::too_many_arguments)]
    fn paint_chip(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        g: &FieldGeometry,
        code: &str,
        fill: Color,
        right: u32,
        cy: i64,
    ) {
        let mut buf = [0u8; 12];
        let label = chip_label(code, &mut buf);
        if label.is_empty() {
            return;
        }
        let s = &self.style;
        let em = g.px(11) as f32;
        let h = g.px(LAYOUT_CHIP);
        let pad = g.px(7);
        let wide = text.measure(None, label, em).saturating_add(2 * pad);
        let x = right.saturating_sub(wide);
        let y = (cy - i64::from(h / 2)).max(0) as u32;
        let chip = fill.mix(s.foreground, StateColors::HOVER);
        canvas.fill_rounded_gradient(
            Rect {
                x,
                y,
                width: wide,
                height: h,
            },
            h / 2,
            chip,
            chip,
            255,
        );
        let baseline = i64::from(y) + text.metrics(em).baseline(h);
        let clip = Span { x, width: wide };
        text.draw(
            canvas,
            None,
            label,
            em,
            i64::from(x + pad),
            baseline,
            s.foreground,
            clip,
        );
    }
}

/// `code`'s first three characters, ASCII uppercased, in `buf`: the
/// chip's label, built without allocating.
pub(super) fn chip_label<'b>(code: &str, buf: &'b mut [u8; 12]) -> &'b str {
    let mut len = 0;
    for c in code.chars().filter(|c| !c.is_control()).take(3) {
        let c = c.to_ascii_uppercase();
        let n = c.len_utf8();
        let Some(dst) = buf.get_mut(len..len + n) else {
            break;
        };
        c.encode_utf8(dst);
        len += n;
    }
    // Whole characters were written, so the prefix is valid UTF-8.
    core::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
}

/// `rect` grown by `by` on every side (saturating at the canvas origin).
fn grow(rect: Rect, by: u32) -> Rect {
    let x = rect.x.saturating_sub(by);
    let y = rect.y.saturating_sub(by);
    Rect {
        x,
        y,
        width: rect.x.saturating_add(rect.width).saturating_add(by) - x,
        height: rect.y.saturating_add(rect.height).saturating_add(by) - y,
    }
}
