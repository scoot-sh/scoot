//! Painting the two regions into an output's scene buffer, to the visual
//! spec (`https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234`): the clock (kicker or date, and the
//! time) and the user stack (avatar, name, the password field and the
//! message row). Pure over pixels (no Wayland), so every state is a unit
//! test; nothing here allocates (every line is written into a stack
//! buffer, every shape is a signed-distance blend over its own box).
//!
//! Text is optional: with no usable font the screen still draws the
//! backdrop, the avatar disc, the field, its dots and caret, so a missing
//! font is never a reason not to lock.
//!
//! Where the spec asks for what scootui cannot draw yet, the nearest
//! thing is drawn and the gap is listed in the lab's fidelity list: the
//! light clock weight (Regular), 600 (Bold) and 500 (Medium where the
//! family has it), the spinner (the "Unlocking…" line alone) and the
//! failure shake (none).

use std::io::Write as _;

use scootui::color::Color;
use scootui::paint::{Canvas, Span};
use scootui::text::{Digits, Face, Run, Text};

use crate::auth::policy::{Progress, UiState};
use crate::bake::{COLON_ALPHA, over};
use crate::clock::ClockText;
use crate::layout::{Align, Card, Layout, Line, Rect};
use crate::look::Look;

#[cfg(test)]
mod tests;

/// Medium: the date, the message row's warnings and Caps Lock. The font
/// loads a face for it ([`crate::lock`]); a family without one draws the
/// nearest.
pub(crate) const MEDIUM: u16 = 500;
const MEDIUM_FACE: Face = Face::weight(MEDIUM);

/// The field's fill alpha (`FROSTED.tint`), and at rest 40 % of it.
const FIELD_ALPHA: f32 = 204.0 / 255.0;
const REST_ALPHA: f32 = FIELD_ALPHA * 0.4;
/// The hairline and the avatar ring: `foreground` at 26/255.
const HAIRLINE: f32 = 26.0 / 255.0;
/// The lit top edge on dark looks: white at 15/255.
const HIGHLIGHT: f32 = 15.0 / 255.0;
const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};
const BLACK: Color = Color { r: 0, g: 0, b: 0 };

/// What the card shows this frame.
#[derive(Debug, Clone, Copy)]
pub struct CardContent<'a> {
    /// The user's display name.
    pub name: &'a str,
    /// Characters to draw dots for (typed, or held while checking). Never
    /// the text.
    pub typed: usize,
    pub state: UiState,
    /// The authenticator's message (PAM's text, sanitized), if any.
    pub message: Option<&'a str>,
    pub caps_lock: bool,
    /// The active layout's short name, when the keymap has several.
    pub layout: Option<&'a str>,
}

/// Colors resolved once per bake: the clock's colon is `foreground` at
/// 70 % mixed over the backdrop's average under the clock, so it reads as
/// translucent without a per-glyph alpha. The kicker is full `foreground`,
/// as the auth kit's clock draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inks {
    pub colon: Color,
    pub kicker: Color,
    /// The look is dark (lit top edge, shadow color).
    pub dark: bool,
}

impl Inks {
    pub fn new(look: &Look, average: Color, dark: bool) -> Self {
        Self {
            colon: over(average, look.foreground, COLON_ALPHA),
            kicker: look.foreground,
            dark,
        }
    }
}

/// Restore `rect` from `under` (the pristine backdrop of `under_rect`)
/// into `scene` (`width` px wide): what a region repaint starts from.
pub fn restore(scene: &mut [u8], width: u32, under: &[u8], under_rect: Rect, rect: Rect) {
    let rect = intersect(rect, under_rect);
    if rect.is_empty() {
        return;
    }
    let stride = width as usize * 4;
    let under_stride = under_rect.w as usize * 4;
    let run = rect.w as usize * 4;
    for y in rect.y..rect.bottom() {
        let dst = y as usize * stride + rect.x as usize * 4;
        let src = (y - under_rect.y) as usize * under_stride + (rect.x - under_rect.x) as usize * 4;
        if let (Some(d), Some(s)) = (scene.get_mut(dst..dst + run), under.get(src..src + run)) {
            d.copy_from_slice(s);
        }
    }
}

/// Copy `under_rect` of `scene` into `under`: the pristine backdrop,
/// taken before anything is painted over it.
pub fn capture(scene: &[u8], width: u32, under: &mut [u8], under_rect: Rect) {
    let stride = width as usize * 4;
    let run = under_rect.w as usize * 4;
    for row in 0..under_rect.h as usize {
        let src = (under_rect.y as usize + row) * stride + under_rect.x as usize * 4;
        let dst = row * run;
        if let (Some(s), Some(d)) = (scene.get(src..src + run), under.get_mut(dst..dst + run)) {
            d.copy_from_slice(s);
        }
    }
}

/// The average color of `rect` in a `width`-wide scene (sampled every 8
/// px): what the translucent inks are mixed over.
pub fn average(scene: &[u8], width: u32, rect: Rect) -> Option<Color> {
    let stride = width as usize * 4;
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    let mut y = rect.y;
    while y < rect.bottom() {
        let mut x = rect.x;
        while x < rect.right() {
            let at = y as usize * stride + x as usize * 4;
            if let Some(px) = scene.get(at..at + 4) {
                b += u64::from(px[0]);
                g += u64::from(px[1]);
                r += u64::from(px[2]);
                n += 1;
            }
            x = x.saturating_add(8);
        }
        y = y.saturating_add(8);
    }
    (n > 0).then(|| Color {
        r: (r / n) as u8,
        g: (g / n) as u8,
        b: (b / n) as u8,
    })
}

/// The overlap of two boxes (empty when they do not meet).
pub fn intersect(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = a.right().min(b.right());
    let bottom = a.bottom().min(b.bottom());
    if right <= x || bottom <= y {
        return Rect::default();
    }
    Rect {
        x,
        y,
        w: right - x,
        h: bottom - y,
    }
}

fn full(canvas: &Canvas<'_>) -> Span {
    Span {
        x: 0,
        width: canvas.width(),
    }
}

/// Where a run `width` px wide starts in `line`.
fn start_x(line: Line, width: u32) -> u32 {
    match line.align {
        Align::Start => line.rect.x,
        Align::End => line.rect.right().saturating_sub(width),
        Align::Center => line.rect.x + line.rect.w.saturating_sub(width) / 2,
    }
}

fn baseline(text: &Text, line: Line) -> i64 {
    i64::from(line.rect.y) + text.metrics(line.em).baseline(line.rect.h)
}

/// Draw `s` with its pen at `x` on the absolute `baseline`, clipped to
/// `rect` on both axes: the canvas is narrowed to `rect`'s rows and the
/// glyphs to its columns, so no glyph (a descender, an overlong line)
/// ever lands outside the box the repaint restores.
#[allow(clippy::too_many_arguments)]
fn draw_clipped(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    rect: Rect,
    s: &str,
    (run, tracking): (Run, f32),
    x: i64,
    baseline: i64,
    color: Color,
) {
    if rect.is_empty() || s.is_empty() {
        return;
    }
    let clip = Span {
        x: rect.x,
        width: rect.w,
    };
    let mut window = canvas.window(rect.y, rect.h);
    let baseline = baseline - i64::from(rect.y);
    if tracking == 0.0 {
        text.draw_run(&mut window, None, s, run, x, baseline, color, clip);
    } else {
        text.draw_tracked(
            &mut window,
            None,
            s,
            (run.em, run.face, tracking),
            x,
            baseline,
            color,
            clip,
        );
    }
}

/// The width `s` takes in `face` at `em` with `tracking`.
fn width_of(text: &Text, s: &str, em: f32, face: Face, tracking: f32) -> u32 {
    let w = text.measure_face(None, s, em, face) as f32 + Text::tracking_extra(s, tracking);
    w.max(0.0).round() as u32
}

/// Draw `s` in `face` with `tracking` (device px per character) in
/// `line`, aligned as the line says, on one line: cut with an ellipsis
/// when it does not fit, and clipped to the line's box either way.
fn draw_line(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    line: Line,
    s: &str,
    face: Face,
    tracking: f32,
    color: Color,
) {
    if line.rect.is_empty() || s.is_empty() {
        return;
    }
    let full_w = width_of(text, s, line.em, face, tracking);
    let (shown, ellipsis) = if full_w <= line.rect.w {
        (s, false)
    } else {
        let room = line.rect.w as f32 - text.advance_face(ELLIPSIS, line.em, face) - tracking;
        (
            &s[..fit_prefix(text, s, line.em, face, tracking, room)],
            true,
        )
    };
    let shown_w = width_of(text, shown, line.em, face, tracking);
    let dots_w = if ellipsis {
        width_of(text, "…", line.em, face, tracking)
    } else {
        0
    };
    let x = start_x(line, shown_w + dots_w);
    let base = baseline(text, line);
    let run = Run::new(line.em).with_face(face);
    draw_clipped(
        canvas,
        text,
        line.rect,
        shown,
        (run, tracking),
        i64::from(x),
        base,
        color,
    );
    if ellipsis {
        draw_clipped(
            canvas,
            text,
            line.rect,
            "…",
            (run, tracking),
            i64::from(x + shown_w),
            base,
            color,
        );
    }
}

const ELLIPSIS: char = '…';

/// A combining mark: never separated from the character before it (the
/// grapheme rule this text needs, without a Unicode segmentation table:
/// the combining blocks).
fn is_combining(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'..='\u{036f}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{200d}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{fe20}'..='\u{fe2f}'
    )
}

/// The byte length of the longest prefix of `s` that fits `room` px, cut
/// between characters and never before a combining mark.
fn fit_prefix(text: &Text, s: &str, em: f32, face: Face, tracking: f32, room: f32) -> usize {
    let mut width = 0.0;
    let mut cut = 0;
    for (at, c) in s.char_indices() {
        if !is_combining(c) {
            cut = at;
        }
        width += text.advance_face(c, em, face) + tracking;
        if width > room {
            return cut;
        }
    }
    s.len()
}

/// Where `s` breaks into two lines of `room` px: the first line's end,
/// and where the second starts. At the last space that fits; a word
/// longer than the line breaks between characters. `None`: it fits on
/// one line.
pub fn wrap_point(text: &Text, s: &str, em: f32, face: Face, room: f32) -> Option<(usize, usize)> {
    let mut width = 0.0;
    let mut char_cut = 0;
    let mut space: Option<usize> = None;
    for (at, c) in s.char_indices() {
        if !is_combining(c) {
            char_cut = at;
        }
        if c == ' ' && at > 0 {
            space = Some(at);
        }
        width += text.advance_face(c, em, face);
        if width > room {
            return Some(match space {
                Some(at) => (at, at + 1),
                // At least one character on the first line.
                None if char_cut == 0 => {
                    let next = s.chars().next().map_or(s.len(), char::len_utf8);
                    (next, next)
                }
                None => (char_cut, char_cut),
            });
        }
    }
    None
}

/// Draw `s` wrapped into the two lines of `rect` (each `line_h` tall),
/// the second ending in an ellipsis when the rest does not fit.
fn draw_wrapped(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    message: Line,
    s: &str,
    face: Face,
    color: Color,
) {
    let rect = message.rect;
    if rect.is_empty() || s.is_empty() {
        return;
    }
    let half = rect.h / 2;
    let first = Line {
        rect: Rect { h: half, ..rect },
        ..message
    };
    let second = Line {
        rect: Rect {
            y: rect.y + half,
            h: rect.h - half,
            ..rect
        },
        ..message
    };
    match wrap_point(text, s, message.em, face, rect.w as f32) {
        None => draw_line(canvas, text, first, s, face, 0.0, color),
        Some((end, next)) => {
            draw_line(canvas, text, first, &s[..end], face, 0.0, color);
            let rest = s[next.min(s.len())..].trim_start();
            draw_line(canvas, text, second, rest, face, 0.0, color);
        }
    }
}

/// Paint the clock: the kicker (capitals, tracked) above the time, or the
/// date under it; the time in tabular figures with the colon set by hand,
/// raised and tightened, in its own lighter ink.
pub fn paint_clock(
    canvas: &mut Canvas<'_>,
    text: Option<&mut Text>,
    look: &Look,
    layout: &Layout,
    clock: &ClockText,
    inks: Inks,
) {
    let Some(text) = text else {
        return;
    };
    if layout.kicker {
        let mut upper = [0u8; 48];
        let date = ascii_upper(clock.date(), &mut upper);
        let tracking = layout.date.em * 0.08;
        draw_line(
            canvas,
            text,
            layout.date,
            date,
            Face::BOLD,
            tracking,
            inks.kicker,
        );
    } else {
        draw_line(
            canvas,
            text,
            layout.date,
            clock.date(),
            MEDIUM_FACE,
            0.0,
            look.foreground,
        );
    }
    paint_time(canvas, text, look, layout.time, clock.time(), inks);
}

/// The time's face: the body weight at the display optical size (Inter
/// Display), or the text face when the font has no display face.
const TIME_FACE: Face = Face::BODY.with_display(true);

/// The time's run at `em`: [`TIME_FACE`], tabular digits. What the layout
/// measures the clock's ink with, too.
pub fn time_run(em: f32) -> Run {
    Run::new(em)
        .with_face(TIME_FACE)
        .with_digits(Digits::Tabular)
}

fn paint_time(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    look: &Look,
    line: Line,
    time: &str,
    inks: Inks,
) {
    if line.rect.is_empty() {
        return;
    }
    let Some((hours, minutes)) = time.split_once(':') else {
        draw_line(canvas, text, line, time, TIME_FACE, 0.0, look.foreground);
        return;
    };
    let run = time_run(line.em);
    let em = line.em;
    let tight = (em * 0.04).round() as i64;
    let w_hours = i64::from(text.measure_run(None, hours, run));
    let w_colon = i64::from(text.measure_run(None, ":", run));
    let w_minutes = i64::from(text.measure_run(None, minutes, run));
    let total = (w_hours + w_colon + w_minutes - 2 * tight).max(0) as u32;
    let x = i64::from(start_x(line, total));
    let base = baseline(text, line);
    let r = line.rect;
    draw_clipped(canvas, text, r, hours, (run, 0.0), x, base, look.foreground);
    let colon_x = x + w_hours - tight;
    let raise = (em * 0.05).round() as i64;
    draw_clipped(
        canvas,
        text,
        r,
        ":",
        (run, 0.0),
        colon_x,
        base - raise,
        inks.colon,
    );
    draw_clipped(
        canvas,
        text,
        r,
        minutes,
        (run, 0.0),
        colon_x + w_colon - tight,
        base,
        look.foreground,
    );
}

/// `s` in ASCII capitals, in `buf` (cut at a character boundary if it
/// does not fit).
fn ascii_upper<'b>(s: &str, buf: &'b mut [u8]) -> &'b str {
    let mut len = 0;
    for c in s.chars() {
        let mut tmp = [0u8; 4];
        let encoded = c.to_ascii_uppercase().encode_utf8(&mut tmp);
        let Some(slot) = buf.get_mut(len..len + encoded.len()) else {
            break;
        };
        slot.copy_from_slice(encoded.as_bytes());
        len += encoded.len();
    }
    std::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
}

/// The signed distance from `(px, py)` to a horizontal capsule filling
/// `rect` (radius half its height): negative inside.
fn capsule_distance(px: f32, py: f32, rect: Rect) -> f32 {
    let r = rect.h as f32 / 2.0;
    let left = rect.x as f32 + r;
    let right = (rect.right() as f32 - r).max(left);
    let cx = px.clamp(left, right);
    let cy = rect.y as f32 + r;
    let (dx, dy) = (px - cx, py - cy);
    (dx * dx + dy * dy).sqrt() - r
}

/// The pixel columns of row `py` whose centers lie strictly closer than
/// `inner` to the capsule `shape`'s edge (inside it for a negative
/// `inner`): `None` when the row has none. Closed form, no per-pixel
/// distance.
fn inner_span(shape: Rect, py: f32, inner: f32) -> Option<(u32, u32)> {
    let r = shape.h as f32 / 2.0;
    let k = r + inner;
    let dy = (py - (shape.y as f32 + r)).abs();
    if k <= 0.0 || dy >= k {
        return None;
    }
    let half = (k * k - dy * dy).sqrt();
    let left = shape.x as f32 + r;
    let right = (shape.right() as f32 - r).max(left);
    // Pixel x has its center at x + 0.5.
    let x0 = (left - half - 0.5).floor() as i64 + 1;
    let x1 = (right + half - 0.5).ceil() as i64;
    (x1 > x0).then(|| (x0.max(0) as u32, x1.max(0) as u32))
}

/// Blend over every pixel near the capsule `shape` (within `reach` px
/// outside it, and no closer than `inner` to its edge: rows skip that
/// span in closed form, so an edge-only pass costs its perimeter, not its
/// area), with `alpha_of(distance, y)` deciding each pixel's alpha (0 to
/// 1).
fn shade(
    canvas: &mut Canvas<'_>,
    shape: Rect,
    reach: u32,
    inner: f32,
    color: Color,
    alpha_of: impl Fn(f32, f32) -> f32,
) {
    let bounds = shape.grow(reach).clip(canvas.width(), canvas.height());
    let clip = full(canvas);
    for y in bounds.y..bounds.bottom() {
        let py = y as f32 + 0.5;
        let skip = inner_span(shape, py, inner);
        let mut x = bounds.x;
        while x < bounds.right() {
            if let Some((s0, s1)) = skip
                && x >= s0
                && x < s1
            {
                x = s1;
                continue;
            }
            let d = capsule_distance(x as f32 + 0.5, py, shape);
            let a = alpha_of(d, py).clamp(0.0, 1.0);
            if a > 0.0 {
                let coverage = (a * 255.0).round() as u8;
                canvas.blend(i64::from(x), i64::from(y), coverage, color, clip);
            }
            x += 1;
        }
    }
}

/// Inside coverage of a shape at distance `d` (antialiased edge).
fn inside(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Coverage of a band from `from` to `to` px outside the shape's edge.
fn band(d: f32, from: f32, to: f32) -> f32 {
    (d - from + 0.5).min(to - d + 0.5).clamp(0.0, 1.0)
}

/// Fill the capsule `rect` with `color` at `alpha`: the antialiased rim
/// per pixel, the interior as constant-coverage runs.
fn fill_capsule(canvas: &mut Canvas<'_>, rect: Rect, color: Color, alpha: f32) {
    const RIM: f32 = -1.0;
    shade(canvas, rect, 1, RIM, color, |d, _| inside(d) * alpha);
    let coverage = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    let clip = full(canvas);
    let rows = rect.clip(canvas.width(), canvas.height());
    for y in rows.y..rows.bottom() {
        if let Some((x0, x1)) = inner_span(rect, y as f32 + 0.5, RIM) {
            for x in x0..x1.min(canvas.width()) {
                canvas.blend(i64::from(x), i64::from(y), coverage, color, clip);
            }
        }
    }
}

/// The surface the field is frosted from: `surface` lifted half a hover
/// step (10/255) toward `foreground`.
pub fn field_fill(look: &Look) -> Color {
    look.surface.mix(look.foreground, 10)
}

/// Paint the user stack.
pub fn paint_card(
    canvas: &mut Canvas<'_>,
    mut text: Option<&mut Text>,
    look: &Look,
    card: &Card,
    content: &CardContent<'_>,
    inks: Inks,
) {
    paint_avatar(canvas, text.as_deref_mut(), look, card, content.name);
    if let Some(text) = text.as_deref_mut() {
        draw_line(
            canvas,
            text,
            card.name,
            content.name,
            Face::BOLD,
            0.0,
            look.foreground,
        );
    }
    paint_field(canvas, text.as_deref_mut(), look, card, content, inks);
    if let Some(text) = text {
        let mut buf = [0u8; 200];
        let (line, face) = message_line(&mut buf, content);
        draw_wrapped(canvas, text, card.message, line, face, look.foreground);
    }
}

fn paint_avatar(
    canvas: &mut Canvas<'_>,
    text: Option<&mut Text>,
    look: &Look,
    card: &Card,
    name: &str,
) {
    let disc = card.avatar;
    if disc.is_empty() {
        return;
    }
    fill_capsule(canvas, disc, look.accent, 1.0);
    let px = card.px as f32;
    shade(canvas, disc, card.px, -1.0, look.foreground, |d, _| {
        band(d, 0.0, px) * HAIRLINE
    });
    let Some(text) = text else {
        return;
    };
    let mut buf = [0u8; 8];
    let initials = initials(name, &mut buf);
    let line = Line {
        rect: disc,
        em: card.initial_em,
        align: Align::Center,
    };
    draw_line(
        canvas,
        text,
        line,
        initials,
        Face::BOLD,
        0.0,
        look.accent_fg,
    );
}

/// The first letter (uppercased) of each of the first two words of
/// `name`, written into `buf`.
pub fn initials<'b>(name: &str, buf: &'b mut [u8; 8]) -> &'b str {
    let mut len = 0;
    for word in name.split_whitespace().take(2) {
        let Some(c) = word.chars().find(|c| c.is_alphanumeric()) else {
            continue;
        };
        let upper = c.to_uppercase().next().unwrap_or(c);
        let mut tmp = [0u8; 4];
        let encoded = upper.encode_utf8(&mut tmp);
        let Some(slot) = buf.get_mut(len..len + encoded.len()) else {
            break;
        };
        slot.copy_from_slice(encoded.as_bytes());
        len += encoded.len();
    }
    std::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
}

/// How the field looks in a state.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FieldLook {
    alpha: f32,
    ring: Option<Color>,
    /// The halo and glow of an active ring.
    lit: bool,
    caret: bool,
}

fn field_look(look: &Look, state: UiState) -> FieldLook {
    let rest = FieldLook {
        alpha: REST_ALPHA,
        ring: None,
        lit: false,
        caret: false,
    };
    match state {
        UiState::Idle => FieldLook {
            caret: true,
            ..rest
        },
        UiState::Disabled | UiState::Lockout { .. } => rest,
        UiState::Typing => FieldLook {
            alpha: FIELD_ALPHA,
            ring: Some(look.accent),
            lit: true,
            caret: true,
        },
        UiState::Checking { .. } => FieldLook {
            alpha: FIELD_ALPHA,
            ring: Some(look.dim),
            lit: false,
            caret: false,
        },
        UiState::Failed { .. } => FieldLook {
            alpha: FIELD_ALPHA,
            ring: Some(look.urgent),
            lit: false,
            caret: true,
        },
    }
}

fn paint_field(
    canvas: &mut Canvas<'_>,
    mut text: Option<&mut Text>,
    look: &Look,
    card: &Card,
    content: &CardContent<'_>,
    inks: Inks,
) {
    let field = card.field;
    if field.is_empty() {
        return;
    }
    let style = field_look(look, content.state);
    let px = card.px as f32;
    // Contact shadow: y 2, blur 8, under the fill.
    let shadow = Rect {
        y: field.y.saturating_add(2 * card.px),
        ..field
    };
    let (shadow_color, shadow_alpha) = if inks.dark {
        (BLACK, 0.25)
    } else {
        (look.foreground, 0.08)
    };
    let blur = 8.0 * px;
    shade(
        canvas,
        shadow,
        8 * card.px,
        -blur / 2.0,
        shadow_color,
        |d, _| {
            let t = (1.0 - (d + blur / 2.0) / blur).clamp(0.0, 1.0);
            t * t * shadow_alpha * style.alpha / FIELD_ALPHA
        },
    );
    if let (Some(ring), true) = (style.ring, style.lit) {
        // Glow: `accent` at 35 %, 6 px.
        let reach = 6.0 * px;
        shade(canvas, field, 7 * card.px, 2.0 * px - 1.0, ring, |d, _| {
            if d <= 2.0 * px {
                0.0
            } else {
                let t = (1.0 - (d - 2.0 * px) / reach).clamp(0.0, 1.0);
                0.35 * t * t
            }
        });
    }
    fill_capsule(canvas, field, field_fill(look), style.alpha);
    // Hairline, then the lit top edge (dark looks).
    let mid = field.y as f32 + field.h as f32 / 2.0;
    shade(canvas, field, 1, -px - 1.0, look.foreground, |d, _| {
        band(d, -px, 0.0) * HAIRLINE
    });
    if inks.dark {
        shade(canvas, field, 1, -2.0 * px - 1.0, WHITE, |d, y| {
            if y < mid {
                band(d, -2.0 * px, -px) * HIGHLIGHT
            } else {
                0.0
            }
        });
    }
    if let Some(ring) = style.ring {
        // The ring sits on the field's edge, 2 px wide, with a 1 px halo
        // of `background` at 60 % outside it when active.
        if style.lit {
            shade(
                canvas,
                field,
                4 * card.px,
                2.0 * px - 1.0,
                look.background,
                |d, _| band(d, 2.0 * px, 3.0 * px) * 0.6,
            );
        }
        shade(canvas, field, 3 * card.px, -1.0, ring, |d, _| {
            band(d, 0.0, 2.0 * px)
        });
    }
    let inner_x = field.x.saturating_add(card.pad);
    let inner_end = field.right().saturating_sub(card.pad);
    let trailing_start = paint_trailing(canvas, text.as_deref_mut(), look, card, content);
    let room_end = trailing_start.min(inner_end);
    let cy = field.y + field.h / 2;
    let caret_x = if content.typed > 0 {
        let fits = (room_end.saturating_sub(inner_x) / card.dot_step.max(1)) as usize;
        let shown = content.typed.min(fits.max(1));
        let width = (shown as u32 - 1) * card.dot_step + card.dot;
        let x0 = match card.field_align {
            Align::Center => field.x + field.w.saturating_sub(width) / 2,
            _ => inner_x,
        };
        let top = cy.saturating_sub(card.dot / 2);
        for i in 0..shown {
            let dot = Rect {
                x: x0 + i as u32 * card.dot_step,
                y: top,
                w: card.dot,
                h: card.dot,
            };
            fill_capsule(canvas, dot, look.foreground, 1.0);
        }
        x0 + width + card.caret_gap
    } else {
        let placeholder = "Password";
        let line = Line {
            rect: Rect {
                x: inner_x,
                y: field.y,
                w: room_end.saturating_sub(inner_x),
                h: field.h,
            },
            em: card.text_em,
            align: if card.field_align == Align::Center {
                Align::Center
            } else {
                Align::Start
            },
        };
        let mut caret_x = inner_x;
        let checking = matches!(content.state, UiState::Checking { .. });
        if let Some(text) = text.as_mut()
            && !checking
        {
            draw_line(canvas, text, line, placeholder, Face::BODY, 0.0, look.dim);
            if line.align == Align::Center {
                let w = text.measure(None, placeholder, card.text_em);
                caret_x = start_x(line, w).saturating_sub(card.caret_gap);
            }
        }
        caret_x
    };
    if style.caret {
        let top = cy.saturating_sub(card.caret_h / 2);
        canvas.fill_rect(
            Span {
                x: caret_x.min(room_end),
                width: card.caret_w,
            },
            top,
            top + card.caret_h,
            look.accent,
        );
    }
}

/// The trailing slot, from the field's end: "!" (failed), the Caps Lock
/// glyph (where the state shows it) and the layout chip. Returns where
/// the slot starts (what the dots must not run into).
fn paint_trailing(
    canvas: &mut Canvas<'_>,
    mut text: Option<&mut Text>,
    look: &Look,
    card: &Card,
    content: &CardContent<'_>,
) -> u32 {
    let field = card.field;
    let mut end = field.right().saturating_sub(card.pad);
    let cy = field.y + field.h / 2;
    let slot = |end: u32, w: u32| Rect {
        x: end.saturating_sub(w),
        y: cy.saturating_sub(card.glyph / 2),
        w,
        h: card.glyph,
    };
    let failed = matches!(content.state, UiState::Failed { .. });
    let caps = content.caps_lock
        && matches!(
            content.state,
            UiState::Idle | UiState::Typing | UiState::Failed { .. }
        );
    if failed {
        if let Some(text) = text.as_deref_mut() {
            let line = Line {
                rect: slot(end, card.glyph),
                em: card.text_em,
                align: Align::Center,
            };
            draw_line(canvas, text, line, "!", Face::BOLD, 0.0, look.urgent);
        }
        end = end.saturating_sub(card.glyph + card.glyph_gap);
    }
    if caps {
        caps_glyph(canvas, slot(end, card.glyph), look.foreground);
        end = end.saturating_sub(card.glyph + card.glyph_gap);
    }
    if let (Some(layout), Some(text)) = (content.layout, text) {
        let mut upper = [0u8; 16];
        let chip = ascii_upper(layout, &mut upper);
        let tracking = card.chip_em * 0.06;
        let w = text.measure_face(None, chip, card.chip_em, Face::BOLD) as f32
            + Text::tracking_extra(chip, tracking);
        let w = w.max(0.0).round() as u32;
        let line = Line {
            rect: slot(end, w),
            em: card.chip_em,
            align: Align::End,
        };
        draw_line(canvas, text, line, chip, Face::BOLD, tracking, look.dim);
        end = end.saturating_sub(w + card.glyph_gap);
    }
    end
}

/// The Caps Lock mark (⇪) drawn as shapes, so it needs no glyph: an
/// arrowhead over a stem and a base bar, in `rect`.
fn caps_glyph(canvas: &mut Canvas<'_>, rect: Rect, color: Color) {
    if rect.is_empty() {
        return;
    }
    let (w, h) = (rect.w, rect.h);
    let cx = rect.x + w / 2;
    let head_h = h * 9 / 16;
    // The arrowhead: rows widening from the tip.
    for row in 0..head_h {
        let half = (row * (w / 2)) / head_h.max(1);
        canvas.fill_rect(
            Span {
                x: cx.saturating_sub(half),
                width: half * 2 + 1,
            },
            rect.y + row,
            rect.y + row + 1,
            color,
        );
    }
    let stem_w = (w / 3).max(1);
    let stem_bottom = rect.y + h * 12 / 16;
    canvas.fill_rect(
        Span {
            x: cx.saturating_sub(stem_w / 2),
            width: stem_w,
        },
        rect.y + head_h,
        stem_bottom,
        color,
    );
    let bar = (h / 8).max(1);
    canvas.fill_rect(
        Span {
            x: cx.saturating_sub(stem_w / 2),
            width: stem_w,
        },
        rect.bottom().saturating_sub(bar),
        rect.bottom(),
        color,
    );
}

/// The message row's text and weight for `content` (spec "States"),
/// written into `buf`.
pub fn message_line<'b>(buf: &'b mut [u8], content: &CardContent<'_>) -> (&'b str, Face) {
    let room = buf.len();
    let mut out = &mut buf[..];
    let caps = content.caps_lock;
    let face = match content.state {
        UiState::Idle => {
            if caps {
                let _ = write!(out, "Caps Lock is on");
                MEDIUM_FACE
            } else {
                let _ = write!(out, "Type your password to unlock");
                Face::BODY
            }
        }
        UiState::Typing => {
            if caps {
                let _ = write!(out, "Caps Lock is on");
            }
            MEDIUM_FACE
        }
        UiState::Checking { progress } => match (content.message, progress) {
            // A module's own words while it works ("place your finger").
            (Some(message), _) => {
                let _ = write!(out, "{message}");
                Face::BODY
            }
            (None, Progress::Quiet) => {
                if caps {
                    let _ = write!(out, "Caps Lock is on");
                }
                MEDIUM_FACE
            }
            (None, Progress::Working) => {
                let _ = write!(out, "Unlocking…");
                Face::BODY
            }
            (None, Progress::Slow) => {
                let _ = write!(out, "Still checking…");
                Face::BODY
            }
        },
        UiState::Failed { .. } => {
            let _ = write!(
                out,
                "{}",
                content
                    .message
                    .unwrap_or("That password didn't work. Try again.")
            );
            MEDIUM_FACE
        }
        UiState::Lockout { seconds, .. } => {
            match content.message {
                Some(message) => {
                    let _ = write!(out, "{message}");
                }
                None if seconds >= 60 => {
                    let minutes = seconds.div_ceil(60);
                    let unit = if minutes == 1 { "minute" } else { "minutes" };
                    let _ = write!(out, "Too many attempts. Try again in {minutes} {unit}.");
                }
                None => {
                    let unit = if seconds == 1 { "second" } else { "seconds" };
                    let _ = write!(out, "Too many attempts. Try again in {seconds} {unit}.");
                }
            }
            MEDIUM_FACE
        }
        UiState::Disabled => {
            if let Some(message) = content.message {
                let _ = write!(out, "{message}");
            }
            Face::BODY
        }
    };
    let len = room - out.len();
    (str_prefix(buf, len), face)
}

/// The first `len` bytes of `buf` as text, cut back to a character
/// boundary (a `write!` that ran out of room may stop mid-character).
fn str_prefix(buf: &[u8], len: usize) -> &str {
    let bytes = buf.get(..len).unwrap_or(&[]);
    match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(error) => std::str::from_utf8(&bytes[..error.valid_up_to()]).unwrap_or(""),
    }
}

/// The layout chip's short name: what an `(XX)` in the layout's name
/// holds when it is short ("English (US)" → "US"), else its first three
/// letters ("German" → "Ger").
pub fn short_layout(name: &str) -> &str {
    if let (Some(open), Some(close)) = (name.rfind('('), name.rfind(')'))
        && open < close
    {
        let inner = name[open + 1..close].trim();
        if !inner.is_empty() && inner.chars().count() <= 3 {
            return inner;
        }
    }
    let end = name.char_indices().nth(3).map_or(name.len(), |(at, _)| at);
    name[..end].trim()
}
