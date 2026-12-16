use scootui::bound_text::LOCK_MESSAGE;
use scootui::entry::{Avatar, AvatarPicture, MessageLine, PasswordEntry};
use scootui::paint::Canvas;
use scootui::text::Text;

use super::*;
use crate::auth::policy::UiState;
use crate::clock::ClockText;
use crate::layout::{self, Rect, Side};
use crate::look::Look;
use crate::view::{self, CardContent, Inks, Kit, field_view, row_for, show_row};

fn test_text() -> Text {
    static FONT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    let path = FONT.get_or_init(|| {
        let path =
            std::env::temp_dir().join(format!("scootlock-band-font-{}.ttf", std::process::id()));
        std::fs::write(&path, scootui::testfont::build()).unwrap();
        path
    });
    scootui::font::text(Some(path), &[]).unwrap()
}

/// A frame that is not flat, so a restore from the wrong offset shows.
fn frame_pixels(w: u32, h: u32) -> Vec<u8> {
    let mut frame = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let at = ((y * w + x) * 4) as usize;
            frame[at] = (x % 251) as u8;
            frame[at + 1] = (y % 241) as u8;
            frame[at + 2] = ((x + y) % 239) as u8;
        }
    }
    frame
}

/// The user's avatar with a picture whose quadrants differ, so a disc
/// drawn off its box or a picture cropped wrong shows.
fn picture_avatar() -> Avatar {
    let side = 64u32;
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    for y in 0..side {
        for x in 0..side {
            let at = ((y * side + x) * 4) as usize;
            let quadrant = (x >= side / 2) as u8 + 2 * (y >= side / 2) as u8;
            pixels[at..at + 4].copy_from_slice(&[60 * quadrant + 20, 200 - 40 * quadrant, 90, 255]);
        }
    }
    Avatar::new("ada", "Ada Lovelace")
        .with_picture(AvatarPicture::new(&pixels, side, side).unwrap())
}

fn clock_text() -> ClockText {
    let mut clock = ClockText::default();
    clock.update(1_796_134_050, &scoot_rt::tz::tzif::Tz::utc());
    clock
}

/// The band's pixels laid over the frame: what the compositor shows.
fn composite(frame: &[u8], w: u32, band: Rect, pixels: &[u8]) -> Vec<u8> {
    let mut out = frame.to_vec();
    for y in 0..band.h {
        let src = (y * band.w * 4) as usize;
        let dst = (((band.y + y) * w + band.x) * 4) as usize;
        let run = (band.w * 4) as usize;
        out[dst..dst + run].copy_from_slice(&pixels[src..src + run]);
    }
    out
}

/// How many pixels differ, and the first that does (its index).
fn differing(a: &[u8], b: &[u8]) -> (usize, Option<usize>) {
    let mut first = None;
    let mut count = 0;
    for (at, (p, q)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
        if p != q {
            count += 1;
            first = first.or(Some(at));
        }
    }
    (count, first)
}

/// The pre-band way: the clock and the card painted straight into the
/// whole frame. The bands must show exactly this.
#[test]
fn the_bands_over_the_frame_show_what_painting_the_whole_frame_shows() {
    let look = Look::default();
    let inks = Inks::new(&look, look.background, true);
    let clock = clock_text();
    let mut text = test_text();
    let mut store = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut store[..]);
    entry.insert_text("hunter2");
    let mut line = MessageLine::new(LOCK_MESSAGE);
    show_row(&mut line, 0, row_for(UiState::Typing, false, None));
    line.observe(1);
    for (w, h, scale, side) in [
        (1920u32, 1080u32, 1u32, Side::Left),
        (1920, 1080, 1, Side::Center),
        (3840, 2160, 2, Side::Left),
        (1366, 768, 1, Side::Right),
        (1000, 700, 2, Side::Left),
    ] {
        for (with_card, pictured) in [(true, false), (true, true), (false, false)] {
            // As `rebuild` lays it out: the clock's box fitted to the
            // face's own width.
            let mut full = layout::layout(w, h, scale, side, true);
            let run = view::time_run(full.time.em, true);
            full.fit_clock(text.measure_run(None, "00:00", run));
            let card = full.card.unwrap();
            let kit = Kit::new(&look, true, scale, &card);
            let mut avatar = if pictured {
                picture_avatar()
            } else {
                Avatar::new("ada", "Ada Lovelace")
            };
            assert!(avatar.prepare(kit.avatar_diameter()));
            assert_eq!(avatar.picture().is_some(), pictured);
            let content = CardContent {
                name: "Ada Lovelace",
                entry: &entry,
                field: field_view(UiState::Typing, true, Some("US")),
                message: &line,
            };
            let frame = frame_pixels(w, h);
            // Old: everything into one full frame.
            let mut expected = frame.clone();
            {
                let mut canvas = Canvas::new(&mut expected, w, h).unwrap();
                view::paint_clock(&mut canvas, Some(&mut text), &look, &full, &clock, inks);
                if with_card {
                    view::paint_card(
                        &mut canvas,
                        Some(&mut text),
                        &look,
                        &card,
                        &content,
                        &kit,
                        &avatar,
                    );
                }
            }
            // New: the bands, over the untouched frame.
            let mut shown = frame.clone();
            for band in split(&full, scale, w, h) {
                if band.rect.is_empty() {
                    continue;
                }
                let local = full.within(band.rect);
                let mut pixels = vec![0u8; (band.rect.w * band.rect.h * 4) as usize];
                let scene = Scene {
                    look: &look,
                    layout: &local,
                    clock: &clock,
                    inks,
                    card: with_card.then_some((&content, &kit, &avatar)),
                };
                let damage = paint(
                    &mut pixels,
                    band,
                    &frame,
                    w,
                    Owed::Everything,
                    Some(&mut text),
                    &scene,
                );
                assert_eq!(
                    damage,
                    Rect {
                        x: 0,
                        y: 0,
                        w: band.rect.w,
                        h: band.rect.h
                    }
                );
                shown = composite(&shown, w, band.rect, &pixels);
            }
            let (count, first) = differing(&shown, &expected);
            assert_eq!(
                count,
                0,
                "{w}x{h}@{scale} {side:?} card {with_card} picture {pictured}: the bands differ \
                 from a full-frame paint, first at {:?}; bands {:?}",
                first.map(|at| (at as u32 % w, at as u32 / w)),
                split(&full, scale, w, h)
            );
        }
    }
}

/// A keystroke: the buffer owes the card only, so nothing outside the
/// card's box is written, and the card ends up as a fresh paint has it.
/// Checked on a band holding both regions, the harder case: a card band
/// holds nothing else.
#[test]
fn a_keystroke_touches_only_the_cards_box_in_the_band() {
    let look = Look::default();
    let inks = Inks::new(&look, look.background, true);
    let clock = clock_text();
    let mut text = test_text();
    let (w, h) = (1920u32, 1080u32);
    let full = layout::layout(w, h, 1, Side::Left, true);
    let card = full.card.unwrap();
    let kit = Kit::new(&look, true, 1, &card);
    let avatar = Avatar::new("ada", "Ada Lovelace");
    let band = Band {
        rect: full.dynamic().align_out(1, w, h),
        holds: Repaint {
            clock: true,
            card: true,
        },
    };
    let local = full.within(band.rect);
    let frame = frame_pixels(w, h);
    let mut store = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut store[..]);
    let line = MessageLine::new(LOCK_MESSAGE);
    let mut pixels = vec![0x5au8; (band.rect.w * band.rect.h * 4) as usize];
    let before = pixels.clone();
    entry.insert_text("x");
    let content = CardContent {
        name: "Ada Lovelace",
        entry: &entry,
        field: field_view(UiState::Typing, false, None),
        message: &line,
    };
    let scene = Scene {
        look: &look,
        layout: &local,
        clock: &clock,
        inks,
        card: Some((&content, &kit, &avatar)),
    };
    let damage = paint(
        &mut pixels,
        band,
        &frame,
        w,
        Owed::Regions(Repaint {
            clock: false,
            card: true,
        }),
        Some(&mut text),
        &scene,
    );
    let card_box = local.card.unwrap().rect;
    assert_eq!(damage, card_box);
    for y in 0..band.rect.h {
        for x in 0..band.rect.w {
            let inside =
                x >= card_box.x && x < card_box.right() && y >= card_box.y && y < card_box.bottom();
            let at = ((y * band.rect.w + x) * 4) as usize;
            if !inside {
                assert_eq!(
                    pixels[at..at + 4],
                    before[at..at + 4],
                    "({x},{y}) outside the card changed"
                );
            }
        }
    }
    // Inside, the card is a fresh paint over the frame, nothing of the
    // stale 0x5a left.
    let mut fresh = vec![0u8; pixels.len()];
    paint(
        &mut fresh,
        band,
        &frame,
        w,
        Owed::Everything,
        Some(&mut text),
        &scene,
    );
    for y in card_box.y..card_box.bottom() {
        let at = ((y * band.rect.w + card_box.x) * 4) as usize;
        let run = (card_box.w * 4) as usize;
        assert_eq!(pixels[at..at + run], fresh[at..at + run], "card row {y}");
    }
}

#[test]
fn the_buffer_not_drawn_into_owes_what_the_other_was_drawn_with() {
    let card = Repaint {
        clock: false,
        card: true,
    };
    let clock = Repaint {
        clock: true,
        card: false,
    };
    let mut ledger = Ledger::default();
    // Both buffers are new: each owes everything once.
    assert_eq!(ledger.owed_by(7, card), Owed::Everything);
    assert_eq!(ledger.owed_by(9, card), Owed::Everything);
    // 9 was drawn with the card after 7 was: 7 owes it.
    assert_eq!(ledger.owed_by(7, Repaint::default()), Owed::Regions(card));
    // A clock tick into 9: it owes its tick; 7 now misses the clock.
    assert_eq!(ledger.owed_by(9, clock), Owed::Regions(clock));
    assert_eq!(ledger.owed_by(7, card), Owed::Regions(card.union(clock)));
    // Paid: nothing further is owed by 7 for that.
    assert_eq!(
        ledger.owed_by(7, Repaint::default()),
        Owed::Regions(Repaint::default())
    );
}

#[test]
fn a_rebuilt_band_or_a_third_buffer_owes_everything() {
    let card = Repaint {
        clock: false,
        card: true,
    };
    let mut ledger = Ledger::default();
    ledger.owed_by(7, card);
    ledger.owed_by(9, card);
    ledger.reset();
    assert_eq!(ledger.owed_by(7, card), Owed::Everything);
    assert_eq!(ledger.owed_by(9, card), Owed::Everything);
    // A buffer the ledger never saw (replaced at a new size) owes
    // everything, whatever the table held.
    assert_eq!(ledger.owed_by(11, card), Owed::Everything);
    // An id of 0 (no object) is never trusted.
    assert_eq!(ledger.owed_by(0, card), Owed::Everything);
}

#[test]
fn each_band_holds_its_region_on_whole_logical_pixels() {
    for (w, h, scale, side) in [
        (1920u32, 1080u32, 1u32, Side::Left),
        (3840, 2160, 2, Side::Left),
        (3840, 2160, 3, Side::Center),
        (2560, 1600, 2, Side::Right),
        (640, 480, 1, Side::Left),
        (640, 480, 1, Side::Center),
    ] {
        let l = layout::layout(w, h, scale, side, true);
        let bands = split(&l, scale, w, h);
        let holder = |region: fn(&Repaint) -> bool| {
            let holding: Vec<_> = bands.iter().filter(|b| region(&b.holds)).collect();
            assert_eq!(holding.len(), 1, "{w}x{h}@{scale} {side:?}: {bands:?}");
            holding[0].rect
        };
        let contains = |outer: Rect, inner: Rect| {
            outer.x <= inner.x
                && outer.y <= inner.y
                && outer.right() >= inner.right()
                && outer.bottom() >= inner.bottom()
        };
        assert!(contains(holder(|r| r.clock), l.clock));
        assert!(contains(holder(|r| r.card), l.card.unwrap().rect));
        for band in bands {
            assert!(band.rect.right() <= w && band.rect.bottom() <= h);
            for edge in [band.rect.x, band.rect.y, band.rect.w, band.rect.h] {
                assert_eq!(edge % scale, 0, "{w}x{h}@{scale}: {band:?}");
            }
        }
        // Two bands never overlap: each would hide the other's pixels.
        assert!(view::intersect(bands[0].rect, bands[1].rect).is_empty());
    }
}

#[test]
fn a_clock_and_a_card_that_meet_share_one_band() {
    let mut l = layout::layout(1920, 1080, 1, Side::Left, true);
    let mut card = l.card.unwrap();
    // Pull the card up into the clock's last rows.
    card.rect.y = l.clock.bottom() - 4;
    l.card = Some(card);
    let bands = split(&l, 1, 1920, 1080);
    assert_eq!(
        bands[0].holds,
        Repaint {
            clock: true,
            card: true
        }
    );
    assert_eq!(bands[0].rect, l.clock.union(card.rect));
    assert_eq!(bands[1], Band::default());
    // Apart, they get one band each.
    let apart = split(
        &layout::layout(1920, 1080, 1, Side::Left, true),
        1,
        1920,
        1080,
    );
    assert!(apart.iter().all(|b| !b.rect.is_empty()));
    assert_ne!(apart[0].holds, apart[1].holds);
}

/// The memory budget: the bands' buffers (two each) together are a small
/// part of one full frame on the outputs people lock.
#[test]
fn the_band_buffers_cost_less_than_a_quarter_of_the_frame() {
    for (w, h, scale) in [(1920u32, 1080u32, 1u32), (3840, 2160, 2), (3840, 2160, 1)] {
        for side in [Side::Left, Side::Center] {
            let l = layout::layout(w, h, scale, side, true);
            let bands: u64 = split(&l, scale, w, h)
                .iter()
                .map(|b| 2 * u64::from(b.rect.w) * u64::from(b.rect.h))
                .sum();
            let frame = u64::from(w) * u64::from(h);
            assert!(
                bands * 4 < frame,
                "{w}x{h}@{scale} {side:?}: bands of {bands} px against a {frame} px frame"
            );
        }
    }
}

#[test]
fn restore_reads_the_frame_at_the_bands_offset_and_clips() {
    let (w, h) = (40u32, 30u32);
    let frame = frame_pixels(w, h);
    let band = Rect {
        x: 10,
        y: 5,
        w: 8,
        h: 6,
    };
    let mut pixels = vec![0u8; (band.w * band.h * 4) as usize];
    restore(
        &mut pixels,
        band,
        &frame,
        w,
        Rect {
            x: 0,
            y: 0,
            w: 100,
            h: 100,
        },
    );
    for y in 0..band.h {
        for x in 0..band.w {
            let b = ((y * band.w + x) * 4) as usize;
            let f = (((band.y + y) * w + band.x + x) * 4) as usize;
            assert_eq!(pixels[b..b + 4], frame[f..f + 4]);
        }
    }
    // A short frame or buffer copies what it can, never panics.
    restore(
        &mut pixels,
        band,
        &frame[..100],
        w,
        Rect {
            x: 0,
            y: 0,
            w: 8,
            h: 6,
        },
    );
    restore(
        &mut [],
        band,
        &frame,
        w,
        Rect {
            x: 0,
            y: 0,
            w: 8,
            h: 6,
        },
    );
}

/// A keystroke at any scale (past the avatar painter's 4x too), with a
/// picture: the kit kept and the picture prepared as `lock/output.rs`
/// does, the card band repainted, nothing allocated.
#[test]
fn a_keystroke_band_paint_allocates_nothing_at_any_scale() {
    let look = Look::default();
    let inks = Inks::new(&look, look.background, true);
    let clock = clock_text();
    let mut text = test_text();
    for scale in [1u32, 2, 4, 5, 8] {
        // A small output keeps the 8x frame near 64 MiB; the card fits.
        let (w, h) = (640 * scale, 400 * scale);
        let full = layout::layout(w, h, scale, Side::Left, true);
        let band = split(&full, scale, w, h)
            .into_iter()
            .find(|b| b.holds.card)
            .expect("a card band");
        let local = full.within(band.rect);
        let placed = local.card.unwrap();
        let frame = vec![0x30u8; (w * h * 4) as usize];
        let mut pixels = vec![0u8; (band.rect.w * band.rect.h * 4) as usize];
        let mut kit = Some(Kit::new(&look, true, scale, &placed));
        let mut avatar = picture_avatar();
        let mut store = [0u8; 64];
        let mut entry = PasswordEntry::new(&mut store[..]);
        let mut line = MessageLine::new(LOCK_MESSAGE);
        let mut ledger = Ledger::default();
        let mut frame_at = |now: u32,
                            entry: &PasswordEntry<&mut [u8]>,
                            line: &mut MessageLine,
                            pixels: &mut Vec<u8>,
                            text: &mut Text| {
            show_row(line, now, row_for(UiState::Typing, false, None));
            line.observe(now);
            let k = match kit.take() {
                Some(k) if k.fits(scale, &placed) => k,
                _ => Kit::new(&look, true, scale, &placed),
            };
            avatar.prepare(k.avatar_diameter());
            let content = CardContent {
                name: "Ada Lovelace",
                entry,
                field: field_view(UiState::Typing, true, Some("US")),
                message: line,
            };
            let scene = Scene {
                look: &look,
                layout: &local,
                clock: &clock,
                inks,
                card: Some((&content, &k, &avatar)),
            };
            let owed = ledger.owed_by(
                7 + now % 2,
                Repaint {
                    clock: now.is_multiple_of(5),
                    card: true,
                },
            );
            paint(pixels, band, &frame, w, owed, Some(text), &scene);
            kit = Some(k);
        };
        for now in 0..3 {
            entry.insert_text("x");
            frame_at(now, &entry, &mut line, &mut pixels, &mut text);
        }
        let ((), count) = scootbg_mem::count_allocations(|| {
            for now in 3..20 {
                entry.insert_text("x");
                frame_at(now, &entry, &mut line, &mut pixels, &mut text);
            }
        });
        assert_eq!(count, 0, "a keystroke band paint allocated at {scale}x");
    }
}

/// The avatar's contact shadow is painted where the card band holds it,
/// at every scale: past the painter's 4x and on both layouts.
#[test]
fn the_avatars_shadow_stays_inside_the_card_band_at_every_scale() {
    let look = Look::default();
    for (lw, lh, side) in [
        (1920u32, 1080u32, Side::Left),
        (1920, 1080, Side::Center),
        (1280, 800, Side::Right),
        (1080, 1920, Side::Left),
        (640, 400, Side::Left),
    ] {
        for scale in 1..=8u32 {
            let (w, h) = (lw * scale, lh * scale);
            let full = layout::layout(w, h, scale, side, true);
            let card = full.card.unwrap();
            let band = split(&full, scale, w, h)
                .into_iter()
                .find(|b| b.holds.card)
                .expect("a card band");
            let placed = full.within(band.rect).card.unwrap();
            let kit = Kit::new(&look, true, scale, &placed);
            let shadow = kit.avatar_damage(placed.avatar);
            let at = format!("{lw}x{lh}@{scale} {side:?}");
            assert!(shadow.width > 0 && shadow.height > 0, "{at}");
            // Inside the card's region, and so inside its band.
            let region = placed.rect;
            assert!(
                shadow.x >= region.x
                    && shadow.y >= region.y
                    && shadow.x + shadow.width <= region.right()
                    && shadow.y + shadow.height <= region.bottom(),
                "{at}: shadow {shadow:?} outside the card {region:?}"
            );
            // The kit built in band coordinates is the frame's own.
            assert!(kit.fits(scale, &card), "{at}");
        }
    }
}
