//! The avatar: its initials, its tile in the user's own color, its
//! picture scaled once and masked to the circle, the hairline and the
//! shadow, its damage, and that a paint allocates nothing.

use scootbg_mem::count_allocations;

use super::avatar::{Avatar, AvatarPainter, AvatarPicture, first_grapheme, initials};
use super::field::FieldStyle;
use super::field_tests::{afterglow, linen, text};
use crate::app_color::avatar_accent;
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;

const BACKDROP: Color = Color {
    r: 40,
    g: 60,
    b: 80,
};
const X: u32 = 30;
const Y: u32 = 24;

fn canvas_pixels(w: u32, h: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
    pixels
}

fn at(pixels: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * w + x) * 4) as usize;
    [pixels[i + 2], pixels[i + 1], pixels[i]]
}

fn near(p: [u8; 3], c: Color, tol: u8) -> bool {
    p[0].abs_diff(c.r) <= tol && p[1].abs_diff(c.g) <= tol && p[2].abs_diff(c.b) <= tol
}

fn paint(style: FieldStyle, size: u32, scale: f32, avatar: &Avatar, (w, h): (u32, u32)) -> Vec<u8> {
    let painter = AvatarPainter::new(style, size, scale);
    let mut pixels = canvas_pixels(w, h);
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    painter.paint(&mut canvas, &mut text(), avatar, X, Y);
    pixels
}

// Outcome 2: initials.

#[test]
fn initials_are_the_first_and_last_words_first_graphemes_uppercased() {
    assert_eq!(initials("Alex Rivera", "alex"), "AR");
    assert_eq!(initials("ada", "ada"), "A");
    assert_eq!(initials("Mary Ann  de la Cruz", "m"), "MC");
    assert_eq!(initials("", "kenji"), "K", "no name: the login's");
    assert_eq!(initials("   ", ""), "?");
    assert_eq!(initials("", ""), "?");
    assert_eq!(initials("émile zola", "e"), "ÉZ");
    assert_eq!(initials("straße", "s"), "S");
    assert_eq!(initials("ßen", "s"), "SS", "uppercasing may grow a letter");
}

#[test]
fn a_grapheme_keeps_its_marks_joiners_and_flags() {
    // e + combining acute.
    assert_eq!(first_grapheme("e\u{301}mile"), "e\u{301}");
    // A family emoji: man ZWJ woman ZWJ girl.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    assert_eq!(first_grapheme(&format!("{family}x")), family);
    // A skin tone and a variation selector stay with their base.
    assert_eq!(first_grapheme("\u{1f44b}\u{1f3fd}hi"), "\u{1f44b}\u{1f3fd}");
    assert_eq!(first_grapheme("\u{2764}\u{fe0f}x"), "\u{2764}\u{fe0f}");
    // A flag is two regional indicators; a third starts the next.
    let flag = "\u{1f1ef}\u{1f1f5}";
    assert_eq!(first_grapheme(&format!("{flag}\u{1f1fa}")), flag);
    assert_eq!(first_grapheme(""), "");
}

#[test]
fn hostile_names_are_bounded_before_their_initials_are_taken() {
    // A bidi override reads as a space: two words.
    assert_eq!(initials("a\u{202e}b", "x"), "AB");
    let huge = "w".repeat(100_000);
    assert_eq!(initials(&huge, "x"), "W");
}

// Outcome 2: the tile.

#[test]
fn with_no_picture_the_tile_is_the_users_own_color_with_ink_at_four_and_a_half() {
    for style in [afterglow(), linen()] {
        let avatar = Avatar::new("alex", "Alex Rivera");
        let pixels = paint(style, 64, 1.0, &avatar, (140, 120));
        let tile = avatar_accent("alex", style.dark, style.background, style.foreground);
        assert!(tile.ink.contrast_ratio(tile.fill) >= 4.5);
        // A point inside the circle, off the letters: the tile's fill.
        assert!(
            near(at(&pixels, 140, X + 32, Y + 6), tile.fill, 2),
            "{:?}",
            at(&pixels, 140, X + 32, Y + 6)
        );
        // The initials draw in the ink somewhere in the middle.
        let inked = (Y + 20..Y + 44)
            .any(|y| (X + 14..X + 50).any(|x| near(at(&pixels, 140, x, y), tile.ink, 40)));
        assert!(inked, "initials drawn");
        // Outside the circle's corner: the backdrop (no square tile).
        assert!(near(at(&pixels, 140, X + 1, Y + 1), BACKDROP, 24));
    }
}

#[test]
fn two_users_get_different_tiles_and_one_user_always_the_same() {
    let style = afterglow();
    let a = paint(style, 40, 1.0, &Avatar::new("alex", ""), (100, 90));
    let b = paint(style, 40, 1.0, &Avatar::new("ada", ""), (100, 90));
    let again = paint(style, 40, 1.0, &Avatar::new(" ALEX ", ""), (100, 90));
    assert_ne!(at(&a, 100, X + 20, Y + 4), at(&b, 100, X + 20, Y + 4));
    assert_eq!(at(&a, 100, X + 20, Y + 4), at(&again, 100, X + 20, Y + 4));
}

#[test]
fn the_diameter_is_the_size_times_the_scale() {
    for (size, scale, want) in [
        (64, 1.0, 64),
        (56, 1.0, 56),
        (40, 1.5, 60),
        (32, 2.0, 64),
        (40, 1.25, 50),
    ] {
        assert_eq!(
            AvatarPainter::new(afterglow(), size, scale).diameter(),
            want
        );
    }
}

#[test]
fn the_hairline_and_the_contact_shadow_are_drawn() {
    let style = afterglow();
    let avatar = Avatar::new("alex", "");
    let painter = AvatarPainter::new(style, 64, 1.0);
    let with = paint(style, 64, 1.0, &avatar, (140, 120));
    // Below the circle: the shadow darkens the backdrop.
    let below = at(&with, 140, X + 32, Y + 64 + 3);
    assert!(below[0] < BACKDROP.r && below[2] < BACKDROP.b, "{below:?}");
    // The hairline: the edge pixel differs from the tile's fill inside it.
    let tile = avatar_accent("alex", style.dark, style.background, style.foreground);
    assert!(!near(at(&with, 140, X + 32, Y), tile.fill, 1));
    assert!(painter.damage(X, Y).height > 64);
}

// Outcome 3: the picture.

/// A `w` x `h` opaque picture: left half red, right half blue.
fn halves(w: u32, h: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..h {
        for x in 0..w {
            px.extend_from_slice(if x < w / 2 {
                &[0, 0, 255, 255]
            } else {
                &[255, 0, 0, 255]
            });
        }
    }
    px
}

#[test]
fn a_picture_is_cropped_to_its_centre_square_and_masked_to_the_circle() {
    // A wide picture: 300 x 100, a green bar on each side that the crop drops.
    let (w, h) = (300u32, 100u32);
    let mut px = halves(w, h);
    for y in 0..h {
        for x in (0..50).chain(250..300) {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[0, 255, 0, 255]);
        }
    }
    let mut picture = AvatarPicture::new(&px, w, h).unwrap();
    assert!(picture.prepare(64));
    let avatar = Avatar::new("alex", "Alex").with_picture(picture);
    let pixels = paint(afterglow(), 64, 1.0, &avatar, (140, 120));
    let left = at(&pixels, 140, X + 12, Y + 32);
    let right = at(&pixels, 140, X + 52, Y + 32);
    assert!(left[0] > 200 && left[1] < 40, "red left: {left:?}");
    assert!(right[2] > 200 && right[1] < 40, "blue right: {right:?}");
    // No green: the sides were cropped away.
    assert!((Y..Y + 64).all(|y| (X..X + 64).all(|x| at(&pixels, 140, x, y)[1] < 120)));
    // The corner of the square is the backdrop: masked to the circle.
    assert!(near(at(&pixels, 140, X + 1, Y + 1), BACKDROP, 24));
}

#[test]
fn a_picture_not_prepared_for_this_size_draws_the_tile() {
    let px = halves(32, 32);
    let mut picture = AvatarPicture::new(&px, 32, 32).unwrap();
    picture.prepare(40);
    let avatar = Avatar::new("alex", "").with_picture(picture);
    let tile = avatar_accent("alex", true, afterglow().background, afterglow().foreground);
    let pixels = paint(afterglow(), 64, 1.0, &avatar, (140, 120));
    assert!(near(at(&pixels, 140, X + 32, Y + 6), tile.fill, 2));
}

#[test]
fn a_small_picture_is_enlarged_and_a_big_one_shrunk() {
    for side in [8u32, 2000] {
        let px = halves(side, side);
        let mut picture = AvatarPicture::new(&px, side, side).unwrap();
        assert!(picture.prepare(128));
        let avatar = Avatar::new("a", "").with_picture(picture);
        let pixels = paint(afterglow(), 64, 2.0, &avatar, (220, 200));
        assert!(at(&pixels, 220, X + 30, Y + 64)[0] > 200, "{side}: red");
        assert!(at(&pixels, 220, X + 98, Y + 64)[2] > 200, "{side}: blue");
    }
}

#[test]
fn a_bad_picture_is_refused() {
    assert!(AvatarPicture::new(&[], 0, 10).is_none());
    assert!(
        AvatarPicture::new(&[0; 16], 4, 4).is_none(),
        "buffer too short"
    );
    assert!(AvatarPicture::new(&[0; 4], 9000, 1).is_none(), "too large");
    assert!(AvatarPicture::new(&[0; 4], 1, 1).is_some());
}

// Outcome 10: damage, allocation, absurd input.

#[test]
fn every_avatar_paints_inside_its_damage_rect() {
    let (w, h) = (300, 300);
    let blank = canvas_pixels(w, h);
    let px = halves(50, 50);
    for style in [afterglow(), linen()] {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            for size in [64, 56, 40, 32] {
                let painter = AvatarPainter::new(style, size, scale);
                let damage = painter.damage(X, Y);
                let mut picture = AvatarPicture::new(&px, 50, 50).unwrap();
                picture.prepare(painter.diameter());
                for avatar in [
                    Avatar::new("alex", "Alex Rivera"),
                    Avatar::new("a", "").with_picture(picture.clone()),
                ] {
                    let mut pixels = canvas_pixels(w, h);
                    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
                    painter.paint(&mut canvas, &mut text(), &avatar, X, Y);
                    changes_inside(&blank, &pixels, w, damage, &format!("{size} at {scale}"));
                }
            }
        }
    }
}

pub(super) fn changes_inside(a: &[u8], b: &[u8], w: u32, r: Rect, what: &str) {
    // Row by row, so a row with no change is one comparison rather than a
    // walk of its pixels (the walk is slow in the unoptimized test build).
    let stride = w as usize * 4;
    for (y, (ra, rb)) in a.chunks(stride).zip(b.chunks(stride)).enumerate() {
        if ra == rb {
            continue;
        }
        for (x, (pa, pb)) in ra.chunks(4).zip(rb.chunks(4)).enumerate() {
            if pa != pb {
                let (x, y) = (x as u32, y as u32);
                assert!(
                    x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height,
                    "{what}: ({x}, {y}) changed outside {r:?}"
                );
            }
        }
    }
}

#[test]
fn painting_an_avatar_allocates_nothing_after_warm_up() {
    let mut text = text();
    let painter = AvatarPainter::new(afterglow(), 40, 1.5);
    let px = halves(60, 60);
    let mut picture = AvatarPicture::new(&px, 60, 60).unwrap();
    picture.prepare(painter.diameter());
    let avatars = [
        Avatar::new("alex", "Alex Rivera"),
        Avatar::new("b", "").with_picture(picture),
    ];
    let mut pixels = canvas_pixels(200, 200);
    let mut canvas = Canvas::new(&mut pixels, 200, 200).unwrap();
    for a in &avatars {
        painter.paint(&mut canvas, &mut text, a, X, Y);
    }
    let (_, allocs) = count_allocations(|| {
        for _ in 0..50 {
            for a in &avatars {
                painter.paint(&mut canvas, &mut text, a, X, Y);
            }
        }
    });
    assert_eq!(allocs, 0);
}

#[test]
fn avatars_survive_absurd_sizes_scales_and_positions() {
    let mut text = text();
    let avatar = Avatar::new("a", &"W".repeat(1000));
    for scale in [f32::NAN, f32::INFINITY, -3.0, 0.0, 1e9] {
        for size in [0, 1, 64, u32::MAX] {
            let painter = AvatarPainter::new(linen(), size, scale);
            let mut pixels = canvas_pixels(40, 30);
            let mut canvas = Canvas::new(&mut pixels, 40, 30).unwrap();
            for (x, y) in [(0, 0), (39, 29), (u32::MAX, u32::MAX), (20, u32::MAX - 1)] {
                painter.paint(&mut canvas, &mut text, &avatar, x, y);
                let _ = painter.damage(x, y);
            }
        }
    }
    let mut p = AvatarPicture::new(&[255; 4], 1, 1).unwrap();
    assert!(p.prepare(0));
    // Past the largest circle nothing is scaled, and the tile draws.
    assert!(!p.prepare(u32::MAX));
    assert!(!p.prepare(1025));
    assert!(p.prepare(1024));
    assert!(p.prepare(1024), "the size it stored is the size it finds");
}

#[test]
fn an_avatars_debug_shows_no_pixels() {
    let px = halves(8, 8);
    let picture = AvatarPicture::new(&px, 8, 8).unwrap();
    let shown = format!("{picture:?}");
    assert!(shown.len() < 80, "{shown}");
}
