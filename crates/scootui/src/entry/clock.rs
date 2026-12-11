//! The lock screen's and the greeter's big clock and its date, drawn: the
//! lab auth kit's `Clock` (`lab/src/scene/auth/Clock.vue`) in the
//! [`auth`](crate::surface::auth) tokens.
//!
//! - The time at [`clock_px`](crate::surface::auth::clock_px) of the
//!   output, light (300) on a dark look and regular (400) on a light one,
//!   at the display optical size (Inter Display) when the text has a
//!   display face (the app loads one for [`TIME_WEIGHTS`] through
//!   `font::Spec::display`; else the text face), tracked −0.03 em, on a
//!   0.92 em line, with tabular digits so it never jitters. 24-hour shows `09:05`; 12-hour shows `9:05` with no AM/PM
//!   (the date anchors the day). [`HourCycle::from_env`] reads which from
//!   `LC_TIME`.
//! - The colon is two dots drawn by hand (scootui has no `calt`): each
//!   [`COLON_DOT_LIGHT_PERMILLE`] (or the regular one) of the size across,
//!   [`COLON_GAP_PERMILLE`] apart, centered on the digits' cap height in a
//!   0.26 em box, `foreground` at 70 %.
//! - The date in full `foreground`: the editorial kicker above it
//!   ([`KICKER`] px, 600, capitals tracked 0.08 em), or over or under it
//!   at [`date_px`](crate::surface::auth::date_px) (500) in the centered
//!   layouts, or after it on one line on a short output (`14:07 · Tue,
//!   Dec 1`). English names, the year left out: "Tuesday, December 1".
//!
//! Minutes only: [`next_tick_ms`] is the one wake, once a minute. A tick
//! repaints [`ClockPainter::damage`]: the time's rect, which is the same
//! for every minute (it holds two hour digits whichever the hour), and the
//! date's at midnight. [`ClockPainter::paint`] allocates nothing once the
//! glyphs are cached, which the tests pin.

use scoot_rt::tz::tzif::{civil_from_days, weekday};

use super::field_glyph::draw_disc;
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::{
    CLOCK_MAX, COLON_DOT_LIGHT_PERMILLE, COLON_DOT_REGULAR_PERMILLE, COLON_GAP_PERMILLE, KICKER,
    date_px,
};
use crate::text::{Digits, Face, Run, Text};

/// The time's line height, in ems (the lab's `line-height: 0.92`).
const TIME_LINE: f32 = 0.92;
/// The time's letter spacing, in ems: Inter Display's tighter spacing,
/// approximated on Inter as the lab does.
const TIME_TRACKING: f32 = -0.03;
/// The time's left bearing at display size, pulled onto the column (the
/// lab's `margin-left: -0.045em`).
const TIME_PULL: f32 = 0.045;
/// The colon's box: its width and height (the cap height, Inter's), in ems.
const COLON_WIDTH: f32 = 0.26;
const CAP_HEIGHT: f32 = 0.727;
/// The colon's alpha (70 %).
const COLON_ALPHA: u8 = 179;
/// The date's and the kicker's line height, in ems.
const DATE_LINE: f32 = 1.2;
/// The kicker's weight and letter spacing, in ems.
const KICKER_WEIGHT: u16 = 600;
const KICKER_TRACKING: f32 = 0.08;
/// The date's weight in the centered and inline layouts.
const DATE_WEIGHT: u16 = 500;
/// The inline date's size, in ems of the time.
const INLINE_DATE: f32 = 0.36;
/// The smallest date, in logical pixels, however small the clock.
const DATE_MIN: u32 = 12;
/// The time's weight on a dark look and on a light one.
const LIGHT: u16 = 300;
const REGULAR: u16 = 400;
/// The time's weights, dark look first: what an app drawing the clock
/// passes as `font::Spec::display`.
pub const TIME_WEIGHTS: [u16; 2] = [LIGHT, REGULAR];
/// Room either side of the time's advances for a glyph's overhang, in
/// ems: what its damage adds.
const INK_SLACK: f32 = 0.06;

/// Indexed by `scoot_rt`'s `weekday` (0 is Sunday).
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// Room for the longest date: "Wednesday, September 30", and the inline
/// date's separator.
const DATE_BYTES: usize = 32;

/// 12- or 24-hour time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HourCycle {
    #[default]
    H24,
    H12,
}

/// The territories whose English locales write a 12-hour clock.
const TWELVE_HOUR: &[&str] = &["en_US", "en_CA", "en_AU", "en_NZ", "en_PH", "en_IN"];

impl HourCycle {
    /// From a locale name (`en_US.UTF-8`): 12-hour for the English
    /// locales of the territories that write one, else 24-hour (`C`,
    /// `POSIX` and anything unknown included).
    pub fn for_locale(locale: &str) -> Self {
        let base = locale.split(['.', '@']).next().unwrap_or("");
        if TWELVE_HOUR.contains(&base) {
            Self::H12
        } else {
            Self::H24
        }
    }

    /// From the process's `LC_ALL`, else `LC_TIME`, else `LANG` (the
    /// first that is set and not empty, as POSIX resolves `LC_TIME`).
    pub fn from_env() -> Self {
        ["LC_ALL", "LC_TIME", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .map_or(Self::H24, |locale| Self::for_locale(&locale))
    }
}

/// One local minute: what the clock shows. Made by [`ClockTime::new`]
/// (checked) or [`ClockTime::from_local_seconds`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockTime {
    hour: u8,
    minute: u8,
    /// 0 is Sunday.
    weekday: u8,
    /// 1 to 12.
    month: u8,
    day: u8,
}

impl ClockTime {
    /// `hour` (0 to 23) and `minute` on `weekday` (0 is Sunday) the
    /// `day` (1 to 31) of `month` (1 to 12); `None` for anything out of
    /// range.
    pub fn new(hour: u8, minute: u8, weekday: u8, month: u8, day: u8) -> Option<Self> {
        (hour < 24
            && minute < 60
            && weekday < 7
            && (1..=12).contains(&month)
            && (1..=31).contains(&day))
        .then_some(Self {
            hour,
            minute,
            weekday,
            month,
            day,
        })
    }

    /// The minute holding `local`, seconds since 1970 in local time (Unix
    /// time plus the zone's offset, as `scoot_rt::tz` gives it). Any
    /// `i64` is accepted.
    pub fn from_local_seconds(local: i64) -> Self {
        let days = local.div_euclid(86_400);
        let secs = local.rem_euclid(86_400);
        let (_, month, day) = civil_from_days(days);
        // Each is in range by construction, so the narrowings cannot
        // truncate.
        Self {
            hour: (secs / 3600) as u8,
            minute: (secs % 3600 / 60) as u8,
            weekday: weekday(days) as u8,
            month: month as u8,
            day: day as u8,
        }
    }

    /// The hour as `cycle` writes it: 0 to 23, or 1 to 12.
    fn hour_in(self, cycle: HourCycle) -> u8 {
        match cycle {
            HourCycle::H24 => self.hour,
            HourCycle::H12 => match self.hour % 12 {
                0 => 12,
                h => h,
            },
        }
    }

    /// The hour's digits and the minute's, in `buf`: `09` and `05` in
    /// 24-hour time, `9` and `05` in 12-hour.
    fn digits(self, cycle: HourCycle, buf: &mut [u8; 4]) -> (&str, &str) {
        let hour = self.hour_in(cycle);
        let pad = cycle == HourCycle::H24 || hour >= 10;
        *buf = [
            b'0' + hour / 10,
            b'0' + hour % 10,
            b'0' + self.minute / 10,
            b'0' + self.minute % 10,
        ];
        let (hh, mm) = buf.split_at(2);
        let hh = if pad { hh } else { &hh[1..] };
        // ASCII digits.
        (
            core::str::from_utf8(hh).unwrap_or(""),
            core::str::from_utf8(mm).unwrap_or(""),
        )
    }

    /// The date as `layout` writes it, in `buf`: "Tuesday, December 1",
    /// in capitals for the kicker, and " · Tue, Dec 1" after an inline
    /// time.
    fn date(self, layout: ClockLayout, buf: &mut [u8; DATE_BYTES]) -> &str {
        let weekday = WEEKDAYS
            .get(usize::from(self.weekday))
            .copied()
            .unwrap_or("");
        let month = MONTHS
            .get(usize::from(self.month).wrapping_sub(1))
            .copied()
            .unwrap_or("");
        let short = |name: &'static str| name.get(..3).unwrap_or(name);
        let digits = [b'0' + self.day / 10, b'0' + self.day % 10];
        let day: &[u8] = if self.day >= 10 {
            &digits
        } else {
            &digits[1..]
        };
        let (lead, weekday, month): (&[u8], &str, &str) = match layout {
            // No-break spaces either side of the middle dot.
            ClockLayout::Inline => (
                "\u{a0}\u{b7}\u{a0}".as_bytes(),
                short(weekday),
                short(month),
            ),
            _ => (b"", weekday, month),
        };
        let upper = layout == ClockLayout::Kicker;
        let mut len = 0;
        for part in [lead, weekday.as_bytes(), b", ", month.as_bytes(), b" ", day] {
            for &b in part {
                let Some(slot) = buf.get_mut(len) else { break };
                *slot = if upper { b.to_ascii_uppercase() } else { b };
                len += 1;
            }
        }
        // Whole characters (the buffer holds the longest date).
        core::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
    }
}

/// How long from `now_ms` (milliseconds since 1970, Unix time) to the
/// next minute boundary: the clock's one wake. Never 0 (a call exactly on
/// the boundary waits for the next), at most 60 000. Arm the timer on the
/// realtime clock so a suspend, an NTP step or a zone change re-reads it.
pub fn next_tick_ms(now_ms: i64) -> u32 {
    // In 1..=60_000, so the narrowing cannot truncate.
    (60_000 - now_ms.rem_euclid(60_000)) as u32
}

/// Where the date goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockLayout {
    /// The editorial kicker: the date in capitals above the time.
    #[default]
    Kicker,
    /// The centered layouts: the date over the time ...
    Above,
    /// ... or under it.
    Below,
    /// One line on a short output: "14:07 · Tue, Dec 1", the date at
    /// 36 % of the time's size.
    Inline,
}

/// Which edge the clock's lines share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// One frame's worth of what the clock shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockView {
    pub time: ClockTime,
    pub cycle: HourCycle,
    pub layout: ClockLayout,
    pub align: ClockAlign,
}

/// One line's place: its band's top and height, and its em, in device
/// pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    top: f32,
    height: f32,
    em: f32,
}

/// The clock's lines for a layout: the date's band and the time's.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bands {
    date: Band,
    time: Band,
}

/// Draws the clock. Build once per look, size and scale.
#[derive(Debug, Clone)]
pub struct ClockPainter {
    foreground: Color,
    /// The time's weight: light on a dark look, regular on a light one.
    weight: u16,
    /// The colon's dot, across, in thousandths of the size.
    dot_permille: u32,
    /// The clock's size and the centered layouts' date size, in logical
    /// pixels.
    size: u32,
    date: u32,
    scale: f32,
}

impl ClockPainter {
    /// A painter for a clock `size` logical pixels tall
    /// ([`clock_px`](crate::surface::auth::clock_px) of the output's
    /// height), in `foreground`, light on a `dark` look, at `scale`
    /// (device pixels per logical pixel times the text scale; clamped to
    /// 1..=4).
    pub fn new(foreground: Color, dark: bool, size: u32, scale: f32) -> Self {
        let scale = if scale.is_finite() {
            scale.clamp(1.0, 4.0)
        } else {
            1.0
        };
        // Never past the tokens' largest, which `clock_px` never exceeds.
        let size = size.min(CLOCK_MAX);
        Self {
            foreground,
            weight: if dark { LIGHT } else { REGULAR },
            dot_permille: if dark {
                COLON_DOT_LIGHT_PERMILLE
            } else {
                COLON_DOT_REGULAR_PERMILLE
            },
            size,
            date: date_px(size).max(DATE_MIN),
            scale,
        }
    }

    fn px(&self, n: u32) -> f32 {
        (n as f32 * self.scale).round()
    }

    fn time_run(&self) -> Run {
        Run::new(self.px(self.size))
            .with_face(Face::weight(self.weight).with_display(true))
            .with_digits(Digits::Tabular)
    }

    /// The date's run and letter spacing for `layout`.
    fn date_set(&self, layout: ClockLayout) -> (Run, f32) {
        match layout {
            ClockLayout::Kicker => {
                let em = self.px(KICKER);
                (
                    Run::new(em).with_face(Face::weight(KICKER_WEIGHT)),
                    em * KICKER_TRACKING,
                )
            }
            ClockLayout::Above | ClockLayout::Below => (
                Run::new(self.px(self.date)).with_face(Face::weight(DATE_WEIGHT)),
                0.0,
            ),
            ClockLayout::Inline => (
                Run::new(self.px(self.size) * INLINE_DATE).with_face(Face::weight(DATE_WEIGHT)),
                0.0,
            ),
        }
    }

    /// The bands from the clock's top, as the lab's column stacks them.
    fn bands(&self, layout: ClockLayout) -> Bands {
        let px = self.px(self.size);
        let (date_run, _) = self.date_set(layout);
        let date_h = date_run.em * DATE_LINE;
        let time_h = px * TIME_LINE;
        match layout {
            ClockLayout::Kicker | ClockLayout::Above => {
                let gap = if layout == ClockLayout::Kicker {
                    (px * 0.02).round()
                } else {
                    (px * 0.1).round()
                };
                Bands {
                    date: Band {
                        top: 0.0,
                        height: date_h,
                        em: date_run.em,
                    },
                    time: Band {
                        top: date_h + gap,
                        height: time_h,
                        em: px,
                    },
                }
            }
            ClockLayout::Below => Bands {
                time: Band {
                    top: 0.0,
                    height: time_h,
                    em: px,
                },
                date: Band {
                    top: time_h + (px * 0.04).round(),
                    height: date_h,
                    em: date_run.em,
                },
            },
            // The date sits on the time's line and baseline.
            ClockLayout::Inline => {
                let time = Band {
                    top: 0.0,
                    height: time_h,
                    em: px,
                };
                Bands { date: time, time }
            }
        }
    }

    /// The time's width for an hour of `hour_digits` digits: each digit
    /// its tabular advance plus the tracking, and the colon's box.
    fn time_width(&self, text: &Text, hour_digits: u32) -> f32 {
        let run = self.time_run();
        let digit = text.advance_run('0', run) + run.em * TIME_TRACKING;
        digit * (hour_digits + 2) as f32 + run.em * COLON_WIDTH
    }

    /// Where a line `width` wide starts for the clock anchored at `x`
    /// (its left edge, its center or its right edge, by `align`), shifted
    /// by `margin` as a CSS left margin shifts a flex item.
    fn start(align: ClockAlign, x: u32, width: f32, margin: f32) -> f32 {
        let x = x as f32;
        match align {
            ClockAlign::Left => x + margin,
            ClockAlign::Center => x - (width + margin) / 2.0 + margin,
            ClockAlign::Right => x - width,
        }
    }

    /// The date's width, in device pixels.
    fn date_width(&self, text: &Text, view: &ClockView) -> f32 {
        let (run, tracking) = self.date_set(view.layout);
        let mut buf = [0u8; DATE_BYTES];
        let date = view.time.date(view.layout, &mut buf);
        text.measure_run(None, date, run) as f32 + Text::tracking_extra(date, tracking)
    }

    /// The date's extent, `(left, width)` in device pixels: its own line,
    /// or after the time on an inline one.
    fn date_span(&self, text: &Text, view: &ClockView, x: u32) -> (f32, f32) {
        let width = self.date_width(text, view);
        if view.layout == ClockLayout::Inline {
            let (left, time) = self.inline_time(text, view, x);
            return (left + time, width);
        }
        (Self::start(view.align, x, width, 0.0), width)
    }

    /// An inline clock's time: `(left, width)`, the whole line aligned.
    fn inline_time(&self, text: &Text, view: &ClockView, x: u32) -> (f32, f32) {
        let mut digits = [0u8; 4];
        let (hh, _) = view.time.digits(view.cycle, &mut digits);
        let time = self.time_width(text, hh.len() as u32);
        let line = time + self.date_width(text, view);
        let pull = -self.px(self.size) * TIME_PULL;
        (Self::start(view.align, x, line, pull), time)
    }

    /// The time's rect for the clock anchored at `(x, y)`: the same for
    /// every minute and either hour cycle's digits (it holds two hour
    /// digits), what a tick repaints.
    /// An inline clock's time shares its line with the date, which moves
    /// with the hour's digits: its rect is the whole line's.
    pub fn time_rect(&self, text: &Text, view: &ClockView, x: u32, y: u32) -> Rect {
        let band = self.bands(view.layout).time;
        if view.layout == ClockLayout::Inline {
            let (left, time) = self.inline_time(text, view, x);
            let width = time + self.date_width(text, view);
            let slack = band.em * INK_SLACK;
            return span_rect(
                left - slack,
                width + 2.0 * slack,
                y as f32 + band.top,
                band.height,
            );
        }
        let wide = self.time_width(text, 2);
        let pull = -band.em * TIME_PULL;
        let slack = band.em * INK_SLACK;
        let left = Self::start(view.align, x, wide, pull) - slack;
        // A one-digit hour sits inside: at the left edge, centered, or at
        // the right edge, as the two-digit one would.
        span_rect(left, wide + 2.0 * slack, y as f32 + band.top, band.height)
    }

    /// The date's rect (the kicker's) for the clock anchored at `(x, y)`.
    pub fn date_rect(&self, text: &Text, view: &ClockView, x: u32, y: u32) -> Rect {
        let band = self.bands(view.layout).date;
        let (left, width) = self.date_span(text, view, x);
        let slack = band.em * INK_SLACK;
        span_rect(
            left - slack,
            width + 2.0 * slack,
            y as f32 + band.top,
            band.height,
        )
    }

    /// Everything the clock draws, anchored at `(x, y)`: what its first
    /// frame, or a change of layout, alignment, look or size, repaints.
    pub fn rect(&self, text: &Text, view: &ClockView, x: u32, y: u32) -> Rect {
        union(
            self.time_rect(text, view, x, y),
            self.date_rect(text, view, x, y),
        )
    }

    /// What changed from `before` to `after` for the clock anchored at
    /// `(x, y)`: the time's rect for a new minute (or hour cycle), the
    /// two dates' rects for a new day, both for a new layout or
    /// alignment; empty when nothing did.
    pub fn damage(
        &self,
        text: &Text,
        before: &ClockView,
        after: &ClockView,
        x: u32,
        y: u32,
    ) -> Rect {
        if before == after {
            return Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            };
        }
        if before.layout != after.layout
            || before.align != after.align
            || after.layout == ClockLayout::Inline
        {
            return union(self.rect(text, before, x, y), self.rect(text, after, x, y));
        }
        let mut b = [0u8; 4];
        let mut a = [0u8; 4];
        let mut damage = Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        if before.time.digits(before.cycle, &mut b) != after.time.digits(after.cycle, &mut a) {
            damage = self.time_rect(text, after, x, y);
        }
        let mut db = [0u8; DATE_BYTES];
        let mut da = [0u8; DATE_BYTES];
        if before.time.date(before.layout, &mut db) != after.time.date(after.layout, &mut da) {
            damage = union(damage, self.date_rect(text, before, x, y));
            damage = union(damage, self.date_rect(text, after, x, y));
        }
        damage
    }

    /// Draws `view` anchored at `(x, y)`: `x` is the clock's left edge,
    /// its center or its right edge by [`ClockView::align`], `y` its top.
    /// Over what the canvas holds (the backdrop); clipped to the canvas.
    /// Allocates nothing once `text` has the glyphs cached.
    pub fn paint(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        view: &ClockView,
        x: u32,
        y: u32,
    ) {
        let bands = self.bands(view.layout);
        let clip = Span {
            x: 0,
            width: canvas.width(),
        };
        let top = y as f32;

        // The date.
        let (run, tracking) = self.date_set(view.layout);
        let mut buf = [0u8; DATE_BYTES];
        let date = view.time.date(view.layout, &mut buf);
        let (left, _) = self.date_span(text, view, x);
        // The inline date's band is the time's: it shares the baseline.
        let baseline = band_baseline(text, bands.date, top);
        text.draw_run_tracked(
            canvas,
            None,
            date,
            (run, tracking),
            left.round() as i64,
            baseline,
            self.foreground,
            clip,
        );

        // The time: the hour, the colon's dots, the minute.
        let run = self.time_run();
        let em = run.em;
        let tracking = em * TIME_TRACKING;
        let mut digits = [0u8; 4];
        let (hh, mm) = view.time.digits(view.cycle, &mut digits);
        let mut pen = if view.layout == ClockLayout::Inline {
            self.inline_time(text, view, x).0
        } else {
            let width = self.time_width(text, hh.len() as u32);
            Self::start(view.align, x, width, -em * TIME_PULL)
        };
        let baseline = band_baseline(text, bands.time, top);
        let step = text.advance_run('0', run) + tracking;
        text.draw_run_tracked(
            canvas,
            None,
            hh,
            (run, tracking),
            pen.round() as i64,
            baseline,
            self.foreground,
            clip,
        );
        pen += step * hh.len() as f32;
        self.paint_colon(canvas, (pen + em * COLON_WIDTH / 2.0, baseline), em);
        pen += em * COLON_WIDTH;
        text.draw_run_tracked(
            canvas,
            None,
            mm,
            (run, tracking),
            pen.round() as i64,
            baseline,
            self.foreground,
            clip,
        );
    }

    /// The colon: two dots about the stroke's width, `gap` apart, centered
    /// on `cx` and on the cap height above `baseline`.
    fn paint_colon(&self, canvas: &mut Canvas<'_>, (cx, baseline): (f32, i64), em: f32) {
        let dot = (em * self.dot_permille as f32 / 1000.0).round().max(2.0);
        let gap = (em * COLON_GAP_PERMILLE as f32 / 1000.0).round();
        let cy = baseline as f32 - em * CAP_HEIGHT / 2.0;
        let r = dot / 2.0;
        // Each dot from a whole pixel, so its edges are crisp.
        let left = (cx - r).round();
        for center in [cy - (gap + dot) / 2.0, cy + (gap + dot) / 2.0] {
            let top = (center - r).round();
            draw_disc(
                canvas,
                (left + r, top + r),
                r,
                self.foreground,
                COLON_ALPHA,
                |_| 255,
            );
        }
    }
}

/// The baseline that centers a line in `band` (the CSS line box's
/// half-leading), from the clock's `top`.
fn band_baseline(text: &Text, band: Band, top: f32) -> i64 {
    let metrics = text.metrics(band.em);
    let line = metrics.ascent - metrics.descent;
    (top + band.top + (band.height - line) / 2.0 + metrics.ascent).round() as i64
}

/// The whole-pixel rect holding `left..left + width` by `top..top +
/// height` (clamped at the canvas origin).
fn span_rect(left: f32, width: f32, top: f32, height: f32) -> Rect {
    let x0 = left.floor().max(0.0);
    let x1 = (left + width).ceil().max(x0);
    let y0 = top.floor().max(0.0);
    let y1 = (top + height).ceil().max(y0);
    // `as` saturates past u32.
    Rect {
        x: x0 as u32,
        y: y0 as u32,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
    }
}

fn union(a: Rect, b: Rect) -> Rect {
    super::field::union(a, b)
}
