//! The clock: its minute and its date, the hour cycle, the colon's hand
//! placement read back from pixels, the damage a tick repaints at
//! fractional scales, no allocation per paint, and its goldens.

use scootbg_mem::count_allocations;

use super::clock::{
    ClockAlign, ClockLayout, ClockPainter, ClockTime, ClockView, HourCycle, next_tick_ms,
};
use super::field_tests::{afterglow, color, linen, text};
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::clock_px;
use crate::testfont;
use crate::text::Text;
use ab_glyph::{FontArc, FontVec};

const BACKDROP: Color = Color {
    r: 30,
    g: 34,
    b: 40,
};

/// 2026-12-01 14:07:30, a Tuesday, as local seconds.
const TUESDAY: i64 = 1_796_134_050;

fn at(hour: u8, minute: u8) -> ClockTime {
    ClockTime::new(hour, minute, 2, 12, 1).unwrap()
}

fn view(time: ClockTime) -> ClockView {
    ClockView {
        time,
        cycle: HourCycle::H24,
        layout: ClockLayout::Kicker,
        align: ClockAlign::Left,
    }
}

fn painter(scale: f32) -> ClockPainter {
    let s = afterglow();
    ClockPainter::new(s.foreground, s.dark, 96, scale)
}

/// The clock painted into a fresh `w` x `h` canvas washed with the
/// backdrop, anchored at `(x, y)`.
fn paint(p: &ClockPainter, v: &ClockView, (w, h): (u32, u32), (x, y): (u32, u32)) -> Vec<u8> {
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
        p.paint(&mut canvas, &mut text(), v, x, y);
    }
    pixels
}

/// Every pixel that differs between `a` and `b` (both `w` wide) lies in
/// `rect`; returns how many differ.
fn diff_inside(a: &[u8], b: &[u8], w: u32, rect: Rect, what: &str) -> usize {
    let mut n = 0;
    // Row by row, so a row with no change is one comparison rather than a
    // walk of its pixels (the walk is slow in the unoptimized test build).
    let stride = w as usize * 4;
    for (y, (ra, rb)) in a.chunks(stride).zip(b.chunks(stride)).enumerate() {
        if ra == rb {
            continue;
        }
        for (x, (pa, pb)) in ra
            .as_chunks::<4>()
            .0
            .iter()
            .zip(rb.as_chunks::<4>().0)
            .enumerate()
        {
            if pa != pb {
                n += 1;
                let (x, y) = (x as u32, y as u32);
                assert!(
                    x >= rect.x
                        && x < rect.x + rect.width
                        && y >= rect.y
                        && y < rect.y + rect.height,
                    "{what}: ({x}, {y}) changed outside {rect:?}"
                );
            }
        }
    }
    n
}

/// Whether `outer` covers all of `inner`.
fn contains(outer: Rect, inner: Rect) -> bool {
    inner.width == 0
        || (inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.width <= outer.x + outer.width
            && inner.y + inner.height <= outer.y + outer.height)
}

fn hash(pixels: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in pixels {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[test]
fn a_local_moment_is_its_minute_and_date() {
    let t = ClockTime::from_local_seconds(TUESDAY);
    assert_eq!(t, ClockTime::new(14, 7, 2, 12, 1).unwrap());
    // The next 29 seconds are the same minute; the 30th is the next.
    assert_eq!(ClockTime::from_local_seconds(TUESDAY + 29), t);
    assert_eq!(
        ClockTime::from_local_seconds(TUESDAY + 30),
        ClockTime::new(14, 8, 2, 12, 1).unwrap()
    );
    // 1970-01-01 was a Thursday; the second before it a Wednesday.
    assert_eq!(
        ClockTime::from_local_seconds(0),
        ClockTime::new(0, 0, 4, 1, 1).unwrap()
    );
    assert_eq!(
        ClockTime::from_local_seconds(-1),
        ClockTime::new(23, 59, 3, 12, 31).unwrap()
    );
    for t in [i64::MIN, i64::MAX, i64::MIN / 2, i64::MAX / 2] {
        let _ = ClockTime::from_local_seconds(t);
    }
}

#[test]
fn an_out_of_range_moment_is_refused() {
    assert!(ClockTime::new(24, 0, 0, 1, 1).is_none());
    assert!(ClockTime::new(0, 60, 0, 1, 1).is_none());
    assert!(ClockTime::new(0, 0, 7, 1, 1).is_none());
    assert!(ClockTime::new(0, 0, 0, 0, 1).is_none());
    assert!(ClockTime::new(0, 0, 0, 13, 1).is_none());
    assert!(ClockTime::new(0, 0, 0, 1, 0).is_none());
    assert!(ClockTime::new(0, 0, 0, 1, 32).is_none());
    assert!(ClockTime::new(23, 59, 6, 12, 31).is_some());
}

#[test]
fn locales_pick_the_hour_cycle() {
    assert_eq!(HourCycle::for_locale("en_US.UTF-8"), HourCycle::H12);
    assert_eq!(HourCycle::for_locale("en_AU"), HourCycle::H12);
    assert_eq!(HourCycle::for_locale("en_GB.UTF-8"), HourCycle::H24);
    assert_eq!(HourCycle::for_locale("de_DE.UTF-8@euro"), HourCycle::H24);
    assert_eq!(HourCycle::for_locale("C"), HourCycle::H24);
    assert_eq!(HourCycle::for_locale(""), HourCycle::H24);
}

#[test]
fn the_tick_is_the_next_minute_boundary_and_never_sooner() {
    assert_eq!(next_tick_ms(0), 60_000);
    assert_eq!(next_tick_ms(1), 59_999);
    assert_eq!(next_tick_ms(59_999), 1);
    assert_eq!(next_tick_ms(60_000), 60_000);
    assert_eq!(next_tick_ms(-1), 1);
    for t in [i64::MIN, i64::MAX, -60_001, TUESDAY * 1000] {
        assert!((1..=60_000).contains(&next_tick_ms(t)), "{t}");
    }
}

/// The colon's two dots sit at 70 % `foreground` on the cap height's
/// center, one above the other, and nothing else is drawn between the
/// digits on the colon's centerline.
#[test]
fn the_colon_is_two_dots_at_seventy_percent_centered_on_the_cap_height() {
    let p = painter(1.0);
    let text = text();
    let v = view(at(14, 7));
    let (w, h) = (520, 200);
    let px = paint(&p, &v, (w, h), (20, 10));
    let time = p.time_rect(&text, &v, 20, 10);
    // The em is 96 and the test font's digits are 600 units: the hour
    // ends 2 × (57.6 − 2.88) after the pull, the colon box is 25 px wide.
    let em = 96.0f32;
    let digit = 0.6 * em - 0.03 * em;
    let cx = (20.0 - 0.045 * em + 2.0 * digit + 0.13 * em).round() as u32;
    let fg = afterglow().foreground;
    let want = BACKDROP.mix(fg, 179);
    let near = |p: [u8; 3], c: Color| {
        p[0].abs_diff(c.r) <= 2 && p[1].abs_diff(c.g) <= 2 && p[2].abs_diff(c.b) <= 2
    };
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [px[i + 2], px[i + 1], px[i]]
    };
    let column: Vec<u32> = (time.y..time.y + time.height)
        .filter(|&y| !near(at(cx, y), BACKDROP))
        .collect();
    assert!(!column.is_empty(), "no colon ink at x {cx}");
    // Two runs, each about the dot (8 % of 96: 8 px), 24 px apart.
    let runs: Vec<(u32, u32)> = column.iter().fold(Vec::new(), |mut runs, &y| {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == y => *end = y,
            _ => runs.push((y, y)),
        }
        runs
    });
    assert_eq!(runs.len(), 2, "two dots: {runs:?}");
    for &(a, b) in &runs {
        assert!((7..=9).contains(&(b - a + 1)), "a dot is 8 px: {runs:?}");
        assert!(near(at(cx, (a + b) / 2), want), "70 % at its middle");
    }
    let mid = (runs[0].0 + runs[1].1) as f32 / 2.0;
    // Their pair centers on the cap height: the baseline less 0.3635 em.
    text.metrics(em);
    let band_top = 10.0 + 13.0 * 1.2 + (96.0f32 * 0.02).round();
    let baseline = band_top + (96.0 * 0.92 - 96.0) / 2.0 + 0.8 * 96.0;
    let cap_mid = baseline - 0.727 * em / 2.0;
    assert!(
        (mid - cap_mid).abs() <= 1.0,
        "dots centered {mid} vs {cap_mid}"
    );
}

#[test]
fn a_light_look_draws_bigger_dots_than_a_dark_one() {
    let dark = afterglow();
    let light = linen();
    let ink = |style: &super::FieldStyle| {
        let p = ClockPainter::new(style.foreground, style.dark, 96, 1.0);
        let px = paint(&p, &view(at(0, 0)), (520, 200), (20, 10));
        let bg = [BACKDROP.b, BACKDROP.g, BACKDROP.r];
        // Colon pixels only: its column band.
        let cx = (20.0 - 0.045 * 96.0 + 2.0 * (0.57 * 96.0) + 0.13 * 96.0) as u32;
        (0..200u32)
            .flat_map(|y| (cx - 6..cx + 6).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let i = ((y * 520 + x) * 4) as usize;
                px[i..i + 3] != bg
            })
            .count()
    };
    assert!(ink(&light) > ink(&dark), "9.6 % dots over 8 %");
}

/// Every minute of a day, in both cycles, draws inside the one time rect,
/// and every tick changes only pixels inside the damage, at whole and
/// fractional scales and every alignment.
#[test]
fn a_tick_repaints_only_inside_its_damage_at_fractional_scales() {
    let text = text();
    let style = afterglow();
    // The lab's 96 px clock, and a 40 px one whose date (at its 12 px
    // floor) is wider than its time, so a date's rect is not hidden in
    // the time's.
    for (scale, size) in [
        (1.0f32, 96),
        (1.25, 96),
        (1.5, 96),
        (2.25, 96),
        (1.25, 40),
        (1.5, 40),
    ] {
        let p = ClockPainter::new(style.foreground, style.dark, size, scale);
        let (w, h) = ((420.0 * scale) as u32, (200.0 * scale) as u32);
        for align in [ClockAlign::Left, ClockAlign::Center, ClockAlign::Right] {
            let x = match align {
                ClockAlign::Left => (30.0 * scale) as u32,
                ClockAlign::Center => w / 2,
                ClockAlign::Right => w - (30.0 * scale) as u32,
            };
            let y = (12.0 * scale) as u32;
            for layout in [
                ClockLayout::Kicker,
                ClockLayout::Above,
                ClockLayout::Below,
                ClockLayout::Inline,
            ] {
                for cycle in [HourCycle::H24, HourCycle::H12] {
                    // 9:59 to 10:00 (one hour digit to two in 12-hour time),
                    // 12:59 to 13:00 (two to one), a plain minute, and
                    // two midnights: to a longer date (Tuesday to
                    // Wednesday) and to a shorter one (Wednesday to
                    // Thursday), so each day's rect is the only cover for
                    // some pixel.
                    let ticks = [
                        (at(9, 59), at(10, 0), false),
                        (at(12, 59), at(13, 0), false),
                        (at(14, 7), at(14, 8), false),
                        (
                            ClockTime::new(23, 59, 2, 12, 1).unwrap(),
                            ClockTime::new(0, 0, 3, 12, 2).unwrap(),
                            true,
                        ),
                        (
                            ClockTime::new(23, 59, 3, 12, 2).unwrap(),
                            ClockTime::new(0, 0, 4, 12, 3).unwrap(),
                            true,
                        ),
                    ];
                    for (from, to, new_day) in ticks {
                        let before = ClockView {
                            time: from,
                            cycle,
                            layout,
                            align,
                        };
                        let after = ClockView { time: to, ..before };
                        let a = paint(&p, &before, (w, h), (x, y));
                        let b = paint(&p, &after, (w, h), (x, y));
                        let damage = p.damage(&text, &before, &after, x, y);
                        let what =
                            format!("{scale} {size} {align:?} {layout:?} {cycle:?} {from:?}");
                        assert!(
                            diff_inside(&a, &b, w, damage, &what) > 0,
                            "{what}: no change"
                        );
                        // A tick within the day never touches the date.
                        // (Inline, the date moves with the hour's digits.)
                        if !new_day && layout != ClockLayout::Inline {
                            assert_eq!(damage, p.time_rect(&text, &after, x, y), "{what}");
                        }
                        // A new day repaints both days' dates.
                        if new_day {
                            for v in [&before, &after] {
                                let date = p.date_rect(&text, v, x, y);
                                assert!(
                                    contains(damage, date),
                                    "{what}: {date:?} not in {damage:?}"
                                );
                            }
                        }
                        // And the first frame's rect holds everything drawn.
                        let blank = paint(
                            &p,
                            &before,
                            (w, h),
                            (x, h + 100), // off the canvas: nothing drawn
                        );
                        diff_inside(&blank, &a, w, p.rect(&text, &before, x, y), &what);
                    }
                }
            }
        }
    }
}

/// Ink past the advances (a real font's round letters and italics) stays
/// inside the rects: the test font's own glyphs keep 100 units clear of
/// each side, so this font reaches [`testfont::OVERHANG`] past them.
#[test]
fn ink_past_the_advances_stays_inside_the_rects() {
    let mut text = Text::new(FontArc::new(
        FontVec::try_from_vec(testfont::build_overhang()).unwrap(),
    ));
    for scale in [1.5f32, 2.25] {
        let p = painter(scale);
        let (w, h) = ((420.0 * scale) as u32, (200.0 * scale) as u32);
        for align in [ClockAlign::Left, ClockAlign::Center, ClockAlign::Right] {
            let x = match align {
                ClockAlign::Left => (30.0 * scale) as u32,
                ClockAlign::Center => w / 2,
                ClockAlign::Right => w - (30.0 * scale) as u32,
            };
            let y = (12.0 * scale) as u32;
            for layout in [
                ClockLayout::Kicker,
                ClockLayout::Above,
                ClockLayout::Below,
                ClockLayout::Inline,
            ] {
                let what = format!("{scale} {align:?} {layout:?}");
                let draw = |text: &mut Text, v: &ClockView, top: u32| {
                    let mut pixels = vec![0u8; (w * h * 4) as usize];
                    {
                        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
                        canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
                        p.paint(&mut canvas, text, v, x, top);
                    }
                    pixels
                };
                let v = ClockView {
                    layout,
                    align,
                    ..view(at(14, 7))
                };
                let blank = draw(&mut text, &v, h + 100);
                let drawn = draw(&mut text, &v, y);
                // The time's rect alone, then the date's alone, then both.
                let time = ClockView {
                    time: at(10, 8),
                    ..v
                };
                let ticked = draw(&mut text, &time, y);
                if layout != ClockLayout::Inline {
                    diff_inside(&drawn, &ticked, w, p.time_rect(&text, &v, x, y), &what);
                }
                diff_inside(&blank, &drawn, w, p.rect(&text, &v, x, y), &what);
                let mut date_only = drawn.clone();
                let time_rect = p.time_rect(&text, &v, x, y);
                // Blank out the time: what is left is the date's.
                for row in time_rect.y..(time_rect.y + time_rect.height).min(h) {
                    for col in time_rect.x..(time_rect.x + time_rect.width).min(w) {
                        let i = ((row * w + col) * 4) as usize;
                        date_only[i..i + 4].copy_from_slice(&blank[i..i + 4]);
                    }
                }
                if layout != ClockLayout::Inline {
                    diff_inside(&blank, &date_only, w, p.date_rect(&text, &v, x, y), &what);
                }
            }
        }
    }
}

#[test]
fn the_same_minute_is_no_damage_and_a_new_layout_repaints_both() {
    let p = painter(1.5);
    let text = text();
    let v = view(at(14, 7));
    assert_eq!(p.damage(&text, &v, &v, 40, 20).width, 0);
    let centered = ClockView {
        layout: ClockLayout::Above,
        align: ClockAlign::Center,
        ..v
    };
    let damage = p.damage(&text, &v, &centered, 200, 20);
    let both = super::field::union(
        p.rect(&text, &v, 200, 20),
        p.rect(&text, &centered, 200, 20),
    );
    assert_eq!(damage, both);
}

#[test]
fn every_minute_keeps_the_time_rect() {
    let p = painter(1.0);
    let text = text();
    let first = p.time_rect(&text, &view(at(0, 0)), 100, 0);
    for hour in 0..24 {
        for minute in [0, 7, 59] {
            for cycle in [HourCycle::H24, HourCycle::H12] {
                let v = ClockView {
                    cycle,
                    ..view(at(hour, minute))
                };
                assert_eq!(p.time_rect(&text, &v, 100, 0), first);
            }
        }
    }
}

#[test]
fn a_clock_off_the_canvas_or_at_the_edges_clips_without_panicking() {
    let mut text = text();
    for (w, h) in [(1u32, 1u32), (8, 300), (600, 4)] {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        for scale in [1.0, 4.0, f32::NAN, f32::INFINITY, -2.0] {
            let p = ClockPainter::new(color("#ffffff"), true, u32::MAX, scale);
            for align in [ClockAlign::Left, ClockAlign::Center, ClockAlign::Right] {
                for (x, y) in [(0, 0), (u32::MAX, u32::MAX), (w / 2, h / 2), (0, u32::MAX)] {
                    let v = ClockView {
                        align,
                        ..view(at(23, 59))
                    };
                    p.paint(&mut canvas, &mut text, &v, x, y);
                    let _ = p.rect(&text, &v, x, y);
                }
            }
        }
    }
}

#[test]
fn a_paint_allocates_nothing_once_the_glyphs_are_cached() {
    let p = painter(2.0);
    let mut text = text();
    let (w, h) = (900, 420);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    // Warm-up: every digit and the date's characters.
    for hour in 0..24 {
        p.paint(&mut canvas, &mut text, &view(at(hour, hour * 2)), 40, 20);
    }
    let (_, allocs) = count_allocations(|| {
        for minute in 0..60 {
            let v = ClockView {
                cycle: if minute % 2 == 0 {
                    HourCycle::H12
                } else {
                    HourCycle::H24
                },
                ..view(at(minute % 24, minute))
            };
            p.paint(&mut canvas, &mut text, &v, 40, 20);
            let _ = p.damage(&text, &v, &view(at(1, 1)), 40, 20);
        }
    });
    assert_eq!(allocs, 0, "a tick's paint owns no heap");
}

/// The test font with a display face at `weight` whose digits are of
/// different widths (`testfont::build_proportional`), so its pixels and
/// advances tell it from the text face.
fn text_with_display(weight: u16) -> Text {
    let display = FontArc::new(FontVec::try_from_vec(testfont::build_proportional()).unwrap());
    text().with_display_face(weight, display)
}

#[test]
fn the_time_draws_in_the_display_face_and_the_date_in_the_text_face() {
    // A dark look's clock is light (300): the nearest display face draws.
    let p = painter(1.0);
    let v = view(at(18, 18));
    let (w, h) = (700, 260);
    let draw = |mut text: Text| {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
            canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
            p.paint(&mut canvas, &mut text, &v, 20, 20);
        }
        pixels
    };
    let plain = draw(text());
    let display = draw(text_with_display(400));
    let shown = text_with_display(400);
    let time = p.time_rect(&shown, &v, 20, 20);
    let changed = diff_inside(&plain, &display, w, time, "the display face");
    assert!(changed > 0, "the time is drawn in the display face");
    // Its tabular digits take the display face's widest digit: the rect is
    // measured in the face that draws.
    assert_ne!(time, p.time_rect(&text(), &v, 20, 20));
}

#[test]
fn a_paint_with_a_display_face_allocates_nothing_once_cached() {
    let p = painter(1.0);
    let mut text = text_with_display(300);
    let (w, h) = (700, 260);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    for hour in 0..24 {
        p.paint(&mut canvas, &mut text, &view(at(hour, hour * 2)), 20, 20);
    }
    let (_, allocs) = count_allocations(|| {
        for minute in 0..60 {
            p.paint(
                &mut canvas,
                &mut text,
                &view(at(minute % 24, minute)),
                20,
                20,
            );
        }
    });
    assert_eq!(allocs, 0);
}

const GOLDEN_KICKER_AFTERGLOW: u64 = 2805075466941266692;
const GOLDEN_ABOVE_CENTERED_LINEN_12H: u64 = 8247983336464686139;
const GOLDEN_BELOW_RIGHT_AT_ONE_AND_A_HALF: u64 = 12899134324712674197;

#[test]
fn golden_clocks() {
    let style = afterglow();
    let p = ClockPainter::new(style.foreground, true, 96, 1.0);
    let mut wrong = Vec::new();
    let mut golden = |name: &str, actual: u64, want: u64| {
        if actual != want {
            wrong.push(format!("{name}: golden is {want}, drawn {actual}"));
        }
    };
    golden(
        "kicker, afterglow, 14:07",
        hash(&paint(&p, &view(at(14, 7)), (420, 180), (24, 12))),
        GOLDEN_KICKER_AFTERGLOW,
    );
    let style = linen();
    let p = ClockPainter::new(style.foreground, false, 96, 1.0);
    let v = ClockView {
        cycle: HourCycle::H12,
        layout: ClockLayout::Above,
        align: ClockAlign::Center,
        ..view(at(21, 5))
    };
    golden(
        "above, centered, linen, 9:05",
        hash(&paint(&p, &v, (420, 200), (210, 12))),
        GOLDEN_ABOVE_CENTERED_LINEN_12H,
    );
    let p = ClockPainter::new(style.foreground, false, clock_px(720), 1.5);
    let v = ClockView {
        layout: ClockLayout::Below,
        align: ClockAlign::Right,
        ..view(at(0, 0))
    };
    golden(
        "below, right, at 1.5, 00:00",
        hash(&paint(&p, &v, (600, 360), (580, 12))),
        GOLDEN_BELOW_RIGHT_AT_ONE_AND_A_HALF,
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}
