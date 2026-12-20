//! The session picker, drawn: the lab auth kit's `SessionPicker` at its
//! `control` size (the greeter's corner group, beside the power row), in
//! the [`auth`](crate::surface::auth) tokens and the look's colors.
//!
//! - The chip: a [`ICON_BUTTON`]-tall capsule of the control fill at the
//!   frosted tint, with a hairline, the lit top edge on a dark look and
//!   the contact shadow, holding the current session's name at 14 px in
//!   `foreground` and a chevron. With no session installed it says "No
//!   sessions installed" and has no chevron; with one it draws nothing.
//!   Keyboard focus draws the shared ring.
//! - The popup, open, [`POPUP_GAP`] above the chip (or below it) and lined
//!   up with its left or right edge: the bar popup's panel (surface at
//!   94 %, [`PAD_COMPACT`] in, a hairline, the lit edge, a `0 8px 24px`
//!   shadow), as wide as its widest row and never narrower than the chip.
//!   It shows the rows its picker shows ([`SessionPicker::rows_shown`],
//!   as many as [`SessionPickerPainter::popup_rows_within`] fits), scrolled
//!   to the cursor.
//!   Rows 32 px tall, 2 px apart, at [`ROW_RADIUS`]: the name at 13 px,
//!   the current one on the ladder's selected fill with an accent check,
//!   the cursor's on the hover step.
//!
//! [`SessionPickerPainter::new`] builds the shadows' tables once per look
//! and scale; [`SessionPickerPainter::paint`] allocates nothing once the
//! names' glyphs are cached.

use super::button::{
    BLACK, WHITE, contact_shadow, control_alpha, hairline_alpha, reach, shadow_ink,
};
use super::field::FieldStyle;
use super::icon_glyph::{AuthIcon, draw_icon};
use super::maths::grown;
use super::ring::{FocusRing, clamp_scale, px};
use super::session_picker::{NO_SESSIONS, SessionPicker};
use crate::class::MAX_TEXT;
use crate::ellipsis::{Cut, cut_run};
use crate::paint::{Canvas, Shadow, ShadowSpec, Span};
use crate::region::Rect;
use crate::surface::auth::{CONTROL_WEIGHT, FIELD_WIDTH, ICON_BUTTON};
use crate::surface::{PAD_COMPACT, RADIUS, ROW_INSET, ROW_RADIUS};
use crate::text::{Face, Run, Text};
use crate::theme::StateColors;

/// The chip's label size, its pads (left, right) and the gap before the
/// chevron.
const LABEL: u32 = 14;
const PAD_LEFT: u32 = 18;
const PAD_RIGHT: u32 = 14;
const GAP: u32 = 6;
/// The chip's chevron: size and stroke.
const CHEVRON: u32 = 14;
const CHEVRON_STROKE: f32 = 1.6;
/// The widest a session's name draws, in the chip and the popup, before
/// its ellipsis.
pub const NAME_MAX: u32 = FIELD_WIDTH;
/// The space between the chip and its popup.
pub const POPUP_GAP: u32 = 8;
/// A popup row: height, the gap between rows, the side pad, the text size,
/// the gap before the check, the check and its stroke.
const ROW: u32 = 32;
const ROW_GAP: u32 = 2;
const ROW_PAD: u32 = ROW_INSET + 4;
const ROW_TEXT: u32 = 13;
const ROW_WEIGHT: u16 = 400;
const CHECK_GAP: u32 = 10;
const CHECK: u32 = 14;
const CHECK_STROKE: f32 = 1.8;
/// The popup's fill alpha: 94 %, 98 % under high contrast.
const POPUP_ALPHA: u8 = 240;
const POPUP_ALPHA_HIGH_CONTRAST: u8 = 250;
/// The popup's shadow: `0 8px 24px`, black at 35 % on a dark look,
/// `foreground` at 12 % on a light one.
const POPUP_SHADOW_Y: u32 = 8;
const POPUP_SHADOW_BLUR: u32 = 24;

/// Where the popup opens. The default is the greeter's: above the chip,
/// lined up with its left edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupPlacement {
    /// Above the chip (the greeter's corner group: below would leave the
    /// screen).
    pub up: bool,
    /// Lined up with the chip's right edge rather than its left.
    pub align_right: bool,
}

impl Default for PopupPlacement {
    fn default() -> Self {
        Self {
            up: true,
            align_right: false,
        }
    }
}

/// One frame of the session picker, from the caller's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SessionPickerView {
    /// Keyboard focus is on the chip: its ring shows.
    pub focus_visible: bool,
    pub placement: PopupPlacement,
}

/// Draws the session picker. Build once per look and scale.
#[derive(Debug, Clone)]
pub struct SessionPickerPainter {
    style: FieldStyle,
    scale: f32,
    chip_shadow: Shadow,
    popup_shadow: Shadow,
    /// The widest a name draws in the chip, and in a popup row, before its
    /// ellipsis: [`NAME_MAX`] until [`Self::fit`] narrows them.
    chip_name: u32,
    popup_name: u32,
    /// The widest installed name as the chip draws it ([`Self::measure_names`]),
    /// at most [`NAME_MAX`]: the chip never reserves more.
    widest: u32,
}

impl SessionPickerPainter {
    /// A painter for `style` at `scale` (clamped to 1..=4). Allocates the
    /// shadows' tables; [`Self::paint`] does not.
    pub fn new(style: FieldStyle, scale: f32) -> Self {
        let scale = clamp_scale(scale);
        let height = px(ICON_BUTTON, scale);
        let mut chip_shadow = contact_shadow(&style, scale);
        chip_shadow.prepare(height / 2, [(height, height)]);
        let mut popup_shadow = Shadow::new(ShadowSpec {
            offset_x: 0,
            offset_y: px(POPUP_SHADOW_Y, scale) as i32,
            blur: px(POPUP_SHADOW_BLUR, scale),
            alpha: if style.dark { 89 } else { 31 },
        });
        let pad = px(PAD_COMPACT, scale);
        popup_shadow.prepare(
            px(RADIUS, scale) + pad / 2,
            [(px(ROW, scale), px(ROW, scale))],
        );
        let name = px(NAME_MAX, scale);
        Self {
            style,
            scale,
            chip_shadow,
            popup_shadow,
            chip_name: name,
            popup_name: name,
            widest: name,
        }
    }

    /// Narrows the names so the chip's damage (box, ring and shadow) is at
    /// most `chip` device px wide and the popup's at most `popup`: a
    /// screen too narrow for a whole name ellipsizes it, and at the very
    /// least the chip keeps its chevron. Never wider than [`NAME_MAX`].
    pub fn fit(&mut self, chip: u32, popup: u32) {
        let most = self.px(NAME_MAX);
        self.chip_name = most;
        // Away from the canvas's edge, so the shadow counts on both sides.
        let chip_fixed = self.chip_damage(1 << 20, 1 << 20).width - self.chip_name;
        self.chip_name = chip.saturating_sub(chip_fixed).min(most);
        let shadow = self.popup_shadow.pad();
        let popup_fixed = 2 * self.px(PAD_COMPACT)
            + 2 * self.px(ROW_PAD)
            + self.px(CHECK_GAP)
            + self.px(CHECK)
            + shadow.left
            + shadow.right;
        self.popup_name = popup.saturating_sub(popup_fixed).min(most);
        // The popup is at least as wide as the chip, with its own shadow.
        let chip_box = self.px(PAD_LEFT) + self.px(GAP) + self.px(CHEVRON) + self.px(PAD_RIGHT);
        let under_popup = popup.saturating_sub(shadow.left + shadow.right + chip_box);
        self.chip_name = self.chip_name.min(under_popup).min(self.widest);
    }

    /// Measures `picker`'s names in the chip's own type, so the chip is
    /// only as wide as its widest name needs ([`Self::fit`] keeps to it).
    /// Allocates nothing.
    pub fn measure_names(&mut self, text: &Text, picker: &SessionPicker) {
        let run = self.label_run();
        let widest = picker
            .names()
            .iter()
            .map(|name| text.measure_run(None, name, run))
            .max()
            .unwrap_or_else(|| text.measure_run(None, NO_SESSIONS, run));
        self.widest = widest.min(self.px(NAME_MAX));
        self.chip_name = self.chip_name.min(self.widest);
    }

    /// The chip's box with no room for a name: its pads and chevron.
    pub fn chip_width_least(&self) -> u32 {
        self.px(PAD_LEFT) + self.px(GAP) + self.px(CHEVRON) + self.px(PAD_RIGHT)
    }

    /// The chip's box at its widest, its name as long as [`Self::fit`]
    /// lets it be: device px.
    pub fn chip_width_widest(&self) -> u32 {
        self.px(PAD_LEFT) + self.chip_name + self.px(GAP) + self.px(CHEVRON) + self.px(PAD_RIGHT)
    }

    pub fn style(&self) -> &FieldStyle {
        &self.style
    }

    fn px(&self, n: u32) -> u32 {
        px(n, self.scale)
    }

    fn label_run(&self) -> Run {
        Run::new(self.px(LABEL) as f32).with_face(Face::weight(CONTROL_WEIGHT))
    }

    fn row_run(&self) -> Run {
        Run::new(self.px(ROW_TEXT) as f32).with_face(Face::weight(ROW_WEIGHT))
    }

    fn label(picker: &SessionPicker) -> &str {
        picker.current_name().unwrap_or(NO_SESSIONS)
    }

    /// The chip's box, in device pixels: `(width, height)`. `(0, 0)` for
    /// one session (nothing drawn).
    pub fn chip_size(&self, text: &Text, picker: &SessionPicker) -> (u32, u32) {
        if !picker.is_shown() {
            return (0, 0);
        }
        let name = text
            .measure_run(None, Self::label(picker), self.label_run())
            .min(self.chip_name);
        let chevron = if picker.is_live() {
            self.px(GAP) + self.px(CHEVRON)
        } else {
            0
        };
        let height = self.px(ICON_BUTTON);
        let width = (self.px(PAD_LEFT) + name + chevron + self.px(PAD_RIGHT)).max(height);
        (width, height)
    }

    /// What a change to the chip repaints with its top-left at `(x, y)`
    /// (another session current, focus): every width its names can take,
    /// with the ring and the shadow.
    pub fn chip_damage(&self, x: u32, y: u32) -> Rect {
        let width = self.px(PAD_LEFT)
            + self.chip_name
            + self.px(GAP)
            + self.px(CHEVRON)
            + self.px(PAD_RIGHT);
        let rect = Rect {
            x,
            y,
            width,
            height: self.px(ICON_BUTTON),
        };
        grown(rect, reach(self.scale))
    }

    /// The width of row `index` as the lab sizes it to its content.
    fn row_width(&self, text: &Text, picker: &SessionPicker, index: usize) -> u32 {
        let Some(name) = picker.names().get(index) else {
            return 0;
        };
        let name = text
            .measure_run(None, name, self.row_run())
            .min(self.popup_name);
        let check = if index == picker.current() {
            self.px(CHECK_GAP) + self.px(CHECK)
        } else {
            0
        };
        2 * self.px(ROW_PAD) + name + check
    }

    /// How many rows an open popup can show with `space` device px between
    /// the chip and the screen's edge it opens toward: its gap, pads and
    /// shadow taken out first. At least one.
    pub fn popup_rows_within(&self, space: u32) -> usize {
        let fixed = self.px(POPUP_GAP) + 2 * self.px(PAD_COMPACT) + self.popup_shadow.pad().top;
        let gap = self.px(ROW_GAP);
        let step = self.px(ROW) + gap;
        ((space.saturating_sub(fixed) + gap) / step.max(1)).max(1) as usize
    }

    /// The open popup's panel for a chip at `(x, y)`.
    pub fn popup_rect(
        &self,
        text: &Text,
        picker: &SessionPicker,
        placement: PopupPlacement,
        x: u32,
        y: u32,
    ) -> Rect {
        let (chip_w, chip_h) = self.chip_size(text, picker);
        let pad = self.px(PAD_COMPACT);
        let n = picker.rows_shown() as u32;
        let rows = (0..picker.names().len())
            .map(|i| self.row_width(text, picker, i))
            .max()
            .unwrap_or(0);
        let width = (rows + 2 * pad).max(chip_w);
        let height = 2 * pad + n * self.px(ROW) + n.saturating_sub(1) * self.px(ROW_GAP);
        let gap = self.px(POPUP_GAP);
        let top = if placement.up {
            y.saturating_sub(gap + height)
        } else {
            y.saturating_add(chip_h + gap)
        };
        let left = if placement.align_right {
            x.saturating_add(chip_w).saturating_sub(width)
        } else {
            x
        };
        Rect {
            x: left,
            y: top,
            width,
            height,
        }
    }

    /// What opening, closing or moving in the popup repaints: its panel
    /// and shadow.
    pub fn popup_damage(
        &self,
        text: &Text,
        picker: &SessionPicker,
        placement: PopupPlacement,
        x: u32,
        y: u32,
    ) -> Rect {
        let rect = self.popup_rect(text, picker, placement, x, y);
        let pad = self.popup_shadow.pad();
        grown(rect, (pad.left, pad.top, pad.right, pad.bottom))
    }

    fn row_rect(&self, popup: Rect, index: usize) -> Rect {
        let pad = self.px(PAD_COMPACT);
        let step = self.px(ROW) + self.px(ROW_GAP);
        Rect {
            x: popup.x.saturating_add(pad),
            y: popup
                .y
                .saturating_add(pad)
                .saturating_add((index as u32).saturating_mul(step)),
            width: popup.width.saturating_sub(2 * pad),
            height: self.px(ROW),
        }
    }

    /// The session under `(at_x, at_y)` in the open popup of a chip at
    /// `(x, y)`: a pointer's hover and click.
    pub fn entry_at(
        &self,
        text: &Text,
        picker: &SessionPicker,
        placement: PopupPlacement,
        (x, y): (u32, u32),
        (at_x, at_y): (u32, u32),
    ) -> Option<usize> {
        if !picker.is_open() {
            return None;
        }
        let popup = self.popup_rect(text, picker, placement, x, y);
        let range = picker.rows_range();
        let first = range.start;
        range.into_iter().find(|&i| {
            let r = self.row_rect(popup, i - first);
            (r.x..r.x.saturating_add(r.width)).contains(&at_x)
                && (r.y..r.y.saturating_add(r.height)).contains(&at_y)
        })
    }

    /// Draws `picker` with its chip's top-left at `(x, y)`, and its popup
    /// when open, over what the canvas holds. Nothing for one session.
    /// Clipped to the canvas; allocates nothing once the names' glyphs
    /// are cached.
    pub fn paint(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        picker: &SessionPicker,
        view: &SessionPickerView,
        x: u32,
        y: u32,
    ) {
        if !picker.is_shown() || x >= canvas.width() || y >= canvas.height() {
            return;
        }
        self.paint_chip(canvas, text, picker, view, x, y);
        if picker.is_open() {
            self.paint_popup(canvas, text, picker, view.placement, x, y);
        }
    }

    fn paint_chip(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        picker: &SessionPicker,
        view: &SessionPickerView,
        x: u32,
        y: u32,
    ) {
        let s = &self.style;
        let (width, height) = self.chip_size(text, picker);
        let rect = Rect {
            x,
            y,
            width,
            height,
        };
        let radius = height / 2;
        self.chip_shadow.paint(canvas, rect, radius, shadow_ink(s));
        canvas.fill_rounded_gradient(rect, radius, s.surface, s.surface, control_alpha(s));
        let line = self.px(1).max(1);
        canvas.stroke_rounded(rect, radius, line, s.foreground, hairline_alpha(s));
        if s.dark && !s.high_contrast {
            canvas.edge_light(rect, radius, WHITE, StateColors::HIGHLIGHT);
        }
        let run = self.label_run();
        let left = x + self.px(PAD_LEFT);
        let room = self.chip_name;
        let name = Self::label(picker);
        let mut buf = [0u8; MAX_TEXT];
        let shown = match cut_run(text, name, run, room, &mut buf) {
            Cut::Fits => name,
            Cut::Blank => "",
            Cut::Shown(cut) => cut,
        };
        let baseline = i64::from(y) + text.metrics(run.em).baseline(height);
        text.draw_run(
            canvas,
            None,
            shown,
            run,
            i64::from(left),
            baseline,
            s.foreground,
            Span {
                x: left,
                width: room,
            },
        );
        if picker.is_live() {
            let chevron = self.px(CHEVRON);
            let cx = x + width - self.px(PAD_RIGHT) - chevron;
            let cy = y + (height - chevron.min(height)) / 2;
            draw_icon(
                canvas,
                AuthIcon::Chevron,
                cx as f32,
                cy as f32,
                chevron as f32,
                CHEVRON_STROKE * self.scale,
                s.foreground,
                255,
            );
        }
        if view.focus_visible {
            let ring = FocusRing {
                tone: s.accent,
                gap: s.surface,
                gap_alpha: 255,
            };
            ring.paint(canvas, rect, radius, s, self.scale);
        }
    }

    fn paint_popup(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        picker: &SessionPicker,
        placement: PopupPlacement,
        x: u32,
        y: u32,
    ) {
        let s = &self.style;
        let popup = self.popup_rect(text, picker, placement, x, y);
        if popup.x >= canvas.width() || popup.y >= canvas.height() {
            return;
        }
        let pad = self.px(PAD_COMPACT);
        let radius = self.px(RADIUS) + pad / 2;
        let ink = if s.dark { BLACK } else { s.foreground };
        self.popup_shadow.paint(canvas, popup, radius, ink);
        let alpha = if s.high_contrast {
            POPUP_ALPHA_HIGH_CONTRAST
        } else {
            POPUP_ALPHA
        };
        canvas.fill_rounded_gradient(popup, radius, s.surface, s.surface, alpha);
        let line = self.px(1).max(1);
        canvas.stroke_rounded(popup, radius, line, s.foreground, hairline_alpha(s));
        if s.dark && !s.high_contrast {
            canvas.edge_light(popup, radius, WHITE, StateColors::HIGHLIGHT);
        }
        let run = self.row_run();
        let check = self.px(CHECK);
        let range = picker.rows_range();
        let first = range.start;
        for (i, name) in picker
            .names()
            .iter()
            .enumerate()
            .take(range.end)
            .skip(first)
        {
            let row = self.row_rect(popup, i - first);
            if row.y >= canvas.height() {
                break;
            }
            let current = i == picker.current();
            let fill = if current {
                Some(s.surface.mix(s.foreground, StateColors::SELECTED))
            } else if i == picker.cursor() {
                Some(s.surface.mix(s.foreground, StateColors::HOVER))
            } else {
                None
            };
            if let Some(fill) = fill {
                canvas.fill_rounded_gradient(row, self.px(ROW_RADIUS), fill, fill, 255);
            }
            let left = row.x + self.px(ROW_PAD);
            let right = row.x + row.width.saturating_sub(self.px(ROW_PAD));
            let end = if current {
                right.saturating_sub(check + self.px(CHECK_GAP))
            } else {
                right
            };
            let room = end.saturating_sub(left);
            let mut buf = [0u8; MAX_TEXT];
            let shown = match cut_run(text, name, run, room, &mut buf) {
                Cut::Fits => name.as_str(),
                Cut::Blank => "",
                Cut::Shown(cut) => cut,
            };
            let baseline = i64::from(row.y) + text.metrics(run.em).baseline(row.height);
            text.draw_run(
                canvas,
                None,
                shown,
                run,
                i64::from(left),
                baseline,
                s.foreground,
                Span {
                    x: left,
                    width: room,
                },
            );
            if current {
                let cx = right.saturating_sub(check);
                let cy = row.y + row.height.saturating_sub(check) / 2;
                draw_icon(
                    canvas,
                    AuthIcon::Check,
                    cx as f32,
                    cy as f32,
                    check as f32,
                    CHECK_STROKE * self.scale,
                    s.accent,
                    255,
                );
            }
        }
    }
}
