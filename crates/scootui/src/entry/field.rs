//! The lock screen's and the greeter's password field, drawn: the lab
//! auth kit's `PasswordField` (with its `CapsIndicator`, `LayoutChip` and
//! the message row under it) in the [`auth`](crate::surface::auth) tokens
//! and the look's colors.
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
//!   [`DOT_FADE`]. A solid `accent` caret at the entry's caret, never
//!   blinking. A visible (echoed) PAM prompt draws its text instead
//!   ([`FieldPainter::paint_echo`]).
//! - The trailing slot: the layout chip (only when the caller has more
//!   than one layout; its label semibold), then one glyph: the spinner
//!   (checking, after [`BUSY_DELAY_MS`], static past [`BUSY_STOP_MS`]),
//!   the failure mark, the padlock (lockout) or ⇪ (Caps Lock, while
//!   focused).
//! - Above the field, PAM's prompt as a label when it asks for something
//!   other than the password ("Verification code"); under it, the row:
//!   "Caps Lock is on" while focused, and for the first
//!   [`LAYOUT_HINT_MS`] after the field first takes focus, the layout hint
//!   (`field_text`).
//!
//! The animated parts are pure functions of the caller's clock: the
//! spinner's turn of `elapsed_ms` in the state, [`shake_offset`] for the
//! failure, and the tweens between states ([`FieldMotion`], kept by a
//! [`FieldClock`](super::FieldClock)). Nothing here keeps time, and
//! nothing loops at idle.
//!
//! [`FieldPainter`] owns the one thing built ahead of the paint (the
//! contact shadow's tables, at construction); [`FieldPainter::paint`]
//! allocates nothing, which the tests pin.

pub use super::field_geometry::FieldGeometry;
pub(super) use super::field_geometry::{NO_DAMAGE, union};
use super::field_glyph::{Glyph, draw_arc, draw_disc, draw_glyph, scale as scale_alpha};
use super::field_motion::FieldMotion;
use super::field_text;
use super::line::Entry;
use super::password::PasswordEntry;
use super::secret::SecretStore;
use crate::color::Color;
use crate::motion::Curve;
use crate::paint::{Canvas, Shadow, ShadowSpec, Span};
use crate::region::Rect;
use crate::surface::FROSTED;
use crate::surface::auth::{
    BUSY_DELAY_MS, BUSY_STOP_MS, CARET, DOT_FADE, FIELD_LIFT, MESSAGE_LINE, REST_FILL_PCT,
    REVEAL_LIFT, RING, RING_WIDTH_HIGH_CONTRAST, SPINNER_ARC_DEG, SPINNER_FPS, SPINNER_REV_MS,
    SPINNER_STROKE,
};
use crate::text::Text;
use crate::theme::{StateColors, Theme};

const BLACK: Color = Color { r: 0, g: 0, b: 0 };
const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};
/// The content's alpha when disabled (55 %).
const DISABLED_ALPHA: u8 = 140;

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
    /// their own, and no dots (they hold nothing).
    pub(super) fn quiet(self) -> bool {
        matches!(self, Self::Lockout | Self::Disabled)
    }
}

/// The colors the field draws with: the look's palette roles (`surface`
/// and the polarity are the look's, beside the bar's [`Theme`]), its
/// motion curve and the high-contrast setting.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// The look's `motion`: the reveal (rest to active) follows the spring
    /// when it is [`Curve::Spring`], else ease-out, as the lab's does.
    pub curve: Curve,
    /// The look's `motion-bounce` (0 to 1), for the spring.
    pub bounce: f32,
}

impl FieldStyle {
    /// The field's colors from `theme`, the look's `surface` and polarity,
    /// with the ease-out curve (set [`Self::curve`] and [`Self::bounce`]
    /// from the look's motion).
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
            curve: Curve::EaseOut,
            bounce: 0.0,
        }
    }

    /// The field's fill as one opaque color: `foreground` lifted over
    /// `surface` by [`FIELD_LIFT`].
    pub(super) fn fill(&self) -> Color {
        self.surface.mix(self.foreground, FIELD_LIFT)
    }

    /// The fill's alpha over the backdrop, `reveal` of the way (0 to 1)
    /// from rest to active.
    fn fill_alpha(&self, reveal: f32) -> u8 {
        if self.high_contrast {
            return 240;
        }
        let full = f32::from(FROSTED.tint);
        let rest = full * REST_FILL_PCT as f32 / 100.0;
        (rest + (full - rest) * reveal.clamp(0.0, 1.0)).round() as u8
    }

    pub(super) fn dim(&self) -> Color {
        if self.high_contrast {
            self.foreground
        } else {
            self.dim
        }
    }

    /// The ring's color for `tone`.
    pub(super) fn tone(&self, tone: Tone) -> Color {
        match tone {
            Tone::Accent => self.accent,
            Tone::Urgent => self.urgent,
            Tone::Dim => self.dim(),
        }
    }
}

/// The ring's role: `accent`, `urgent` on a failure, `dim` while checking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Tone {
    #[default]
    Accent,
    Urgent,
    Dim,
}

/// What the caller's [`MessageLine`](super::MessageLine) takes of the row
/// under the field ([`MessagePainter::row_share`](super::MessagePainter::row_share)),
/// so the row reads in the lab's order: a failure or a lockout, then
/// "Caps Lock is on", then anything quieter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowShare {
    /// The row is the field's own.
    #[default]
    None,
    /// An error or a lockout of this many lines (1 or 2), read first: the
    /// field's own lines follow it.
    First(u8),
    /// Information or a hint after "Caps Lock is on", in the layout
    /// hint's place (the hint does not show).
    Last,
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
    /// The active layout's full name ("English (US)") for the hint under
    /// the field the first time it takes focus, or `None` for no hint.
    /// Untrusted: bound it when it arrives (`bound_text::NAME`).
    pub layout_name: Option<&'a str>,
    /// The keys that switch layouts ("Alt+Shift"), named in the hint.
    pub layout_switch: Option<&'a str>,
    /// PAM's prompt as `bound_text::prompt_label_into` leaves it
    /// ("Password", "Verification code"; empty for the plain one): the
    /// placeholder ("Password" when empty, "Locked" in a lockout), and a
    /// label above the field when it asks for anything but the password.
    pub prompt: &'a str,
    /// Milliseconds since the field entered `state`: the spinner's delay
    /// and turn, and the failure shake.
    pub elapsed_ms: u32,
    /// Reduced motion: no lift, no shake, no spinner, no dot scale; every
    /// tween ease-out within 120 ms.
    pub reduced_motion: bool,
    /// The output is compact ([`crate::surface::auth::compact`]).
    pub compact: bool,
    /// Where the tweens between states stand
    /// ([`FieldClock::observe`](super::FieldClock::observe)), or
    /// [`FieldMotion::SETTLED`] to draw every state at once.
    pub motion: FieldMotion,
    /// What the caller's message line takes of the row under the field.
    pub row: RowShare,
}

impl FieldView<'_> {
    /// What the empty field says.
    pub(super) fn placeholder(&self) -> &str {
        if self.state == PasswordFieldState::Lockout {
            "Locked"
        } else if self.prompt.is_empty() {
            "Password"
        } else {
            self.prompt
        }
    }

    /// The prompt when it names something other than the password: the
    /// label above the field, whatever the state.
    pub(super) fn label_text(&self) -> Option<&str> {
        (!self.prompt.is_empty() && !self.prompt.eq_ignore_ascii_case("password"))
            .then_some(self.prompt)
    }
}

/// What occupies the trailing slot's glyph place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Slot {
    /// The busy arc, turned this many degrees.
    Spinner(f32),
    Alert,
    Lock,
    Caps,
    Empty,
}

/// What a view shows, before any tween: the one reading of a
/// [`FieldView`] the paint and the clock share.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shown {
    /// The full fill, the lift and the contact shadow.
    pub active: bool,
    /// The ring in place of the hairline.
    pub ring: bool,
    pub tone: Tone,
    /// No dots (or echoed text): the placeholder.
    pub empty: bool,
    pub slot: Slot,
    /// "Caps Lock is on" in the row.
    pub caps_line: bool,
    pub disabled: bool,
    /// The state leaves the row to the layout hint (the lab's failure,
    /// busy and lockout lines take its place).
    pub hint_room: bool,
    /// The prompt shows as a label above the field.
    pub label: bool,
}

impl Shown {
    /// `view` over an entry of `chars` characters.
    pub(super) fn of(view: &FieldView<'_>, chars: usize) -> Self {
        use PasswordFieldState::*;
        let quiet = view.state.quiet();
        let empty = quiet || chars == 0;
        let active = !quiet && (view.state != Idle || !empty);
        let ring = active && (view.focused || matches!(view.state, Failed | Checking));
        let tone = match view.state {
            Failed => Tone::Urgent,
            Checking => Tone::Dim,
            _ => Tone::Accent,
        };
        // The spinner, once its delay is over; until then (and under
        // reduced motion) the slot falls through to ⇪, as the lab's does.
        let spinner = match view.state {
            Checking if !view.reduced_motion => spinner_turn(view.elapsed_ms),
            _ => None,
        };
        let slot = match (spinner, view.state) {
            (Some(turn), _) => Slot::Spinner(turn),
            (None, Failed) => Slot::Alert,
            (None, Lockout) => Slot::Lock,
            _ if view.caps_lock && view.focused && !quiet => Slot::Caps,
            _ => Slot::Empty,
        };
        Self {
            active,
            ring,
            tone,
            empty,
            slot,
            caps_line: view.caps_lock && view.focused && !quiet,
            disabled: view.state == Disabled,
            hint_room: matches!(view.state, Idle | Typing | Disabled) && view.row != RowShare::Last,
            label: view.state != Lockout && view.label_text().is_some(),
        }
    }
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

/// The spinner's frames per turn: [`SPINNER_FPS`] over [`SPINNER_REV_MS`].
pub(super) fn spinner_frames() -> u32 {
    (SPINNER_REV_MS * SPINNER_FPS).div_ceil(1000).max(1)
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
    let frames = spinner_frames();
    let spun = u64::from(elapsed_ms - BUSY_DELAY_MS);
    let frame = (spun * u64::from(frames) / u64::from(SPINNER_REV_MS)) % u64::from(frames);
    Some(frame as f32 * 360.0 / frames as f32)
}

/// What the mask shows of an entry, for [`FieldGeometry::keystroke_damage`]
/// and the clock: its character count, the caret's character index and
/// select-all (and, for an echoed prompt, a hash of its text). The
/// mask's own facts, never the secret's bytes.
///
/// The count and the caret are private, as the entry's own `char_len`
/// and `caret_chars` are, and `Debug` prints only select-all and whether
/// the mask is empty (the one fact [`PasswordEntry::is_empty`] gives), so
/// logging one never logs the password's length or the caret.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct MaskState {
    pub(super) chars: usize,
    pub(super) caret: usize,
    pub(super) selected: bool,
    /// An echoed prompt's text, hashed (never a password's).
    echo: Option<u64>,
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
            echo: None,
        }
    }

    /// Whether this is an echoed prompt's (no dots, no secret).
    pub(super) fn is_echo(&self) -> bool {
        self.echo.is_some()
    }

    /// The mask `entry` shows now.
    pub fn of<S: SecretStore>(entry: &PasswordEntry<S>) -> Self {
        let chars = entry.char_len();
        Self {
            chars,
            caret: entry.caret_chars().min(chars),
            selected: entry.selected_all() && chars > 0,
            echo: None,
        }
    }

    /// What an echoed (visible) prompt's `entry` shows now, for the
    /// clock and [`FieldGeometry::keystroke_damage`] beside
    /// [`FieldPainter::paint_echo`]. Its text is not secret; it is hashed
    /// so an edit that keeps the count still reads as one.
    pub fn of_text(entry: &Entry) -> Self {
        let text = entry.text();
        let chars = text.chars().count();
        let caret = text
            .get(..entry.caret().min(text.len()))
            .map_or(chars, |head| head.chars().count());
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in text.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        Self {
            chars,
            caret,
            selected: entry.selected_all() && chars > 0,
            echo: Some(hash),
        }
    }
}

/// What fills the field: the password's mask or an echoed prompt.
#[derive(Clone, Copy)]
enum Content<'e> {
    Mask(MaskState),
    Echo(&'e Entry),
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
            .with_label(view.label_text().is_some())
            .with_row(view.row)
    }

    /// Where the caller's message line goes under the field resting at
    /// `y` ([`MessagePainter::paint`](super::MessagePainter::paint)'s
    /// `tops`): a line read first at the row's top, any other after the
    /// first line's share and "Caps Lock is on" when it shows.
    pub fn message_tops(&self, view: &FieldView<'_>, y: u32) -> (u32, u32) {
        let g = self.geometry(view);
        let first = g.row_top(y);
        let caps = Shown::of(view, 0).caps_line;
        let last = g
            .own_row_top(y)
            .saturating_add(if caps { g.px(MESSAGE_LINE) } else { 0 });
        (first, last)
    }

    /// Draws the field for `view` and `entry` (its character count, caret
    /// and select-all; never its bytes) with its resting top-left at
    /// `(x, y)`, over what the canvas holds (the blurred backdrop), with
    /// the label above it and the row under it. The canvas must have room
    /// for [`FieldGeometry::state_damage`]; anything past it is clipped.
    /// Allocates nothing once `text` has its glyphs cached.
    pub fn paint<S: SecretStore>(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        entry: &PasswordEntry<S>,
        view: &FieldView<'_>,
        x: u32,
        y: u32,
    ) {
        self.paint_content(
            canvas,
            text,
            Content::Mask(MaskState::of(entry)),
            view,
            x,
            y,
        );
    }

    /// [`Self::paint`] for a visible PAM prompt (a one-time code, a
    /// username): `entry`'s text in plain sight, one line, the newest end
    /// kept in view, with the caret at the entry's caret. Every edit
    /// repaints [`FieldGeometry::interior`]. Allocates nothing once `text`
    /// has its glyphs cached.
    ///
    /// The plain [`Entry`] keeps what was typed: [`Entry::clear`] it once
    /// the answer is submitted. Clearing (or erasing) empties the line but
    /// does not wipe the buffer's spare bytes, so a hidden answer belongs
    /// in a [`PasswordEntry`], never here.
    pub fn paint_echo(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        entry: &Entry,
        view: &FieldView<'_>,
        x: u32,
        y: u32,
    ) {
        self.paint_content(canvas, text, Content::Echo(entry), view, x, y);
    }

    fn paint_content(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        content: Content<'_>,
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
        let mask = match content {
            Content::Mask(mask) => mask,
            Content::Echo(entry) => MaskState::of_text(entry),
        };
        let shown = Shown::of(view, mask.chars);
        let chars = if shown.empty { 0 } else { mask.chars };
        let selected = mask.selected && chars > 0;
        let quiet = view.state.quiet();
        let m = &view.motion;
        let level = |tween: Option<f32>, on: bool| tween.unwrap_or(if on { 1.0 } else { 0.0 });
        let reveal = level(m.reveal, shown.active);
        let ring = level(m.ring, shown.ring).clamp(0.0, 1.0);
        let unit = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;

        let lift = if view.reduced_motion {
            0
        } else {
            (g.px(REVEAL_LIFT) as f32 * reveal).round().max(0.0) as u32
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

        let shadow = unit(reveal);
        if shadow > 0 {
            let ink = if s.dark { BLACK } else { s.foreground };
            self.shadow.paint_faded(canvas, field, radius, ink, shadow);
        }
        canvas.fill_rounded_gradient(field, radius, fill, fill, s.fill_alpha(reveal));
        if s.dark && !s.high_contrast {
            canvas.edge_light(field, radius, WHITE, StateColors::HIGHLIGHT);
        }
        let ring_alpha = unit(ring);
        if ring_alpha > 0 {
            let target = s.tone(shown.tone);
            let tone = match m.tone {
                Some((from, mix)) => from.mix(target, unit(mix)),
                None => target,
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
            let gap_alpha = scale_alpha(s.fill_alpha(1.0), ring_alpha);
            canvas.stroke_rounded(gap, radius + offset, offset, fill, gap_alpha);
            let band = grow(field, offset + width);
            canvas.stroke_rounded(band, radius + offset + width, width, tone, ring_alpha);
            let outer = grow(field, offset + width + halo);
            canvas.stroke_rounded(
                outer,
                radius + offset + width + halo,
                halo,
                s.background,
                scale_alpha(RING.halo_alpha, ring_alpha),
            );
        }
        if ring_alpha < 255 {
            let hairline = if s.high_contrast {
                77
            } else {
                StateColors::HAIRLINE
            };
            let hairline = scale_alpha(hairline, 255 - ring_alpha);
            canvas.stroke_rounded(field, radius, 1, s.foreground, hairline);
        }

        // The content: dimmed to 55 % when disabled.
        let disabled = level(m.disabled, shown.disabled).clamp(0.0, 1.0);
        let dimmed = 255 - ((255 - DISABLED_ALPHA) as f32 * disabled).round() as u8;
        let cy = i64::from(fy) + i64::from(g.height / 2);
        let placeholder = unit(level(m.placeholder, shown.empty));
        if placeholder > 0 {
            let em = g.px(if view.compact { 14 } else { 15 }) as f32;
            let alpha = if s.high_contrast { 255 } else { 191 };
            let alpha = scale_alpha(scale_alpha(alpha, dimmed), placeholder);
            let ink = fill.mix(s.foreground, alpha);
            let baseline = i64::from(fy) + text.metrics(em).baseline(g.height);
            let clip = Span {
                x: fx + g.lead,
                width: g.right.saturating_sub(g.lead),
            };
            text.draw(
                canvas,
                None,
                view.placeholder(),
                em,
                i64::from(fx + g.lead),
                baseline,
                ink,
                clip,
            );
        }
        let caret_on =
            view.focused && !quiet && view.state != PasswordFieldState::Checking && !selected;
        let mut caret_x = (caret_on && chars == 0).then(|| fx + g.caret_x(0, 0));
        match content {
            Content::Mask(_) if chars > 0 => {
                self.paint_dots(canvas, &g, view, chars, selected, (fx, cy, dimmed));
                if caret_on {
                    caret_x = Some(fx + g.caret_x(chars, mask.caret));
                }
            }
            // A quiet field shows no text, so the echo is never dimmed.
            Content::Echo(entry) if chars > 0 => {
                caret_x = field_text::paint_echo(
                    canvas,
                    text,
                    (&g, s),
                    entry,
                    (view.compact, caret_on, selected),
                    (fx, fy),
                );
            }
            _ => {}
        }
        if let Some(cx) = caret_x {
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

        self.paint_slot(canvas, text, &g, view, shown.slot, (fx, cy, fill));
        if shown.label
            && let Some(label) = view.label_text()
        {
            field_text::paint_label(canvas, text, &g, s.foreground, label, (x, y));
        }
        let hint = view.motion.hint && shown.hint_room;
        field_text::paint_row(
            canvas,
            text,
            &g,
            view,
            (shown.caps_line, hint),
            s.foreground,
            (x, y),
        );
    }

    /// The mask's dots, `chars` of them (non-zero), the newest scaling
    /// in as the motion says; `at` is the field's left, its center row
    /// and the content's alpha.
    fn paint_dots(
        &self,
        canvas: &mut Canvas<'_>,
        g: &FieldGeometry,
        view: &FieldView<'_>,
        chars: usize,
        selected: bool,
        (fx, cy, content): (u32, i64, u8),
    ) {
        let s = &self.style;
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
        let r = g.dot as f32 / 2.0;
        let top = cy - i64::from(g.dot / 2);
        let first = chars - shown as usize;
        for i in 0..shown {
            let size = if view.reduced_motion {
                1.0
            } else {
                view.motion.dot_scale(first + i as usize)
            };
            let dx = i64::from(fx + x0 + i * g.step);
            let (cx, cy) = (dx as f32 + r, top as f32 + r);
            draw_disc(canvas, (cx, cy), r * size, ink, content, fade);
        }
    }

    /// The trailing slot, right to left: the glyph (and ⇪ fading out when
    /// nothing else takes its place), then the chip. `at` is the field's
    /// left, its center row and its fill.
    fn paint_slot(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        g: &FieldGeometry,
        view: &FieldView<'_>,
        slot: Slot,
        (fx, cy, fill): (u32, i64, Color),
    ) {
        let s = &self.style;
        let mut slot_right = fx + g.width - g.trail;
        let top = cy - i64::from(g.slot / 2);
        let left = i64::from(slot_right.saturating_sub(g.slot));
        let fading = match (slot, view.motion.caps) {
            (Slot::Empty, Some(level)) => (level.clamp(0.0, 1.0) * 255.0).round() as u8,
            _ => 0,
        };
        let mut drew = true;
        match slot {
            Slot::Spinner(turn) => draw_arc(
                canvas,
                left,
                top,
                g.slot,
                g.px(SPINNER_STROKE),
                SPINNER_ARC_DEG,
                turn,
                s.accent,
            ),
            Slot::Alert => draw_glyph(
                canvas,
                Glyph::Alert,
                left,
                top,
                (g.slot, g.scale()),
                s.urgent,
                255,
            ),
            Slot::Lock => draw_glyph(
                canvas,
                Glyph::Lock,
                left,
                top,
                (g.slot, g.scale()),
                s.dim(),
                255,
            ),
            Slot::Caps => draw_glyph(
                canvas,
                Glyph::Caps,
                left,
                top,
                (g.slot, g.scale()),
                s.foreground,
                255,
            ),
            // ⇪ fading out keeps its place (and the chip's) until it is gone.
            Slot::Empty if fading > 0 => {
                draw_glyph(
                    canvas,
                    Glyph::Caps,
                    left,
                    top,
                    (g.slot, g.scale()),
                    s.foreground,
                    fading,
                );
            }
            Slot::Empty => drew = false,
        }
        if drew {
            slot_right = slot_right.saturating_sub(g.slot + g.px(8));
        }
        if let Some(code) = view.layout {
            field_text::paint_chip(
                canvas,
                text,
                (g, s),
                code,
                fill,
                (fx + g.right, slot_right),
                cy,
            );
        }
    }
}

/// How long from `elapsed_ms` into checking until the spinner's picture
/// next changes (it appears, steps, or stops), if it will.
pub(super) fn spinner_wake(elapsed_ms: u32) -> Option<u32> {
    if elapsed_ms < BUSY_DELAY_MS {
        return Some(BUSY_DELAY_MS - elapsed_ms);
    }
    if elapsed_ms >= BUSY_STOP_MS {
        return None;
    }
    let frames = u64::from(spinner_frames());
    let rev = u64::from(SPINNER_REV_MS);
    let spun = u64::from(elapsed_ms - BUSY_DELAY_MS);
    // The next frame's start, in ms after the delay.
    let next = ((spun * frames / rev + 1) * rev).div_ceil(frames);
    let wake = (next - spun).min(u64::from(BUSY_STOP_MS - elapsed_ms));
    // At most one frame, so the narrowing cannot truncate.
    Some(wake.max(1) as u32)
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
