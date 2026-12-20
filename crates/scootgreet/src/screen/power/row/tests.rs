//! Where the power row, the session chip, the confirm and a refusal sit
//! on the card's window: never on the card's text or the clock (its text
//! column), never past the window's edges, at every size the login screen
//! meets, with short session names and long ones, the text on either
//! side, at every text scale; and a short name stays beside the buttons
//! where it fits. Where the bottom corner has no room the row takes a top
//! one, and only the tiniest outputs have room for neither.

use scootui::auth_screen::bake;
use scootui::auth_screen::layout::{self, Side};
use scootui::auth_screen::look::Look;
use scootui::auth_screen::view::field_style;
use scootui::entry::{
    PowerAction, PowerActions, PowerCan, PowerPainter, SessionPicker, SessionPickerPainter,
};
use scootui::region::Rect;
use scootui::text::Text;

use super::{FAR, Geometry, Key, REFUSED_LINES, fitted, lift, state_corner};

const SHORT: &[&str] = &["Scoot", "sway"];
const LONG: &[&str] = &["GNOME on Xorg (Classic)", "Plasma (Wayland)"];
/// Device px and scale: laptops, desktops, tablets and phones either way
/// up, and the smallest outputs.
const SIZES: &[((u32, u32), u32)] = &[
    ((1920, 1080), 1),
    ((1920, 1080), 2),
    ((1920, 1200), 2),
    ((1600, 900), 2),
    ((1280, 800), 1),
    ((1280, 800), 2),
    ((1024, 768), 1),
    ((800, 600), 1),
    ((800, 480), 1),
    ((640, 480), 1),
    ((360, 640), 1),
    ((412, 915), 1),
    ((360, 840), 1),
    ((480, 800), 1),
    ((720, 1280), 2),
    ((800, 1280), 2),
    ((1080, 2400), 3),
    ((720, 2200), 2),
    ((640, 480), 3),
    ((320, 240), 1),
    // Square: the bottom-left corner's confirm, lifted over a refusal,
    // reaches the card's message lines unless the refusal goes on the card.
    ((900, 900), 1),
    ((1024, 1024), 1),
];
/// greet.toml's `text-scale` values tried at every size.
const TEXT_SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
/// Where the row has no room in either corner, at a text scale, with
/// the text on either side (`None`) or on one (`Some(Side::Right)`): the
/// card's text keeps the scale, so a larger one leaves the row less room.
type NoRoom = ((u32, u32), u32, f32, Option<Side>);

const NO_ROOM: &[NoRoom] = &[
    ((640, 480), 3, 1.0, None),
    ((320, 240), 1, 1.0, None),
    ((1280, 800), 2, 1.25, None),
    ((640, 480), 3, 1.25, None),
    ((320, 240), 1, 1.25, None),
    ((1280, 800), 2, 1.5, None),
    ((640, 480), 1, 1.5, None),
    ((640, 480), 3, 1.5, None),
    ((320, 240), 1, 1.5, None),
    ((1280, 800), 2, 2.0, None),
    ((800, 600), 1, 2.0, None),
    ((800, 480), 1, 2.0, None),
    ((640, 480), 1, 2.0, None),
    ((640, 480), 3, 2.0, None),
    ((320, 240), 1, 2.0, None),
];

fn no_room(size: (u32, u32), scale: u32, text_scale: f32, side: Side) -> bool {
    NO_ROOM.iter().any(|&(s, k, t, only)| {
        s == size && k == scale && t == text_scale && only.is_none_or(|o| o == side)
    })
}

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
    /// greet.toml's text scale, which the card keeps.
    text_scale: f32,
}

fn place(text: &Text, size: (u32, u32), scale: u32, side: Side, names: &[&str]) -> Placed {
    place_at(text, size, scale, 1.0, side, names)
}

fn place_at(
    text: &Text,
    size: (u32, u32),
    scale: u32,
    text_scale: f32,
    side: Side,
    names: &[&str],
) -> Placed {
    let look = Look {
        side,
        ..Look::default()
    };
    let picker = SessionPicker::new(names.iter().copied());
    let chip = (!names.is_empty()).then_some(&picker);
    let column_at = |zoom: f32| {
        let (mut layout, _) = layout::fitted(size.0, size.1, scale, zoom, side);
        let run =
            scootui::auth_screen::view::time_run(layout.time.em, bake::is_dark(look.background));
        layout.fit_clock(text.measure_run(None, "00:00", run));
        layout.text_extent()
    };
    let extent = |c: layout::Rect| Some((c.x, c.y, c.right(), c.bottom()));
    let column = column_at(text_scale);
    let key: Key = (
        scale,
        text_scale.to_bits(),
        (size.0 / scale, size.1 / scale),
        side == Side::Right,
        !names.is_empty(),
        extent(column),
    );
    let style = field_style(&look, bake::is_dark(look.background));
    let (power, sessions, g) = fitted(style, text, key, chip);
    Placed {
        g,
        power,
        sessions,
        column,
        size,
        scale,
        text_scale,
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

/// Left, top, right and bottom edges on the window, device px.
type Edges = (i64, i64, i64, i64);

/// Every shape each state draws solid, on the window, and everything it
/// draws (rings and shadows too): the calm row with its chip and its
/// focus labels, each confirm, and the row lifted over a refusal with the
/// refusal.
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

/// What `p` draws on the card's text or past the window: none, or the
/// first.
fn misplaced(p: &Placed, text: &Text) -> Option<String> {
    if !p.g.shown {
        return None;
    }
    for (what, shape, all) in drawn(p, text) {
        if overlaps(shape, p.column) {
            return Some(format!("{what} {shape:?} on the text {:?}", p.column));
        }
        // A buffer left of or above the window moves it; past its right
        // or bottom edge only a shadow may reach.
        if all.0 < 0 || all.1 < 0 {
            return Some(format!("{what} {all:?} before the window"));
        }
        if shape.2 > i64::from(p.size.0) || shape.3 > i64::from(p.size.1) {
            return Some(format!("{what} {shape:?} past the window"));
        }
    }
    None
}

#[test]
fn the_row_chip_confirm_and_refusal_never_reach_the_text_or_past_the_window() {
    let text = text();
    for (&(size, scale), text_scale) in SIZES.iter().flat_map(|s| TEXT_SCALES.map(|t| (s, t))) {
        for side in [Side::Left, Side::Right] {
            for names in [SHORT, LONG, &[][..]] {
                let p = place_at(&text, size, scale, text_scale, side, names);
                if let Some(wrong) = misplaced(&p, &text) {
                    panic!(
                        "{}x{} at {scale}, text scale {text_scale}, text {side:?}, {names:?}: {wrong}",
                        size.0, size.1
                    );
                }
            }
        }
    }
}

#[test]
fn the_row_shows_wherever_the_screen_has_room_and_gives_way_where_it_has_none() {
    let text = text();
    for (&(size, scale), text_scale) in SIZES.iter().flat_map(|s| TEXT_SCALES.map(|t| (s, t))) {
        for side in [Side::Left, Side::Right] {
            for names in [SHORT, LONG] {
                let p = place_at(&text, size, scale, text_scale, side, names);
                let at = format!(
                    "{}x{} at {scale}, text scale {text_scale}, {side:?}, {names:?}",
                    size.0, size.1
                );
                assert_eq!(p.text_scale, text_scale, "{at}: the text keeps its scale");
                if !no_room(size, scale, text_scale, side) {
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
    // 640 logical px wide, the text leaves 224 px beside it at the bottom:
    // the buttons take 156 of them and the gap 12, too little for any chip
    // (52 px before its name) or the whole confirm. The top corner, beside
    // the clock, has room for all of it: the row moves there before it
    // gives anything up.
    for &(size, scale) in &[((640, 480), 1), ((1280, 800), 2)] {
        let p = place(&text, size, scale, Side::Left, SHORT);
        let at = format!("{}x{} at {scale}", size.0, size.1);
        assert!(p.g.top, "{at}: in the top corner");
        assert!(!p.g.compact, "{at}: the whole confirm");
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
    // A tall narrow screen whose card reaches the bottom corner's line:
    // the long name has room only on a line of its own.
    let p = place(&text, (720, 2200), 2, Side::Left, LONG);
    assert!(!p.g.top);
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
    // 720×2200 at 2: the text reaches the bottom corner's line, and the
    // top corner has no room either; the question goes.
    let p = place(&text, (720, 2200), 2, Side::Left, SHORT);
    assert!(p.g.shown && !p.g.top && p.g.compact);
    // At a larger text scale, the row tries its own scale and the top
    // corner before it drops the question.
    let p = place_at(&text, (1920, 1080), 2, 1.5, Side::Left, SHORT);
    assert!(
        !p.g.compact && p.g.drawn == 2.0,
        "the row at the output's scale"
    );
    let p = place_at(&text, (1600, 900), 2, 1.25, Side::Left, SHORT);
    assert!(!p.g.compact && p.g.top, "the row in the top corner");
}

#[test]
fn under_a_tall_narrow_card_the_row_drops_its_labels_and_the_card_says_a_refusal() {
    let text = text();
    // A tall narrow screen (360×840), the top corner no better: the row
    // fits under what the card can say, but not with a label over a
    // focused button, nor lifted over a refusal.
    for names in [SHORT, LONG] {
        let p = place(&text, (360, 840), 1, Side::Left, names);
        assert!(p.g.shown && p.g.chip_shown && !p.g.top, "{names:?}");
        assert!(!p.g.labels, "{names:?}");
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

#[test]
fn a_larger_text_scale_keeps_the_card_and_moves_the_row_before_it_gives_way() {
    let text = text();
    // Room at the text scale: the row is drawn at it.
    for text_scale in TEXT_SCALES {
        let p = place_at(&text, (1920, 1080), 1, text_scale, Side::Left, LONG);
        assert!(p.g.shown && p.g.chip_shown && !p.g.top, "{text_scale}");
        assert_eq!(p.g.drawn, text_scale, "{text_scale}");
    }
    // No room for the row at the text's scale: the output's own, in the
    // bottom corner.
    let p = place_at(&text, (1920, 1080), 2, 1.25, Side::Left, LONG);
    assert!(p.g.shown && p.g.chip_shown && !p.g.top && !p.g.compact);
    assert_eq!(p.g.drawn, 2.0);
    // Nor there: the top corner, before the labels or the question go.
    for &(size, scale, text_scale) in &[
        ((1600, 900), 2, 1.25),
        ((800, 600), 1, 1.25),
        ((800, 600), 1, 1.5),
        ((1024, 768), 1, 2.0),
    ] {
        let p = place_at(&text, size, scale, text_scale, Side::Left, LONG);
        let at = format!("{}x{} at {scale}, text scale {text_scale}", size.0, size.1);
        assert!(p.g.shown && p.g.chip_shown && p.g.top, "{at}");
        assert!(!p.g.compact && p.g.labels, "{at}");
    }
    // Nowhere: the row is left out, and the text still keeps its scale.
    for &(size, scale, text_scale) in &[((800, 600), 1, 2.0), ((1280, 800), 2, 1.25)] {
        let p = place_at(&text, size, scale, text_scale, Side::Left, LONG);
        assert!(!p.g.shown, "{size:?} at {scale}, text scale {text_scale}");
        assert_eq!(p.text_scale, text_scale);
    }
}

#[test]
fn on_an_upright_screen_the_row_takes_a_top_corner_its_chip_and_labels_under_it() {
    let text = text();
    let calm = PowerActions::new(PowerCan {
        suspend: true,
        restart: true,
        shut_down: true,
    });
    for &(size, scale) in &[
        ((360, 640), 1),
        ((480, 800), 1),
        ((720, 1280), 2),
        ((800, 1280), 2),
        ((1080, 2400), 3),
    ] {
        for side in [Side::Left, Side::Right] {
            let p = place(&text, size, scale, side, LONG);
            let at = format!("{}x{} at {scale}, {side:?}", size.0, size.1);
            assert!(
                p.g.shown && p.g.chip_shown && p.g.top,
                "{at}: in a top corner"
            );
            assert!(p.g.refusal_on_card, "{at}: a refusal said on the card");
            // As far from the top as a bottom corner's row from the bottom.
            let layout = p.power.layout(&text, &calm, p.g.corner.0, p.g.corner.1, 0);
            let buttons_top =
                i64::from(p.g.origin.1) * i64::from(scale) + i64::from(layout.row[0].y);
            assert_eq!(
                buttons_top,
                i64::from(p.g.inset),
                "{at}: the buttons at the top inset"
            );
            // The chip beside the buttons or under them, never over; the
            // focus labels under them.
            let at_chip = p
                .power
                .layout(&text, &calm, FAR, FAR, p.sessions.chip_width_widest());
            assert!(
                at_chip.lead.expect("the chip").y >= at_chip.row[0].y,
                "{at}: the chip beside or under the buttons"
            );
            let (_, top, _, _) = p.power.reach();
            assert_eq!(
                p.power.row_damage(&text, FAR, FAR).y + top,
                at_chip.row[0].y,
                "{at}: nothing over the buttons"
            );
        }
    }
    // Landscape, the bottom corner as before.
    for &(size, scale) in &[((1920, 1080), 1), ((1280, 800), 1), ((1024, 768), 1)] {
        assert!(
            !place(&text, size, scale, Side::Left, LONG).g.top,
            "{size:?} at {scale}"
        );
    }
}

/// The text on the left or on the right, the row in the corner away from
/// it gives way alike: the same corner, scale, chip, labels and confirm,
/// and shown or left out at the same sizes.
#[test]
fn both_text_sides_give_the_row_the_same_room() {
    let text = text();
    for (&(size, scale), text_scale) in SIZES.iter().flat_map(|s| TEXT_SCALES.map(|t| (s, t))) {
        for names in [SHORT, LONG] {
            let [left, right] = [Side::Left, Side::Right].map(|side| {
                let g = place_at(&text, size, scale, text_scale, side, names).g;
                (g.shown, g.chip_shown, g.top, g.drawn, g.labels, g.compact)
            });
            assert_eq!(
                left, right,
                "{}x{} at {scale}, text scale {text_scale}, {names:?}: \
                 (shown, chip, top, drawn, labels, compact)",
                size.0, size.1
            );
        }
    }
}

/// The chip comes after the buttons in the focus chain exactly where it is
/// drawn under them: on its own line in a top corner. Beside them, or on
/// its own line over them in a bottom corner, it comes first.
#[test]
fn the_chip_is_last_in_the_focus_chain_only_where_it_is_drawn_under_the_buttons() {
    let text = text();
    let calm = PowerActions::new(PowerCan {
        suspend: true,
        restart: true,
        shut_down: true,
    });
    let mut seen = [false; 2];
    for (&(size, scale), text_scale) in SIZES.iter().flat_map(|s| TEXT_SCALES.map(|t| (s, t))) {
        for side in [Side::Left, Side::Right] {
            for names in [SHORT, LONG] {
                let p = place_at(&text, size, scale, text_scale, side, names);
                let at = format!(
                    "{}x{} at {scale}, text scale {text_scale}, {side:?}, {names:?}",
                    size.0, size.1
                );
                if !p.g.chip_shown {
                    assert!(!p.g.chip_last, "{at}: no chip");
                    continue;
                }
                let layout = p
                    .power
                    .layout(&text, &calm, FAR, FAR, p.sessions.chip_width_widest());
                let lead = layout.lead.expect("the chip");
                let under = lead.y >= layout.row[0].y + layout.row[0].height;
                assert_eq!(p.g.chip_last, under, "{at}");
                seen[usize::from(under)] = true;
            }
        }
    }
    assert_eq!(seen, [true, true], "both orders met");
}

/// Every size the sweep tries: widths 320 to 3840 and heights 240 to 2400
/// device px on a coarse grid, at scales 1 to 3 and every text scale, and
/// the asymmetric sizes below.
fn sweep() -> Vec<((u32, u32), u32, f32)> {
    let mut out = Vec::new();
    for w in (320..=3840).step_by(352) {
        for h in (240..=2400).step_by(240) {
            for scale in 1..=3 {
                for text_scale in TEXT_SCALES {
                    out.push(((w, h), scale, text_scale));
                }
            }
        }
    }
    out.extend(
        ASYMMETRIC
            .iter()
            .map(|&(size, scale, text_scale, _)| (size, scale, text_scale)),
    );
    out
}

/// What a placement is: shown, the chip shown, in a top corner, the scale
/// it is drawn at, the focus labels, and the confirm compact.
type Placement = (bool, bool, bool, f32, bool, bool);

fn placement(g: &Geometry) -> Placement {
    (g.shown, g.chip_shown, g.top, g.drawn, g.labels, g.compact)
}

/// Sizes where the two sides choose different placements, each valid, and
/// what differs. The row is not a mirror image: both corners read Suspend,
/// Restart, Shut down from the left with the chip before them, so in the
/// bottom-left corner the chip sits at the edge and the buttons nearer the
/// text, and the widest focus label (Shut down) is the inner one. Within a
/// few px of the room a step needs, one corner has it and the other does
/// not, and each side takes the best placement it has. Whether the row,
/// its chip and the whole confirm show is the same on both sides at every
/// size (`the_row_never_reaches_the_text_and_both_sides_show_the_same_anywhere`).
const ASYMMETRIC: &[((u32, u32), u32, f32, &str)] = &[
    ((768, 864), 1, 1.0, "corner"),
    ((704, 480), 1, 1.25, "scale"),
    ((896, 672), 1, 2.0, "labels"),
];

/// Over the whole sweep, both text sides and short and long session names:
/// nothing the row draws reaches the card's text or past the window, the
/// row, its chip and the whole confirm show on both sides alike, and the
/// whole placement is the same on both sides except at `ASYMMETRIC`.
#[test]
fn the_row_never_reaches_the_text_and_both_sides_show_the_same_anywhere() {
    let sizes = sweep();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let found: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = sizes
            .chunks(sizes.len().div_ceil(threads))
            .map(|part| {
                s.spawn(move || {
                    let text = text();
                    let mut found = Vec::new();
                    for &(size, scale, text_scale) in part {
                        let asymmetric = ASYMMETRIC
                            .iter()
                            .find(|a| a.0 == size && a.1 == scale && a.2 == text_scale);
                        for names in [SHORT, LONG] {
                            let at = format!(
                                "{}x{} at {scale}, text scale {text_scale}, {names:?}",
                                size.0, size.1
                            );
                            let [left, right] = [Side::Left, Side::Right].map(|side| {
                                let p = place_at(&text, size, scale, text_scale, side, names);
                                if let Some(wrong) = misplaced(&p, &text) {
                                    found.push(format!("{at}, text {side:?}: {wrong}"));
                                }
                                placement(&p.g)
                            });
                            let shows = |p: Placement| (p.0, p.0 && p.1, p.0 && p.5);
                            if shows(left) != shows(right) {
                                found.push(format!(
                                    "{at}: (shown, chip, compact) {:?} on the left, {:?} on the right",
                                    shows(left),
                                    shows(right)
                                ));
                            }
                            let same = !left.0 && !right.0 || left == right;
                            match asymmetric {
                                None if !same => found.push(format!(
                                    "{at}: {left:?} with the text on the left, {right:?} on the right"
                                )),
                                Some(a) if same => {
                                    found.push(format!("{at}: the same on both sides, not {}", a.3));
                                }
                                Some(a) => {
                                    let differs = match a.3 {
                                        "corner" => left.2 != right.2,
                                        "scale" => left.3 != right.3,
                                        _ => left.4 != right.4,
                                    };
                                    if !differs {
                                        found.push(format!("{at}: {left:?} and {right:?}: not {}", a.3));
                                    }
                                }
                                None => {}
                            }
                        }
                    }
                    found
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap())
            .collect()
    });
    assert!(
        found.is_empty(),
        "{} found:\n{}",
        found.len(),
        found.join("\n")
    );
}
