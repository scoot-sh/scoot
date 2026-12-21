//! The message row's line under the password field: the lab auth kit's
//! `MessageLine` (`lab/src/scene/auth/MessageLine.vue`). Information
//! ("Unlocking…"), a quieter hint, a warning, an error (a failed attempt)
//! or a lockout with its countdown, always in `foreground` (`accent` and
//! `urgent` fail on a scrimmed wallpaper); errors, warnings and lockouts
//! at [`MESSAGE_WEIGHT`], information and hints at [`INFO_WEIGHT`], a
//! hint at 86 % (full under high contrast).
//!
//! The text is untrusted (PAM's) and goes through
//! [`bound_text`](crate::bound_text) when it arrives, never per frame:
//! [`LOCK_MESSAGE`](crate::bound_text::LOCK_MESSAGE) (two lines of 120
//! characters) on the lock screen, so pam_faillock's wait time shows, and
//! [`GREETER_MESSAGE`](crate::bound_text::GREETER_MESSAGE) (512 bytes) on
//! the greeter, which shows the newest
//! [`GREET_MAX_MESSAGES`](crate::bound_text::GREET_MAX_MESSAGES) of PAM's
//! messages ([`newest_messages`]). Drawn, it wraps at the field's width
//! onto at most two lines, the second ending in "…" when more is left.
//!
//! A lockout counts down on the caller's clock: once a minute while a
//! minute or more is left, measured back from the lockout's end, then once
//! a second ([`lockout_wake_ms`]), and "You can try again now." at the
//! end. PAM's own lockout text replaces scoot's line only for a known
//! account (the lock screen, a user picked from a list): for a typed
//! username the line is always scoot's uniform one, whatever PAM said,
//! because pam_faillock's text would confirm the account exists
//! ([`Account`]). With PAM's text the line does not change, and the only
//! wake is the lockout's end.
//!
//! A new line fades in over [`MESSAGE_IN_MS`] while the one it replaces
//! fades out over [`MESSAGE_OUT_MS`] in its place (both within
//! [`REDUCED_MS`] under reduced motion), ease-out, as the lab's keyed
//! transition does. [`MessageLine::observe`], fed every frame, says
//! whether the frame changed and when the next is due; nothing wakes once
//! the fades land, except a countdown.
//!
//! [`MessageLine::new`] reserves the line's buffers for its bound;
//! nothing after it allocates ([`MessageLine::set`], the countdown, the
//! paint), which the tests pin.

use scoot_rt::easing::{Easing, easing_factor};

use super::elapsed::elapsed_ms;
use super::field::{FieldGeometry, FieldStyle, RowShare};
use super::field_glyph::scale as scale_alpha;
use crate::bound_text::{Bound, GREET_MAX_MESSAGES, bound_text_into};
use crate::class::MAX_TEXT;
use crate::color::Color;
use crate::ellipsis::{Cut, cut_run_more};
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::{
    INFO_WEIGHT, MESSAGE_IN_MS, MESSAGE_LINE, MESSAGE_OUT_MS, MESSAGE_SIZE, MESSAGE_WEIGHT,
    REDUCED_MS,
};
use crate::text::{Face, Run, Text};

/// The busy line on the lock screen, after [`BUSY_DELAY_MS`](crate::surface::auth::BUSY_DELAY_MS).
pub const UNLOCKING: &str = "Unlocking…";
/// The busy line on the greeter.
pub const SIGNING_IN: &str = "Signing in…";
/// The busy line past [`BUSY_STOP_MS`](crate::surface::auth::BUSY_STOP_MS).
pub const STILL_CHECKING: &str = "Still checking…";
/// A failed attempt for a known account (the lock screen, a picked user).
pub const FAILED: &str = "That password didn't work. Try again.";
/// A failed attempt for a typed username: it never says which part was
/// wrong.
pub const FAILED_TYPED_NAME: &str = "Wrong username or password. Try again.";
/// The lockout's line once it is over.
pub const LOCKOUT_OVER: &str = "You can try again now.";

/// A hint's alpha (86 %): quieter by alpha, never by `dim`, which is
/// tuned for a surface and can fail on a wallpaper.
const HINT_ALPHA: u8 = 219;
/// The longest lockout line scoot writes, with room to spare.
const LOCKOUT_BYTES: usize = 64;
/// A lockout longer than a day is clamped to one: the countdown's clock
/// is a wrapping `u32` of milliseconds.
const LOCKOUT_MAX_MS: u32 = 86_400_000;

/// What the line says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// Information: the busy line, PAM's info text.
    Info,
    /// A quieter hint ("Type your password to unlock").
    Hint,
    /// A warning.
    Warning,
    /// A failed attempt: read first in the row.
    Error,
}

/// How the account being checked was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Account {
    /// Known to exist: the lock screen's user, or one picked from a list.
    /// PAM's lockout text may show.
    Known,
    /// A typed username (no list, or Other…): never PAM's lockout text,
    /// always scoot's uniform countdown.
    Typed,
}

/// What a line shows: one of the kinds, or a lockout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain(MessageKind),
    Lockout,
}

impl Kind {
    /// Read first in the row (before "Caps Lock is on").
    fn first(self) -> bool {
        matches!(self, Kind::Plain(MessageKind::Error) | Kind::Lockout)
    }

    fn weight(self) -> u16 {
        match self {
            Kind::Plain(MessageKind::Info | MessageKind::Hint) => INFO_WEIGHT,
            _ => MESSAGE_WEIGHT,
        }
    }
}

/// One line's text and its fade: in when it is the line shown, out when
/// it is the one leaving, from the level it had when the fade began.
#[derive(Clone, Default)]
struct Slot {
    kind: Option<Kind>,
    text: String,
    /// When its fade began, how long it runs (0 once it landed), and the
    /// level it began at.
    at: u32,
    ms: u32,
    from: f32,
}

impl Slot {
    /// How far the fade has got, 0 to 1 eased, at `now` (1 once it
    /// landed).
    fn progress(&self, now: u32) -> f32 {
        let elapsed = elapsed_ms(now, self.at);
        if elapsed >= self.ms {
            1.0
        } else {
            easing_factor(elapsed as f32 / self.ms as f32, Easing::EaseOut)
        }
    }

    /// The level fading in: from `from` up to 1.
    fn rising(&self, now: u32) -> f32 {
        self.from + (1.0 - self.from) * self.progress(now)
    }

    /// The level fading out: from `from` down to 0.
    fn falling(&self, now: u32) -> f32 {
        self.from * (1.0 - self.progress(now))
    }

    /// Forgets a fade that has landed, so a clock that wraps never
    /// replays it.
    fn settle(&mut self, now: u32) {
        if elapsed_ms(now, self.at) >= self.ms {
            self.ms = 0;
        }
    }
}

/// A lockout's countdown on the caller's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Countdown {
    set_at: u32,
    total_ms: u32,
    /// scoot's uniform line (else PAM's text, which never changes).
    uniform: bool,
    /// The end was reported.
    over: bool,
}

impl Countdown {
    fn left_ms(&self, now: u32) -> u32 {
        self.total_ms
            .saturating_sub(elapsed_ms(now, self.set_at).min(self.total_ms))
    }
}

/// One frame from [`MessageLine::observe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageFrame {
    /// The line's pixels differ from the frame observed before: repaint
    /// [`MessagePainter::damage`].
    pub changed: bool,
    /// `Some(0)`: a fade is running, observe and paint again on the next
    /// frame. `Some(ms)`: nothing changes for `ms` (a countdown's next
    /// step, or its end). `None`: idle until the next event.
    pub wake_ms: Option<u32>,
    /// The lockout ended on this frame (reported once): put the field back
    /// to idle and [`clear`](MessageLine::clear) or replace the line.
    pub expired: bool,
}

/// The message row's line: what it says, its fades and a lockout's
/// countdown. One per field, made once.
///
/// `Debug` gives the kind, not the text (it is PAM's, and can name the
/// account).
#[derive(Clone)]
pub struct MessageLine {
    bound: Bound,
    shown: Slot,
    leaving: Slot,
    /// Where new text is bounded before it is compared with the shown.
    scratch: String,
    countdown: Option<Countdown>,
    reduced_motion: bool,
    /// The levels drawn, `(shown, leaving)`, as of the last observe.
    levels: (f32, f32),
    /// What the last observed frame showed.
    seen: Option<Seen>,
}

/// Everything a frame's pixels depend on.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    shown: (Option<Kind>, u64, f32),
    leaving: (Option<Kind>, u64, f32),
}

impl core::fmt::Debug for MessageLine {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MessageLine")
            .field("kind", &self.shown.kind)
            .field("lockout", &self.countdown.is_some())
            .finish_non_exhaustive()
    }
}

/// The bytes [`bound_text_into`] can hold for `bound` while it works (it
/// cleans before it cuts), and the lockout line's: each of the line's
/// three buffers reserves this once.
fn capacity(bound: &Bound) -> usize {
    let max_chars = bound.max_chars.unwrap_or(usize::MAX);
    let budget = bound.max_bytes.min(max_chars.saturating_mul(4));
    budget
        .saturating_mul(8)
        .saturating_add(64 + 4)
        .max(LOCKOUT_BYTES)
}

impl MessageLine {
    /// An empty line whose untrusted text is bounded by `bound`
    /// ([`LOCK_MESSAGE`](crate::bound_text::LOCK_MESSAGE) on the lock
    /// screen, [`GREETER_MESSAGE`](crate::bound_text::GREETER_MESSAGE) on
    /// the greeter). Reserves its buffers; nothing after allocates.
    pub fn new(bound: Bound) -> Self {
        let room = capacity(&bound);
        Self {
            bound,
            shown: Slot {
                text: String::with_capacity(room),
                ..Slot::default()
            },
            leaving: Slot {
                text: String::with_capacity(room),
                ..Slot::default()
            },
            scratch: String::with_capacity(room),
            countdown: None,
            reduced_motion: false,
            levels: (0.0, 0.0),
            seen: None,
        }
    }

    /// Reduced motion: every fade within [`REDUCED_MS`].
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
    }

    fn fade(&self, ms: u32) -> u32 {
        if self.reduced_motion {
            ms.min(REDUCED_MS)
        } else {
            ms
        }
    }

    /// The line shown now moves to the leaving slot, fading out from the
    /// level it had reached (a line already leaving is dropped).
    fn retire(&mut self, now: u32) {
        if self.shown.kind.is_none() {
            return;
        }
        let level = self.shown.rising(now);
        core::mem::swap(&mut self.shown, &mut self.leaving);
        self.leaving.at = now;
        self.leaving.ms = self.fade(MESSAGE_OUT_MS);
        self.leaving.from = level;
        self.shown.kind = None;
        self.shown.text.clear();
        // Until the next observe, paint where the fades begin.
        self.levels = (0.0, level);
    }

    /// The scratch text, as `kind`, takes the shown line's place from
    /// `now`, fading in while the line it replaces fades out.
    fn replace(&mut self, now: u32, kind: Kind) {
        self.retire(now);
        core::mem::swap(&mut self.shown.text, &mut self.scratch);
        self.scratch.clear();
        self.shown.kind = Some(kind);
        self.shown.at = now;
        self.shown.ms = self.fade(MESSAGE_IN_MS);
        self.shown.from = 0.0;
        self.levels.0 = 0.0;
    }

    /// Shows `text` (untrusted: bounded here) as `kind` from `now`, fading
    /// in while the line it replaces fades out. The same kind and text as
    /// shown is no change; text that bounds to nothing clears the line.
    ///
    /// For a typed username the caller must already have dropped PAM's
    /// lockout text (pam_faillock's "Account temporarily locked…"): it
    /// says the account exists. A lockout goes through
    /// [`set_lockout`](Self::set_lockout) with [`Account::Typed`] instead.
    pub fn set(&mut self, now: u32, kind: MessageKind, text: &str) {
        self.countdown = None;
        bound_text_into(text, &self.bound, &mut self.scratch);
        if self.scratch.is_empty() {
            self.retire(now);
        } else if self.shown.kind != Some(Kind::Plain(kind)) || self.shown.text != self.scratch {
            self.replace(now, Kind::Plain(kind));
        }
        self.scratch.clear();
    }

    /// A lockout of `left_ms` from `now` for an account chosen as
    /// `account`. `pam` is PAM's own lockout text, shown (bounded) in
    /// place of scoot's line only for a [`Account::Known`] account; for a
    /// typed username it is ignored, and the line is scoot's uniform
    /// countdown. Clamped to a day.
    ///
    /// For a typed username, `left_ms` must come only from the greeter's
    /// own uniform backoff (the brief's §1.5), the same for every name,
    /// never from PAM or pam_faillock: a lockout that only a real account
    /// gets confirms the account exists.
    pub fn set_lockout(&mut self, now: u32, left_ms: u32, account: Account, pam: Option<&str>) {
        let total_ms = left_ms.min(LOCKOUT_MAX_MS);
        self.scratch.clear();
        if let (Account::Known, Some(pam)) = (account, pam) {
            bound_text_into(pam, &self.bound, &mut self.scratch);
        }
        let uniform = self.scratch.is_empty();
        if uniform {
            write_lockout(total_ms, &mut self.scratch);
        }
        self.countdown = Some(Countdown {
            set_at: now,
            total_ms,
            uniform,
            over: false,
        });
        if self.shown.kind != Some(Kind::Lockout) || self.shown.text != self.scratch {
            self.replace(now, Kind::Lockout);
        }
        self.scratch.clear();
    }

    /// Fades the line out from `now`.
    pub fn clear(&mut self, now: u32) {
        self.countdown = None;
        self.retire(now);
    }

    /// The shown line's kind: `None` for none, or for a lockout's
    /// countdown ([`Self::is_lockout`]).
    pub fn kind(&self) -> Option<MessageKind> {
        match self.shown.kind? {
            Kind::Plain(kind) => Some(kind),
            Kind::Lockout => None,
        }
    }

    /// Whether the shown line is a lockout's countdown.
    pub fn is_lockout(&self) -> bool {
        self.shown.kind == Some(Kind::Lockout)
    }

    /// The shown line's text as bounded (not one fading out), if any.
    pub fn text(&self) -> Option<&str> {
        self.shown.kind.map(|_| self.shown.text.as_str())
    }

    /// Records the frame at `now`: steps a countdown, runs the fades.
    /// Returns whether the line's pixels changed since the frame observed
    /// before, when to come back, and whether a lockout just ended. Call
    /// it before each paint: the paint draws the levels it found.
    pub fn observe(&mut self, now: u32) -> MessageFrame {
        let mut expired = false;
        let mut wake: Option<u32> = None;
        if let Some(mut countdown) = self.countdown {
            // Once over, over: a clock that wraps never restarts it.
            let left = if countdown.over {
                0
            } else {
                countdown.left_ms(now)
            };
            if left == 0 && !countdown.over {
                countdown.over = true;
                expired = true;
            }
            if countdown.uniform {
                write_lockout(left, &mut self.scratch);
                if self.shown.text != self.scratch {
                    self.replace(now, Kind::Lockout);
                }
                self.scratch.clear();
                wake = lockout_wake_ms(left);
            } else if left > 0 {
                wake = Some(left);
            }
            self.countdown = Some(countdown);
        }
        self.shown.settle(now);
        self.leaving.settle(now);
        if self.leaving.ms == 0 {
            self.leaving.kind = None;
        }
        let shown = if self.shown.kind.is_some() {
            self.shown.rising(now)
        } else {
            0.0
        };
        let leaving = if self.leaving.kind.is_some() {
            self.leaving.falling(now)
        } else {
            0.0
        };
        self.levels = (shown, leaving);
        if self.shown.ms > 0 || self.leaving.ms > 0 {
            wake = Some(0);
        }
        let seen = Seen {
            shown: (self.shown.kind, hash(&self.shown.text), shown),
            leaving: (self.leaving.kind, hash(&self.leaving.text), leaving),
        };
        let changed = self.seen.replace(seen) != Some(seen);
        MessageFrame {
            changed,
            wake_ms: wake,
            expired,
        }
    }
}

/// scoot's lockout line for `left_ms` left into `out` (cleared first):
/// minutes (rounded up) while a minute or more is left, then seconds, then
/// [`LOCKOUT_OVER`]. The lab's `lockoutText`.
fn write_lockout(left_ms: u32, out: &mut String) {
    use core::fmt::Write as _;
    out.clear();
    let seconds = left_ms.div_ceil(1000);
    if seconds == 0 {
        out.push_str(LOCKOUT_OVER);
        return;
    }
    let (n, unit) = if seconds >= 60 {
        (seconds.div_ceil(60), "minute")
    } else {
        (seconds, "second")
    };
    let plural = if n == 1 { "" } else { "s" };
    // Within the reserved capacity: at most 50 bytes for a day's minutes.
    let _ = write!(out, "Too many attempts. Try again in {n} {unit}{plural}.");
}

/// How long until a uniform lockout's line changes, `left_ms` before the
/// lockout ends: the next whole second while a minute or less is left,
/// else the next whole minute measured back from the end (not the clock's
/// minute). `None` once it is over. The lab's `lockoutWakeMs`.
pub fn lockout_wake_ms(left_ms: u32) -> Option<u32> {
    if left_ms == 0 {
        return None;
    }
    if left_ms <= 60_000 {
        return Some(match left_ms % 1000 {
            0 => 1000,
            r => r,
        });
    }
    Some(match left_ms % 60_000 {
        0 => 60_000,
        r => r,
    })
}

/// The newest [`GREET_MAX_MESSAGES`] of `messages` (oldest first): what
/// the greeter shows of a PAM conversation's messages, each on its own
/// [`MessageLine`] bounded by
/// [`GREETER_MESSAGE`](crate::bound_text::GREETER_MESSAGE).
///
/// For a typed username, filter PAM's lockout text out of `messages`
/// first: it says the account exists ([`MessageLine::set`]).
pub fn newest_messages<T>(messages: &[T]) -> &[T] {
    let from = messages.len().saturating_sub(GREET_MAX_MESSAGES);
    messages.get(from..).unwrap_or(&[])
}

/// Draws a [`MessageLine`] in the row under a field. Build once per look,
/// scale and field size.
#[derive(Debug, Clone)]
pub struct MessagePainter {
    foreground: Color,
    high_contrast: bool,
    width: u32,
    line: u32,
    em: f32,
}

/// Where a shown line's lines break: up to two `(start, end)` byte ranges
/// of its text, and whether more is left past the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Breaks {
    lines: [(usize, usize); 2],
    count: usize,
    more: bool,
}

impl MessagePainter {
    /// A painter for `style` at `scale` (the field's: device pixels per
    /// logical pixel times the text scale), as wide as the field
    /// (`compact` or not).
    pub fn new(style: &FieldStyle, scale: f32, compact: bool) -> Self {
        let g = FieldGeometry::new(scale, compact, false);
        Self {
            foreground: style.foreground,
            high_contrast: style.high_contrast,
            width: g.width,
            line: g.px(MESSAGE_LINE),
            em: g.px(MESSAGE_SIZE) as f32,
        }
    }

    fn run(&self, kind: Kind) -> Run {
        Run::new(self.em).with_face(Face::weight(kind.weight()))
    }

    /// How many lines (0 to 2) the shown line takes at this width.
    pub fn lines(&self, text: &Text, line: &MessageLine) -> u8 {
        match line.shown.kind {
            Some(kind) => self.breaks(text, &line.shown.text, self.run(kind)).count as u8,
            None => 0,
        }
    }

    /// What the shown line takes of the field's row
    /// ([`FieldView::row`](super::FieldView::row)): an error or a lockout
    /// is read first, its lines before "Caps Lock is on"; anything else
    /// follows it, in the layout hint's place.
    ///
    /// While one line fades out for another the larger share wins: a
    /// quieter line arriving as an error leaves is set after the error
    /// and "Caps Lock is on", not on them, and moves to its own place
    /// once the fade is over. A quieter line leaving as an error arrives
    /// fades where it was ([`paint`](Self::paint)); with Caps Lock on that
    /// is where "Caps Lock is on" now sits, where the lab fades it at the
    /// row's top instead (fidelity: auth-message-wrap).
    pub fn row_share(&self, text: &Text, line: &MessageLine) -> RowShare {
        let share = |slot: &Slot| match slot.kind {
            Some(kind) if kind.first() => {
                let lines = self.breaks(text, &slot.text, self.run(kind)).count;
                RowShare::First((lines as u8).max(1))
            }
            Some(_) => RowShare::Last,
            None => RowShare::None,
        };
        match (share(&line.shown), share(&line.leaving)) {
            (RowShare::First(a), RowShare::First(b)) => RowShare::First(a.max(b)),
            (RowShare::First(n), _) | (_, RowShare::First(n)) => RowShare::First(n),
            (RowShare::Last, _) | (_, RowShare::Last) => RowShare::Last,
            (RowShare::None, RowShare::None) => RowShare::None,
        }
    }

    /// What a changed frame repaints, for the row whose first line's top
    /// is `row_top` ([`FieldPainter::message_tops`](super::FieldPainter::message_tops)'s
    /// first) and whose left is `x`: the message's two lines read first,
    /// "Caps Lock is on" and the two read last. "Caps Lock is on" is the
    /// [`FieldPainter`](super::FieldPainter)'s to draw, and it moves when
    /// the share does: repaint the field over this rect too, not only the
    /// message.
    pub fn damage(&self, x: u32, row_top: u32) -> Rect {
        Rect {
            x,
            y: row_top,
            width: self.width,
            height: self.line.saturating_mul(5),
        }
    }

    /// Draws `line` from `x`: a line read first (an error, a lockout) at
    /// `tops.0`, any other at `tops.1`
    /// ([`FieldPainter::message_tops`](super::FieldPainter::message_tops)),
    /// the leaving one at its own kind's top (a quieter one where it was
    /// before a line read first arrived). Over what the canvas holds;
    /// nothing outside each line's band. Allocates nothing once `text` has
    /// the glyphs cached.
    pub fn paint(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        line: &MessageLine,
        x: u32,
        tops: (u32, u32),
    ) {
        let (shown, leaving) = line.levels;
        // A quieter line leaving keeps the top it had: when a line read
        // first arrives, the field's tops move the quieter place down by
        // that line's share, and the leaving one stays where it was.
        let first_lines = match line.shown.kind {
            Some(kind) if kind.first() => {
                let lines = self.breaks(text, &line.shown.text, self.run(kind)).count;
                self.line.saturating_mul((lines as u32).clamp(1, 2))
            }
            _ => 0,
        };
        for (slot, level, lift) in [
            (&line.leaving, leaving, first_lines),
            (&line.shown, shown, 0),
        ] {
            let Some(kind) = slot.kind else { continue };
            let mut alpha = (level.clamp(0.0, 1.0) * 255.0).round() as u8;
            if kind == Kind::Plain(MessageKind::Hint) && !self.high_contrast {
                alpha = scale_alpha(alpha, HINT_ALPHA);
            }
            if alpha == 0 {
                continue;
            }
            let top = if kind.first() {
                tops.0
            } else {
                // Never above the row, whatever tops the caller passes.
                tops.1.saturating_sub(lift).max(tops.0)
            };
            self.paint_text(canvas, text, &slot.text, self.run(kind), alpha, (x, top));
        }
    }

    fn paint_text(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        words: &str,
        run: Run,
        alpha: u8,
        (x, top): (u32, u32),
    ) {
        let breaks = self.breaks(text, words, run);
        let baseline = text.metrics(run.em).baseline(self.line);
        let clip = Span {
            x,
            width: self.width,
        };
        for (i, &(start, end)) in breaks.lines.iter().take(breaks.count).enumerate() {
            let band_top = top.saturating_add(self.line.saturating_mul(i as u32));
            let mut band = canvas.window(band_top, self.line);
            if band.height() == 0 {
                return;
            }
            let last = i + 1 == breaks.count;
            let mut buf = [0u8; MAX_TEXT];
            let shown = if last && breaks.more {
                // The rest of the paragraph, cut to the width, and "…"
                // even when it fits: a paragraph after it is left out.
                let rest = words.get(start..).unwrap_or("");
                let rest = rest.split('\n').next().unwrap_or("");
                match cut_run_more(text, rest, run, self.width, &mut buf) {
                    Cut::Fits => rest,
                    Cut::Blank => return,
                    Cut::Shown(cut) => cut,
                }
            } else {
                words.get(start..end).unwrap_or("")
            };
            text.draw_run_alpha(
                &mut band,
                shown,
                run,
                i64::from(x),
                baseline,
                (self.foreground, alpha),
                clip,
            );
        }
    }

    /// `words` broken greedily at spaces (and at its line breaks) onto at
    /// most two lines of the painter's width; a word wider than a line
    /// breaks between characters.
    fn breaks(&self, text: &Text, words: &str, run: Run) -> Breaks {
        let room = self.width as f32;
        let mut out = Breaks {
            lines: [(0, 0); 2],
            count: 0,
            more: false,
        };
        let mut offset = 0;
        for para in words.split('\n') {
            let base = offset;
            offset += para.len() + 1;
            let mut start = 0;
            while start < para.len() {
                if out.count == out.lines.len() {
                    out.more = true;
                    return out;
                }
                let rest = para.get(start..).unwrap_or("");
                let (end, next) = fit(text, rest, run, room);
                out.lines[out.count] = (base + start, base + start + end);
                out.count += 1;
                start += next;
            }
        }
        out
    }
}

/// How much of `line` fits in `room` device pixels set as `run`: the
/// bytes to draw (trailing space dropped) and where the next line starts.
/// At a space when one fits, else between characters; at least one
/// character.
fn fit(text: &Text, line: &str, run: Run, room: f32) -> (usize, usize) {
    let mut pen = 0.0f32;
    let mut space = None;
    for (i, c) in line.char_indices() {
        if c == ' ' {
            space = Some(i);
        }
        pen += text.advance_run(c, run);
        if pen.ceil() > room && i > 0 {
            return match space {
                Some(at) if at > 0 => (at, at + 1),
                _ => (i, i),
            };
        }
    }
    (line.len(), line.len())
}

/// FNV-1a over `text`: whether a line's words changed.
fn hash(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    hash
}
