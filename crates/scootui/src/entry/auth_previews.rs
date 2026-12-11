//! Preview images of the clock, the message line and the power row, in afterglow and
//! linen at 2x, one per state the lab auth kit's sheet draws (its Clock
//! and Message line sections, and the failed, known-account lockout and
//! checking fields with their rows), for a side-by-side at the same scale.
//! Not a check: run by hand with `SCOOTUI_PREVIEW_DIR` set (and
//! `SCOOTUI_PREVIEW_FONT` to a font file, else the first well-known one;
//! the family's 300, 500 and 600 faces load beside it, from the static
//! files named for them when it is one, and the faces found are printed).

use std::path::{Path, PathBuf};

use ab_glyph::{FontArc, FontVec};

use super::clock::{ClockAlign, ClockLayout, ClockPainter, ClockTime, ClockView, HourCycle};
use super::field::{FieldPainter, FieldStyle, FieldView, PasswordFieldState};
use super::field_tests::{afterglow, color, linen, view};
use super::message::{Account, FAILED, MessageKind, MessageLine, MessagePainter, UNLOCKING};
use super::password::PasswordEntry;
use super::power::{PowerAction, PowerActions, PowerCan};
use super::power_paint::{PowerPainter, PowerView};
use crate::bound_text::LOCK_MESSAGE;
use crate::color::Color;
use crate::font::{Spec, text_with};
use crate::paint::{Canvas, Span};
use crate::surface::auth::{FIELD_HEIGHT, FIELD_WIDTH, MESSAGE_GAP, MESSAGE_LINE};
use crate::text::{Face, Text};

pub(super) const SCALE: f32 = 2.0;
/// The margin round each image, in logical pixels.
pub(super) const MARGIN: u32 = 16;
const FAILLOCK: &str =
    "Account temporarily locked due to 3 failed logins (10 minutes left to unlock)";
/// The lab sheet's long PAM message: a right-to-left override (bounded
/// away) and more than two lines' worth, so it ends in "…".
const LONG_PAM: &str = "Account temporarily locked due to 3 failed logins (10 minutes left to \
                        unlock)\u{202e} and a very long PAM message that goes on";

pub(super) struct Look {
    pub(super) name: &'static str,
    pub(super) style: FieldStyle,
    top: Color,
    bottom: Color,
}

pub(super) fn looks() -> [Look; 2] {
    [
        Look {
            name: "afterglow",
            style: afterglow(),
            top: color("#2b2522"),
            bottom: color("#141615"),
        },
        Look {
            name: "linen",
            style: linen(),
            top: color("#e9e1d4"),
            bottom: color("#d9cfbf"),
        },
    ]
}

pub(super) fn px(logical: u32) -> u32 {
    (logical as f32 * SCALE).round() as u32
}

/// A `w` x `h` image washed in `look`'s backdrop, drawn into by `draw`,
/// written to `dir/name.png`.
pub(super) fn image(
    dir: &Path,
    name: &str,
    look: &Look,
    (w, h): (u32, u32),
    draw: impl FnOnce(&mut Canvas<'_>),
) {
    let mut sheet = vec![0u8; (w * h * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut sheet, w, h).unwrap();
        for y in 0..h {
            let c = look.top.mix(look.bottom, (y * 255 / h.max(1)) as u8);
            canvas.fill_rect(Span { x: 0, width: w }, y, y + 1, c);
        }
        draw(&mut canvas);
    }
    write_png(&dir.join(format!("{}-{name}.png", look.name)), &sheet, w, h);
}

fn write_png(path: &Path, sheet: &[u8], w: u32, h: u32) {
    // BGRA (premultiplied, opaque) to RGB.
    let rgb: Vec<u8> = sheet
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgb)
        .unwrap();
    eprintln!("wrote {}", path.display());
}

pub(super) fn preview_text() -> Option<(PathBuf, Text)> {
    let dir = PathBuf::from(std::env::var("SCOOTUI_PREVIEW_DIR").ok()?);
    std::fs::create_dir_all(&dir).unwrap();
    let font = std::env::var_os("SCOOTUI_PREVIEW_FONT").map(PathBuf::from);
    let spec = Spec {
        given: font.as_deref(),
        weights: &[300, 500, 600],
        ..Spec::default()
    };
    let (mut text, note) = text_with(&spec).unwrap();
    // The loader reads at most two static faces into the heap; a family
    // of static files named for their weights ("Inter-Regular.otf") gets
    // all three here, as a mapped or variable one does at run time.
    if let Some(regular) = font.as_deref().and_then(Path::to_str)
        && regular.contains("Regular")
    {
        for (weight, name) in [(300, "Light"), (500, "Medium"), (600, "SemiBold")] {
            let Ok(bytes) = std::fs::read(regular.replace("Regular", name)) else {
                continue;
            };
            let face = FontArc::new(FontVec::try_from_vec(bytes).unwrap());
            text = text.with_face(weight, false, face);
        }
    }
    let faces: Vec<_> = text.faces().collect();
    eprintln!(
        "font {font:?}: faces {faces:?}; weight 600 draws {}{}",
        text.drawn_weight(Face::weight(600)),
        note.map(|n| format!(" ({n})")).unwrap_or_default()
    );
    Some((dir, text))
}

/// The lab sheet's three clocks at 2026-12-01 14:07: a 96 px kicker, a
/// 56 px 12-hour clock with the date below, a 40 px inline one.
#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_clock_previews() {
    let Some((dir, mut text)) = preview_text() else {
        return;
    };
    let time = ClockTime::new(14, 7, 2, 12, 1).unwrap();
    let clocks = [
        ("clock-kicker", 96, ClockLayout::Kicker, HourCycle::H24),
        ("clock-below", 56, ClockLayout::Below, HourCycle::H12),
        ("clock-inline", 40, ClockLayout::Inline, HourCycle::H24),
    ];
    for look in looks() {
        for (name, size, layout, cycle) in clocks {
            let v = ClockView {
                time,
                cycle,
                layout,
                align: ClockAlign::Left,
            };
            let p = ClockPainter::new(look.style.foreground, look.style.dark, size, SCALE);
            let m = px(MARGIN);
            let r = p.rect(&text, &v, m, m);
            let wh = (r.x + r.width + m, r.y + r.height + m);
            image(&dir, name, &look, wh, |canvas| {
                p.paint(canvas, &mut text, &v, m, m);
            });
        }
    }
}

/// The lab sheet's message lines (information, an error, a lockout's
/// countdown, a warning, a hint, a long PAM message cut to two lines),
/// then three fields with their rows: a failure, a known account's
/// lockout in PAM's words, and the busy line over nine typed characters.
#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_message_previews() {
    let Some((dir, mut text)) = preview_text() else {
        return;
    };
    let m = px(MARGIN);
    for look in looks() {
        let painter = MessagePainter::new(&look.style, SCALE, false);
        let lines: [(&str, Option<MessageKind>, &str); 6] = [
            ("message-info", Some(MessageKind::Info), UNLOCKING),
            ("message-error", Some(MessageKind::Error), FAILED),
            ("message-lockout", None, ""),
            (
                "message-warning",
                Some(MessageKind::Warning),
                "Caps Lock is on",
            ),
            (
                "message-hint",
                Some(MessageKind::Hint),
                "Type your password to unlock",
            ),
            ("message-long", Some(MessageKind::Error), LONG_PAM),
        ];
        for (name, kind, words) in lines {
            let mut line = MessageLine::new(LOCK_MESSAGE);
            match kind {
                Some(kind) => line.set(0, kind, words),
                None => line.set_lockout(0, 600_000, Account::Typed, None),
            }
            line.observe(1000);
            let rows = u32::from(painter.lines(&text, &line));
            let wh = (px(FIELD_WIDTH) + 2 * m, px(MESSAGE_LINE) * rows + 2 * m);
            image(&dir, name, &look, wh, |canvas| {
                painter.paint(canvas, &mut text, &line, m, (m, m));
            });
        }

        let field = FieldPainter::new(look.style, SCALE);
        let mut error = MessageLine::new(LOCK_MESSAGE);
        error.set(0, MessageKind::Error, FAILED);
        let mut known = MessageLine::new(LOCK_MESSAGE);
        known.set_lockout(0, 600_000, Account::Known, Some(FAILLOCK));
        let mut busy = MessageLine::new(LOCK_MESSAGE);
        busy.set(0, MessageKind::Info, UNLOCKING);
        let fields: [(&str, FieldView<'_>, usize, &mut MessageLine); 3] = [
            (
                "field-failed",
                FieldView {
                    elapsed_ms: 1000,
                    ..view(PasswordFieldState::Failed)
                },
                0,
                &mut error,
            ),
            (
                "field-lockout-known",
                FieldView {
                    focused: false,
                    ..view(PasswordFieldState::Lockout)
                },
                0,
                &mut known,
            ),
            (
                "field-checking",
                FieldView {
                    elapsed_ms: 450,
                    ..view(PasswordFieldState::Checking)
                },
                9,
                &mut busy,
            ),
        ];
        for (name, mut v, chars, line) in fields {
            let mut backing = [0u8; 16];
            let mut entry = PasswordEntry::new(&mut backing[..]);
            entry.insert_text(&"x".repeat(chars));
            line.observe(1000);
            v.row = painter.row_share(&text, line);
            let rows = px(MESSAGE_LINE) * 2;
            let wh = (
                px(FIELD_WIDTH) + 2 * m,
                px(FIELD_HEIGHT) + px(MESSAGE_GAP) + rows + 2 * m,
            );
            image(&dir, name, &look, wh, |canvas| {
                field.paint(canvas, &mut text, &entry, &v, m, m);
                let tops = field.message_tops(&v, m);
                painter.paint(canvas, &mut text, line, m, tops);
            });
        }
    }
}

/// The power row as the greeter's corner draws it: at rest, with the
/// keyboard ring on Restart, with Shut down not offered, and the two
/// confirms (Cancel focused; Tab on to the action).
#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_power_previews() {
    let Some((dir, mut text)) = preview_text() else {
        return;
    };
    let rest = PowerActions::new(PowerCan::default());
    let withdrawn = PowerActions::new(PowerCan {
        shut_down: false,
        ..PowerCan::default()
    });
    let mut restart = rest;
    restart.press(PowerAction::Restart, 0);
    let mut shut_down = rest;
    shut_down.press(PowerAction::ShutDown, 0);
    let mut action = shut_down;
    action.key(
        super::line::KEY_TAB,
        super::auth_chain::KeyMods::default(),
        0,
    );
    let states = [
        ("power-row", rest, None),
        ("power-row-focus", rest, Some(PowerAction::Restart)),
        ("power-row-unavailable", withdrawn, None),
        ("power-confirm-restart", restart, None),
        ("power-confirm-shut-down-action-focused", action, None),
    ];
    for look in looks() {
        let painter = PowerPainter::new(look.style, SCALE);
        for (name, power, ring) in states {
            let v = PowerView {
                power: &power,
                ring,
                hover: None,
                pressed: None,
                reduced_motion: false,
            };
            // The widget's corner 24 px in, as the greeter's POWER_INSET,
            // with room under the row for a focus label.
            let (w, h) = (px(360), px(116));
            let (right, bottom) = (w - px(24), px(64));
            image(&dir, name, &look, (w, h), |canvas| {
                painter.paint(canvas, &mut text, &v, right, bottom, 0);
            });
        }
    }
}
