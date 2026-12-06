//! Preview sheets of the clock and the message line, in afterglow and
//! linen, for the side-by-side with the lab auth kit's sheet (its Clock
//! and Message line sections, and the password field's row). Not a
//! check: run by hand with `SCOOTUI_PREVIEW_DIR` set (and
//! `SCOOTUI_PREVIEW_FONT` to a font file, else the first well-known one;
//! the family's 300, 500 and 600 faces load beside it).

use std::path::{Path, PathBuf};

use super::clock::{ClockAlign, ClockLayout, ClockPainter, ClockTime, ClockView, HourCycle};
use super::field::{FieldPainter, FieldStyle, FieldView, PasswordFieldState};
use super::field_tests::{afterglow, color, linen, view};
use super::message::{Account, FAILED, MessageKind, MessageLine, MessagePainter, UNLOCKING};
use super::password::PasswordEntry;
use crate::bound_text::LOCK_MESSAGE;
use crate::color::Color;
use crate::font::{Spec, text_with};
use crate::paint::{Canvas, Span};
use crate::text::Text;

const SCALE: f32 = 2.0;
const FAILLOCK: &str =
    "Account temporarily locked due to 3 failed logins (10 minutes left to unlock)";

struct Look {
    name: &'static str,
    style: FieldStyle,
    top: Color,
    bottom: Color,
}

fn looks() -> [Look; 2] {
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

fn wash(canvas: &mut Canvas<'_>, look: &Look) {
    let (w, h) = (canvas.width(), canvas.height());
    for y in 0..h {
        let c = look.top.mix(look.bottom, (y * 255 / h.max(1)) as u8);
        canvas.fill_rect(Span { x: 0, width: w }, y, y + 1, c);
    }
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

fn preview_text() -> Option<(PathBuf, Text)> {
    let dir = PathBuf::from(std::env::var("SCOOTUI_PREVIEW_DIR").ok()?);
    std::fs::create_dir_all(&dir).unwrap();
    let font = std::env::var_os("SCOOTUI_PREVIEW_FONT").map(PathBuf::from);
    let spec = Spec {
        given: font.as_deref(),
        weights: &[300, 500, 600],
        ..Spec::default()
    };
    let (text, _) = text_with(&spec).unwrap();
    Some((dir, text))
}

/// The lab sheet's clocks at 2026-12-01 14:07: a 96 px kicker, a 56 px
/// 12-hour clock with the date below, a 40 px inline one; and the lock
/// screen's 160 px kicker as the 1080 p output draws it.
#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_clock_previews() {
    let Some((dir, mut text)) = preview_text() else {
        return;
    };
    let time = ClockTime::new(14, 7, 2, 12, 1).unwrap();
    let at = |layout, cycle| ClockView {
        time,
        cycle,
        layout,
        align: ClockAlign::Left,
    };
    let (w, h) = (1100u32, 900u32);
    for look in looks() {
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut sheet, w, h).unwrap();
            wash(&mut canvas, &look);
            let (fg, dark) = (look.style.foreground, look.style.dark);
            let rows = [
                (96, at(ClockLayout::Kicker, HourCycle::H24), (60, 40)),
                (56, at(ClockLayout::Below, HourCycle::H12), (60, 330)),
                (40, at(ClockLayout::Inline, HourCycle::H24), (520, 360)),
                (160, at(ClockLayout::Kicker, HourCycle::H24), (60, 520)),
            ];
            for (size, v, (x, y)) in rows {
                let painter = ClockPainter::new(fg, dark, size, SCALE);
                painter.paint(&mut canvas, &mut text, &v, x, y);
            }
        }
        write_png(
            &dir.join(format!("{}-clock-sheet.png", look.name)),
            &sheet,
            w,
            h,
        );
    }
}

/// The lab sheet's message lines (info, error, a lockout's countdown,
/// warning, hint), then the row under a field: a failure with Caps Lock
/// on, a known account's lockout in PAM's words over two lines, and the
/// busy line after Caps Lock.
#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_message_previews() {
    let Some((dir, mut text)) = preview_text() else {
        return;
    };
    let (w, h) = (880u32, 1260u32);
    for look in looks() {
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut sheet, w, h).unwrap();
            wash(&mut canvas, &look);
            let painter = MessagePainter::new(&look.style, SCALE, false);
            let lines: [(Option<MessageKind>, &str); 5] = [
                (Some(MessageKind::Info), UNLOCKING),
                (Some(MessageKind::Error), FAILED),
                (None, ""),
                (Some(MessageKind::Warning), "Caps Lock is on"),
                (Some(MessageKind::Hint), "Type your password to unlock"),
            ];
            for (i, (kind, words)) in lines.into_iter().enumerate() {
                let mut line = MessageLine::new(LOCK_MESSAGE);
                match kind {
                    Some(kind) => line.set(0, kind, words),
                    None => line.set_lockout(0, 600_000, Account::Typed, None),
                }
                line.observe(1000);
                let top = 40 + i as u32 * 56;
                painter.paint(&mut canvas, &mut text, &line, 60, (top, top));
            }

            let field = FieldPainter::new(look.style, SCALE);
            let mut backing = [0u8; 16];
            let entry = PasswordEntry::new(&mut backing[..]);
            let mut failed = FieldView {
                caps_lock: true,
                elapsed_ms: 1000,
                ..view(PasswordFieldState::Failed)
            };
            let mut lockout = FieldView {
                focused: false,
                ..view(PasswordFieldState::Lockout)
            };
            let mut checking = FieldView {
                caps_lock: true,
                elapsed_ms: 450,
                ..view(PasswordFieldState::Checking)
            };
            let mut error = MessageLine::new(LOCK_MESSAGE);
            error.set(0, MessageKind::Error, FAILED);
            let mut known = MessageLine::new(LOCK_MESSAGE);
            known.set_lockout(0, 600_000, Account::Known, Some(FAILLOCK));
            let mut busy = MessageLine::new(LOCK_MESSAGE);
            busy.set(0, MessageKind::Info, UNLOCKING);
            let rows: [(&mut FieldView<'_>, &mut MessageLine); 3] = [
                (&mut failed, &mut error),
                (&mut lockout, &mut known),
                (&mut checking, &mut busy),
            ];
            for (i, (v, line)) in rows.into_iter().enumerate() {
                line.observe(1000);
                v.row = painter.row_share(&text, line);
                let (x, y) = (60, 400 + i as u32 * 280);
                field.paint(&mut canvas, &mut text, &entry, v, x, y);
                let tops = field.message_tops(v, y);
                painter.paint(&mut canvas, &mut text, line, x, tops);
            }
        }
        write_png(
            &dir.join(format!("{}-message-sheet.png", look.name)),
            &sheet,
            w,
            h,
        );
    }
}
