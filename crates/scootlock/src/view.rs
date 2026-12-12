//! Painting the two regions (into their bands, `band.rs`), to the visual
//! spec (`https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234`): the clock (kicker or date, and the
//! time) and the user stack (avatar, name, the password field and the
//! message row). Pure over pixels (no Wayland), so every state is a unit
//! test; nothing here allocates (every line is written into a stack
//! buffer, every shape is a signed-distance blend over its own box).
//!
//! The field and its message row are the shared auth kit's (scootui's
//! `FieldPainter` and `MessagePainter`, the lab's `PasswordField` and
//! `MessageLine`): the dots come from the entry itself, through the kit's
//! paint, and the row's text is bounded by `scootui::bound_text`. This
//! module says which state and which line ([`field_state`], [`row_for`]);
//! the kit draws them.
//!
//! The avatar is the kit's too (scootui's `AvatarPainter`, the lab's
//! `Avatar`): the user's AccountsService picture ([`crate::avatar`]),
//! else the initials tile in their own color.
//!
//! Text is optional: with no usable font the screen still draws the
//! backdrop and the avatar's tile (no initials, no picture: the painter
//! draws both with the font's help). The field needs the font (its
//! placeholder, chip and row are text), so without one it is not drawn;
//! typing and unlocking work the same.
//!
//! The field moves as the kit's does (its tweens, the spinner's turn, the
//! failure shake), on the look's curve; the frame's [`FieldMotion`] comes
//! from the locker's `FieldClock` ([`observe_field`]), and reduced motion
//! (a look with no motion) stills it. Without a font the field is drawn
//! plain and settled.

use scootui::app_color::AvatarPalette;
use scootui::color::Color;
use scootui::entry::{Account, FAILED, LOCKOUT_OVER, STILL_CHECKING, UNLOCKING};
use scootui::entry::{Avatar, AvatarPainter};
use scootui::entry::{
    FieldClock, FieldMotion, FieldPainter, FieldStyle, FieldView, MaskState, MessageKind,
    MessageLine, MessagePainter, PasswordEntry, PasswordFieldState, RowShare, SecretBuf,
    SecretStore,
};
use scootui::motion::Curve;
use scootui::paint::{Canvas, Span};
use scootui::text::{Digits, Face, Run, Text};

use crate::auth::policy::{Progress, UiState};
use crate::bake::{COLON_ALPHA, over};
use crate::clock::ClockText;
use crate::layout::{Align, Card, Layout, Line, Rect};
use crate::look::Look;

#[cfg(test)]
mod motion_tests;
#[cfg(test)]
mod tests;

/// Medium: the name and the hero's date.
pub(crate) const MEDIUM: u16 = 500;
const MEDIUM_FACE: Face = Face::weight(MEDIUM);
/// Semibold: the kicker (the lab's 600).
pub(crate) const SEMIBOLD: u16 = 600;
const SEMIBOLD_FACE: Face = Face::weight(SEMIBOLD);
/// Every weight the screen draws besides the body's: what the font loads
/// faces for ([`crate::lock`]). The kit's message row draws information
/// at 450, warnings at 500, and the layout chip at 600.
pub const WEIGHTS: [u16; 3] = [scootui::surface::auth::INFO_WEIGHT, MEDIUM, SEMIBOLD];

/// The avatar ring: `foreground` at 26/255.
const HAIRLINE: f32 = 26.0 / 255.0;

/// The rest line under an empty field (the lab's `hint`).
pub const REST_HINT: &str = "Type your password to unlock";

/// What the card shows this frame.
pub struct CardContent<'a, S: SecretStore = SecretBuf> {
    /// The user's display name, bounded on arrival.
    pub name: &'a str,
    /// The field: the kit's painter reads its mask (character count and
    /// caret, never the bytes) for the dots.
    pub entry: &'a PasswordEntry<S>,
    pub field: FieldView<'a>,
    /// The message row's line, observed for this frame.
    pub message: &'a MessageLine,
}

/// The auth kit's painters for one output's scale, field size and avatar
/// size: built when the card is first drawn there, again only when those
/// change.
#[derive(Debug, Clone)]
pub struct Kit {
    pub field: FieldPainter,
    pub message: MessagePainter,
    avatar: AvatarPainter,
    /// The card's avatar box this kit was built for (device px): what
    /// [`Self::fits`] compares, since the painter's own diameter can differ.
    avatar_box: u32,
    /// The avatar tiles, for the fontless fallback.
    tiles: AvatarPalette,
    scale: u32,
    compact: bool,
}

impl Kit {
    /// The painters for `card` at `scale`, in `look`'s colors.
    pub fn new(look: &Look, dark: bool, scale: u32, card: &Card) -> Self {
        let style = field_style(look, dark);
        let scale = scale.max(1);
        let scale_f = scale as f32;
        Self {
            message: MessagePainter::new(&style, scale_f, card.compact),
            avatar: avatar_painter(style, card.avatar.w, scale),
            avatar_box: card.avatar.w,
            tiles: AvatarPalette::new(dark, look.background, look.foreground),
            field: FieldPainter::new(style, scale_f),
            scale,
            compact: card.compact,
        }
    }

    /// Whether this kit draws `card` at `scale`.
    pub fn fits(&self, scale: u32, card: &Card) -> bool {
        self.scale == scale && self.compact == card.compact && self.avatar_box == card.avatar.w
    }

    /// The avatar's side in device px: what [`Avatar::prepare`] takes.
    pub fn avatar_diameter(&self) -> u32 {
        self.avatar.diameter()
    }

    /// Where the disc's top-left sits in the card's avatar box `disc`:
    /// centred, so a disc the painter rounds or caps below the box stays
    /// in place. Defensive: today the disc always fills the box.
    pub fn avatar_origin(&self, disc: Rect) -> (u32, u32) {
        let inset = |side: u32| side.saturating_sub(self.avatar.diameter()) / 2;
        (disc.x + inset(disc.w), disc.y + inset(disc.h))
    }

    /// What the avatar paints in the card's avatar box `disc`, its contact
    /// shadow included.
    pub fn avatar_damage(&self, disc: Rect) -> scootui::region::Rect {
        let (x, y) = self.avatar_origin(disc);
        self.avatar.damage(x, y)
    }
}

/// The largest scale scootui's avatar painter draws at.
const AVATAR_MAX_SCALE: u32 = 4;

/// A painter whose disc fills a `side`-px avatar box at `scale`. scootui
/// draws avatars at up to 4x; past it (scootlock scales to 8x) the disc is
/// asked for in 4x logical pixels, so past 4x the circle still fills its
/// box, but its contact shadow, hairline and picture detail stay at 4x
/// (named in the lab's `gap:auth-avatar`).
fn avatar_painter(style: FieldStyle, side: u32, scale: u32) -> AvatarPainter {
    let at = scale.clamp(1, AVATAR_MAX_SCALE);
    AvatarPainter::new(style, side / at, at as f32)
}

/// The kit's field colors from the look: its palette roles, the look's
/// `surface` and polarity, and its curve: the spring with its bounce, else
/// ease-out (the lab's `provideAuthTheme`).
pub fn field_style(look: &Look, dark: bool) -> FieldStyle {
    FieldStyle {
        background: look.background,
        foreground: look.foreground,
        dim: look.dim,
        accent: look.accent,
        urgent: look.urgent,
        surface: look.surface,
        dark,
        high_contrast: false,
        curve: if look.motion == Curve::Spring {
            Curve::Spring
        } else {
            Curve::EaseOut
        },
        bounce: look.bounce,
    }
}

/// The field's state for the policy's.
pub fn field_state(state: UiState) -> PasswordFieldState {
    match state {
        UiState::Disabled => PasswordFieldState::Disabled,
        UiState::Idle => PasswordFieldState::Idle,
        UiState::Typing => PasswordFieldState::Typing,
        UiState::Checking { .. } => PasswordFieldState::Checking,
        UiState::Failed { .. } => PasswordFieldState::Failed,
        UiState::Lockout { .. } => PasswordFieldState::Lockout,
    }
}

/// What the message row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row<'a> {
    /// Nothing (the field's own lines, such as "Caps Lock is on", may
    /// still show).
    Empty,
    Line(MessageKind, &'a str),
    /// A lockout with `left_ms` to go; PAM's own text in place of scoot's
    /// countdown when it gave one (the lock's account is known, so
    /// pam_faillock's text may show).
    Lockout {
        left_ms: u32,
        pam: Option<&'a str>,
    },
}

/// The row for `state` (the lab's `PasswordField` `primary`): a failure
/// or a lockout first; the busy line once the check has run 300 ms, "Still
/// checking…" past 10 s; "You can try again now." from a lockout's end to
/// the next key or Enter (`lockout_over`); the authenticator's `message`;
/// the rest hint under an empty field.
pub fn row_for<'a>(state: UiState, lockout_over: bool, message: Option<&'a str>) -> Row<'a> {
    match state {
        UiState::Lockout { seconds, .. } => Row::Lockout {
            left_ms: seconds.saturating_mul(1000),
            pam: message,
        },
        UiState::Failed { .. } => Row::Line(MessageKind::Error, message.unwrap_or(FAILED)),
        UiState::Checking { progress } => match progress {
            Progress::Quiet => Row::Empty,
            Progress::Working => Row::Line(MessageKind::Info, message.unwrap_or(UNLOCKING)),
            Progress::Slow => Row::Line(MessageKind::Info, STILL_CHECKING),
        },
        _ if lockout_over => Row::Line(MessageKind::Info, LOCKOUT_OVER),
        _ => match (message, state) {
            (Some(message), _) => Row::Line(MessageKind::Info, message),
            (None, UiState::Idle) => Row::Line(MessageKind::Hint, REST_HINT),
            (None, _) => Row::Empty,
        },
    }
}

/// Put `row` on `line` at `now_ms` (the line's clock). Saying the same
/// thing again changes nothing, so this runs every frame.
pub fn show_row(line: &mut MessageLine, now_ms: u32, row: Row<'_>) {
    match row {
        Row::Empty => line.clear(now_ms),
        Row::Line(kind, text) => line.set(now_ms, kind, text),
        Row::Lockout { left_ms, pam } => {
            line.set_lockout(now_ms, left_ms, Account::Known, pam);
        }
    }
}

/// The field's view this frame: focused (the card follows the keyboard),
/// settled, no time into its state. The locker sets `elapsed_ms` and
/// `reduced_motion`, and [`observe_field`] the frame's motion; the
/// output's field size and the row's share are filled in where the card
/// is painted ([`placed_field`]).
pub fn field_view(state: UiState, caps_lock: bool, layout: Option<&str>) -> FieldView<'_> {
    FieldView {
        state: field_state(state),
        focused: true,
        caps_lock,
        layout,
        layout_name: None,
        layout_switch: None,
        prompt: "",
        elapsed_ms: 0,
        reduced_motion: false,
        compact: false,
        motion: FieldMotion::SETTLED,
        row: RowShare::None,
    }
}

/// Colors resolved once per bake: the clock's colon is `foreground` at
/// 70 % mixed over the backdrop's average under the clock, so it reads as
/// translucent without a per-glyph alpha. The kicker is full `foreground`
/// (at 80 % it measured 3.8 to 4.2:1, under the 4.5:1 its 13 px needs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inks {
    pub colon: Color,
    pub kicker: Color,
    /// The look is dark.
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
/// into `scene` (`width` px wide): the tests' full-frame repaint. The
/// locker restores a band from its frame instead (`band::restore`).
#[cfg(test)]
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
/// taken before anything is painted over it (the tests' full frame).
#[cfg(test)]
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
            SEMIBOLD_FACE,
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

/// The time's weight: light (300) on dark looks, regular (400) on light
/// ones, as scootui's `ClockPainter` and the lab draw it.
pub const fn time_weight(dark: bool) -> u16 {
    let [light, regular] = scootui::entry::TIME_WEIGHTS;
    if dark { light } else { regular }
}

/// The time's face: [`time_weight`] at the display optical size (Inter's
/// opsz axis), or the text face nearest that weight when the font has no
/// display face.
pub const fn time_face(dark: bool) -> Face {
    Face::weight(time_weight(dark)).with_display(true)
}

/// The time's run at `em` on a `dark` look: [`time_face`], tabular digits.
/// What the layout measures the clock's ink with, too.
pub fn time_run(em: f32, dark: bool) -> Run {
    Run::new(em)
        .with_face(time_face(dark))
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
        draw_line(
            canvas,
            text,
            line,
            time,
            time_face(inks.dark),
            0.0,
            look.foreground,
        );
        return;
    };
    let run = time_run(line.em, inks.dark);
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

/// Paint the user stack: the avatar (its picture when prepared for the
/// kit's diameter, see [`Kit::avatar_diameter`]) and the name, then the
/// kit's field (its dots from the entry) and the message row under it.
pub fn paint_card<S: SecretStore>(
    canvas: &mut Canvas<'_>,
    mut text: Option<&mut Text>,
    look: &Look,
    card: &Card,
    content: &CardContent<'_, S>,
    kit: &Kit,
    avatar: &Avatar,
) {
    paint_avatar(canvas, text.as_deref_mut(), look, card, kit, avatar);
    let Some(text) = text else {
        paint_fontless_field(canvas, look, card, content, kit);
        return;
    };
    draw_line(
        canvas,
        text,
        card.name,
        content.name,
        MEDIUM_FACE,
        0.0,
        look.foreground,
    );
    let field = card.field;
    let view = placed_field(text, card, content, kit);
    kit.field
        .paint(canvas, text, content.entry, &view, field.x, field.y);
    let tops = kit.field.message_tops(&view, field.y);
    kit.message
        .paint(canvas, text, content.message, field.x, tops);
}

/// The field's view as [`paint_card`] draws it on `card`: the card's
/// size, and the row's share of the room under the field.
pub fn placed_field<'a, S: SecretStore>(
    text: &mut Text,
    card: &Card,
    content: &CardContent<'a, S>,
    kit: &Kit,
) -> FieldView<'a> {
    FieldView {
        compact: card.compact,
        row: kit.message.row_share(text, content.message),
        ..content.field
    }
}

/// Moves the field's tweens on to `now_ms` for the frame about to paint
/// `content` on `card` with `kit`, and puts where they stand into
/// `content`'s view. Returns when to draw again (the kit's wake: `Some(0)`
/// next frame, `Some(ms)` the spinner's next step, `None` at rest).
/// Allocates nothing.
pub fn observe_field<S: SecretStore>(
    clock: &mut FieldClock,
    now_ms: u32,
    text: &mut Text,
    card: &Card,
    content: &mut CardContent<'_, S>,
    kit: &Kit,
) -> Option<u32> {
    let view = placed_field(text, card, content, kit);
    let frame = clock.observe(
        &kit.field,
        now_ms,
        &view,
        MaskState::of(content.entry),
        (card.field.x, card.field.y),
    );
    content.field.motion = frame.motion;
    frame.wake_ms
}

/// The field with no font at all, where the kit cannot paint (its
/// placeholder, slot and row are text): its capsule, the state's ring and
/// one dot per character up to what fits, on the kit's geometry, so typing
/// still shows and the ring still says a failure. Settled, no lift.
fn paint_fontless_field<S: SecretStore>(
    canvas: &mut Canvas<'_>,
    look: &Look,
    card: &Card,
    content: &CardContent<'_, S>,
    kit: &Kit,
) {
    let view = FieldView {
        compact: card.compact,
        ..content.field
    };
    let g = kit.field.geometry(&view);
    let px = |n: u32| (n as f32 * kit.scale.clamp(1, 4) as f32).round() as u32;
    let field = Rect {
        x: card.field.x,
        y: card.field.y,
        w: g.width,
        h: g.height,
    };
    let tone = match view.state {
        PasswordFieldState::Typing => Some(look.accent),
        PasswordFieldState::Checking => Some(look.dim),
        PasswordFieldState::Failed => Some(look.urgent),
        _ => None,
    };
    if let Some(tone) = tone {
        fill_capsule(canvas, field.grow(px(4)), tone, 1.0);
        fill_capsule(canvas, field.grow(px(2)), look.surface, 1.0);
    }
    fill_capsule(canvas, field, look.surface, 1.0);
    // Counted in place from the secret (no copy), never logged.
    let chars = std::str::from_utf8(content.entry.secret_bytes()).map_or(0, |s| s.chars().count());
    let shown = chars.min(g.fit as usize) as u32;
    let top = field.y + g.height.saturating_sub(g.dot) / 2;
    for i in 0..shown {
        let dot = Rect {
            x: field.x + g.lead + i * g.step,
            y: top,
            w: g.dot,
            h: g.dot,
        };
        fill_capsule(canvas, dot, look.foreground, 1.0);
    }
}

/// The avatar: the kit's painter with a font; without one, the user's
/// tile and the hairline (the initials and the picture go with the font).
fn paint_avatar(
    canvas: &mut Canvas<'_>,
    text: Option<&mut Text>,
    look: &Look,
    card: &Card,
    kit: &Kit,
    avatar: &Avatar,
) {
    let disc = card.avatar;
    if disc.is_empty() {
        return;
    }
    if let Some(text) = text {
        let (x, y) = kit.avatar_origin(disc);
        kit.avatar.paint(canvas, text, avatar, x, y);
        return;
    }
    fill_capsule(canvas, disc, kit.tiles.of_hue(avatar.hue()).fill, 1.0);
    let px = card.px as f32;
    shade(canvas, disc, card.px, -1.0, look.foreground, |d, _| {
        band(d, 0.0, px) * HAIRLINE
    });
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
