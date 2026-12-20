//! Sweep goldens of the busy spinner and the focus ring on the password
//! field, the text buttons and a bare [`FocusRing`]: every spinner frame
//! from the start of busy past its stop, the ring's fade in and its tone
//! tween, in afterglow and linen, at fractional scales and under high
//! contrast. Each sweep folds every frame's whole canvas into one FNV-1a
//! hash, so a one-pixel change in any frame alters it. They pin that the
//! field and the buttons keep drawing exactly these pixels when the
//! maths they share moves.

use super::button::{ButtonKind, ButtonPainter, ButtonView, ControlState};
use super::field::{FieldPainter, FieldStyle, FieldView, MaskState, PasswordFieldState};
use super::field_motion::FieldClock;
use super::field_tests::{BACKDROP, afterglow, linen, text, view};
use super::password::PasswordEntry;
use super::ring::FocusRing;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::auth::{BUSY_DELAY_MS, BUSY_STOP_MS, FIELD_WIDTH, SPINNER_REV_MS};
use crate::text::Text;

/// Wide enough for the field ([`FIELD_WIDTH`]) at `X` with its ring's
/// reach, so its spinner slot at the right end is in every frame.
const W: u32 = 460;
const H: u32 = 120;
const _: () = assert!(X + FIELD_WIDTH + 12 <= W, "the field and its ring fit");
const X: u32 = 40;
const Y: u32 = 30;
const SCALES: [f32; 3] = [1.0, 1.25, 2.0];

const GOLDEN_FIELD_SPINNER_SWEEP: u64 = 18245316264500394149;
const GOLDEN_FIELD_RING_FADE_SWEEP: u64 = 5310877536225727556;
const GOLDEN_FIELD_RING_TONE_SWEEP: u64 = 12560425108533243941;
const GOLDEN_BUTTON_SPINNER_SWEEP: u64 = 11786417499733187319;
const GOLDEN_BUTTON_RING_SWEEP: u64 = 8148192061790522631;
const GOLDEN_BARE_RING_SWEEP: u64 = 9189374614432695337;

/// FNV-1a over `pixels`, continuing from `hash`. Indexed, with a plain
/// cast: in the unoptimized test build a slice iterator's `next` and
/// `u64::from` are each a call per byte, and a sweep folds hundreds of
/// megabytes.
fn fold(mut hash: u64, pixels: &[u8]) -> u64 {
    let mut i = 0;
    while i < pixels.len() {
        hash ^= pixels[i] as u64;
        hash = hash.wrapping_mul(0x100000001b3);
        i += 1;
    }
    hash
}

const FNV_START: u64 = 0xcbf29ce484222325;

/// The two looks, each also under high contrast.
fn styles() -> [FieldStyle; 4] {
    let contrast = |style: FieldStyle| FieldStyle {
        high_contrast: true,
        ..style
    };
    [
        afterglow(),
        linen(),
        contrast(afterglow()),
        contrast(linen()),
    ]
}

/// A backdrop-washed canvas `scale` times the test size, handed to `draw`
/// at the scaled origin, then folded into `hash`.
fn frame(hash: u64, scale: f32, draw: impl FnOnce(&mut Canvas<'_>, u32, u32)) -> u64 {
    let (w, h) = ((W as f32 * scale) as u32, (H as f32 * scale) as u32);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
        draw(
            &mut canvas,
            (X as f32 * scale) as u32,
            (Y as f32 * scale) as u32,
        );
    }
    fold(hash, &pixels)
}

/// The field with `chars` typed, painted as `v` at `scale`.
fn field_frame(
    hash: u64,
    text: &mut Text,
    painter: &FieldPainter,
    scale: f32,
    chars: usize,
    v: &FieldView<'_>,
) -> u64 {
    let mut backing = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    for _ in 0..chars {
        entry.insert_text("x");
    }
    frame(hash, scale, |canvas, x, y| {
        painter.paint(canvas, text, &entry, v, x, y);
    })
}

/// Each frame of a field tweening from `from` to `to`, every `step` ms
/// for `span` ms, folded into `hash`.
fn field_tween(
    mut hash: u64,
    text: &mut Text,
    style: FieldStyle,
    (from, to): (&FieldView<'_>, &FieldView<'_>),
    chars: usize,
    (span, step): (u32, u32),
) -> u64 {
    let painter = FieldPainter::new(style, 1.0);
    let painters = SCALES.map(|scale| (scale, FieldPainter::new(style, scale)));
    let mask = MaskState::new(chars, chars, false);
    let mut clock = FieldClock::new();
    clock.observe(&painter, 0, from, mask, (X, Y));
    for ms in (0..=span).step_by(step as usize) {
        let mut v = *to;
        v.motion = clock.observe(&painter, 1000 + ms, to, mask, (X, Y)).motion;
        for (scale, painter) in &painters {
            hash = field_frame(hash, text, painter, *scale, chars, &v);
        }
    }
    hash
}

/// Every spinner frame of the first two turns after the field's delay,
/// then the last frames before the stop and the static arc after it.
fn spin_times() -> impl Iterator<Item = u32> {
    (0..BUSY_DELAY_MS + 2 * SPINNER_REV_MS)
        .step_by(13)
        .chain((BUSY_STOP_MS - 60..BUSY_STOP_MS + 60).step_by(20))
}

/// The canvas holds the field whole: its spinner frames differ from each
/// other and from the field without one, at every scale, so the spinner
/// sweep hashes the spinner's own pixels.
#[test]
fn the_sweep_canvas_holds_the_field_spinner() {
    let mut text = text();
    for scale in SCALES {
        let painter = FieldPainter::new(afterglow(), scale);
        let at = |text: &mut Text, ms| {
            let mut v = view(PasswordFieldState::Checking);
            v.elapsed_ms = ms;
            field_frame(FNV_START, text, &painter, scale, 4, &v)
        };
        let none = at(&mut text, BUSY_DELAY_MS - 1);
        let first = at(&mut text, BUSY_DELAY_MS);
        let later = at(&mut text, BUSY_DELAY_MS + SPINNER_REV_MS / 3);
        assert_ne!(none, first, "the spinner appears at {scale}x");
        assert_ne!(first, later, "the spinner turns at {scale}x");
    }
}

fn assert_sweep(name: &str, actual: u64, golden: u64) {
    assert_eq!(actual, golden, "{name}: golden is {golden}, drawn {actual}");
}

#[test]
fn the_field_spinner_draws_the_same_frames() {
    let mut hash = FNV_START;
    let mut text = text();
    for style in styles() {
        let painters = SCALES.map(|scale| (scale, FieldPainter::new(style, scale)));
        for ms in spin_times() {
            let mut v = view(PasswordFieldState::Checking);
            v.elapsed_ms = ms;
            for (scale, painter) in &painters {
                hash = field_frame(hash, &mut text, painter, *scale, 4, &v);
            }
        }
    }
    assert_sweep("the field's spinner", hash, GOLDEN_FIELD_SPINNER_SWEEP);
}

#[test]
fn the_field_ring_fades_in_through_the_same_frames() {
    let mut hash = FNV_START;
    let mut text = text();
    for style in styles() {
        let mut idle = view(PasswordFieldState::Idle);
        idle.focused = false;
        let typing = view(PasswordFieldState::Typing);
        hash = field_tween(hash, &mut text, style, (&idle, &typing), 0, (400, 9));
        hash = field_tween(hash, &mut text, style, (&typing, &idle), 0, (400, 9));
    }
    assert_sweep("the field's ring fade", hash, GOLDEN_FIELD_RING_FADE_SWEEP);
}

#[test]
fn the_field_ring_tone_tweens_through_the_same_frames() {
    let mut hash = FNV_START;
    let mut text = text();
    for style in styles() {
        let mut failed = view(PasswordFieldState::Failed);
        failed.elapsed_ms = 1000;
        let typing = view(PasswordFieldState::Typing);
        hash = field_tween(hash, &mut text, style, (&failed, &typing), 3, (300, 11));
        let checking = view(PasswordFieldState::Checking);
        hash = field_tween(hash, &mut text, style, (&checking, &failed), 3, (300, 11));
    }
    assert_sweep("the field's ring tone", hash, GOLDEN_FIELD_RING_TONE_SWEEP);
}

fn button_view(kind: ButtonKind, state: ControlState) -> ButtonView<'static> {
    ButtonView {
        kind,
        state,
        label: "Unlock",
        focus_visible: false,
        elapsed_ms: 0,
        reduced_motion: false,
    }
}

fn button_frame(
    hash: u64,
    text: &mut Text,
    painter: &ButtonPainter,
    scale: f32,
    v: &ButtonView<'_>,
) -> u64 {
    frame(hash, scale, |canvas, x, y| {
        painter.paint(canvas, text, v, x, y);
    })
}

const KINDS: [ButtonKind; 3] = [ButtonKind::Primary, ButtonKind::Quiet, ButtonKind::Danger];

#[test]
fn the_button_spinner_draws_the_same_frames() {
    let mut hash = FNV_START;
    let mut text = text();
    for style in styles() {
        let painters = SCALES.map(|scale| (scale, ButtonPainter::new(style, scale)));
        for kind in [ButtonKind::Primary, ButtonKind::Quiet] {
            for ms in spin_times() {
                // Every frame in full motion, and one in five reduced too.
                let modes: &[bool] = if ms % 5 == 0 {
                    &[false, true]
                } else {
                    &[false]
                };
                for &reduced_motion in modes {
                    let mut v = button_view(kind, ControlState::Busy);
                    v.elapsed_ms = ms;
                    v.reduced_motion = reduced_motion;
                    for (scale, painter) in &painters {
                        hash = button_frame(hash, &mut text, painter, *scale, &v);
                    }
                }
            }
        }
    }
    assert_sweep("the buttons' spinner", hash, GOLDEN_BUTTON_SPINNER_SWEEP);
}

#[test]
fn the_button_ring_draws_the_same_pixels() {
    let mut hash = FNV_START;
    let mut text = text();
    for style in styles() {
        let painters = SCALES.map(|scale| (scale, ButtonPainter::new(style, scale)));
        for kind in KINDS {
            for state in [
                ControlState::Rest,
                ControlState::Hover,
                ControlState::Pressed,
                ControlState::Disabled,
                ControlState::Busy,
            ] {
                let mut v = button_view(kind, state);
                v.focus_visible = true;
                v.elapsed_ms = BUSY_DELAY_MS;
                for (scale, painter) in &painters {
                    hash = button_frame(hash, &mut text, painter, *scale, &v);
                }
            }
        }
    }
    assert_sweep("the buttons' ring", hash, GOLDEN_BUTTON_RING_SWEEP);
}

#[test]
fn a_bare_focus_ring_draws_the_same_pixels() {
    let mut hash = FNV_START;
    for style in styles() {
        let ring = FocusRing {
            tone: style.accent,
            gap: style.surface,
            gap_alpha: 200,
        };
        for scale in SCALES {
            for (width, height, radius) in [(120, 40, 20), (40, 40, 20), (90, 30, 6), (1, 1, 0)] {
                hash = frame(hash, scale, |canvas, x, y| {
                    let px = |n: u32| (n as f32 * scale).round() as u32;
                    let control = Rect {
                        x,
                        y,
                        width: px(width),
                        height: px(height),
                    };
                    ring.paint(canvas, control, px(radius), &style, scale);
                });
            }
        }
    }
    assert_sweep("a bare focus ring", hash, GOLDEN_BARE_RING_SWEEP);
}
