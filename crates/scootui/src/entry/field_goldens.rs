//! Snapshot goldens of the password field: its settled states with the
//! text this change added (the chip, an echo, the label and the row) and
//! frames inside each tween. Each is an FNV-1a hash of the whole canvas
//! (backdrop-washed first, so undrawn pixels pin too), drawn with the
//! test font built in code, so any rendering change alters it; the
//! targeted pixel asserts in `field_tests`, `field_motion_tests` and
//! `field_text_tests` say what moved.

use super::field::{FieldPainter, FieldStyle, FieldView, MaskState, PasswordFieldState};
use super::field_motion::{FieldClock, FieldMotion};
use super::field_tests::{BACKDROP, afterglow, linen, text, view};
use super::line::Entry;
use super::password::PasswordEntry;
use crate::motion::Curve;
use crate::paint::{Canvas, Span};

const W: u32 = 460;
const H: u32 = 200;
const X: u32 = 40;
const Y: u32 = 64;

const GOLDEN_REST_FOCUSED: u64 = 5002965265458871092;
const GOLDEN_TYPING_CAPS_CHIP: u64 = 16370218690697950949;
const GOLDEN_ECHO_CARET_MID: u64 = 9664703783359396766;
const GOLDEN_LABEL_AND_ROW: u64 = 9780002463127042614;
const GOLDEN_REVEAL_FRAME: u64 = 2352230851359160015;
const GOLDEN_DOT_SCALING_FRAME: u64 = 6790003590057398337;
const GOLDEN_CAPS_FADING_FRAME: u64 = 7138720836016168897;
const GOLDEN_URGENT_TO_ACCENT_FRAME: u64 = 5780046204023824601;
const GOLDEN_LINEN_TYPING_AT_ONE_AND_A_HALF: u64 = 11646728044295440314;

fn spring() -> FieldStyle {
    FieldStyle {
        curve: Curve::Spring,
        bounce: 0.15,
        ..afterglow()
    }
}

fn hash(pixels: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in pixels {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// The field painted at `scale` with `chars` typed, washed first.
fn paint(style: FieldStyle, scale: f32, chars: usize, v: &FieldView<'_>) -> u64 {
    let painter = FieldPainter::new(style, scale);
    let mut backing = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut backing[..]);
    for _ in 0..chars {
        entry.insert_text("x");
    }
    let (w, h) = ((W as f32 * scale) as u32, (H as f32 * scale) as u32);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
        let (x, y) = ((X as f32 * scale) as u32, (Y as f32 * scale) as u32);
        painter.paint(&mut canvas, &mut text(), &entry, v, x, y);
    }
    hash(&pixels)
}

/// The motion `ms` after the field went from `from` (with `before`
/// characters) to `to` (with `after`).
fn motion(
    style: FieldStyle,
    (from, before): (&FieldView<'_>, usize),
    (to, after): (&FieldView<'_>, usize),
    ms: u32,
) -> FieldMotion {
    let painter = FieldPainter::new(style, 1.0);
    let mut clock = FieldClock::new();
    let mask = |n| MaskState::new(n, n, false);
    clock.observe(&painter, 0, from, mask(before), (X, Y));
    clock.observe(&painter, 1000, to, mask(after), (X, Y));
    clock
        .observe(&painter, 1000 + ms, to, mask(after), (X, Y))
        .motion
}

fn assert_golden(name: &str, actual: u64, golden: u64) {
    assert_eq!(actual, golden, "{name}: golden is {golden}, drawn {actual}");
}

#[test]
fn golden_settled_states() {
    assert_golden(
        "rest, focused",
        paint(afterglow(), 1.0, 0, &view(PasswordFieldState::Idle)),
        GOLDEN_REST_FOCUSED,
    );
    let mut v = view(PasswordFieldState::Typing);
    v.caps_lock = true;
    v.layout = Some("18");
    assert_golden(
        "typing with Caps Lock and the chip",
        paint(afterglow(), 1.0, 5, &v),
        GOLDEN_TYPING_CAPS_CHIP,
    );
    let mut v = view(PasswordFieldState::Typing);
    v.prompt = "123";
    v.caps_lock = true;
    v.layout = Some("de");
    v.layout_name = Some("1");
    v.layout_switch = Some("2");
    let painter = FieldPainter::new(afterglow(), 1.0);
    v.motion = FieldClock::new()
        .observe(&painter, 0, &v, MaskState::new(4, 4, false), (X, Y))
        .motion;
    assert_golden(
        "the label above and the row under",
        paint(afterglow(), 1.0, 4, &v),
        GOLDEN_LABEL_AND_ROW,
    );
    let mut v = view(PasswordFieldState::Typing);
    v.layout = Some("en");
    assert_golden(
        "linen, typing, at 1.5",
        paint(linen(), 1.5, 7, &v),
        GOLDEN_LINEN_TYPING_AT_ONE_AND_A_HALF,
    );
}

#[test]
fn golden_echo() {
    let painter = FieldPainter::new(afterglow(), 1.0);
    let mut entry = Entry::new(64);
    entry.insert_text("482913");
    entry.move_left();
    entry.move_left();
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
        canvas.fill_rect(Span { x: 0, width: W }, 0, H, BACKDROP);
        let mut v = view(PasswordFieldState::Typing);
        v.prompt = "123";
        painter.paint_echo(&mut canvas, &mut text(), &entry, &v, X, Y);
    }
    assert_golden(
        "an echo with the caret mid-text",
        hash(&pixels),
        GOLDEN_ECHO_CARET_MID,
    );
}

#[test]
fn golden_tween_frames() {
    let idle = view(PasswordFieldState::Idle);
    let typing = view(PasswordFieldState::Typing);
    let mut v = typing;
    v.motion = motion(spring(), (&idle, 0), (&typing, 1), 60);
    assert_golden(
        "60 ms into the reveal",
        paint(spring(), 1.0, 1, &v),
        GOLDEN_REVEAL_FRAME,
    );
    v.motion = motion(spring(), (&typing, 4), (&typing, 5), 30);
    assert_golden(
        "30 ms into a dot's scale",
        paint(spring(), 1.0, 5, &v),
        GOLDEN_DOT_SCALING_FRAME,
    );
    let mut caps = typing;
    caps.caps_lock = true;
    v.motion = motion(spring(), (&caps, 3), (&typing, 3), 40);
    assert_golden(
        "40 ms into ⇪'s fade",
        paint(spring(), 1.0, 3, &v),
        GOLDEN_CAPS_FADING_FRAME,
    );
    let mut failed = view(PasswordFieldState::Failed);
    failed.elapsed_ms = 1000;
    v.motion = motion(spring(), (&failed, 3), (&typing, 4), 80);
    assert_golden(
        "80 ms from urgent back to accent",
        paint(spring(), 1.0, 4, &v),
        GOLDEN_URGENT_TO_ACCENT_FRAME,
    );
}

/// Renders the field's states and tween frames in afterglow and linen to
/// PNGs, for the side-by-side with the lab's auth kit sheet. Not a check:
/// run it by hand with `SCOOTUI_PREVIEW_DIR` set (and
/// `SCOOTUI_PREVIEW_FONT` to a font file, else the first well-known one;
/// the family's 500 and 600 faces load beside it).
#[cfg(feature = "png")]
#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_previews() {
    use std::path::PathBuf;

    use crate::font::{Spec, text_with};
    use crate::surface::auth::{BUSY_DELAY_MS, SHAKE};

    let Ok(dir) = std::env::var("SCOOTUI_PREVIEW_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let font = std::env::var_os("SCOOTUI_PREVIEW_FONT").map(PathBuf::from);
    let spec = Spec {
        given: font.as_deref(),
        weights: &[600, 500],
        ..Spec::default()
    };
    let (mut text, _) = text_with(&spec).unwrap();
    const SCALE: f32 = 2.0;
    let (w, row) = (880u32, 230u32);
    let looks = [
        (
            "afterglow",
            FieldStyle {
                curve: Curve::Spring,
                bounce: 0.15,
                ..afterglow()
            },
            super::field_tests::color("#2b2522"),
            super::field_tests::color("#141615"),
        ),
        (
            "linen",
            FieldStyle {
                curve: Curve::Spring,
                bounce: 0.15,
                ..linen()
            },
            super::field_tests::color("#e9e1d4"),
            super::field_tests::color("#d9cfbf"),
        ),
    ];
    /// One row of the sheet: what the field shows, and the tween frame
    /// to draw (`ms` after the field turned from `from` with `before`
    /// characters), or none.
    struct Row {
        name: &'static str,
        view: FieldView<'static>,
        chars: usize,
        echo: Option<&'static str>,
        from: Option<(FieldView<'static>, usize, u32)>,
    }
    let base = |state| FieldView {
        focused: true,
        ..view(state)
    };
    let mut typing_caps = base(PasswordFieldState::Typing);
    typing_caps.caps_lock = true;
    typing_caps.layout = Some("en");
    let mut failed = base(PasswordFieldState::Failed);
    failed.elapsed_ms = SHAKE.ms;
    let mut checking = base(PasswordFieldState::Checking);
    checking.elapsed_ms = BUSY_DELAY_MS + 150;
    let mut lockout = base(PasswordFieldState::Lockout);
    lockout.focused = false;
    let mut rest = base(PasswordFieldState::Idle);
    rest.focused = false;
    let mut otp = base(PasswordFieldState::Typing);
    otp.prompt = "Verification code";
    let mut hint = base(PasswordFieldState::Idle);
    hint.caps_lock = true;
    hint.layout = Some("en");
    hint.layout_name = Some("English (US)");
    hint.layout_switch = Some("Alt+Shift");
    let typing = base(PasswordFieldState::Typing);
    let idle = base(PasswordFieldState::Idle);
    let mut caps_on = typing;
    caps_on.caps_lock = true;
    let rows = [
        Row {
            name: "rest",
            view: rest,
            chars: 0,
            echo: None,
            from: None,
        },
        Row {
            name: "rest-focused",
            view: idle,
            chars: 0,
            echo: None,
            from: None,
        },
        Row {
            name: "typing-caps-layout",
            view: typing_caps,
            chars: 9,
            echo: None,
            from: None,
        },
        Row {
            name: "failed",
            view: failed,
            chars: 9,
            echo: None,
            from: None,
        },
        Row {
            name: "checking",
            view: checking,
            chars: 9,
            echo: None,
            from: None,
        },
        Row {
            name: "lockout",
            view: lockout,
            chars: 0,
            echo: None,
            from: None,
        },
        Row {
            name: "echo-label",
            view: otp,
            chars: 0,
            echo: Some("482913"),
            from: None,
        },
        Row {
            name: "row-caps-hint",
            view: hint,
            chars: 0,
            echo: None,
            from: Some((hint, 0, 1)),
        },
        Row {
            name: "reveal-60ms",
            view: typing,
            chars: 1,
            echo: None,
            from: Some((idle, 0, 60)),
        },
        Row {
            name: "dot-30ms",
            view: typing,
            chars: 6,
            echo: None,
            from: Some((typing, 5, 30)),
        },
        Row {
            name: "caps-fade-40ms",
            view: typing,
            chars: 6,
            echo: None,
            from: Some((caps_on, 6, 40)),
        },
    ];
    for (name, style, top, bottom) in looks {
        let painter = FieldPainter::new(style, SCALE);
        let height = row * rows.len() as u32;
        let mut sheet = vec![0u8; (w * height * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut sheet, w, height).unwrap();
            for y in 0..height {
                let c = top.mix(bottom, (y * 255 / height) as u8);
                canvas.fill_rect(Span { x: 0, width: w }, y, y + 1, c);
            }
            for (i, r) in rows.iter().enumerate() {
                let (x, y) = (80, i as u32 * row + 60);
                let mut v = r.view;
                if let Some((from, before, ms)) = r.from {
                    let mut clock = FieldClock::new();
                    let mask = |n| MaskState::new(n, n, false);
                    clock.observe(&painter, 0, &from, mask(before), (x, y));
                    clock.observe(&painter, 1000, &v, mask(r.chars), (x, y));
                    v.motion = clock
                        .observe(&painter, 1000 + ms, &v, mask(r.chars), (x, y))
                        .motion;
                }
                match r.echo {
                    Some(typed) => {
                        let mut entry = Entry::new(64);
                        entry.insert_text(typed);
                        painter.paint_echo(&mut canvas, &mut text, &entry, &v, x, y);
                    }
                    None => {
                        let mut backing = [0u8; 64];
                        let mut entry = PasswordEntry::new(&mut backing[..]);
                        for _ in 0..r.chars {
                            entry.insert_text("x");
                        }
                        painter.paint(&mut canvas, &mut text, &entry, &v, x, y);
                    }
                }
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
        let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        eprintln!("wrote {} (rows: {})", path.display(), names.join(", "));
    }
}
