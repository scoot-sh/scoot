//! The lock screen's and the greeter's icon buttons (power, switch user,
//! back), drawn: the lab auth kit's `IconButton`.
//!
//! - A circle [`ICON_BUTTON`] across of the frosted `surface`, with a
//!   hairline, the lit top edge on a dark look and the contact shadow,
//!   holding an [`ICON_GLYPH`] glyph ([`AuthIcon`]) in `foreground`. No
//!   ghost buttons: the glyph's contrast never depends on the wallpaper.
//! - Hover lays `foreground` over the fill at the hover step, pressed at
//!   the pressed step with the glyph at [`PRESSED_GLYPH_PCT`] (not under
//!   reduced motion); disabled draws at [`DISABLED_PCT`].
//! - Keyboard focus draws the shared [`FocusRing`] and, so no meaning
//!   hangs on hover alone, the label in a small capsule
//!   ([`ICON_LABEL`] tall) [`ICON_LABEL_GAP`] under the button.
//!
//! [`IconButtonPainter::paint`] allocates nothing once the label's glyphs
//! are cached.

use super::button::{
    ControlState, WHITE, contact_shadow, control_alpha, dimmed, hairline_alpha, reach, shadow_ink,
};
use super::field::FieldStyle;
use super::icon_glyph::{AuthIcon, draw_icon};
use super::maths::grown;
use super::ring::{FocusRing, clamp_scale, px};
use crate::paint::{Canvas, Shadow, Span};
use crate::region::Rect;
use crate::surface::auth::{
    CONTROL_WEIGHT, ICON_BUTTON, ICON_GLYPH, ICON_LABEL, ICON_LABEL_GAP, ICON_LABEL_PAD,
    ICON_LABEL_TEXT, ICON_STROKE, PRESSED_GLYPH_PCT,
};
use crate::text::{Face, Text};
use crate::theme::StateColors;

/// One frame of an icon button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconButtonView<'a> {
    pub icon: AuthIcon,
    /// What it does ("Shut down"): drawn under the button on keyboard
    /// focus.
    pub label: &'a str,
    /// [`ControlState::Busy`] draws as [`ControlState::Rest`].
    pub state: ControlState,
    /// Keyboard focus is here: the ring and the label show.
    pub focus_visible: bool,
    /// Reduced motion: a press does not scale the glyph.
    pub reduced_motion: bool,
}

/// No bound on where a focus label goes but the canvas's left edge.
const ANYWHERE: (u32, u32) = (0, u32::MAX);

/// Draws icon buttons. Build once per look and scale (the shadow's
/// tables), paint every frame.
#[derive(Debug, Clone)]
pub struct IconButtonPainter {
    style: FieldStyle,
    shadow: Shadow,
    scale: f32,
    /// The focus label goes over the button, not under it: for a row at
    /// the screen's bottom edge, whose inset is less than the label's
    /// reach.
    label_above: bool,
}

impl IconButtonPainter {
    /// A painter for `style` at `scale` (clamped to 1..=4). Allocates the
    /// contact shadow's tables; [`Self::paint`] does not.
    pub fn new(style: FieldStyle, scale: f32) -> Self {
        let scale = clamp_scale(scale);
        let side = px(ICON_BUTTON, scale);
        let label = px(ICON_LABEL, scale);
        let mut shadow = contact_shadow(&style, scale);
        // The circle, and the label capsule (never narrower than tall).
        shadow.prepare(side / 2, [(side, side), (label, label)]);
        Self {
            style,
            shadow,
            scale,
            label_above: false,
        }
    }

    /// The same painter with the focus label over the button.
    pub fn with_label_above(mut self) -> Self {
        self.label_above = true;
        self
    }

    /// Whether the focus label goes over the button (else under it).
    pub fn set_label_above(&mut self, above: bool) {
        self.label_above = above;
    }

    pub fn style(&self) -> &FieldStyle {
        &self.style
    }

    /// The button's diameter, in device pixels.
    pub fn side(&self) -> u32 {
        px(ICON_BUTTON, self.scale)
    }

    fn em(&self) -> f32 {
        px(ICON_LABEL_TEXT, self.scale) as f32
    }

    /// The label capsule under (or, [`Self::with_label_above`], over) the
    /// button whose top-left is `(x, y)`, and the label's drawn width;
    /// `None` for an empty label.
    fn label_box(
        &self,
        text: &Text,
        label: &str,
        x: u32,
        y: u32,
        span: (u32, u32),
    ) -> Option<(Rect, u32)> {
        if label.is_empty() {
            return None;
        }
        let height = px(ICON_LABEL, self.scale);
        let wide = text.measure_face(None, label, self.em(), Face::weight(CONTROL_WEIGHT));
        let width = wide
            .saturating_add(2 * px(ICON_LABEL_PAD, self.scale))
            .max(height);
        let side = self.side();
        // Centered under the button; at the canvas's left edge it starts
        // there rather than past it, and kept within `span` when it fits.
        let center = x.saturating_add(side / 2);
        let mut left = center.saturating_sub(width / 2);
        if width <= span.1.saturating_sub(span.0) {
            left = left.clamp(span.0, span.1 - width);
        }
        let gap = px(ICON_LABEL_GAP, self.scale);
        Some((
            Rect {
                x: left,
                y: if self.label_above {
                    y.saturating_sub(gap.saturating_add(height))
                } else {
                    y.saturating_add(side).saturating_add(gap)
                },
                width,
                height,
            },
            wide,
        ))
    }

    /// What any change of state or focus repaints for the button labelled
    /// `label` with its top-left at `(x, y)`: the circle, its ring, halo
    /// and shadow, and the label capsule with its shadow.
    pub fn damage(&self, text: &Text, label: &str, x: u32, y: u32) -> Rect {
        self.damage_within(text, label, x, y, ANYWHERE)
    }

    /// [`Self::damage`] for a button painted with
    /// [`Self::paint_within`] `span`: its label kept within it.
    pub fn damage_within(
        &self,
        text: &Text,
        label: &str,
        x: u32,
        y: u32,
        span: (u32, u32),
    ) -> Rect {
        let side = self.side();
        let reach = reach(self.scale);
        let button = grown(
            Rect {
                x,
                y,
                width: side,
                height: side,
            },
            reach,
        );
        match self.label_box(text, label, x, y, span) {
            Some((tip, _)) => union(button, grown(tip, reach)),
            None => button,
        }
    }

    /// Draws the button for `view` with its top-left at `(x, y)`, over
    /// what the canvas holds. Anything past the canvas is clipped; a
    /// button wholly past it draws nothing. Allocates nothing once `text`
    /// has the label's glyphs cached.
    pub fn paint(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        view: &IconButtonView<'_>,
        x: u32,
        y: u32,
    ) {
        self.paint_within(canvas, text, view, x, y, ANYWHERE);
    }

    /// As [`Self::paint`], with the focus label kept between the device x
    /// coordinates `span` (a row's ends) when it fits there: a label wider
    /// than the button at a row's end lines up with that end rather than
    /// reaching past it. Its damage stays [`Self::damage`]'s, which holds
    /// the label wherever `span` puts it within the row.
    #[allow(clippy::too_many_arguments)] // `paint` and the row's ends.
    pub fn paint_within(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        view: &IconButtonView<'_>,
        x: u32,
        y: u32,
        span: (u32, u32),
    ) {
        let side = self.side();
        let rect = Rect {
            x,
            y,
            width: side,
            height: side,
        };
        // The label shows only with the ring, and it can reach past the
        // button's sides: a button just off the canvas may still show it.
        let tip = if view.focus_visible {
            self.label_box(text, view.label, x, y, span)
        } else {
            None
        };
        let reach = reach(self.scale);
        let on_canvas = |r: Rect| {
            let r = grown(r, reach);
            r.x < canvas.width() && r.y < canvas.height()
        };
        if !on_canvas(rect) && !tip.is_some_and(|(t, _)| on_canvas(t)) {
            return;
        }
        let s = &self.style;
        let radius = side / 2;
        let disabled = view.state == ControlState::Disabled;
        let solid = s.surface.mix(s.foreground, view.state.step());
        let alpha = dimmed(control_alpha(s), disabled);

        // The lab keeps the contact shadow on a disabled icon button.
        self.shadow.paint(canvas, rect, radius, shadow_ink(s));
        canvas.fill_rounded_gradient(rect, radius, solid, solid, alpha);
        let line = px(1, self.scale).max(1);
        canvas.stroke_rounded(
            rect,
            radius,
            line,
            s.foreground,
            dimmed(hairline_alpha(s), disabled),
        );
        if s.dark && !s.high_contrast {
            canvas.edge_light(
                rect,
                radius,
                WHITE,
                dimmed(StateColors::HIGHLIGHT, disabled),
            );
        }

        let full = px(ICON_GLYPH, self.scale).min(side) as f32;
        // Pressed, the glyph scales to 96 % about the button's centre, as
        // the lab's transform does: a fractional box, not a rounded one.
        // The line scales with it, as the transform's does (1.68 px, not
        // 1.75 px, at 1x).
        let pct = if view.state == ControlState::Pressed && !view.reduced_motion {
            PRESSED_GLYPH_PCT as f32 / 100.0
        } else {
            1.0
        };
        let glyph = full * pct;
        let stroke = ICON_STROKE * self.scale * pct;
        let at = |o: u32| o as f32 + (side as f32 - glyph) / 2.0;
        draw_icon(
            canvas,
            view.icon,
            at(x),
            at(y),
            glyph,
            stroke,
            s.foreground,
            dimmed(255, disabled),
        );

        if view.focus_visible {
            let ring = FocusRing {
                tone: s.accent,
                gap: solid,
                gap_alpha: 255,
            };
            ring.paint(canvas, rect, radius, s, self.scale);
            if let Some((tip, wide)) = tip {
                self.paint_label(canvas, text, view.label, tip, wide);
            }
        }
    }

    /// The label capsule: the frosted surface with a hairline and the
    /// contact shadow, the label centered in `foreground`.
    fn paint_label(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        label: &str,
        tip: Rect,
        wide: u32,
    ) {
        let s = &self.style;
        let radius = tip.height / 2;
        self.shadow.paint(canvas, tip, radius, shadow_ink(s));
        canvas.fill_rounded_gradient(tip, radius, s.surface, s.surface, control_alpha(s));
        canvas.stroke_rounded(
            tip,
            radius,
            px(1, self.scale).max(1),
            s.foreground,
            hairline_alpha(s),
        );
        let em = self.em();
        let pen = i64::from(tip.x) + i64::from(tip.width.saturating_sub(wide) / 2);
        let baseline = i64::from(tip.y) + text.metrics(em).baseline(tip.height);
        let clip = Span {
            x: tip.x,
            width: tip.width,
        };
        text.draw_tracked(
            canvas,
            None,
            label,
            (em, Face::weight(CONTROL_WEIGHT), 0.0),
            pen,
            baseline,
            s.foreground,
            clip,
        );
    }
}

/// The smallest rectangle holding `a` and `b`.
pub(super) fn union(a: Rect, b: Rect) -> Rect {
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
