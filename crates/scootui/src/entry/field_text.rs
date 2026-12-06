//! The password field's text past its placeholder: the layout chip's
//! label, an echoed (visible) prompt, the prompt's label above the field
//! and the row under it ("Caps Lock is on", the layout hint). The lab's
//! `LayoutChip`, `PasswordField`'s echo and label, and its `MessageLine`s
//! for those two lines; the row's other lines (a failure, the busy text,
//! a lockout) are the caller's.
//!
//! Every string is the caller's or a constant, laid out in stack buffers:
//! nothing here allocates once the glyphs are cached.

use super::field::{FieldGeometry, FieldStyle, FieldView};
use super::line::Entry;
use crate::class::MAX_TEXT;
use crate::color::Color;
use crate::ellipsis::{Cut, cut_run};
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::{
    CARET, CHIP_WEIGHT, ECHO_SIZE, ECHO_SIZE_COMPACT, INFO_WEIGHT, LABEL_LINE, LABEL_SIZE,
    LABEL_WEIGHT, LAYOUT_CHIP, MESSAGE_LINE, MESSAGE_SIZE, MESSAGE_WEIGHT,
};
use crate::text::{Digits, Face, Run, Text};
use crate::theme::StateColors;

/// The warning the row shows while Caps Lock is on.
pub(super) const CAPS_LINE: &str = "Caps Lock is on";
/// The chip label's letter spacing, in ems.
const CHIP_TRACKING: f32 = 0.04;
/// An echoed prompt's letter spacing, in ems.
const ECHO_TRACKING: f32 = 0.02;

/// The layout chip with its right edge at `right` (and never left of
/// `left`, where the dots end), centered on `cy`: the short code
/// uppercased and semibold in `foreground` on a hover step of ink over
/// the field's `fill`.
pub(super) fn paint_chip(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    (g, s): (&FieldGeometry, &FieldStyle),
    code: &str,
    fill: Color,
    (left, right): (u32, u32),
    cy: i64,
) {
    let mut buf = [0u8; 12];
    let label = chip_label(code, &mut buf);
    if label.is_empty() {
        return;
    }
    let em = g.px(11) as f32;
    let run = Run::new(em)
        .with_face(Face::weight(CHIP_WEIGHT))
        .with_digits(Digits::Tabular);
    let tracking = em * CHIP_TRACKING;
    let h = g.px(LAYOUT_CHIP);
    let pad = g.px(7);
    let inked = text.measure_run(None, label, run) as f32 + Text::tracking_extra(label, tracking);
    let wide = (inked.ceil() as u32).saturating_add(2 * pad);
    let x = right.saturating_sub(wide).max(left);
    let width = right.saturating_sub(x);
    if width == 0 {
        return;
    }
    let y = (cy - i64::from(h / 2)).max(0) as u32;
    let chip = fill.mix(s.foreground, StateColors::HOVER);
    canvas.fill_rounded_gradient(
        Rect {
            x,
            y,
            width,
            height: h,
        },
        h / 2,
        chip,
        chip,
        255,
    );
    let baseline = i64::from(y) + text.metrics(em).baseline(h);
    text.draw_run_tracked(
        canvas,
        None,
        label,
        (run, tracking),
        i64::from(x + pad),
        baseline,
        s.foreground,
        Span { x, width },
    );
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

/// An echoed prompt's `entry` in the field whose top-left (lifted and
/// shaken) is `(fx, fy)`: its text in `foreground` (`background` on the
/// accent when selected), tabular, one line, the newest end in view.
/// Returns where the caret goes, when `caret` and it is in view: just
/// after the text at the end, else centered on the character boundary.
/// Past the room the newest end stays in view, so a caret in the start
/// that scrolled out is not shown.
pub(super) fn paint_echo(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    (g, s): (&FieldGeometry, &FieldStyle),
    entry: &Entry,
    (compact, caret, selected): (bool, bool, bool),
    (fx, fy): (u32, u32),
) -> Option<u32> {
    let em = g.px(if compact {
        ECHO_SIZE_COMPACT
    } else {
        ECHO_SIZE
    }) as f32;
    let run = Run::new(em).with_digits(Digits::Tabular);
    let tracking = em * ECHO_TRACKING;
    let line = entry.text();
    let width = |text: &Text, part: &str| {
        text.measure_run(None, part, run) as f32 + Text::tracking_extra(part, tracking)
    };
    let full = width(text, line);
    let at = entry.caret().min(line.len());
    let at_end = at >= line.len();
    let (gap, caret_w) = (g.px(3), g.px(CARET));
    let room = g.right.saturating_sub(g.lead);
    // The caret at the end sits after the text, so the text gives it room.
    let text_room = if caret && at_end {
        room.saturating_sub(gap + caret_w)
    } else {
        room
    };
    let room_f = text_room as f32;
    // Past the room, the start scrolls out of view.
    let start = if full <= room_f { 0.0 } else { room_f - full };
    let left = fx + g.lead;
    let cy = i64::from(fy) + i64::from(g.height / 2);
    let metrics = text.metrics(em);
    if selected {
        let h = (metrics.ascent - metrics.descent).ceil().max(1.0) as u32;
        let from = start.max(0.0);
        let to = (start + full).min(room_f);
        let sel = Rect {
            x: left + from as u32,
            y: (cy - i64::from(h / 2)).max(0) as u32,
            width: (to - from).ceil().max(0.0) as u32,
            height: h,
        };
        canvas.fill_rounded_gradient(sel, g.px(4), s.accent, s.accent, 255);
    }
    let ink = if selected { s.background } else { s.foreground };
    let baseline = i64::from(fy) + metrics.baseline(g.height);
    text.draw_run_tracked(
        canvas,
        None,
        line,
        (run, tracking),
        (left as f32 + start).round() as i64,
        baseline,
        ink,
        Span {
            x: left,
            width: text_room,
        },
    );
    if !caret {
        return None;
    }
    if at_end {
        let end = (start + full).clamp(0.0, room_f);
        return Some(left + end.round() as u32 + gap);
    }
    // Centered on the boundary, while the boundary is in view.
    let boundary = start + width(text, line.get(..at).unwrap_or(""));
    let x = (boundary - caret_w as f32 / 2.0).round() as i64;
    ((0.0..=room_f).contains(&boundary)).then(|| (i64::from(left) + x).max(0) as u32)
}

/// PAM's prompt as a label above the field resting at `at`, in
/// `foreground` at the label's weight, cut with an ellipsis to the
/// field's width.
pub(super) fn paint_label(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    g: &FieldGeometry,
    color: Color,
    label: &str,
    (x, y): (u32, u32),
) {
    let band = g.label_rect(x, y);
    let run = Run::new(g.px(LABEL_SIZE) as f32).with_face(Face::weight(LABEL_WEIGHT));
    paint_line(
        canvas,
        text,
        g,
        (label, run),
        color,
        (x, band.y, g.px(LABEL_LINE)),
    );
}

/// The row under the field resting at `at`: "Caps Lock is on" when
/// `caps`, then the layout hint when `hint` and the view names a layout
/// ("Layout: English (US) · Alt+Shift to switch"), each one line of
/// `foreground` cut with an ellipsis to the field's width.
pub(super) fn paint_row(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    g: &FieldGeometry,
    view: &FieldView<'_>,
    (caps, hint): (bool, bool),
    color: Color,
    (x, y): (u32, u32),
) {
    let em = g.px(MESSAGE_SIZE) as f32;
    let line = g.px(MESSAGE_LINE);
    let mut top = g.own_row_top(y);
    if caps {
        let run = Run::new(em).with_face(Face::weight(MESSAGE_WEIGHT));
        paint_line(canvas, text, g, (CAPS_LINE, run), color, (x, top, line));
        top = top.saturating_add(line);
    }
    let Some(name) = view.layout_name.filter(|_| hint) else {
        return;
    };
    let mut buf = [0u8; MAX_TEXT];
    let parts: [&str; 5] = match view.layout_switch {
        Some(keys) => ["Layout: ", name, " · ", keys, " to switch"],
        None => ["Layout: ", name, "", "", ""],
    };
    let hint = join(&parts, &mut buf);
    let run = Run::new(em).with_face(Face::weight(INFO_WEIGHT));
    paint_line(canvas, text, g, (hint, run), color, (x, top, line));
}

/// One line of `words` set as `run` in the band `line` tall at `top`,
/// from `x`, cut to the field's width; nothing outside the band.
fn paint_line(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    g: &FieldGeometry,
    (words, run): (&str, Run),
    color: Color,
    (x, top, line): (u32, u32, u32),
) {
    let mut buf = [0u8; MAX_TEXT];
    let shown = match cut_run(text, words, run, g.width, &mut buf) {
        Cut::Fits => words,
        Cut::Blank => return,
        Cut::Shown(cut) => cut,
    };
    let mut band = canvas.window(top, line);
    if band.height() == 0 {
        return;
    }
    let baseline = text.metrics(run.em).baseline(line);
    let clip = Span { x, width: g.width };
    text.draw_run(
        &mut band,
        None,
        shown,
        run,
        i64::from(x),
        baseline,
        color,
        clip,
    );
}

/// `parts` one after another in `buf`, as many whole characters as fit.
pub(super) fn join<'b>(parts: &[&str], buf: &'b mut [u8; MAX_TEXT]) -> &'b str {
    let mut len = 0;
    'parts: for part in parts {
        for c in part.chars() {
            let n = c.len_utf8();
            let Some(dst) = buf.get_mut(len..len + n) else {
                break 'parts;
            };
            c.encode_utf8(dst);
            len += n;
        }
    }
    // Whole characters were written, so the prefix is valid UTF-8.
    core::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
}
