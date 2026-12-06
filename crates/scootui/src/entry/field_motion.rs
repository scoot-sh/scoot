//! The password field's tweens, on the caller's clock: the lab's
//! transitions between states (`PasswordField.vue`, `CapsIndicator.vue`).
//!
//! - Rest to active (the fill, the contact shadow, the lift):
//!   [`REVEAL_MS`] on the look's curve; back to rest [`REST_MS`]
//!   ease-out. The ring (in place of the hairline) and its color take
//!   the same durations, except that turning `dim` on Enter or `urgent`
//!   on a failure is at once: an acknowledgement, not motion.
//! - The placeholder fades over [`REVEAL_MS`] either way, and disabling
//!   dims the content over [`REST_MS`].
//! - Each new dot (a key, or every dot of a paste) scales in from 60 %
//!   over [`DOT_MS`], ease-out.
//! - ⇪ appears at once and fades out over [`MESSAGE_OUT_MS`].
//! - The layout hint shows for [`LAYOUT_HINT_MS`] from the field's first
//!   focus. The row's lines appear and go at once, as the lab's do.
//! - Reduced motion: every duration at most [`REDUCED_MS`], ease-out, no
//!   lift and no dot scale.
//!
//! A change mid-tween starts the next from where the last had got to, as
//! a CSS transition does. [`FieldClock::observe`] turns each frame's
//! view into a [`FieldMotion`] (where the tweens stand, which
//! [`FieldView::motion`] carries to the paint), the rectangle that frame
//! repaints, and when the next frame is due: the caller drives it from
//! frame callbacks while something moves and goes idle when nothing does.
//!
//! Times are milliseconds on any clock the caller keeps, as a `u32` that
//! wraps (differences are taken wrapping). Nothing here reads a clock or
//! allocates.

use scoot_rt::easing::{Easing, bounce_factor, easing_factor};

use super::elapsed::elapsed_ms;
use super::field::{
    FieldGeometry, FieldPainter, FieldStyle, FieldView, MaskState, NO_DAMAGE, PasswordFieldState,
    Shown, Slot, Tone, shake_offset, spinner_wake, union,
};
use crate::color::Color;
use crate::motion::Curve;
use crate::region::Rect;
use crate::surface::auth::{
    DOT_MS, LAYOUT_HINT_MS, MESSAGE_OUT_MS, REDUCED_MS, REST_MS, REVEAL_MS, SHAKE,
};

/// The key (or paste) batches whose dots scale at once: four keys inside
/// one [`DOT_MS`] is faster than key repeat; past it the oldest batch
/// lands at once.
const DOT_BATCHES: usize = 4;
/// A new dot's size as it lands, of its full size (the lab's
/// `scale: 0.6`).
const DOT_FROM: f32 = 0.6;

/// Where the field's tweens stand at one moment: what
/// [`FieldView::motion`] carries to the paint. Made by
/// [`FieldClock::observe`]; [`FieldMotion::SETTLED`] draws every state
/// as it is, with no tween.
///
/// `Debug` leaves out the dots (when keys landed is keystroke timing).
#[derive(Clone, Copy, PartialEq)]
pub struct FieldMotion {
    /// Rest (0) to active (1); past 1 on the spring's overshoot.
    pub(super) reveal: Option<f32>,
    /// The ring's strength, 0 to 1 (the hairline the rest).
    pub(super) ring: Option<f32>,
    /// The ring's color it turns from, and how far it has turned (0 to 1).
    pub(super) tone: Option<(Color, f32)>,
    /// The placeholder's opacity, 0 to 1.
    pub(super) placeholder: Option<f32>,
    /// ⇪'s opacity as it fades out, 0 to 1.
    pub(super) caps: Option<f32>,
    /// How far the content has dimmed (0 to 1).
    pub(super) disabled: Option<f32>,
    /// `(first dot, size)` per batch scaling in, oldest first.
    dots: [Option<(usize, f32)>; DOT_BATCHES],
    /// The layout hint's time is not over.
    pub(super) hint: bool,
}

impl FieldMotion {
    /// No tween running, and the layout hint not shown.
    pub const SETTLED: Self = Self {
        reveal: None,
        ring: None,
        tone: None,
        placeholder: None,
        caps: None,
        disabled: None,
        dots: [None; DOT_BATCHES],
        hint: false,
    };

    /// The size (of its full size) of the dot at character `index`: the
    /// newest batch's that holds it, else full.
    pub(super) fn dot_scale(&self, index: usize) -> f32 {
        self.dots
            .iter()
            .flatten()
            .rev()
            .find(|(from, _)| *from <= index)
            .map_or(1.0, |(_, size)| *size)
    }

    /// Whether any tween is still running.
    fn moving(&self) -> bool {
        self.reveal.is_some()
            || self.ring.is_some()
            || self.tone.is_some()
            || self.placeholder.is_some()
            || self.caps.is_some()
            || self.disabled.is_some()
            || self.dots.iter().any(Option::is_some)
    }
}

impl Default for FieldMotion {
    fn default() -> Self {
        Self::SETTLED
    }
}

impl core::fmt::Debug for FieldMotion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("FieldMotion")
            .field("reveal", &self.reveal)
            .field("ring", &self.ring)
            .field("tone", &self.tone.map(|(_, mix)| mix))
            .field("placeholder", &self.placeholder)
            .field("caps", &self.caps)
            .field("disabled", &self.disabled)
            .field("hint", &self.hint)
            .finish_non_exhaustive()
    }
}

/// One frame from [`FieldClock::observe`]: where the tweens stand, what
/// changed since the frame before, and when the next is due.
#[derive(Clone, Copy, PartialEq)]
pub struct FieldFrame {
    /// Set as [`FieldView::motion`] before painting.
    pub motion: FieldMotion,
    /// Every pixel that differs from the frame observed before (the first
    /// frame: [`FieldGeometry::state_damage`]); empty when nothing does.
    /// Its position can encode the password's length: never log or send
    /// it anywhere but the surface's damage.
    pub damage: Rect,
    /// `Some(0)`: a tween is running, observe and paint again on the next
    /// frame. `Some(ms)`: nothing moves for `ms` (the spinner's next step,
    /// the hint's end). `None`: idle until the next event.
    pub wake_ms: Option<u32>,
}

impl core::fmt::Debug for FieldFrame {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("FieldFrame")
            .field("motion", &self.motion)
            .field(
                "damaged",
                &(self.damage.width > 0 && self.damage.height > 0),
            )
            .field("wake_ms", &self.wake_ms)
            .finish()
    }
}

/// The curves a tween can take: the look's (the spring with its bounce,
/// or ease-out) and plain ease-out.
#[derive(Clone, Copy)]
struct Ease {
    spring: bool,
    bounce: f32,
}

impl Ease {
    fn of(style: &FieldStyle) -> Self {
        Self {
            spring: style.curve == Curve::Spring,
            bounce: style.bounce,
        }
    }

    /// `progress` (0 to 1) eased: on the look's curve when `look`.
    fn at(self, progress: f32, look: bool) -> f32 {
        if look && self.spring {
            bounce_factor(progress, self.bounce)
        } else {
            easing_factor(progress, Easing::EaseOut)
        }
    }
}

/// One switch that tweens: its side, and the tween toward it from
/// `from` begun at `at` (none once `ms` is 0).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Flip {
    on: bool,
    from: f32,
    at: u32,
    ms: u32,
    look: bool,
}

impl Flip {
    fn settled(on: bool) -> Self {
        Self {
            on,
            ..Self::default()
        }
    }

    fn target(&self) -> f32 {
        if self.on { 1.0 } else { 0.0 }
    }

    /// The switch's level at `now` while its tween runs.
    fn level(&self, now: u32, ease: Ease) -> Option<f32> {
        let elapsed = elapsed_ms(now, self.at);
        if elapsed >= self.ms {
            return None;
        }
        let eased = ease.at(elapsed as f32 / self.ms as f32, self.look);
        Some(self.from + (self.target() - self.from) * eased)
    }

    /// Turns the switch to `on` at `now`, tweening `ms` from where it is.
    fn set(&mut self, on: bool, now: u32, ms: u32, look: bool, ease: Ease) {
        if on == self.on {
            return;
        }
        let from = self.level(now, ease).unwrap_or(self.target());
        *self = Self {
            on,
            from,
            at: now,
            ms,
            look,
        };
    }

    /// Forgets a tween that has landed, so a clock that wraps never
    /// replays it.
    fn settle(&mut self, now: u32) {
        if elapsed_ms(now, self.at) >= self.ms {
            self.ms = 0;
        }
    }
}

/// The ring's color as it turns from one role to another.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ToneFlip {
    tone: Tone,
    from: Color,
    at: u32,
    ms: u32,
    look: bool,
}

impl Default for ToneFlip {
    fn default() -> Self {
        Self {
            tone: Tone::default(),
            from: Color { r: 0, g: 0, b: 0 },
            at: 0,
            ms: 0,
            look: false,
        }
    }
}

impl ToneFlip {
    fn level(&self, now: u32, ease: Ease) -> Option<(Color, f32)> {
        let elapsed = elapsed_ms(now, self.at);
        if elapsed >= self.ms {
            return None;
        }
        Some((
            self.from,
            ease.at(elapsed as f32 / self.ms as f32, self.look),
        ))
    }

    fn set(
        &mut self,
        tone: Tone,
        now: u32,
        (ms, look): (u32, bool),
        ease: Ease,
        style: &FieldStyle,
    ) {
        if tone == self.tone {
            return;
        }
        let here = style.tone(self.tone);
        let from = match self.level(now, ease) {
            Some((from, mix)) => from.mix(here, unit(mix)),
            None => here,
        };
        *self = Self {
            tone,
            from,
            at: now,
            ms,
            look,
        };
    }

    fn settle(&mut self, now: u32) {
        if elapsed_ms(now, self.at) >= self.ms {
            self.ms = 0;
        }
    }
}

/// When the layout hint showed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Hint {
    #[default]
    Never,
    Since(u32),
    Over,
}

/// Everything a frame's pixels depend on, grouped by what a change to it
/// repaints: the clock's memory of the frame before.
#[derive(Clone, Copy, PartialEq)]
struct Picture {
    at: (u32, u32),
    geometry: FieldGeometry,
    /// The field's box, its ring and shadow, the caret's focus, and so
    /// the row and label beside it: what the field shows (active, ring,
    /// its tone, disabled), focus, state and reduced motion (the lift,
    /// the dots' scale), the levels of the reveal, ring, tone and
    /// dimming, and the shake.
    whole: Whole,
    /// The placeholder and the prompt it says.
    interior: (Option<f32>, u64),
    /// The glyph, ⇪'s fade and the chip.
    trailing: (Slot, Option<f32>, u64),
    dots: [Option<(usize, f32)>; DOT_BATCHES],
    /// "Caps Lock is on", the hint shown and what it says.
    row: (bool, bool, u64),
    label: u64,
    mask: MaskState,
}

/// The parts of a [`Picture`] that move the whole field.
type Whole = (
    (bool, bool, Tone, bool),
    (bool, PasswordFieldState, bool),
    [Option<f32>; 3],
    Option<(Color, f32)>,
    i64,
);

/// The tweens' memory across frames: what the field showed and when each
/// switch last flipped. One per field, kept as long as the field is (the
/// layout hint shows once in that life). Feed it every frame with
/// [`FieldClock::observe`].
///
/// `Debug` says nothing of the entry (its length, or when keys landed).
#[derive(Clone, Default)]
pub struct FieldClock {
    seen: Option<Picture>,
    active: Flip,
    ring: Flip,
    tone: ToneFlip,
    empty: Flip,
    caps: Flip,
    disabled: Flip,
    /// The characters shown, and the dot batches scaling in, oldest
    /// first: `(first dot, when)`.
    chars: usize,
    dots: [Option<(usize, u32)>; DOT_BATCHES],
    hint: Hint,
}

impl core::fmt::Debug for FieldClock {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("FieldClock")
            .field("seen", &self.seen.is_some())
            .field("hint", &self.hint)
            .finish_non_exhaustive()
    }
}

impl FieldClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records the frame `painter` is about to draw at `now_ms`: `view`
    /// (its `motion` is ignored) over `mask` (from [`MaskState::of`], or
    /// [`MaskState::of_text`] for an echoed prompt), the field resting at
    /// `at`. Returns the motion to paint it with, the damage since the
    /// frame observed before, and when to come back.
    ///
    /// The damage covers what changed in `view`, `mask` and `at`: a new
    /// look, style or painter changes pixels this cannot see, so after
    /// one the caller repaints the whole field.
    pub fn observe(
        &mut self,
        painter: &FieldPainter,
        now_ms: u32,
        view: &FieldView<'_>,
        mask: MaskState,
        at: (u32, u32),
    ) -> FieldFrame {
        let now = now_ms;
        let style = painter.style();
        let ease = Ease::of(style);
        let reduced = view.reduced_motion;
        let shown = Shown::of(view, mask.chars);
        let chars = if shown.empty { 0 } else { mask.chars };
        if self.seen.is_none() {
            self.active = Flip::settled(shown.active);
            self.ring = Flip::settled(shown.ring);
            self.tone = ToneFlip {
                tone: shown.tone,
                ..ToneFlip::default()
            };
            self.empty = Flip::settled(shown.empty);
            self.caps = Flip::settled(shown.slot == Slot::Caps);
            self.disabled = Flip::settled(shown.disabled);
            self.chars = chars;
        }
        for flip in [
            &mut self.active,
            &mut self.ring,
            &mut self.empty,
            &mut self.caps,
            &mut self.disabled,
        ] {
            flip.settle(now);
        }
        self.tone.settle(now);

        let within = |ms: u32| if reduced { ms.min(REDUCED_MS) } else { ms };
        // The capsule's transitions (fill, shadow, lift, ring): the
        // reveal's length and curve toward active, the return's toward
        // rest.
        let boxed = if shown.active {
            (within(REVEAL_MS), !reduced)
        } else {
            (within(REST_MS), false)
        };
        let at_once = matches!(
            view.state,
            PasswordFieldState::Checking | PasswordFieldState::Failed
        );
        let ring = if at_once { (0, false) } else { boxed };
        self.active.set(shown.active, now, boxed.0, boxed.1, ease);
        self.ring.set(shown.ring, now, ring.0, ring.1, ease);
        self.tone.set(shown.tone, now, ring, ease, style);
        self.empty
            .set(shown.empty, now, within(REVEAL_MS), false, ease);
        let caps = shown.slot == Slot::Caps;
        self.caps.set(
            caps,
            now,
            if caps { 0 } else { MESSAGE_OUT_MS },
            false,
            ease,
        );
        self.disabled
            .set(shown.disabled, now, within(REST_MS), false, ease);
        self.track_dots(now, chars, reduced || mask.is_echo());

        if self.hint == Hint::Never
            && view.focused
            && view.layout.is_some()
            && view.layout_name.is_some()
        {
            self.hint = Hint::Since(now);
        }
        let mut hint_left = None;
        if let Hint::Since(since) = self.hint {
            let elapsed = elapsed_ms(now, since);
            if elapsed < LAYOUT_HINT_MS {
                hint_left = Some(LAYOUT_HINT_MS - elapsed);
            } else {
                self.hint = Hint::Over;
            }
        }

        let mut dots = [None; DOT_BATCHES];
        for (slot, batch) in dots.iter_mut().zip(self.dots) {
            *slot = batch.and_then(|(from, since)| {
                let elapsed = elapsed_ms(now, since);
                (elapsed < DOT_MS).then(|| {
                    let eased = easing_factor(elapsed as f32 / DOT_MS as f32, Easing::EaseOut);
                    (from, DOT_FROM + (1.0 - DOT_FROM) * eased)
                })
            });
        }
        let motion = FieldMotion {
            reveal: self.active.level(now, ease),
            ring: self.ring.level(now, ease),
            tone: self.tone.level(now, ease),
            placeholder: self.empty.level(now, ease),
            caps: self.caps.level(now, ease),
            disabled: self.disabled.level(now, ease),
            dots,
            hint: hint_left.is_some(),
        };

        let geometry = painter.geometry(view);
        let shake = if view.state == PasswordFieldState::Failed {
            (shake_offset(view.elapsed_ms, reduced) * geometry.scale()).round() as i64
        } else {
            0
        };
        let picture = Picture {
            at,
            geometry,
            whole: (
                (shown.active, shown.ring, shown.tone, shown.disabled),
                (view.focused, view.state, view.reduced_motion),
                [motion.reveal, motion.ring, motion.disabled],
                motion.tone,
                shake,
            ),
            interior: (motion.placeholder, hash(view.prompt)),
            trailing: (shown.slot, motion.caps, view.layout.map_or(0, hash)),
            dots: motion.dots,
            row: (
                shown.caps_line,
                motion.hint && shown.hint_room && view.layout_name.is_some(),
                view.layout_name.map_or(0, hash) ^ view.layout_switch.map_or(1, hash),
            ),
            label: hash(view.prompt),
            mask,
        };
        let damage = match self.seen.replace(picture) {
            None => geometry.state_damage(at.0, at.1),
            Some(before) => damage(&before, &picture),
        };

        let mut wake = motion.moving().then_some(0u32);
        let mut sooner = |ms: Option<u32>| {
            if let Some(ms) = ms {
                wake = Some(wake.map_or(ms, |w: u32| w.min(ms)));
            }
        };
        if !reduced {
            match view.state {
                PasswordFieldState::Failed if view.elapsed_ms < SHAKE.ms => sooner(Some(0)),
                PasswordFieldState::Checking => sooner(spinner_wake(view.elapsed_ms)),
                _ => {}
            }
        }
        sooner(hint_left);
        FieldFrame {
            motion,
            damage,
            wake_ms: wake,
        }
    }

    /// Follows the dots: a rise in `chars` is a new batch scaling in from
    /// the old count; batches past the count (erased) or landed go.
    fn track_dots(&mut self, now: u32, chars: usize, still: bool) {
        let mut kept = [None; DOT_BATCHES];
        let mut n = 0;
        for (from, since) in self.dots.into_iter().flatten() {
            if !still && from < chars && elapsed_ms(now, since) < DOT_MS {
                kept[n] = Some((from, since));
                n += 1;
            }
        }
        if !still && chars > self.chars {
            if n == DOT_BATCHES {
                kept.rotate_left(1);
                n -= 1;
            }
            kept[n] = Some((self.chars, now));
        }
        self.dots = kept;
        self.chars = chars;
    }
}

/// What changed from `before` to `after`.
fn damage(before: &Picture, after: &Picture) -> Rect {
    let g = &after.geometry;
    let (x, y) = after.at;
    if before.at != after.at || before.geometry != after.geometry {
        let old = before.geometry.state_damage(before.at.0, before.at.1);
        return union(old, g.state_damage(x, y));
    }
    if before.whole != after.whole {
        return g.state_damage(x, y);
    }
    let mut damage = g.keystroke_damage(x, y, before.mask, after.mask);
    if before.interior != after.interior {
        damage = union(damage, g.interior(x, y));
    }
    if before.trailing != after.trailing {
        damage = union(damage, g.trailing(x, y));
    }
    if before.dots != after.dots {
        let first = before
            .dots
            .iter()
            .chain(&after.dots)
            .flatten()
            .map(|(from, _)| *from)
            .min();
        if let Some(from) = first {
            let chars = before.mask.chars.max(after.mask.chars);
            damage = union(damage, g.dots_rect(x, y, from, chars));
        }
    }
    if before.row != after.row {
        damage = union(damage, g.row_rect(x, y));
    }
    if before.label != after.label {
        damage = union(damage, g.label_rect(x, y));
    }
    if damage.width == 0 || damage.height == 0 {
        NO_DAMAGE
    } else {
        damage
    }
}

/// 0 to 1 as a byte.
fn unit(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// FNV-1a over `text`: whether a string the frame draws changed.
fn hash(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    hash
}
