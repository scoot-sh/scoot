//! Where the power row, the session chip, the confirm and a refusal sit
//! on the card's window: never on the card's text or the clock (its text
//! column), never past the window's edges, at every size the login screen
//! meets, with short session names and long ones, the text on either
//! side; and a short name stays beside the buttons where it fits.

use scootui::auth_screen::bake;
use scootui::auth_screen::layout::{self, Side};
use scootui::auth_screen::look::Look;
use scootui::auth_screen::view::field_style;
use scootui::entry::{
    PowerAction, PowerActions, PowerCan, PowerPainter, SessionPicker, SessionPickerPainter,
};
use scootui::region::Rect;
use scootui::text::Text;

use super::{FAR, Geometry, Key, REFUSED_LINES, geometry, lift, state_corner};

const SHORT: &[&str] = &["Scoot", "sway"];
const LONG: &[&str] = &["GNOME on Xorg (Classic)", "Plasma (Wayland)"];
/// Device px and scale.
const SIZES: &[((u32, u32), u32)] = &[
    ((1920, 1080), 1),
    ((1280, 800), 1),
    ((1024, 768), 1),
    ((800, 600), 1),
    ((640, 480), 1),
    ((1280, 800), 2),
    ((360, 640), 1),
    ((412, 915), 1),
    ((720, 2200), 2),
    ((640, 480), 3),
    ((320, 240), 1),
];
/// Where the card and what it can say under its field fill the screen's
/// width down to its foot: no room for the row.
const NO_ROOM: &[((u32, u32), u32)] = &[((360, 640), 1), ((640, 480), 3), ((320, 240), 1)];

fn text() -> Text {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.ttf");
    std::fs::write(&path, scootui::testfont::build()).unwrap();
    let spec = scootui::font::Spec {
        file: Some(&path),
        ..scootui::font::Spec::default()
    };
    scootui::font::text_with(&spec).expect("the test font").0
}

struct Placed {
    g: Geometry,
    power: PowerPainter,
    sessions: SessionPickerPainter,
    column: layout::Rect,
    size: (u32, u32),
    scale: u32,
}

fn place(text: &Text, size: (u32, u32), scale: u32, side: Side, names: &[&str]) -> Placed {
    let (layout, _) = layout::fitted(size.0, size.1, scale, 1.0, side);
    let column = layout.text_extent();
    let key: Key = (
        scale,
        1.0f32.to_bits(),
        (size.0 / scale, size.1 / scale),
        side == Side::Right,
        !names.is_empty(),
        Some((column.x, column.y, column.right(), column.bottom())),
    );
    let look = Look::default();
    let style = field_style(&look, bake::is_dark(look.background));
    let drawn = scale as f32;
    let mut power = PowerPainter::new(style, drawn);
    let mut sessions = SessionPickerPainter::new(style, drawn);
    if !names.is_empty() {
        sessions.measure_names(text, &SessionPicker::new(names.iter().copied()));
    }
    let g = geometry(&mut power, &mut sessions, text, key, drawn);
    Placed {
        g,
        power,
        sessions,
        column,
        size,
        scale,
    }
}

/// `r`, measured on the row's buffer, on the window.
fn on_window(p: &Placed, r: Rect) -> (i64, i64, i64, i64) {
    let x = i64::from(r.x) + i64::from(p.g.origin.0) * i64::from(p.scale);
    let y = i64::from(r.y) + i64::from(p.g.origin.1) * i64::from(p.scale);
    (x, y, x + i64::from(r.width), y + i64::from(r.height))
}

fn overlaps(a: (i64, i64, i64, i64), b: layout::Rect) -> bool {
    a.0 < i64::from(b.right())
        && i64::from(b.x) < a.2
        && a.1 < i64::from(b.bottom())
        && i64::from(b.y) < a.3
}

/// `r` less a control's ring and shadow: what it draws solid.
fn solid(p: &Placed, r: Rect) -> Rect {
    let (l, t, rr, b) = p.power.reach();
    Rect {
        x: r.x + l,
        y: r.y + t,
        width: r.width.saturating_sub(l + rr),
        height: r.height.saturating_sub(t + b),
    }
}

/// Every shape each state draws solid, on the window, and everything it
/// draws (rings and shadows too): the calm row with its chip and its
/// focus labels, each confirm, and the row lifted over a refusal with the
/// refusal.
/// Left, top, right and bottom edges on the window, device px.
type Edges = (i64, i64, i64, i64);

fn drawn(p: &Placed, text: &Text) -> Vec<(String, Edges, Edges)> {
    let mut out = Vec::new();
    let can = PowerCan {
        suspend: true,
        restart: true,
        shut_down: true,
    };
    let lead = if p.g.chip_shown {
        p.sessions.chip_width_widest()
    } else {
        0
    };
    let mut states = vec![("calm".to_owned(), PowerActions::new(can))];
    for action in PowerAction::ALL {
        let mut armed = PowerActions::new(can);
        armed.press(action, 0);
        assert_eq!(armed.armed(), Some(action));
        states.push((format!("{action:?} confirm"), armed));
    }
    let lifts = if p.g.refusal_on_card {
        vec![0]
    } else {
        vec![0, REFUSED_LINES]
    };
    for (name, power) in &states {
        for &lines in &lifts {
            let corner = state_corner(p.g, &p.power, text, power, lead);
            let bottom = p.g.corner.1.saturating_sub(lift(p.g, lines));
            let at = p.power.layout(text, power, corner, bottom, lead);
            let what = format!("{name}, lifted {lines}");
            let mut add = |what: String, shape: Rect, all: Rect| {
                out.push((what, on_window(p, shape), on_window(p, all)));
            };
            if let Some(c) = at.confirm {
                let all = p.power.confirm_damage(text, corner, bottom);
                add(format!("{what}: capsule"), c.capsule, all);
            } else {
                let all = p.power.row_damage(text, corner, bottom);
                for (i, r) in at.row.iter().enumerate() {
                    add(format!("{what}: button {i}"), *r, all);
                }
                // The buttons with their focus labels.
                add(format!("{what}: labels"), solid(p, all), all);
                if let Some(lead) = at.lead {
                    let all = p.sessions.chip_damage(lead.x, lead.y);
                    add(format!("{what}: chip"), lead, all);
                }
            }
            if lines > 0 {
                let r = Rect {
                    x: corner.saturating_sub(p.g.width),
                    y: bottom + p.g.gap,
                    width: p.g.width,
                    height: p.g.line * lines as u32,
                };
                add(format!("{what}: refusal"), r, r);
            }
        }
    }
    out
}

#[test]
fn the_row_chip_confirm_and_refusal_never_reach_the_text_or_past_the_window() {
    let text = text();
    for &(size, scale) in SIZES {
        for side in [Side::Left, Side::Right] {
            for names in [SHORT, LONG, &[][..]] {
                let p = place(&text, size, scale, side, names);
                let at = format!("{}x{} at {scale}, text {side:?}, {names:?}", size.0, size.1);
                if !p.g.shown {
                    continue;
                }
                for (what, shape, all) in drawn(&p, &text) {
                    assert!(
                        !overlaps(shape, p.column),
                        "{at}: {what} {shape:?} on the text {:?}",
                        p.column
                    );
                    // A buffer left of or above the window moves it; past
                    // its right or bottom edge only a shadow may reach.
                    assert!(
                        all.0 >= 0 && all.1 >= 0,
                        "{at}: {what} {all:?} before the window"
                    );
                    assert!(
                        shape.2 <= i64::from(p.size.0) && shape.3 <= i64::from(p.size.1),
                        "{at}: {what} {shape:?} past the window"
                    );
                }
            }
        }
    }
}

#[test]
fn the_row_shows_wherever_the_screen_has_room_and_gives_way_where_it_has_none() {
    let text = text();
    for &(size, scale) in SIZES {
        for side in [Side::Left, Side::Right] {
            for names in [SHORT, LONG] {
                let p = place(&text, size, scale, side, names);
                let at = format!("{}x{} at {scale}, {side:?}, {names:?}", size.0, size.1);
                if !NO_ROOM.contains(&(size, scale)) {
                    assert!(p.g.shown, "{at}: the row has room");
                    assert!(p.g.chip_shown, "{at}: the chip has room");
                } else {
                    assert!(!p.g.shown, "{at}: no room for the row");
                    assert!(!p.g.chip_shown, "{at}: nor for the chip");
                }
            }
        }
    }
}

#[test]
fn a_short_session_name_stays_beside_the_buttons() {
    let text = text();
    let calm = PowerActions::new(PowerCan {
        suspend: true,
        restart: true,
        shut_down: true,
    });
    for &(size, scale) in &[((800, 600), 1), ((1024, 768), 1), ((1280, 800), 1)] {
        let p = place(&text, size, scale, Side::Left, SHORT);
        let at = p
            .power
            .layout(&text, &calm, FAR, FAR, p.sessions.chip_width_widest());
        let lead = at.lead.expect("the chip");
        assert_eq!(
            lead.y, at.row[0].y,
            "{}x{} at {scale}: on the buttons' line",
            size.0, size.1
        );
    }
    // 640 logical px wide, the text leaves 224 px beside it: the buttons
    // take 156 of them and the gap 12, too little for any chip (52 px
    // before its name). It takes its own line above them instead.
    for &(size, scale) in &[((640, 480), 1), ((1280, 800), 2)] {
        let p = place(&text, size, scale, Side::Left, SHORT);
        let at = p
            .power
            .layout(&text, &calm, FAR, FAR, p.sessions.chip_width_widest());
        let lead = at.lead.expect("the chip");
        assert!(
            lead.y < at.row[0].y,
            "{}x{} at {scale}: above",
            size.0,
            size.1
        );
        assert!(
            p.g.compact,
            "{}x{} at {scale}: the confirm is compact",
            size.0, size.1
        );
    }
}

#[test]
fn a_long_session_name_takes_its_own_line_where_the_buttons_leave_too_little() {
    let text = text();
    let calm = PowerActions::new(PowerCan {
        suspend: true,
        restart: true,
        shut_down: true,
    });
    let p = place(&text, (640, 480), 1, Side::Left, LONG);
    let at = p
        .power
        .layout(&text, &calm, FAR, FAR, p.sessions.chip_width_widest());
    assert!(
        at.lead.expect("the chip").y < at.row[0].y,
        "above the buttons"
    );
    // Wide enough, it stays beside them.
    let p = place(&text, (1920, 1080), 1, Side::Left, LONG);
    let at = p
        .power
        .layout(&text, &calm, FAR, FAR, p.sessions.chip_width_widest());
    assert_eq!(at.lead.expect("the chip").y, at.row[0].y);
}

#[test]
fn the_confirm_leaves_its_question_out_only_where_the_text_leaves_too_little() {
    let text = text();
    assert!(!place(&text, (1280, 800), 1, Side::Left, SHORT).g.compact);
    assert!(!place(&text, (1920, 1080), 1, Side::Right, LONG).g.compact);
    // 640 px wide: the text reaches the buttons' line, 224 px beside it.
    assert!(place(&text, (640, 480), 1, Side::Left, SHORT).g.compact);
}

#[test]
fn under_a_tall_narrow_card_the_row_drops_its_labels_and_the_card_says_a_refusal() {
    let text = text();
    // A phone held upright: the row fits under what the card can say,
    // but not with a label over a focused button, nor lifted over a
    // refusal.
    for names in [SHORT, LONG] {
        let p = place(&text, (412, 915), 1, Side::Left, names);
        assert!(p.g.shown && p.g.chip_shown, "{names:?}");
        let row = p.power.layout(
            &text,
            &PowerActions::new(PowerCan {
                suspend: true,
                restart: true,
                shut_down: true,
            }),
            FAR,
            FAR,
            0,
        );
        let reach = p.power.row_damage(&text, FAR, FAR);
        let (_, top, _, _) = p.power.reach();
        assert_eq!(
            reach.y + top,
            row.row[0].y,
            "{names:?}: no label over the buttons"
        );
        assert!(p.g.refusal_on_card, "{names:?}");
    }
    // With room, both stay.
    let p = place(&text, (1280, 800), 1, Side::Left, SHORT);
    let row = p.power.layout(
        &text,
        &PowerActions::new(PowerCan {
            suspend: true,
            restart: true,
            shut_down: true,
        }),
        FAR,
        FAR,
        0,
    );
    let (_, top, _, _) = p.power.reach();
    assert!(
        p.power.row_damage(&text, FAR, FAR).y + top < row.row[0].y,
        "a label over a focused button"
    );
    assert!(!p.g.refusal_on_card);
}
