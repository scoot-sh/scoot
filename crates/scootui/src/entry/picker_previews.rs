//! Preview images of the avatar, the user picker and the session picker,
//! in afterglow and linen at 2x, one per state the lab auth kit's sheet
//! draws (its Avatar, User picker and Session picker sections), for a
//! side-by-side at the same scale. Not a check: run by hand with
//! `SCOOTUI_PREVIEW_DIR` set (and `SCOOTUI_PREVIEW_FONT`, as
//! `auth_previews`).

use super::auth_chain::KeyMods;
use super::auth_previews::{MARGIN, image, looks, preview_text, px};
use super::avatar::{Avatar, AvatarPainter, AvatarPicture};
use super::line::KEY_DOWN;
use super::session_picker::SessionPicker;
use super::session_picker_paint::{PopupPlacement, SessionPickerPainter, SessionPickerView};
use super::user_picker::UserPicker;
use super::user_picker_paint::{UserPickerPainter, UserPickerView};

const SCALE: f32 = super::auth_previews::SCALE;

/// The lab sheet's users (`lab/src/scene/auth/sample.ts`).
fn team() -> UserPicker {
    UserPicker::listed([
        ("alex", "Alex Rivera"),
        ("sam", "Sam Okafor"),
        ("sam.o", "Sam Okafor"),
        ("priya", "Priya Natarajan"),
        ("kenji", "Kenji Watanabe"),
        ("grace", "Grace Hopper"),
        ("noor", ""),
    ])
}

/// The lab sheet's look-alikes (`KitSheet.vue`'s `lookalikes`): a name
/// that reads as another user's login, and a login with a zero width
/// space in it.
fn lookalikes() -> UserPicker {
    UserPicker::listed([
        ("admin", "Administrator"),
        ("mallory", "admin"),
        ("ad\u{200b}min", "Admin"),
    ])
}

/// Long look-alike logins (`KitSheet.vue`'s `longLookalikes`): three
/// service accounts under one name, two differing only in their last
/// digit and one only by a zero width space, all too wide for the row.
fn long_lookalikes() -> UserPicker {
    UserPicker::listed([
        (
            "build-runner.integration-pipeline.worker-0001",
            "Build runner",
        ),
        (
            "build-runner.integration-pipeline.worker-0002",
            "Build runner",
        ),
        (
            "build-runner.integration-pipeline.worker-0001\u{200b}",
            "Build runner",
        ),
    ])
}

/// A soft radial picture, standing in for an AccountsService icon.
fn picture() -> AvatarPicture {
    let side = 96u32;
    let mut px4 = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let d = ((x as f32 - 40.0).hypot(y as f32 - 34.0) / 90.0).min(1.0);
            let r = (230.0 - 120.0 * d) as u8;
            let g = (170.0 - 90.0 * d) as u8;
            let b = (120.0 + 60.0 * d) as u8;
            px4.extend_from_slice(&[b, g, r, 255]);
        }
    }
    AvatarPicture::new(&px4, side, side).unwrap()
}

#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_picker_previews() {
    let Some((dir, mut text)) = preview_text() else {
        return;
    };
    let m = px(MARGIN);
    let none = KeyMods::default();
    for look in looks() {
        // Avatars: initials at 64, 56, 40 and 32, and a picture.
        let sizes = [64u32, 56, 40, 32];
        let people = [
            ("alex", "Alex Rivera"),
            ("priya", "Priya Natarajan"),
            ("kenji", "Kenji Watanabe"),
            ("noor", ""),
        ];
        let wh = (px(5 * 64 + 4 * 16) + 2 * m, px(4 * 64 + 3 * 16) + 2 * m);
        image(&dir, "avatars", &look, wh, |canvas| {
            for (row, size) in sizes.iter().enumerate() {
                let painter = AvatarPainter::new(look.style, *size, SCALE);
                let y = m + px(row as u32 * 80);
                for (col, (login, name)) in people.iter().enumerate() {
                    painter.paint(
                        canvas,
                        &mut text,
                        &Avatar::new(login, name),
                        m + px(col as u32 * 80),
                        y,
                    );
                }
                let mut pic = picture();
                pic.prepare(painter.diameter());
                let a = Avatar::new("grace", "Grace Hopper").with_picture(pic);
                painter.paint(canvas, &mut text, &a, m + px(4 * 80), y);
            }
        });

        // The user picker: the row, focused, Other…, and the open menu
        // (on the chosen row, then scrolled with both fades).
        let wh = (px(360 + 32), px(52 + 12 + 252 + 40));
        let states: [(&str, usize, bool, usize); 5] = [
            ("users-row", 0, false, 0),
            ("users-row-focus", 0, true, 0),
            ("users-row-other", 7, false, 0),
            ("users-menu", 1, false, 1),
            ("users-menu-scrolled", 1, true, 5),
        ];
        for (name, chosen, focus, downs) in states {
            let mut picker = team();
            picker.pick(chosen);
            for _ in 0..downs {
                picker.key(KEY_DOWN, none, "");
            }
            let mut painter = UserPickerPainter::new(look.style, SCALE);
            let view = UserPickerView {
                focus_visible: focus,
                reduced_motion: false,
            };
            image(&dir, name, &look, wh, |canvas| {
                painter.paint(canvas, &mut text, &picker, &view, m, m);
            });
        }

        // The look-alikes: the closed row on the revealed login, and the
        // open menu; then long ones, whose lines are cut.
        for (name, chosen, downs, long) in [
            ("users-row-lookalike", 2, 0, false),
            ("users-menu-lookalike", 2, 1, false),
            ("users-row-long-lookalike", 2, 0, true),
            ("users-menu-long-lookalike", 2, 1, true),
        ] {
            let mut picker = if long {
                long_lookalikes()
            } else {
                lookalikes()
            };
            picker.pick(chosen);
            for _ in 0..downs {
                picker.key(KEY_DOWN, none, "");
            }
            let mut painter = UserPickerPainter::new(look.style, SCALE);
            picker.prepare_login_lines(&painter, &text);
            image(&dir, name, &look, wh, |canvas| {
                painter.paint(canvas, &mut text, &picker, &UserPickerView::default(), m, m);
            });
        }

        // The session chip (three sessions, none installed, focused) and
        // its popup opening upward, lined up on the right.
        let painter = SessionPickerPainter::new(look.style, SCALE);
        let three = SessionPicker::new(["scoot", "GNOME", "Plasma (Wayland)"]);
        let none_installed = SessionPicker::new(std::iter::empty());
        let mut open = three.clone();
        open.open();
        open.key(KEY_DOWN, none);
        let up = PopupPlacement {
            up: true,
            align_right: true,
        };
        let chips: [(&str, &SessionPicker, bool); 4] = [
            ("session-chip", &three, false),
            ("session-chip-focus", &three, true),
            ("session-chip-none", &none_installed, false),
            ("session-popup", &open, true),
        ];
        let wh = (px(320), px(200));
        for (name, picker, focus) in chips {
            let (cw, ch) = painter.chip_size(&text, picker);
            let (x, y) = (wh.0 - m - cw, wh.1 - m - ch);
            let view = SessionPickerView {
                focus_visible: focus,
                placement: up,
            };
            image(&dir, name, &look, wh, |canvas| {
                painter.paint(canvas, &mut text, picker, &view, x, y);
            });
        }
    }
}
