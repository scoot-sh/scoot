//! The lock screen's and the greeter's text buttons, drawn: the lab auth
//! kit's `Button` in the [`auth`](crate::surface::auth) tokens and the
//! look's colors.
//!
//! - A capsule [`BUTTON_HEIGHT`] tall, [`BUTTON_PAD`] either side of a
//!   [`BUTTON_TEXT`] label at [`CONTROL_WEIGHT`] in `foreground`, never
//!   narrower than tall.
//! - The fills are the desktop's own buttons' (the notification card's):
//!   [`ButtonKind::Primary`] is `accent` washed over `surface` at the
//!   ladder's pressed step, not a solid accent block; [`ButtonKind::Danger`]
//!   the same with `urgent`; [`ButtonKind::Quiet`] the plain `surface`;
//!   all at the frosted tint over the backdrop, with a hairline, the lit
//!   top edge on a dark look and the contact shadow.
//!   [`ButtonKind::Bare`] (inside a capsule group, the armed confirm)
//!   draws nothing until hovered or pressed, and then only its fill.
//! - The states follow the ladder ([`ControlState`]): hover and pressed
//!   lay `foreground` over the fill at those steps; disabled draws at
//!   [`DISABLED_PCT`] with no shadow; busy keeps the width, hides the
//!   label and turns the spinner until [`BUSY_STOP_MS`] (static under
//!   reduced motion).
//! - Keyboard focus draws the shared [`FocusRing`] with the button's own
//!   opaque fill in the gap.
//!
//! [`ButtonPainter`] builds the contact shadow's tables once;
//! [`ButtonPainter::paint`] allocates nothing once the label's glyphs are
//! cached, which the tests pin.

use super::field::FieldStyle;
use super::field_glyph::draw_arc;
use super::ring::{FocusRing, clamp_scale, px};
use crate::color::Color;
use crate::paint::{Canvas, Shadow, ShadowSpec, Span};
use crate::region::Rect;
use crate::surface::FROSTED;
use crate::surface::auth::{
    BUSY_STOP_MS, BUTTON_HEIGHT, BUTTON_PAD, BUTTON_SPINNER, BUTTON_TEXT, CONTROL_WEIGHT,
    DISABLED_PCT, SPINNER_ARC_DEG, SPINNER_FPS, SPINNER_REV_MS, SPINNER_STROKE,
};
use crate::text::{Face, Text};
use crate::theme::StateColors;

pub(super) const BLACK: Color = Color { r: 0, g: 0, b: 0 };
pub(super) const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};
/// A control's fill alpha under high contrast (the lab's 0.94).
const HIGH_CONTRAST_ALPHA: u8 = 240;
/// The hairline's alpha under high contrast (the lab's 30 %).
const HIGH_CONTRAST_HAIRLINE: u8 = 77;
/// The label's letter spacing, in thousandths of its size (the lab's
/// `-0.005em`).
const TRACKING_PERMILLE: f32 = -5.0;

/// Which button: the lab's `kind`, by the same names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonKind {
    /// The screen's main action: `accent` washed over the surface.
    Primary,
    /// Any other action: the plain frosted surface.
    #[default]
    Quiet,
    /// A destructive action: `urgent` washed over the surface.
    Danger,
    /// Inside a capsule group (the armed confirm): nothing until hovered.
    /// Its focus ring's gap is the opaque surface, as in the lab, so draw
    /// it on the group's capsule, never on its own over the backdrop.
    Bare,
}

/// A button's or icon button's state on the ladder. Keyboard focus is
/// separate ([`ButtonView::focus_visible`]): any state can hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlState {
    #[default]
    Rest,
    /// The pointer is over it.
    Hover,
    /// The pointer is down on it, or Enter or Space is held.
    Pressed,
    /// Not taking input: drawn at [`DISABLED_PCT`], no hover or press.
    Disabled,
    /// Waiting on what it started: the spinner in place of the label. An
    /// icon button has no busy state and draws this as [`Self::Rest`].
    Busy,
}

impl ControlState {
    /// The ladder step `foreground` is laid over the fill at.
    pub(super) fn step(self) -> u8 {
        match self {
            Self::Hover => StateColors::HOVER,
            Self::Pressed => StateColors::PRESSED,
            _ => 0,
        }
    }
}

/// A control's fill alpha over the backdrop: the frosted tint, near
/// opaque under high contrast.
pub(super) fn control_alpha(style: &FieldStyle) -> u8 {
    if style.high_contrast {
        HIGH_CONTRAST_ALPHA
    } else {
        FROSTED.tint
    }
}

/// The hairline's alpha.
pub(super) fn hairline_alpha(style: &FieldStyle) -> u8 {
    if style.high_contrast {
        HIGH_CONTRAST_HAIRLINE
    } else {
        StateColors::HAIRLINE
    }
}

/// `alpha` at [`DISABLED_PCT`] when `disabled`.
pub(super) fn dimmed(alpha: u8, disabled: bool) -> u8 {
    if disabled {
        (u32::from(alpha) * DISABLED_PCT / 100) as u8
    } else {
        alpha
    }
}

/// The contact shadow every filled auth control casts: `0 2px 8px`,
/// black at 25 % on a dark look, `foreground` at 8 % on a light one.
pub(super) fn contact_shadow(style: &FieldStyle, scale: f32) -> Shadow {
    Shadow::new(ShadowSpec {
        offset_x: 0,
        offset_y: px(2, scale) as i32,
        blur: px(8, scale),
        alpha: if style.dark { 64 } else { 20 },
    })
}

/// The contact shadow's ink.
pub(super) fn shadow_ink(style: &FieldStyle) -> Color {
    if style.dark { BLACK } else { style.foreground }
}

/// How far a filled control's drawing reaches past its box, per side
/// `(left, top, right, bottom)`: the focus ring and its halo, and the
/// contact shadow.
pub(super) fn reach(scale: f32) -> (u32, u32, u32, u32) {
    let ring = FocusRing::reach(scale);
    let side = ring.max(px(8, scale));
    (side, ring.max(px(6, scale)), side, ring.max(px(10, scale)))
}

/// `rect` grown by `reach` (saturating at the origin).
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

/// The busy spinner's turn, in degrees, `elapsed_ms` into busy: stepped
/// at [`SPINNER_FPS`] (one turn per [`SPINNER_REV_MS`]) from the start (a
/// button has no delay: it was pressed), then 0 from [`BUSY_STOP_MS`] on
/// and under reduced motion (the static arc).
pub fn busy_turn(elapsed_ms: u32, reduced_motion: bool) -> f32 {
    if reduced_motion || elapsed_ms >= BUSY_STOP_MS {
        return 0.0;
    }
    let frames = (SPINNER_REV_MS * SPINNER_FPS).div_ceil(1000).max(1);
    let frame =
        (u64::from(elapsed_ms) * u64::from(frames) / u64::from(SPINNER_REV_MS)) % u64::from(frames);
    frame as f32 * 360.0 / frames as f32
}

/// One frame of a button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonView<'a> {
    pub kind: ButtonKind,
    pub state: ControlState,
    pub label: &'a str,
    /// Keyboard focus is here ([`AuthChain::ring_on`](super::AuthChain::ring_on)):
    /// the ring shows. Pointer focus draws none.
    pub focus_visible: bool,
    /// Milliseconds since the button went busy: the spinner's turn.
    pub elapsed_ms: u32,
    /// Reduced motion: the spinner holds still.
    pub reduced_motion: bool,
}

/// Draws text buttons. Build once per look and scale (the shadow's
/// tables), paint every frame.
#[derive(Debug, Clone)]
pub struct ButtonPainter {
    style: FieldStyle,
    shadow: Shadow,
    scale: f32,
}

impl ButtonPainter {
    /// A painter for `style` at `scale` (device pixels per logical, times
    /// the text scale; clamped to 1..=4). Allocates the contact shadow's
    /// tables; [`Self::paint`] does not.
    pub fn new(style: FieldStyle, scale: f32) -> Self {
        let scale = clamp_scale(scale);
        let height = px(BUTTON_HEIGHT, scale);
        let mut shadow = contact_shadow(&style, scale);
        // Every button is at least as wide as tall: one corner radius.
        shadow.prepare(height / 2, [(height, height)]);
        Self {
            style,
            shadow,
            scale,
        }
    }

    pub fn style(&self) -> &FieldStyle {
        &self.style
    }

    fn em(&self) -> f32 {
        px(BUTTON_TEXT, self.scale) as f32
    }

    fn face() -> Face {
        Face::weight(CONTROL_WEIGHT)
    }

    fn tracking(&self) -> f32 {
        self.em() * TRACKING_PERMILLE / 1000.0
    }

    /// The label's drawn width, in device pixels.
    fn label_width(&self, text: &Text, label: &str) -> u32 {
        let wide = text.measure_face(None, label, self.em(), Self::face()) as f32
            + Text::tracking_extra(label, self.tracking());
        wide.max(0.0).round() as u32
    }

    /// The button's box for `label`, in device pixels: `(width, height)`.
    /// The width is the label's plus the pad, never less than the height;
    /// busy keeps it.
    pub fn size(&self, text: &Text, label: &str) -> (u32, u32) {
        let height = px(BUTTON_HEIGHT, self.scale);
        let width = self
            .label_width(text, label)
            .saturating_add(2 * px(BUTTON_PAD, self.scale))
            .max(height);
        (width, height)
    }

    /// What any change of state, focus or kind repaints for the button
    /// labelled `label` with its top-left at `(x, y)`: the box, its ring
    /// and halo, and its shadow.
    pub fn damage(&self, text: &Text, label: &str, x: u32, y: u32) -> Rect {
        let (width, height) = self.size(text, label);
        grown(
            Rect {
                x,
                y,
                width,
                height,
            },
            reach(self.scale),
        )
    }

    /// What one busy spinner frame repaints: the spinner's square.
    pub fn spinner_damage(&self, text: &Text, label: &str, x: u32, y: u32) -> Rect {
        let (width, height) = self.size(text, label);
        let side = px(BUTTON_SPINNER, self.scale);
        Rect {
            x: x.saturating_add((width - side.min(width)) / 2),
            y: y.saturating_add((height - side.min(height)) / 2),
            width: side,
            height: side,
        }
    }

    /// Draws the button for `view` with its top-left at `(x, y)`, over
    /// what the canvas holds (the blurred backdrop). Anything past the
    /// canvas is clipped; a button wholly past it draws nothing.
    /// Allocates nothing once `text` has the label's glyphs cached.
    pub fn paint(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        view: &ButtonView<'_>,
        x: u32,
        y: u32,
    ) {
        let (width, height) = self.size(text, view.label);
        let rect = Rect {
            x,
            y,
            width,
            height,
        };
        let drawn = grown(rect, reach(self.scale));
        if drawn.x >= canvas.width() || drawn.y >= canvas.height() {
            return;
        }
        let s = &self.style;
        let radius = height / 2;
        let disabled = view.state == ControlState::Disabled;
        let busy = view.state == ControlState::Busy;
        let base = match view.kind {
            ButtonKind::Primary => s.surface.mix(s.accent, StateColors::PRESSED),
            ButtonKind::Danger => s.surface.mix(s.urgent, StateColors::PRESSED),
            ButtonKind::Quiet | ButtonKind::Bare => s.surface,
        };
        let solid = base.mix(s.foreground, view.state.step());
        let bare = view.kind == ButtonKind::Bare;
        let filled = !bare || view.state.step() > 0;

        if !bare && !disabled {
            self.shadow.paint(canvas, rect, radius, shadow_ink(s));
        }
        if filled {
            let alpha = dimmed(control_alpha(s), disabled);
            canvas.fill_rounded_gradient(rect, radius, solid, solid, alpha);
        }
        if !bare {
            let line = px(1, self.scale).max(1);
            let hairline = dimmed(hairline_alpha(s), disabled);
            canvas.stroke_rounded(rect, radius, line, s.foreground, hairline);
            if s.dark && !s.high_contrast {
                let light = dimmed(StateColors::HIGHLIGHT, disabled);
                canvas.edge_light(rect, radius, WHITE, light);
            }
        }

        if busy {
            let side = px(BUTTON_SPINNER, self.scale);
            draw_arc(
                canvas,
                i64::from(x) + i64::from((width - side.min(width)) / 2),
                i64::from(y) + i64::from((height - side.min(height)) / 2),
                side,
                px(SPINNER_STROKE, self.scale),
                SPINNER_ARC_DEG,
                busy_turn(view.elapsed_ms, view.reduced_motion),
                s.foreground,
            );
        } else if !view.label.is_empty() {
            // Disabled: `foreground` at 45 % over the button's own fill,
            // the nearest a per-layer paint gets to the lab's group
            // opacity.
            let ink = if disabled {
                solid.mix(s.foreground, dimmed(255, true))
            } else {
                s.foreground
            };
            let em = self.em();
            let wide = self.label_width(text, view.label);
            let pen = i64::from(x) + i64::from(width.saturating_sub(wide) / 2);
            let baseline = i64::from(y) + text.metrics(em).baseline(height);
            let clip = Span { x, width };
            text.draw_tracked(
                canvas,
                None,
                view.label,
                (em, Self::face(), self.tracking()),
                pen,
                baseline,
                ink,
                clip,
            );
        }

        if view.focus_visible {
            let ring = FocusRing {
                tone: s.accent,
                gap: solid,
                gap_alpha: 255,
            };
            ring.paint(canvas, rect, radius, s, self.scale);
        }
    }
}
