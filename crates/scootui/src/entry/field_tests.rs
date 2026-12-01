//! The password field's paint: the ring, dots, caret and slot glyphs land
//! where the auth tokens say, read back from pixels; the shake and the
//! spinner's clock; the damage rects cover every pixel a change moves;
//! and no paint or keystroke allocates.

use ab_glyph::{FontArc, FontVec};
use scootbg_mem::count_allocations;

use super::field::{
    FieldGeometry, FieldPainter, FieldStyle, FieldView, PasswordFieldState, chip_label,
    shake_offset, spinner_turn,
};
use super::password::PasswordEntry;
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::{
    BUSY_DELAY_MS, DOT, DOT_STEP, FIELD_HEIGHT, FIELD_LIFT, FIELD_WIDTH, RING, SHAKE, SLOT_GLYPH,
};
use crate::testfont;
use crate::text::Text;
use crate::theme::Theme;

const W: u32 = 420;
const H: u32 = 96;
/// The field's resting top-left.
const X: u32 = 30;
const Y: u32 = 24;
const BACKDROP: Color = Color {
    r: 40,
    g: 60,
    b: 80,
};

fn color(hex: &str) -> Color {
    Color::parse(hex).unwrap()
}

/// Afterglow's palette (`looks/afterglow/look.toml`).
pub(super) fn afterglow() -> FieldStyle {
    let theme = Theme {
        background: color("#141615"),
        foreground: color("#f1efea"),
        accent: color("#fd8c60"),
        hover: color("#f2b35c"),
        dim: color("#8e918d"),
        urgent: color("#ff5f6d"),
        state: None,
    };
    FieldStyle::new(&theme, color("#1b1d1c"), true)
}

/// Linen's palette (`looks/linen/look.toml`).
pub(super) fn linen() -> FieldStyle {
    let theme = Theme {
        background: color("#f7f2ea"),
        foreground: color("#1d2433"),
        accent: color("#2f5596"),
        hover: color("#24467f"),
        dim: color("#676b73"),
        urgent: color("#c0392b"),
        state: None,
    };
    FieldStyle::new(&theme, color("#fffdf8"), false)
}

fn text() -> Text {
    Text::new(FontArc::new(
        FontVec::try_from_vec(testfont::build()).unwrap(),
    ))
}

fn view(state: PasswordFieldState) -> FieldView<'static> {
    FieldView {
        state,
        focused: true,
        caps_lock: false,
        layout: None,
        placeholder: "Password",
        elapsed_ms: 0,
        reduced_motion: false,
        compact: false,
    }
}

/// Whether `p` is `c` within `tol` on every channel: a capsule's sides
/// are arcs, so even a ring's middle row is a coverage, not a store.
fn near(p: [u8; 3], c: Color, tol: u8) -> bool {
    let c = rgb(c);
    (0..3).all(|k| p[k].abs_diff(c[k]) <= tol)
}

fn rgb(c: Color) -> [u8; 3] {
    [c.r, c.g, c.b]
}

fn color_of(p: [u8; 3]) -> Color {
    Color {
        r: p[0],
        g: p[1],
        b: p[2],
    }
}

/// Paints `view` with `chars` typed into a fresh canvas washed with the
/// backdrop, and returns the pixels.
fn render(style: FieldStyle, chars: usize, view: &FieldView<'_>) -> Vec<u8> {
    let painter = FieldPainter::new(style, 1.0);
    let mut backing = [0u8; 256];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    for _ in 0..chars {
        entry.insert_text("x");
    }
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
        canvas.fill_rect(Span { x: 0, width: W }, 0, H, BACKDROP);
        painter.paint(&mut canvas, &mut text(), &entry, view, X, Y);
    }
    pixels
}

fn at(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * W + x) * 4) as usize;
    [pixels[i + 2], pixels[i + 1], pixels[i]]
}

/// How far `p` sits from `from` toward `to`, 0.0 to 1.0, on the channel
/// where the two differ most.
fn toward(p: [u8; 3], from: Color, to: Color) -> f32 {
    let (f, t) = (rgb(from), rgb(to));
    let k = (0..3)
        .max_by_key(|&k| (i32::from(t[k]) - i32::from(f[k])).abs())
        .unwrap();
    let span = f32::from(t[k]) - f32::from(f[k]);
    (f32::from(p[k]) - f32::from(f[k])) / span
}

/// The most `to`-ward pixel in the box.
fn strongest(pixels: &[u8], b: Rect, from: Color, to: Color) -> f32 {
    let mut best = f32::MIN;
    for y in b.y..b.y + b.height {
        for x in b.x..b.x + b.width {
            best = best.max(toward(at(pixels, x, y), from, to));
        }
    }
    best
}

/// The field's vertical center row once lifted (active).
const LIFTED_CY: u32 = Y - 4 + FIELD_HEIGHT / 2;

/// The trailing slot's glyph box, for a field whose top is `top`.
fn slot(top: u32) -> Rect {
    Rect {
        x: X + FIELD_WIDTH - 16 - SLOT_GLYPH,
        y: top + FIELD_HEIGHT / 2 - SLOT_GLYPH / 2,
        width: SLOT_GLYPH,
        height: SLOT_GLYPH,
    }
}

#[test]
fn the_states_carry_the_labs_names() {
    use PasswordFieldState::*;
    let names = [Idle, Typing, Checking, Failed, Lockout, Disabled].map(|s| format!("{s:?}"));
    assert_eq!(
        names,
        [
            "Idle", "Typing", "Checking", "Failed", "Lockout", "Disabled"
        ]
    );
    assert_eq!(PasswordFieldState::default(), Idle);
}

#[test]
fn the_shake_is_the_tokens_curve_and_still_under_reduced_motion() {
    for ms in [0, 30, 90, 150, 210, SHAKE.ms, u32::MAX] {
        assert_eq!(
            shake_offset(ms, false),
            crate::surface::auth::shake_offset(ms)
        );
        assert_eq!(shake_offset(ms, true), 0.0);
    }
    // The lab's pinned peaks (lab/tests/auth.test.ts).
    for (ms, want) in [(30, 7.66), (90, -4.49), (150, 2.64), (210, -1.55)] {
        assert!((shake_offset(ms, false) - want).abs() < 0.01, "{ms}");
    }
}

#[test]
fn the_spinner_waits_turns_in_steps_and_stops() {
    use crate::surface::auth::BUSY_STOP_MS;
    assert_eq!(spinner_turn(0), None);
    assert_eq!(spinner_turn(BUSY_DELAY_MS - 1), None);
    assert_eq!(spinner_turn(BUSY_DELAY_MS), Some(0.0));
    // 27 frames a 900 ms turn: one frame is 33.3 ms, 13.3 degrees.
    let frame = spinner_turn(BUSY_DELAY_MS + 34).unwrap();
    assert!((frame - 360.0 / 27.0).abs() < 1e-3, "{frame}");
    assert_eq!(spinner_turn(BUSY_DELAY_MS + 900), Some(0.0));
    assert_eq!(spinner_turn(BUSY_STOP_MS), Some(0.0));
    assert_eq!(spinner_turn(u32::MAX), Some(0.0));
}

#[test]
fn the_geometry_is_the_labs() {
    let g = FieldGeometry::new(1.0, false, false);
    assert_eq!((g.width, g.height), (FIELD_WIDTH, FIELD_HEIGHT));
    assert_eq!((g.lead, g.trail, g.dot, g.step), (20, 16, DOT, DOT_STEP));
    // right = 360 − 16 − 16 − 14; (314 − 20 − 8) / 14 + 1.
    assert_eq!((g.right, g.fit), (314, 21));
    // The chip's room takes two dots.
    let chip = FieldGeometry::new(1.0, false, true);
    assert_eq!((chip.right, chip.fit), (280, 19));
    let compact = FieldGeometry::new(1.0, true, false);
    assert_eq!((compact.width, compact.height), (320, 44));
    // Garbage scales are 1x, huge ones are capped.
    assert_eq!(FieldGeometry::new(f32::NAN, false, false), g);
    assert_eq!(FieldGeometry::new(0.0, false, false), g);
    assert_eq!(FieldGeometry::new(1e9, false, false).width, FIELD_WIDTH * 4);
}

#[test]
fn the_focused_ring_is_two_pixels_at_a_two_pixel_offset_with_a_halo() {
    let s = afterglow();
    let px = render(s, 3, &view(PasswordFieldState::Typing));
    let cy = LIFTED_CY;
    // Left edge, mid row: gap (the field's fill), ring (accent), halo.
    let fill = s.surface.mix(s.foreground, FIELD_LIFT);
    // The gap is one tone (the shadow under it differs by a step).
    let (a, b) = (at(&px, X - 1, cy), at(&px, X - 2, cy));
    assert!((0..3).all(|k| a[k].abs_diff(b[k]) <= 2), "{a:?} vs {b:?}");
    assert!(toward(at(&px, X - 1, cy), BACKDROP, fill) > 0.75);
    assert!(
        near(at(&px, X - 3, cy), s.accent, 4),
        "{:?}",
        at(&px, X - 3, cy)
    );
    assert!(
        near(at(&px, X - 4, cy), s.accent, 4),
        "{:?}",
        at(&px, X - 4, cy)
    );
    let halo = toward(at(&px, X - 5, cy), BACKDROP, s.background);
    let want = f32::from(RING.halo_alpha) / 255.0;
    assert!((halo - want).abs() < 0.1, "{halo}");
    assert!(toward(at(&px, X - 7, cy), BACKDROP, s.accent) < 0.05);
    // The right edge too.
    let right = X + FIELD_WIDTH;
    assert!(
        near(at(&px, right + 2, cy), s.accent, 4),
        "{:?}",
        at(&px, right + 2, cy)
    );
    assert!(
        near(at(&px, right + 3, cy), s.accent, 4),
        "{:?}",
        at(&px, right + 3, cy)
    );
}

#[test]
fn at_rest_there_is_no_ring_and_no_lift() {
    let s = afterglow();
    let px = render(s, 0, &view(PasswordFieldState::Idle));
    let cy = Y + FIELD_HEIGHT / 2;
    for dx in 1..=6 {
        assert_eq!(at(&px, X - dx, cy), rgb(BACKDROP), "{dx} px left");
    }
    // The hairline: the edge column is lighter than the fill inside it.
    let edge = toward(at(&px, X, cy), BACKDROP, s.foreground);
    let inside = toward(at(&px, X + 3, cy), BACKDROP, s.foreground);
    assert!(edge > inside, "{edge} vs {inside}");
    // Unlifted: the row above the field is untouched.
    assert_eq!(at(&px, X + FIELD_WIDTH / 2, Y - 1), rgb(BACKDROP));
}

#[test]
fn a_failure_turns_the_ring_urgent_and_checking_turns_it_dim() {
    let s = linen();
    let mut v = view(PasswordFieldState::Failed);
    v.elapsed_ms = SHAKE.ms; // The shake is over.
    let px = render(s, 4, &v);
    assert!(
        near(at(&px, X - 3, LIFTED_CY), s.urgent, 4),
        "{:?}",
        at(&px, X - 3, LIFTED_CY)
    );
    let mut v = view(PasswordFieldState::Checking);
    v.focused = false;
    let px = render(s, 4, &v);
    assert!(
        near(at(&px, X - 3, LIFTED_CY), s.dim, 4),
        "{:?}",
        at(&px, X - 3, LIFTED_CY)
    );
}

#[test]
fn the_shake_moves_the_whole_field() {
    let s = afterglow();
    let mut v = view(PasswordFieldState::Failed);
    v.elapsed_ms = 30; // +7.66: 8 px right.
    let px = render(s, 4, &v);
    assert!(
        near(at(&px, X + 8 - 3, LIFTED_CY), s.urgent, 4),
        "{:?}",
        at(&px, X + 8 - 3, LIFTED_CY)
    );
    assert_ne!(at(&px, X - 3, LIFTED_CY), rgb(s.urgent));
    v.reduced_motion = true;
    let px = render(s, 4, &v);
    // Reduced motion: no shake and no lift.
    assert!(
        near(at(&px, X - 3, Y + FIELD_HEIGHT / 2), s.urgent, 4),
        "{:?}",
        at(&px, X - 3, Y + FIELD_HEIGHT / 2)
    );
}

#[test]
fn the_dots_are_filled_circles_left_aligned_one_per_character() {
    let s = afterglow();
    let px = render(s, 5, &view(PasswordFieldState::Typing));
    let cy = LIFTED_CY;
    for i in 0..5 {
        let x0 = X + 20 + i * DOT_STEP;
        // The dot's center is solid foreground; its box's corner is not
        // (a circle, not a square), and the gap after it is the fill.
        assert_eq!(at(&px, x0 + DOT / 2, cy), rgb(s.foreground), "dot {i}");
        assert_ne!(at(&px, x0, cy - DOT / 2), rgb(s.foreground), "dot {i}");
        assert_ne!(at(&px, x0 + DOT + 2, cy), rgb(s.foreground), "gap {i}");
    }
    // No sixth dot; the caret 5 px after the fifth, solid accent.
    let sixth = X + 20 + 5 * DOT_STEP;
    let caret = X + 20 + 4 * DOT_STEP + DOT + 5;
    assert!(
        near(at(&px, caret, cy), s.accent, 4),
        "{:?}",
        at(&px, caret, cy)
    );
    assert!(
        near(at(&px, caret + 1, cy), s.accent, 4),
        "{:?}",
        at(&px, caret + 1, cy)
    );
    assert_ne!(at(&px, sixth + DOT / 2, cy), rgb(s.foreground));
}

#[test]
fn an_overflowing_mask_keeps_the_newest_and_fades_the_oldest() {
    let s = afterglow();
    let px = render(s, 40, &view(PasswordFieldState::Typing));
    let g = FieldGeometry::new(1.0, false, false);
    let cy = LIFTED_CY;
    // The newest dot ends at the dots' right edge.
    let last = X + g.right - DOT;
    assert_eq!(at(&px, last + DOT / 2, cy), rgb(s.foreground));
    // The leading dot is faded: well short of full ink.
    let first = X + g.right - DOT - (g.fit + 1) * DOT_STEP;
    let lead = toward(at(&px, first + DOT / 2, cy), BACKDROP, s.foreground);
    assert!(lead < 0.6, "{lead}");
}

#[test]
fn caps_lock_draws_its_mark_in_the_slot_only_while_focused() {
    let s = afterglow();
    let mut v = view(PasswordFieldState::Typing);
    v.caps_lock = true;
    let px = render(s, 2, &v);
    let slot = slot(Y - 4);
    let plain = render(s, 2, &view(PasswordFieldState::Typing));
    let base = color_of(at(&plain, slot.x + 1, slot.y + 1));
    assert!(strongest(&px, slot, base, s.foreground) > 0.8);
    assert!(strongest(&plain, slot, base, s.foreground) < 0.05);
    // The arrow's tip at the top middle.
    let tip = Rect {
        x: slot.x + 6,
        y: slot.y + 2,
        width: 4,
        height: 3,
    };
    assert!(strongest(&px, tip, base, s.foreground) > 0.5);
    // Unfocused: no mark.
    v.focused = false;
    let px = render(s, 2, &v);
    assert!(strongest(&px, slot, base, s.foreground) < 0.05);
}

#[test]
fn the_layout_chip_shows_only_for_more_than_one_layout() {
    let s = linen();
    let mut v = view(PasswordFieldState::Typing);
    let one = render(s, 2, &v);
    v.layout = Some("en");
    let two = render(s, 2, &v);
    // The chip ends at the slot's right edge (no glyph is shown).
    let chip = Rect {
        x: X + FIELD_WIDTH - 16 - 30,
        y: LIFTED_CY - 11,
        width: 30,
        height: 22,
    };
    let mut differ = 0;
    for y in chip.y..chip.y + chip.height {
        for x in chip.x..chip.x + chip.width {
            differ += usize::from(at(&one, x, y) != at(&two, x, y));
        }
    }
    assert!(differ > 200, "{differ}");
}

#[test]
fn lockout_shows_the_padlock_and_checking_the_arc_after_its_delay() {
    let s = afterglow();
    let rest = slot(Y);
    let quiet = render(s, 0, &view(PasswordFieldState::Disabled));
    let base = color_of(at(&quiet, rest.x + 1, rest.y + 1));
    let lock = render(s, 0, &view(PasswordFieldState::Lockout));
    assert!(strongest(&lock, rest, base, s.dim) > 0.8);
    // Lockout is quiet: no ring.
    assert_eq!(at(&lock, X - 3, Y + FIELD_HEIGHT / 2), rgb(BACKDROP));

    let lifted = slot(Y - 4);
    let mut v = view(PasswordFieldState::Checking);
    let early = render(s, 3, &v);
    v.elapsed_ms = BUSY_DELAY_MS;
    let spin = render(s, 3, &v);
    let typing = render(s, 3, &view(PasswordFieldState::Typing));
    let base = color_of(at(&typing, lifted.x + 1, lifted.y + 1));
    assert!(strongest(&early, lifted, base, s.accent) < 0.05);
    assert!(strongest(&spin, lifted, base, s.accent) > 0.9);
    // The arc's open quarter is the top-left: it starts at the top and
    // sweeps 270 degrees clockwise.
    let gap = Rect {
        x: lifted.x + 2,
        y: lifted.y + 3,
        width: 3,
        height: 2,
    };
    assert!(strongest(&spin, gap, base, s.accent) < 0.3);
}

/// Every pixel that differs between `a` and `b` lies inside `damage`.
fn assert_covered(a: &[u8], b: &[u8], damage: Rect, what: &str) {
    let mut any = false;
    for y in 0..H {
        for x in 0..W {
            if at(a, x, y) != at(b, x, y) {
                any = true;
                assert!(
                    x >= damage.x
                        && x < damage.x + damage.width
                        && y >= damage.y
                        && y < damage.y + damage.height,
                    "{what}: ({x}, {y}) changed outside {damage:?}"
                );
            }
        }
    }
    assert!(any, "{what}: nothing changed");
}

#[test]
fn a_keystroke_repaints_only_its_dot_and_the_caret() {
    let s = afterglow();
    let g = FieldGeometry::new(1.0, false, false);
    let mut v = view(PasswordFieldState::Typing);
    for (before, after, reduced) in [
        (3, 4, false),
        (4, 3, false),
        (1, 2, false),
        (20, 21, false),
        (0, 1, false),
        (21, 22, false),
        (1, 0, false),
        (3, 4, true),
        (0, 1, true),
    ] {
        // Under reduced motion the field does not lift.
        v.reduced_motion = reduced;
        let a = render(s, before, &v);
        let b = render(s, after, &v);
        let damage = g.keystroke_damage(X, Y, before, after);
        assert_covered(&a, &b, damage, &format!("{before} → {after}"));
        if before.min(after) > 0 && before.max(after) <= 21 {
            assert!(damage.width <= DOT + 10, "{damage:?}");
        }
    }
    assert_eq!(g.keystroke_damage(X, Y, 5, 5).width, 0);
}

#[test]
fn a_state_change_repaints_within_the_field_and_its_shadow() {
    let s = afterglow();
    let g = FieldGeometry::new(1.0, false, false);
    let damage = g.state_damage(X, Y);
    let idle = render(s, 0, &view(PasswordFieldState::Idle));
    let typing = render(s, 1, &view(PasswordFieldState::Typing));
    assert_covered(&idle, &typing, damage, "idle → typing");
    for ms in [0, 30, 60, 90] {
        let mut v = view(PasswordFieldState::Failed);
        v.elapsed_ms = ms;
        let failed = render(s, 1, &v);
        assert_covered(&typing, &failed, damage, &format!("shake at {ms}"));
    }
    let mut v = view(PasswordFieldState::Checking);
    v.elapsed_ms = BUSY_DELAY_MS + 100;
    assert_covered(&typing, &render(s, 1, &v), damage, "checking");
    assert_covered(
        &typing,
        &render(s, 0, &view(PasswordFieldState::Lockout)),
        damage,
        "lockout",
    );
}

#[test]
fn the_chip_label_is_three_uppercase_characters() {
    let mut buf = [0u8; 12];
    assert_eq!(chip_label("en", &mut buf), "EN");
    assert_eq!(chip_label("english", &mut buf), "ENG");
    assert_eq!(chip_label("d\u{7}e", &mut buf), "DE");
    assert_eq!(chip_label("üñé", &mut buf), "üñé");
    let wide = chip_label("\u{10FFFF}\u{10FFFF}\u{10FFFF}x", &mut buf);
    assert_eq!(wide.chars().count(), 3);
    assert_eq!(chip_label("", &mut buf), "");
}

#[test]
fn painting_and_typing_allocate_nothing() {
    let painter = FieldPainter::new(afterglow(), 1.0);
    let mut text = text();
    let mut backing = [0u8; 256];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    let states = [
        PasswordFieldState::Idle,
        PasswordFieldState::Typing,
        PasswordFieldState::Checking,
        PasswordFieldState::Failed,
        PasswordFieldState::Lockout,
        PasswordFieldState::Disabled,
    ];
    let mut v = view(PasswordFieldState::Typing);
    v.caps_lock = true;
    v.layout = Some("de");
    // Warm the glyph cache.
    for state in states {
        v.state = state;
        painter.paint(&mut canvas, &mut text, &entry, &v, X, Y);
    }
    entry.insert_text("x");
    painter.paint(&mut canvas, &mut text, &entry, &v, X, Y);
    let (_, allocs) = count_allocations(|| {
        for i in 0..60u32 {
            entry.insert_text("x");
            for state in states {
                v.state = state;
                v.elapsed_ms = i * 37;
                painter.paint(&mut canvas, &mut text, &entry, &v, X, Y);
            }
        }
        entry.clear();
        painter.paint(&mut canvas, &mut text, &entry, &v, X, Y);
    });
    assert_eq!(allocs, 0, "the field's paint and keystrokes own no heap");
}

#[test]
fn a_tiny_canvas_and_an_offscreen_field_clip_without_panicking() {
    let painter = FieldPainter::new(linen(), 2.0);
    let mut text = text();
    let mut backing = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    entry.insert_text("secret");
    let mut v = view(PasswordFieldState::Failed);
    v.layout = Some("fr");
    v.caps_lock = true;
    for (w, h) in [(1u32, 1u32), (10, 3), (64, 64)] {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        for (x, y) in [(0, 0), (u32::MAX - 10, u32::MAX - 10), (5, 0)] {
            for ms in [0, 30, u32::MAX] {
                v.elapsed_ms = ms;
                painter.paint(&mut canvas, &mut text, &entry, &v, x, y);
            }
        }
    }
    let g = FieldGeometry::new(1.0, false, false);
    let far = g.state_damage(u32::MAX, u32::MAX);
    assert!(far.width > 0 && far.height > 0);
}

/// Renders the field's states in afterglow and linen to PNGs, for the
/// side-by-side with the lab's auth kit sheet. Not a check: run it by
/// hand with `SCOOTUI_PREVIEW_DIR` set (and `SCOOTUI_PREVIEW_FONT` to a
/// font file, else the first well-known one).
#[cfg(feature = "png")]
#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_previews() {
    use std::path::PathBuf;
    let Ok(dir) = std::env::var("SCOOTUI_PREVIEW_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let font = std::env::var_os("SCOOTUI_PREVIEW_FONT").map(PathBuf::from);
    let mut text = crate::font::text(font.as_deref(), &[]).unwrap();
    const SCALE: f32 = 2.0;
    let (w, row) = (880u32, 150u32);
    let looks = [
        ("afterglow", afterglow(), color("#2b2522"), color("#141615")),
        ("linen", linen(), color("#e9e1d4"), color("#d9cfbf")),
    ];
    // (name, state, chars, caps, layout, elapsed ms, focused)
    type Row = (
        &'static str,
        PasswordFieldState,
        usize,
        bool,
        Option<&'static str>,
        u32,
        bool,
    );
    let states: [Row; 6] = [
        ("rest", PasswordFieldState::Idle, 0, false, None, 0, false),
        (
            "rest-focused",
            PasswordFieldState::Idle,
            0,
            false,
            None,
            0,
            true,
        ),
        (
            "typing-caps-layout",
            PasswordFieldState::Typing,
            9,
            true,
            Some("en"),
            0,
            true,
        ),
        (
            "failed",
            PasswordFieldState::Failed,
            9,
            false,
            None,
            SHAKE.ms,
            true,
        ),
        (
            "checking",
            PasswordFieldState::Checking,
            9,
            false,
            None,
            BUSY_DELAY_MS + 150,
            true,
        ),
        (
            "lockout",
            PasswordFieldState::Lockout,
            0,
            false,
            None,
            0,
            false,
        ),
    ];
    for (name, style, top, bottom) in looks {
        let painter = FieldPainter::new(style, SCALE);
        let height = row * states.len() as u32;
        let mut sheet = vec![0u8; (w * height * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut sheet, w, height).unwrap();
            for y in 0..height {
                let c = top.mix(bottom, (y * 255 / height) as u8);
                canvas.fill_rect(Span { x: 0, width: w }, y, y + 1, c);
            }
            for (i, (_, state, chars, caps, layout, ms, focused)) in states.iter().enumerate() {
                let mut backing = [0u8; 64];
                let mut entry = PasswordEntry::new(&mut backing[..]);
                for _ in 0..*chars {
                    entry.insert_text("x");
                }
                let v = FieldView {
                    state: *state,
                    focused: *focused,
                    caps_lock: *caps,
                    layout: *layout,
                    placeholder: if *state == PasswordFieldState::Lockout {
                        "Locked"
                    } else {
                        "Password"
                    },
                    elapsed_ms: *ms,
                    reduced_motion: false,
                    compact: false,
                };
                let y = i as u32 * row + 40;
                painter.paint(&mut canvas, &mut text, &entry, &v, 80, y);
            }
        }
        // BGRA (premultiplied, opaque) to RGB.
        let rgb: Vec<u8> = sheet
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0]])
            .collect();
        let path = dir.join(format!("{name}-pwfield-sheet.png"));
        let file = std::fs::File::create(&path).unwrap();
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&rgb)
            .unwrap();
        eprintln!("wrote {}", path.display());
    }
}

/// Paint cost per frame for the states a lock screen repaints, at 1x and
/// 2x: a timing, not a check. Run by hand in release with
/// `--run-ignored only paint_timing --no-capture`.
#[test]
#[ignore = "timing; run by hand in release"]
fn paint_timing() {
    let mut text = text();
    let mut backing = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    entry.insert_text("hunter22");
    for scale in [1.0f32, 2.0] {
        let painter = FieldPainter::new(afterglow(), scale);
        let (w, h) = ((W as f32 * scale) as u32, (H as f32 * scale) as u32);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        for (name, state, caps) in [
            ("typing+caps+chip", PasswordFieldState::Typing, true),
            ("checking (spinner)", PasswordFieldState::Checking, false),
            ("failed (shake)", PasswordFieldState::Failed, false),
        ] {
            let mut v = view(state);
            v.caps_lock = caps;
            v.layout = Some("en");
            v.elapsed_ms = 400;
            let x = (X as f32 * scale) as u32;
            let y = (Y as f32 * scale) as u32;
            painter.paint(&mut canvas, &mut text, &entry, &v, x, y);
            let n = 2000u32;
            let start = std::time::Instant::now();
            for i in 0..n {
                v.elapsed_ms = 300 + i % 60;
                painter.paint(&mut canvas, &mut text, &entry, &v, x, y);
            }
            let per = start.elapsed() / n;
            eprintln!("scale {scale}: {name}: {per:?} per frame");
        }
    }
}
