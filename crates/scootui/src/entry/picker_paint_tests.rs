//! The user and session pickers, drawn: the row, the menu's rows, fills,
//! check and fade masks; the session chip and its popup; read back from
//! pixels. Every paint stays inside its damage rect at fractional scales,
//! allocates nothing after warm-up, and survives absurd input.

use scootbg_mem::count_allocations;

use super::auth_chain::KeyMods;
use super::avatar_tests::changes_inside;
use super::field::FieldStyle;
use super::field_tests::{afterglow, linen, text};
use super::line::KEY_DOWN;
use super::session_picker::SessionPicker;
use super::session_picker_paint::{PopupPlacement, SessionPickerPainter, SessionPickerView};
use super::user_picker::UserPicker;
use super::user_picker_paint::{MENU_GAP, MENU_ROW, UserPickerPainter, UserPickerView};
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::FROSTED;
use crate::surface::ROW_INSET;
use crate::surface::auth::{AVATAR_SMALL, FIELD_WIDTH, ICON_BUTTON};
use crate::theme::StateColors;

const BACKDROP: Color = Color {
    r: 40,
    g: 60,
    b: 80,
};
const W: u32 = 520;
const H: u32 = 520;
const X: u32 = 40;
const Y: u32 = 30;
const NONE: KeyMods = KeyMods {
    shift: false,
    ctrl: false,
    alt: false,
    logo: false,
};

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

fn team() -> UserPicker {
    UserPicker::listed([
        ("alex", "Alex Rivera"),
        ("ada", "Ada Lovelace"),
        ("grace", "Grace Hopper"),
        ("kenji", "Kenji Sato"),
        ("noor", "Noor Haddad"),
        ("sam", "Sam Okafor"),
        ("amy", "Amy Pond"),
    ])
}

fn paint_users(
    style: FieldStyle,
    scale: f32,
    picker: &UserPicker,
    view: UserPickerView,
) -> Vec<u8> {
    let mut painter = UserPickerPainter::new(style, scale);
    let mut pixels = canvas_pixels(W, H);
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    painter.paint(&mut canvas, &mut text(), picker, &view, X, Y);
    pixels
}

fn paint_sessions(
    style: FieldStyle,
    scale: f32,
    picker: &SessionPicker,
    view: SessionPickerView,
    x: u32,
    y: u32,
) -> Vec<u8> {
    let painter = SessionPickerPainter::new(style, scale);
    let mut pixels = canvas_pixels(W, H);
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    painter.paint(&mut canvas, &mut text(), picker, &view, x, y);
    pixels
}

fn open(picker: &mut UserPicker) {
    picker.key(KEY_DOWN, NONE, "");
}

// Outcome 4 (drawn): the row.

/// The popup opening below the chip, left edges lined up.
const DOWN: PopupPlacement = PopupPlacement {
    up: false,
    align_right: false,
};

#[test]
fn a_typed_picker_draws_nothing_of_its_own() {
    let pixels = paint_users(
        afterglow(),
        1.0,
        &UserPicker::typed(),
        UserPickerView::default(),
    );
    assert_eq!(pixels, canvas_pixels(W, H));
}

#[test]
fn the_row_is_the_chosen_users_avatar_then_the_name() {
    let s = afterglow();
    let picker = team();
    let pixels = paint_users(s, 1.0, &picker, UserPickerView::default());
    let tile = crate::app_color::avatar_accent("alex", true, s.background, s.foreground);
    assert!(near(
        at(&pixels, W, X + AVATAR_SMALL / 2, Y + 4),
        tile.fill,
        3
    ));
    // The name's ink, light on the dark backdrop, right of the avatar.
    let name_band = Rect {
        x: X + AVATAR_SMALL + 12,
        y: Y + 8,
        width: 120,
        height: 24,
    };
    let inked = (name_band.y..name_band.y + name_band.height).any(|y| {
        (name_band.x..name_band.x + name_band.width).any(|x| at(&pixels, W, x, y)[0] > 180)
    });
    assert!(inked);
}

#[test]
fn keyboard_focus_rings_the_row_and_the_pointer_draws_none() {
    let s = afterglow();
    let picker = team();
    let plain = paint_users(s, 1.0, &picker, UserPickerView::default());
    let ringed = paint_users(
        s,
        1.0,
        &picker,
        UserPickerView {
            focus_visible: true,
            reduced_motion: false,
        },
    );
    // The ring sits 2 px outside the row's box, which is 4 px outside the avatar.
    let ring_y = Y - 4 - 2 - 1;
    let x = X + 60;
    assert!(!near(at(&plain, W, x, ring_y), s.accent, 30));
    assert!(
        near(at(&ringed, W, x, ring_y), s.accent, 30),
        "{:?}",
        at(&ringed, W, x, ring_y)
    );
}

#[test]
fn other_on_the_row_is_a_plus_tile() {
    let s = afterglow();
    let mut picker = team();
    picker.pick(7);
    let pixels = paint_users(s, 1.0, &picker, UserPickerView::default());
    // The plus's arms cross the tile's centre in foreground.
    let c = at(&pixels, W, X + AVATAR_SMALL / 2, Y + AVATAR_SMALL / 2);
    assert!(c[0] > 180, "{c:?}");
}

// Outcome 7: the menu.

fn menu_top(scale: f32) -> u32 {
    Y + ((AVATAR_SMALL + MENU_GAP) as f32 * scale).round() as u32
}

/// The middle of menu row `k` (on screen), right of its name and left of
/// its check (and clear of the avatar's shadow).
fn row_probe(scale: f32, k: u32) -> (u32, u32) {
    let px = |n: u32| (n as f32 * scale).round() as u32;
    (
        X + px(FIELD_WIDTH) - px(44),
        menu_top(scale) + px(ROW_INSET) + k * px(MENU_ROW) + px(MENU_ROW) / 2,
    )
}

#[test]
fn the_open_menu_is_a_frosted_panel_the_fields_width_under_the_row() {
    let s = afterglow();
    let mut picker = team();
    let closed = paint_users(s, 1.0, &picker, UserPickerView::default());
    open(&mut picker);
    let pixels = paint_users(s, 1.0, &picker, UserPickerView::default());
    let top = menu_top(1.0);
    // Inside the panel's inset, left of the rows' fills: the surface at the tint.
    let panel = BACKDROP.mix(s.surface, FROSTED.tint);
    assert!(near(
        at(&pixels, W, X + FIELD_WIDTH - 3, top + 60),
        panel,
        4
    ));
    assert!(near(
        at(&closed, W, X + FIELD_WIDTH - 3, top + 60),
        BACKDROP,
        0
    ));
    // Past the panel's right edge (and its shadow's reach): untouched.
    assert!(near(
        at(&pixels, W, X + FIELD_WIDTH + 40, top + 60),
        BACKDROP,
        0
    ));
}

#[test]
fn the_chosen_row_is_on_the_selected_fill_and_the_cursors_on_the_hover_step() {
    for s in [afterglow(), linen()] {
        let mut picker = team();
        open(&mut picker);
        picker.key(KEY_DOWN, NONE, "");
        picker.key(KEY_DOWN, NONE, "");
        let pixels = paint_users(s, 1.0, &picker, UserPickerView::default());
        let (x, y0) = row_probe(1.0, 0);
        let (_, y2) = row_probe(1.0, 2);
        let (_, y1) = row_probe(1.0, 1);
        let selected = s.surface.mix(s.foreground, StateColors::SELECTED);
        let hover = s.surface.mix(s.foreground, StateColors::HOVER);
        assert!(
            near(at(&pixels, W, x, y0), selected, 2),
            "chosen: {:?}",
            at(&pixels, W, x, y0)
        );
        assert!(
            near(at(&pixels, W, x, y2), hover, 2),
            "cursor: {:?}",
            at(&pixels, W, x, y2)
        );
        let panel = BACKDROP.mix(s.surface, FROSTED.tint);
        assert!(
            near(at(&pixels, W, x, y1), panel, 3),
            "plain: {:?}",
            at(&pixels, W, x, y1)
        );
    }
}

#[test]
fn the_chosen_row_carries_an_accent_check() {
    let s = linen();
    let mut picker = team();
    open(&mut picker);
    let pixels = paint_users(s, 1.0, &picker, UserPickerView::default());
    let (_, y) = row_probe(1.0, 0);
    let right = X + FIELD_WIDTH - ROW_INSET - 10;
    let checked = (y - 8..y + 8)
        .any(|yy| (right - 16..right).any(|x| near(at(&pixels, W, x, yy), s.accent, 40)));
    assert!(checked);
    let (_, y1) = row_probe(1.0, 1);
    let other = (y1 - 8..y1 + 8)
        .any(|yy| (right - 16..right).any(|x| near(at(&pixels, W, x, yy), s.accent, 40)));
    assert!(!other, "only the chosen row");
}

/// How far `p` is from `c`, summed over the channels.
fn dist(p: [u8; 3], c: Color) -> u32 {
    u32::from(p[0].abs_diff(c.r)) + u32::from(p[1].abs_diff(c.g)) + u32::from(p[2].abs_diff(c.b))
}

#[test]
fn a_scrolled_menu_fades_the_edges_that_have_more_beyond_them() {
    let s = afterglow();
    let panel = BACKDROP.mix(s.surface, FROSTED.tint);
    let hover = s.surface.mix(s.foreground, StateColors::HOVER);
    let selected = s.surface.mix(s.foreground, StateColors::SELECTED);
    let list_top = menu_top(1.0) + ROW_INSET;
    let list_bottom = list_top + 5 * MENU_ROW;
    let x = row_probe(1.0, 0).0;

    // At the top, with the cursor on the last shown row: the bottom fades,
    // the top does not.
    let mut picker = team();
    open(&mut picker);
    for _ in 0..4 {
        picker.key(KEY_DOWN, NONE, "");
    }
    assert_eq!(picker.window(), (0, 5));
    let pixels = paint_users(s, 1.0, &picker, UserPickerView::default());
    assert!(
        near(at(&pixels, W, x, list_top + 2), selected, 2),
        "no fade at the top"
    );
    let deep = at(&pixels, W, x, list_bottom - 2);
    let shallow = at(&pixels, W, x, list_bottom - 20);
    assert!(
        dist(deep, panel) < dist(deep, hover),
        "the last rows fade toward the panel: {deep:?}"
    );
    assert!(
        dist(shallow, hover) < dist(deep, hover),
        "less faded further in"
    );

    // Scrolled to the end: the top fades, the bottom does not.
    for _ in 0..3 {
        picker.key(KEY_DOWN, NONE, "");
    }
    assert_eq!(picker.window(), (3, 5));
    let pixels = paint_users(s, 1.0, &picker, UserPickerView::default());
    let bottom = at(&pixels, W, x, list_bottom - 24);
    assert!(near(bottom, hover, 2), "no fade at the end: {bottom:?}");

    // A short list never fades.
    let mut short = UserPicker::listed([("a", "A"), ("b", "B")]);
    open(&mut short);
    short.key(KEY_DOWN, NONE, "");
    short.key(KEY_DOWN, NONE, "");
    let pixels = paint_users(s, 1.0, &short, UserPickerView::default());
    let last = list_top + 3 * MENU_ROW - 2;
    assert!(
        near(at(&pixels, W, x, last), hover, 2),
        "{:?}",
        at(&pixels, W, x, last)
    );
}

#[test]
fn a_pointer_finds_the_row_under_it() {
    let painter = UserPickerPainter::new(afterglow(), 1.0);
    let mut picker = team();
    assert_eq!(
        painter.entry_at(&picker, X, Y, row_probe(1.0, 1)),
        None,
        "closed"
    );
    open(&mut picker);
    assert_eq!(painter.entry_at(&picker, X, Y, row_probe(1.0, 1)), Some(1));
    for _ in 0..7 {
        picker.key(KEY_DOWN, NONE, "");
    }
    assert_eq!(
        painter.entry_at(&picker, X, Y, row_probe(1.0, 4)),
        Some(7),
        "scrolled: Other…"
    );
    assert_eq!(painter.entry_at(&picker, X, Y, (0, 0)), None);
}

// Outcome 8 (drawn): the session chip.

fn sessions(n: usize) -> SessionPicker {
    SessionPicker::new(["scoot", "GNOME", "Plasma"].into_iter().take(n))
}

#[test]
fn the_session_chip_is_a_forty_pixel_frosted_capsule() {
    let s = afterglow();
    let picker = sessions(3);
    let painter = SessionPickerPainter::new(s, 1.0);
    let (w, h) = painter.chip_size(&text(), &picker);
    assert_eq!(h, ICON_BUTTON);
    assert!(w > h);
    let pixels = paint_sessions(s, 1.0, &picker, SessionPickerView::default(), X, 300);
    let panel = BACKDROP.mix(s.surface, FROSTED.tint);
    assert!(near(at(&pixels, W, X + 8, 300 + h / 2), panel, 4));
}

#[test]
fn one_session_draws_no_chip_and_none_draws_the_disabled_one() {
    let s = linen();
    assert_eq!(
        paint_sessions(s, 1.0, &sessions(1), SessionPickerView::default(), X, 300),
        canvas_pixels(W, H)
    );
    let painter = SessionPickerPainter::new(s, 1.0);
    assert_eq!(painter.chip_size(&text(), &sessions(1)), (0, 0));
    let none = paint_sessions(s, 1.0, &sessions(0), SessionPickerView::default(), X, 300);
    assert_ne!(none, canvas_pixels(W, H));
    let (w0, _) = painter.chip_size(&text(), &sessions(0));
    let (w2, _) = painter.chip_size(&text(), &sessions(2));
    assert!(
        w0 > w2,
        "\"No sessions installed\" is wider than \"scoot\" and its chevron"
    );
}

#[test]
fn the_popup_opens_above_the_chip_lined_up_with_the_chosen_edge() {
    let s = afterglow();
    let mut picker = sessions(3);
    picker.open();
    let painter = SessionPickerPainter::new(s, 1.0);
    let t = text();
    let (cw, _) = painter.chip_size(&t, &picker);
    let up = PopupPlacement {
        up: true,
        align_right: true,
    };
    let r = painter.popup_rect(&t, &picker, up, X + 200, 400);
    assert_eq!(r.y + r.height + 8, 400, "8 px above the chip");
    assert_eq!(r.x + r.width, X + 200 + cw, "right edges lined up");
    assert!(r.width >= cw);
    assert_eq!(
        PopupPlacement::default(),
        PopupPlacement {
            up: true,
            align_right: false
        },
        "the greeter's corner opens upward"
    );
    let down = painter.popup_rect(&t, &picker, DOWN, X, 100);
    assert_eq!((down.x, down.y), (X, 100 + ICON_BUTTON + 8));
    let pixels = paint_sessions(
        s,
        1.0,
        &picker,
        SessionPickerView {
            focus_visible: false,
            placement: up,
        },
        X + 200,
        400,
    );
    // The current session's row on the selected fill, at the popup's top row.
    let selected = s.surface.mix(s.foreground, StateColors::SELECTED);
    assert!(
        near(at(&pixels, W, r.x + 12, r.y + 8 + 16), selected, 3),
        "{:?}",
        at(&pixels, W, r.x + 12, r.y + 24)
    );
    assert_eq!(
        painter.entry_at(
            &t,
            &picker,
            up,
            (X + 200, 400),
            (r.x + 12, r.y + 8 + 34 + 16)
        ),
        Some(1)
    );
}

/// With no room for every session, the popup shows the rows that fit
/// between the chip and the edge (its gap, pads and shadow counted) and
/// scrolls to the cursor: the pointer and the paint both see the rows shown.
#[test]
fn a_session_popup_with_no_room_for_every_row_shows_those_that_fit_scrolled_to_the_cursor() {
    let s = afterglow();
    let names: Vec<String> = (0..32).map(|i| format!("session {i}")).collect();
    let mut picker = SessionPicker::new(names.iter().map(String::as_str));
    let painter = SessionPickerPainter::new(s, 1.0);
    let t = text();
    // 8 px gap, 2 × 8 px pads and the shadow's 16 px leave 160 of 200:
    // four 32 px rows 2 px apart.
    assert_eq!(painter.popup_rows_within(200), 4);
    assert_eq!(painter.popup_rows_within(0), 1, "always one");
    assert_eq!(
        SessionPickerPainter::new(s, 2.0).popup_rows_within(400),
        4,
        "scaled"
    );
    picker.set_rows_shown(4);
    picker.open();
    let up = PopupPlacement {
        up: true,
        align_right: false,
    };
    let r = painter.popup_rect(&t, &picker, up, X, 400);
    assert_eq!(r.height, 2 * 8 + 4 * 32 + 3 * 2);
    assert!(r.y >= 400 - 200 + 16, "within the room: {}", r.y);
    for _ in 0..31 {
        picker.key(KEY_DOWN, NONE);
    }
    assert_eq!(picker.cursor(), 31);
    assert_eq!(picker.rows_range(), 28..32);
    let last = (r.x + 12, r.y + r.height - 8 - 16);
    assert_eq!(painter.entry_at(&t, &picker, up, (X, 400), last), Some(31));
    let first = (r.x + 12, r.y + 8 + 16);
    assert_eq!(painter.entry_at(&t, &picker, up, (X, 400), first), Some(28));
    let pixels = paint_sessions(
        s,
        1.0,
        &picker,
        SessionPickerView {
            focus_visible: false,
            placement: up,
        },
        X,
        400,
    );
    let hover = s.surface.mix(s.foreground, StateColors::HOVER);
    assert!(
        near(at(&pixels, W, last.0, last.1), hover, 3),
        "the cursor's row is drawn last: {:?}",
        at(&pixels, W, last.0, last.1)
    );
}

// Outcome 10: damage.

/// The smallest rect holding both.
fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

const SCALES: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];

#[test]
fn every_user_picker_paint_stays_inside_its_damage_rects() {
    let blank = canvas_pixels(W, H);
    for s in [afterglow(), linen()] {
        for scale in SCALES {
            let painter = UserPickerPainter::new(s, scale);
            let row = painter.row_damage(X, Y);
            for chosen in [0, 3, 7] {
                for focus in [false, true] {
                    let mut picker = team();
                    picker.pick(chosen);
                    let view = UserPickerView {
                        focus_visible: focus,
                        reduced_motion: false,
                    };
                    let closed = paint_users(s, scale, &picker, view);
                    changes_inside(&blank, &closed, W, row, &format!("row {chosen} at {scale}"));
                    open(&mut picker);
                    let menu = painter.menu_damage(&picker, X, Y);
                    let both = union(row, menu);
                    for _ in 0..8 {
                        let drawn = paint_users(s, scale, &picker, view);
                        changes_inside(
                            &blank,
                            &drawn,
                            W,
                            both,
                            &format!("menu {chosen} at {scale}"),
                        );
                        picker.key(KEY_DOWN, NONE, "");
                    }
                }
            }
        }
    }
}

#[test]
fn every_session_picker_paint_stays_inside_its_damage_rects() {
    let blank = canvas_pixels(W, H);
    let t = text();
    for s in [afterglow(), linen()] {
        for scale in SCALES {
            let painter = SessionPickerPainter::new(s, scale);
            for n in [0, 2, 3] {
                for placement in [
                    PopupPlacement {
                        up: true,
                        align_right: true,
                    },
                    DOWN,
                ] {
                    let mut picker = sessions(n);
                    let (x, y) = (X + 100, 300);
                    let chip = painter.chip_damage(x, y);
                    for focus in [false, true] {
                        let view = SessionPickerView {
                            focus_visible: focus,
                            placement,
                        };
                        let drawn = paint_sessions(s, scale, &picker, view, x, y);
                        changes_inside(&blank, &drawn, W, chip, &format!("{n} at {scale}"));
                    }
                    if picker.open() {
                        let popup = painter.popup_damage(&t, &picker, placement, x, y);
                        let both = union(chip, popup);
                        for _ in 0..4 {
                            let view = SessionPickerView {
                                focus_visible: true,
                                placement,
                            };
                            let drawn = paint_sessions(s, scale, &picker, view, x, y);
                            changes_inside(
                                &blank,
                                &drawn,
                                W,
                                both,
                                &format!("popup {n} at {scale}"),
                            );
                            picker.key(KEY_DOWN, NONE);
                        }
                    }
                }
            }
        }
    }
}

// Outcome 10: no allocation per paint.

#[test]
fn painting_the_pickers_allocates_nothing_after_warm_up() {
    let mut text = text();
    let s = afterglow();
    let mut users = UserPickerPainter::new(s, 1.5);
    let sessions_painter = SessionPickerPainter::new(s, 1.5);
    let mut picker = team();
    open(&mut picker);
    let mut chips = sessions(3);
    chips.open();
    let mut pixels = canvas_pixels(W * 2, H * 2);
    let mut canvas = Canvas::new(&mut pixels, W * 2, H * 2).unwrap();
    let view = UserPickerView {
        focus_visible: true,
        reduced_motion: false,
    };
    let sview = SessionPickerView {
        focus_visible: true,
        placement: PopupPlacement {
            up: true,
            align_right: true,
        },
    };
    // Warm every glyph: walk the whole menu once.
    for _ in 0..8 {
        users.paint(&mut canvas, &mut text, &picker, &view, X, Y);
        picker.key(KEY_DOWN, NONE, "");
    }
    sessions_painter.paint(&mut canvas, &mut text, &chips, &sview, X, 900);
    let (_, allocs) = count_allocations(|| {
        for _ in 0..16 {
            users.paint(&mut canvas, &mut text, &picker, &view, X, Y);
            picker.key(KEY_DOWN, NONE, "");
            sessions_painter.paint(&mut canvas, &mut text, &chips, &sview, X, 900);
            chips.key(KEY_DOWN, NONE);
            let _ = users.row_damage(X, Y);
            let _ = users.menu_damage(&picker, X, Y);
            let _ = sessions_painter.popup_damage(&text, &chips, sview.placement, X, 900);
        }
    });
    assert_eq!(allocs, 0);
}

// The closed row shows the login line whenever its menu row does.

/// Whether any pixel in `rows` right of the row's avatar is light ink.
fn inked(pixels: &[u8], rows: std::ops::Range<u32>) -> bool {
    rows.into_iter().any(|y| {
        (X + AVATAR_SMALL + 12..X + AVATAR_SMALL + 140).any(|x| at(pixels, W, x, y)[0] > 120)
    })
}

#[test]
fn the_closed_row_shows_the_login_line_when_the_menu_row_would() {
    let s = afterglow();
    // mallory is named "admin", another user's login: flagged.
    let mut clash = UserPicker::listed([("admin", "Administrator"), ("mallory", "admin")]);
    clash.pick(1);
    let mut plain = UserPicker::listed([("root", "Administrator"), ("mallory", "admin")]);
    plain.pick(1);
    assert_eq!(clash.users()[1].sub(), "mallory");
    assert_eq!(plain.users()[1].sub(), "");
    let shown = paint_users(s, 1.0, &clash, UserPickerView::default());
    let quiet = paint_users(s, 1.0, &plain, UserPickerView::default());
    // The login sits under the title, inside the avatar's height.
    assert!(inked(&shown, Y + 30..Y + AVATAR_SMALL), "the login line");
    assert!(!inked(&quiet, Y + 30..Y + AVATAR_SMALL), "no login line");
    // Other… never has one.
    let mut other = clash.clone();
    other.pick(2);
    let none = paint_users(s, 1.0, &other, UserPickerView::default());
    assert!(!inked(&none, Y + 30..Y + AVATAR_SMALL), "Other…");
}

#[test]
fn the_closed_rows_ring_spans_a_login_line_wider_than_the_title() {
    let s = afterglow();
    let painter = UserPickerPainter::new(s, 1.0);
    let t = text();
    let mut wide = UserPicker::listed([("bo", "Ann"), ("ann-with-a-long-login", "Ann")]);
    wide.pick(1);
    let mut narrow = UserPicker::listed([("bo", "Ann"), ("ann-with-a-long-login", "Ann Two")]);
    narrow.pick(1);
    assert!(narrow.users()[1].sub().is_empty());
    let with_login = painter.row_rect(&t, &wide, X, Y);
    let title_only = painter.row_rect(&t, &narrow, X, Y);
    assert!(
        with_login.width > title_only.width,
        "{with_login:?} {title_only:?}"
    );
    assert!(painter.row_damage(X, Y).width >= with_login.width);
}

#[test]
fn painting_a_closed_row_with_its_login_line_allocates_nothing() {
    let s = linen();
    let mut painter = UserPickerPainter::new(s, 2.0);
    let mut picker = UserPicker::listed([("admin", "Administrator"), ("ad\u{200b}min", "admin")]);
    picker.pick(1);
    let mut text = text();
    let mut pixels = canvas_pixels(W * 2, H);
    let mut canvas = Canvas::new(&mut pixels, W * 2, H).unwrap();
    let view = UserPickerView {
        focus_visible: true,
        reduced_motion: false,
    };
    painter.paint(&mut canvas, &mut text, &picker, &view, X, Y);
    let (_, allocs) = count_allocations(|| {
        for _ in 0..8 {
            painter.paint(&mut canvas, &mut text, &picker, &view, X, Y);
            let _ = painter.row_rect(&text, &picker, X, Y);
        }
    });
    assert_eq!(allocs, 0);
}

// Outcome 10: absurd input.

#[test]
fn pickers_survive_absurd_positions_scales_names_and_tiny_canvases() {
    let huge = "W".repeat(10_000);
    let mut picker =
        UserPicker::listed([("a", huge.as_str()), ("", ""), ("c\u{202e}", "\u{0}\u{0}")]);
    open(&mut picker);
    let chips = SessionPicker::new([huge.as_str(), ""]);
    let mut opened = chips.clone();
    opened.open();
    let mut text = text();
    for scale in [f32::NAN, f32::INFINITY, -1.0, 0.0, 1e9, 1.0] {
        let mut users = UserPickerPainter::new(linen(), scale);
        let sp = SessionPickerPainter::new(linen(), scale);
        for (w, h) in [(1, 1), (30, 20), (400, 300)] {
            let mut pixels = canvas_pixels(w, h);
            let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
            for (x, y) in [
                (0, 0),
                (w - 1, h - 1),
                (u32::MAX, u32::MAX),
                (10, u32::MAX - 5),
                (u32::MAX - 5, 3),
            ] {
                users.paint(
                    &mut canvas,
                    &mut text,
                    &picker,
                    &UserPickerView {
                        focus_visible: true,
                        reduced_motion: true,
                    },
                    x,
                    y,
                );
                for placement in [
                    PopupPlacement {
                        up: true,
                        align_right: true,
                    },
                    DOWN,
                ] {
                    let v = SessionPickerView {
                        focus_visible: true,
                        placement,
                    };
                    sp.paint(&mut canvas, &mut text, &chips, &v, x, y);
                    sp.paint(&mut canvas, &mut text, &opened, &v, x, y);
                    let _ = sp.popup_damage(&text, &opened, placement, x, y);
                    let _ = sp.entry_at(&text, &opened, placement, (x, y), (x, y));
                }
                let _ = users.row_damage(x, y);
                let _ = users.menu_damage(&picker, x, y);
                let _ = users.entry_at(&picker, x, y, (x, y));
            }
        }
    }
}

// Goldens: one view of each, pinned.

fn hash(pixels: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in pixels {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

const GOLDEN_MENU_SCROLLED_AFTERGLOW: u64 = 7140804563852425976;
const GOLDEN_ROW_FOCUSED_LINEN: u64 = 16832778514467734317;
const GOLDEN_SESSIONS_OPEN_LINEN: u64 = 9892691116914003608;

#[test]
fn goldens() {
    let mut menu = team();
    open(&mut menu);
    for _ in 0..5 {
        menu.key(KEY_DOWN, NONE, "");
    }
    let a = hash(&paint_users(
        afterglow(),
        1.25,
        &menu,
        UserPickerView::default(),
    ));
    let b = hash(&paint_users(
        linen(),
        2.0,
        &team(),
        UserPickerView {
            focus_visible: true,
            reduced_motion: false,
        },
    ));
    let mut chips = sessions(3);
    chips.open();
    let view = SessionPickerView {
        focus_visible: true,
        placement: PopupPlacement {
            up: true,
            align_right: true,
        },
    };
    let c = hash(&paint_sessions(linen(), 1.5, &chips, view, X + 100, 400));
    assert_eq!(
        [a, b, c],
        [
            GOLDEN_MENU_SCROLLED_AFTERGLOW,
            GOLDEN_ROW_FOCUSED_LINEN,
            GOLDEN_SESSIONS_OPEN_LINEN
        ]
    );
}

#[test]
fn a_fitted_chip_and_popup_stay_within_their_room_and_keep_the_chevron() {
    let s = afterglow();
    let long = SessionPicker::new(["GNOME on Xorg (Classic)", "Plasma (Wayland)"]);
    let far = 1 << 20;
    for scale in [1.0, 2.0] {
        let mut painter = SessionPickerPainter::new(s, scale);
        let whole = painter.chip_size(&text(), &long).0;
        for room in [400, 200, 120] {
            let room = (room as f32 * scale) as u32;
            painter.fit(room, room);
            let damage = painter.chip_damage(far, far).width;
            assert!(damage <= room, "chip at {scale}: {damage} > {room}");
            let (w, _) = painter.chip_size(&text(), &long);
            assert!(w <= whole, "never wider than unfitted");
            let mut open = long.clone();
            open.open();
            let popup = painter
                .popup_damage(&text(), &open, PopupPlacement::default(), far, far)
                .width;
            if room >= (200.0 * scale) as u32 {
                assert!(popup <= room, "popup at {scale}: {popup} > {room}");
            }
        }
        // No room at all: the chip keeps its pads and chevron.
        painter.fit(0, 0);
        let (w, h) = painter.chip_size(&text(), &long);
        assert!(w >= h, "a chevron chip, at least as wide as tall");
        // Room again: the whole name.
        painter.fit(u32::MAX / 4, u32::MAX / 4);
        assert_eq!(painter.chip_size(&text(), &long).0, whole);
    }
}

#[test]
fn the_chip_is_only_as_wide_as_its_widest_session_name() {
    let t = text();
    for scale in [1.0, 2.0] {
        let short = SessionPicker::new(["Scoot", "sway"]);
        let long = SessionPicker::new(["Scoot", "GNOME on Xorg (Classic)"]);
        let measured = |picker: &SessionPicker| {
            let mut painter = SessionPickerPainter::new(afterglow(), scale);
            painter.measure_names(&t, picker);
            painter.fit(10_000, 10_000);
            painter
        };
        let (a, b) = (measured(&short), measured(&long));
        let mut unmeasured = SessionPickerPainter::new(afterglow(), scale);
        unmeasured.fit(10_000, 10_000);
        assert!(a.chip_width_widest() < b.chip_width_widest(), "at {scale}");
        assert!(
            b.chip_width_widest() < unmeasured.chip_width_widest(),
            "at {scale}"
        );
        // The widest name draws whole, in exactly the room kept for it.
        assert_eq!(
            a.chip_size(&t, &short).0,
            a.chip_width_widest(),
            "at {scale}"
        );
        assert!(
            b.chip_size(&t, &long).0 < b.chip_width_widest(),
            "at {scale}"
        );
        assert_eq!(
            a.chip_damage(X, Y).width,
            measured(&short).chip_damage(X, Y).width
        );
        // Narrower room still narrows it.
        let mut tight = measured(&long);
        tight.fit(a.chip_damage(1 << 20, 1 << 20).width, 10_000);
        assert_eq!(
            tight.chip_width_widest(),
            a.chip_width_widest(),
            "at {scale}"
        );
    }
}
