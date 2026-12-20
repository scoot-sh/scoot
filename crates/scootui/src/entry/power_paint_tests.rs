//! The power row's paint, from the outcomes: three icon buttons 12 px
//! apart at the bottom-right anchor, the lead slot before them, the armed
//! confirm's capsule with the question, a bare Cancel and the danger
//! action in the lab's spacing, the ring on the confirm's focused button,
//! a disabled action drawn disabled; every change inside the damage rect
//! at fractional scales; nothing allocated per paint; absurd input never
//! panics; goldens; and the preview sheet beside the lab's.

use ab_glyph::{FontArc, FontVec};
use scootbg_mem::count_allocations;

use super::auth_chain::KeyMods;
use super::button::{ButtonPainter, ControlState};
use super::field::FieldStyle;
use super::field_tests::{afterglow, linen};
use super::icon_button::{IconButtonPainter, IconButtonView};
use super::line::KEY_TAB;
use super::power::{PowerAction, PowerActions, PowerCan};
use super::power_paint::{LeadSlot, PowerHit, PowerLayout, PowerPainter, PowerView};
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::FROSTED;
use crate::surface::auth::{BUTTON_HEIGHT, ICON_BUTTON};
use crate::testfont;
use crate::text::Text;

const W: u32 = 900;
const H: u32 = 200;
/// The anchor: the row's bottom-right corner.
const RIGHT: u32 = 860;
const BOTTOM: u32 = 120;
const BACKDROP: Color = Color {
    r: 40,
    g: 60,
    b: 80,
};
const NONE: KeyMods = KeyMods {
    shift: false,
    ctrl: false,
    alt: false,
    logo: false,
};
const SCALES: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];

fn text() -> Text {
    Text::new(FontArc::new(
        FontVec::try_from_vec(testfont::build()).unwrap(),
    ))
}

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
    let c = [c.r, c.g, c.b];
    (0..3).all(|k| p[k].abs_diff(c[k]) <= tol)
}

fn view(power: &PowerActions) -> PowerView<'_> {
    PowerView {
        power,
        ring: None,
        hover: None,
        pressed: None,
        reduced_motion: false,
    }
}

fn paint(style: FieldStyle, scale: f32, v: &PowerView<'_>, lead: u32) -> Vec<u8> {
    let painter = PowerPainter::new(style, scale);
    let mut pixels = canvas_pixels(W, H);
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    painter.paint(&mut canvas, &mut text(), v, RIGHT, BOTTOM, lead);
    pixels
}

fn layout(style: FieldStyle, scale: f32, power: &PowerActions, lead: u32) -> PowerLayout {
    PowerPainter::new(style, scale).layout(&text(), power, RIGHT, BOTTOM, lead)
}

fn armed(action: PowerAction) -> PowerActions {
    let mut p = PowerActions::new(PowerCan::default());
    p.press(action, 0);
    p
}

fn centre(r: Rect) -> (u32, u32) {
    (r.x + r.width / 2, r.y + r.height / 2)
}

// Outcome 9a: the row.

#[test]
fn the_row_is_three_forty_pixel_buttons_twelve_apart_at_the_bottom_right() {
    let p = PowerActions::new(PowerCan::default());
    let l = layout(afterglow(), 1.0, &p, 0);
    assert!(l.confirm.is_none());
    assert_eq!(l.lead, None, "no lead slot asked for");
    let [suspend, restart, shut_down] = l.row;
    for r in l.row {
        assert_eq!((r.width, r.height), (ICON_BUTTON, ICON_BUTTON));
        assert_eq!(r.y + r.height, BOTTOM);
    }
    assert_eq!(shut_down.x + shut_down.width, RIGHT);
    assert_eq!(restart.x + restart.width + 12, shut_down.x);
    assert_eq!(suspend.x + suspend.width + 12, restart.x);
    // At 2x every length doubles from the same anchor.
    let l2 = layout(afterglow(), 2.0, &p, 0);
    assert_eq!(l2.row[2].x, RIGHT - 80);
    assert_eq!(l2.row[1].x, RIGHT - 80 - 24 - 80);
}

#[test]
fn the_lead_slot_sits_twelve_pixels_before_suspend() {
    let p = PowerActions::new(PowerCan::default());
    let l = layout(linen(), 1.0, &p, 90);
    let lead = l.lead.expect("a lead slot");
    assert_eq!(lead.width, 90);
    assert_eq!(lead.x + lead.width + 12, l.row[0].x);
    assert_eq!((lead.y, lead.height), (l.row[0].y, ICON_BUTTON));
    // The confirm replaces the whole row, the lead slot with it.
    let l = layout(linen(), 1.0, &armed(PowerAction::Restart), 90);
    assert_eq!(l.lead, None);
}

#[test]
fn the_row_draws_exactly_the_three_icon_buttons_in_their_states() {
    let p = PowerActions::new(PowerCan {
        suspend: false,
        ..PowerCan::default()
    });
    for style in [afterglow(), linen()] {
        let mut v = view(&p);
        v.ring = Some(PowerAction::ShutDown);
        v.hover = Some(PowerHit::Row(PowerAction::Restart));
        let drawn = paint(style, 1.5, &v, 0);
        // The same three buttons drawn one by one at the layout's places.
        let l = layout(style, 1.5, &p, 0);
        let icons = IconButtonPainter::new(style, 1.5).with_label_above();
        let mut want = canvas_pixels(W, H);
        let mut canvas = Canvas::new(&mut want, W, H).unwrap();
        let mut t = text();
        for (action, state) in [
            (PowerAction::Suspend, ControlState::Disabled),
            (PowerAction::Restart, ControlState::Hover),
            (PowerAction::ShutDown, ControlState::Rest),
        ] {
            let r = l.row[action.index()];
            let iv = IconButtonView {
                icon: action.icon(),
                label: action.label(),
                state,
                focus_visible: action == PowerAction::ShutDown,
                reduced_motion: false,
            };
            let span = (l.row[0].x, l.row[2].x + l.row[2].width);
            icons.paint_within(&mut canvas, &mut t, &iv, r.x, r.y, span);
        }
        assert!(drawn == want, "the row is its three icon buttons");
    }
}

// Outcome 9b: the confirm.

#[test]
fn the_confirm_is_a_capsule_with_the_question_cancel_and_the_action_in_the_labs_spacing() {
    let t = text();
    for scale in [1.0, 2.0] {
        let s = scale as u32;
        for action in [PowerAction::Restart, PowerAction::ShutDown] {
            let p = armed(action);
            let l = layout(afterglow(), scale, &p, 0);
            let c = l.confirm.expect("armed: the confirm");
            let buttons = ButtonPainter::new(afterglow(), scale);
            assert_eq!(c.capsule.height, (BUTTON_HEIGHT + 8) * s);
            assert_eq!(c.capsule.y + c.capsule.height, BOTTOM, "bottom-aligned");
            assert_eq!(c.capsule.x + c.capsule.width, RIGHT, "right-aligned");
            assert_eq!(c.question_x, c.capsule.x + 18 * s);
            assert_eq!(
                (c.cancel.width, c.cancel.height),
                buttons.size(&t, "Cancel")
            );
            assert_eq!(
                (c.action.width, c.action.height),
                buttons.size(&t, action.label())
            );
            assert_eq!(c.cancel.y, c.capsule.y + 4 * s);
            assert_eq!(c.action.y, c.cancel.y);
            assert_eq!(c.cancel.x + c.cancel.width + 4 * s, c.action.x);
            assert_eq!(c.action.x + c.action.width + 4 * s, RIGHT);
            // 10 px after the question and the group's 4 px gap.
            let asked = c.cancel.x - c.question_x - 14 * s;
            assert!(asked > 0, "the question has width");
        }
    }
}

#[test]
fn the_armed_confirm_draws_its_capsule_and_rings_cancel_then_the_action() {
    for style in [afterglow(), linen()] {
        let mut p = armed(PowerAction::ShutDown);
        let l = layout(style, 1.0, &p, 0);
        let c = l.confirm.unwrap();
        let drawn = paint(style, 1.0, &view(&p), 0);
        // The capsule's padding before the question: the frosted surface.
        let fill = BACKDROP.mix(style.surface, FROSTED.tint);
        let (px, py) = (c.capsule.x + 8, c.capsule.y + c.capsule.height / 2);
        assert!(
            near(at(&drawn, W, px, py), fill, 3),
            "{:?}",
            at(&drawn, W, px, py)
        );
        // The danger action's fill: urgent washed over the surface, laid
        // over the capsule's own fill as the lab's is.
        let solid = style
            .surface
            .mix(style.urgent, crate::theme::StateColors::PRESSED);
        let (ax, ay) = (c.action.x + 6, c.action.y + c.action.height / 2);
        assert!(near(
            at(&drawn, W, ax, ay),
            fill.mix(solid, FROSTED.tint),
            3
        ));
        // The ring sits 2 px outside the focused button, in the accent.
        let ring_at = |pixels: &[u8], r: Rect| {
            (r.x..r.x + r.width).any(|x| near(at(pixels, W, x, r.y - 3), style.accent, 40))
        };
        assert!(ring_at(&drawn, c.cancel), "Cancel holds focus when armed");
        assert!(!ring_at(&drawn, c.action));
        p.key(KEY_TAB, NONE, 0);
        let drawn = paint(style, 1.0, &view(&p), 0);
        assert!(
            ring_at(&drawn, c.action),
            "Tab moves the ring to the action"
        );
        assert!(!ring_at(&drawn, c.cancel));
        // The row is gone: nothing left of the capsule is drawn.
        let left = Rect {
            x: 0,
            y: 0,
            width: c.capsule.x.saturating_sub(12),
            height: H,
        };
        for y in left.y..left.height {
            for x in left.x..left.width {
                assert_eq!(at(&drawn, W, x, y), [40, 60, 80], "({x}, {y})");
            }
        }
    }
}

#[test]
fn the_confirm_buttons_draw_as_the_bare_cancel_and_the_danger_action() {
    let style = afterglow();
    let mut p = armed(PowerAction::Restart);
    p.key(KEY_TAB, NONE, 0);
    let mut v = view(&p);
    v.hover = Some(PowerHit::Cancel);
    v.pressed = Some(PowerHit::Action);
    let drawn = paint(style, 1.25, &v, 0);
    let c = layout(style, 1.25, &p, 0).confirm.unwrap();
    let mid = c.cancel.y + c.cancel.height / 2;
    // Cancel's hovered fill over its own: the same fill laid twice reads
    // darker or lighter, so compare against one paint at the pad.
    let pad = |pixels: &[u8], r: Rect| at(pixels, W, r.x + 4, mid);
    let hovered = style
        .surface
        .mix(style.foreground, crate::theme::StateColors::HOVER);
    let fill = BACKDROP.mix(style.surface, FROSTED.tint);
    assert!(near(
        pad(&drawn, c.cancel),
        fill.mix(hovered, FROSTED.tint),
        3
    ));
    let pressed = style
        .surface
        .mix(style.urgent, crate::theme::StateColors::PRESSED)
        .mix(style.foreground, crate::theme::StateColors::PRESSED);
    assert!(near(
        pad(&drawn, c.action),
        fill.mix(pressed, FROSTED.tint),
        3
    ));
}

// Outcome: pointer hits.

#[test]
fn a_pointer_hits_the_row_or_the_confirm_never_both() {
    let p = PowerActions::new(PowerCan::default());
    let l = layout(afterglow(), 1.5, &p, 0);
    for action in PowerAction::ALL {
        let (x, y) = centre(l.row[action.index()]);
        assert_eq!(l.hit(x, y), Some(PowerHit::Row(action)));
    }
    // Between buttons, above and past the anchor: nothing.
    let gap = l.row[1].x + l.row[1].width + 2;
    assert_eq!(l.hit(gap, centre(l.row[1]).1), None);
    assert_eq!(l.hit(RIGHT, BOTTOM - 5), None);
    assert_eq!(l.hit(RIGHT - 5, BOTTOM), None);
    let p = armed(PowerAction::ShutDown);
    let l = layout(afterglow(), 1.5, &p, 0);
    let c = l.confirm.unwrap();
    let (x, y) = centre(c.cancel);
    assert_eq!(l.hit(x, y), Some(PowerHit::Cancel));
    let (x, y) = centre(c.action);
    assert_eq!(l.hit(x, y), Some(PowerHit::Action));
    // The question is the capsule's: a hit on the widget, no button.
    let (qx, qy) = (c.question_x + 2, c.capsule.y + 4);
    assert_eq!(l.hit(qx, qy), Some(PowerHit::Capsule));
    // Where the row's Suspend was, outside the capsule: nothing.
    let (sx, sy) = centre(l.row[0]);
    if sx < c.capsule.x {
        assert_eq!(l.hit(sx, sy), None);
    }
}

// Outcome 9c: damage.

/// Every pixel that differs between `a` and `b` lies inside `r`.
fn changes_inside(a: &[u8], b: &[u8], r: Rect, what: &str) {
    for (i, (pa, pb)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
        if pa != pb {
            let (x, y) = (i as u32 % W, i as u32 / W);
            assert!(
                x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height,
                "{what}: ({x}, {y}) changed outside {r:?}"
            );
        }
    }
}

/// Every power state a frame can show: the row with each ring, hover,
/// press and an action withdrawn, and each confirm with focus either way.
/// A power state, the ringed row button, and what is hovered and pressed.
type State = (
    PowerActions,
    Option<PowerAction>,
    Option<PowerHit>,
    Option<PowerHit>,
);

fn every_state() -> Vec<State> {
    let mut out = Vec::new();
    let row = PowerActions::new(PowerCan::default());
    let withdrawn = PowerCan {
        shut_down: false,
        ..PowerCan::default()
    };
    for p in [row, PowerActions::new(withdrawn)] {
        out.push((p, None, None, None));
        for action in PowerAction::ALL {
            out.push((p, Some(action), None, None));
            out.push((p, None, Some(PowerHit::Row(action)), None));
            out.push((p, Some(action), None, Some(PowerHit::Row(action))));
        }
    }
    for action in [PowerAction::Restart, PowerAction::ShutDown] {
        for tab in [false, true] {
            let mut p = armed(action);
            if tab {
                p.key(KEY_TAB, NONE, 0);
            }
            out.push((p, None, None, None));
            out.push((p, None, Some(PowerHit::Cancel), Some(PowerHit::Action)));
            out.push((p, None, Some(PowerHit::Action), Some(PowerHit::Cancel)));
        }
    }
    out
}

#[test]
fn every_power_change_repaints_inside_its_damage_rect() {
    let blank = canvas_pixels(W, H);
    for style in [afterglow(), linen()] {
        for scale in SCALES {
            let painter = PowerPainter::new(style, scale);
            let damage = painter.damage(&text(), RIGHT, BOTTOM);
            for (p, ring, hover, pressed) in every_state() {
                let v = PowerView {
                    power: &p,
                    ring,
                    hover,
                    pressed,
                    reduced_motion: false,
                };
                // Against an empty backdrop: every pixel any state draws is
                // inside, so every change between two states is too.
                let drawn = paint(style, scale, &v, 0);
                changes_inside(
                    &blank,
                    &drawn,
                    damage,
                    &format!("{:?} {ring:?} {hover:?} {pressed:?} at {scale}", p.armed()),
                );
            }
        }
    }
}

#[test]
fn the_focus_label_is_over_the_buttons_inside_the_inset() {
    // At the bottom edge with the row's 24 px inset, a label under a
    // button would run off the screen; over it, it stays on and in the
    // damage rect.
    let painter = PowerPainter::new(afterglow(), 1.0);
    let d = painter.damage(&text(), RIGHT, BOTTOM);
    assert!(d.y.saturating_add(d.height) <= BOTTOM + 24, "{d:?}");
    let icons = IconButtonPainter::new(afterglow(), 1.0).with_label_above();
    let at = icons.damage(&text(), "Restart", 100, 100);
    let under = IconButtonPainter::new(afterglow(), 1.0).damage(&text(), "Restart", 100, 100);
    assert!(
        at.y < 100 - 24 && at.y + at.height < under.y + under.height,
        "{at:?} {under:?}"
    );
}

/// The columns where the focus label's middle line differs from the row
/// drawn without a ring: the label capsule over the button.
fn label_columns(scale: f32, ring: PowerAction, lead: u32) -> (u32, u32) {
    let power = PowerActions::new(PowerCan::default());
    let r = layout(afterglow(), scale, &power, lead).row[ring.index()];
    let quiet = paint(afterglow(), scale, &view(&power), lead);
    let ringed = paint(
        afterglow(),
        scale,
        &PowerView {
            ring: Some(ring),
            ..view(&power)
        },
        lead,
    );
    // Halfway up the capsule: the gap and half the label's height over the
    // button's top.
    let y = r.y - ((10.0 + 12.0) * scale).round() as u32;
    let xs: Vec<u32> = (0..W)
        .filter(|&x| at(&quiet, W, x, y) != at(&ringed, W, x, y))
        .collect();
    assert!(!xs.is_empty(), "{ring:?} at {scale}: no label drawn");
    (xs[0], xs[xs.len() - 1])
}

#[test]
fn the_focus_label_stays_within_the_rows_ends() {
    // In the corner the row is the inset from the screen's edge: a label
    // centered over the end button would reach nearly to the edge, so it
    // is drawn flush with the button there, as the lab's.
    // At 2 the label is past the test canvas's top.
    for scale in SCALES.into_iter().filter(|&s| s < 2.0) {
        let power = PowerActions::new(PowerCan::default());
        let row = layout(afterglow(), scale, &power, 0).row;
        // The capsule ends with the button; only its soft contact shadow
        // reaches a few pixels on.
        let shadow = (8.0 * scale).ceil() as u32;
        let (_, last) = label_columns(scale, PowerAction::ShutDown, 0);
        assert!(
            last <= RIGHT + shadow,
            "Shut down's label ends at {last} past {RIGHT} at {scale}"
        );
        let (first, _) = label_columns(scale, PowerAction::Suspend, 0);
        assert!(
            first + shadow >= row[0].x,
            "Suspend's label starts at {first} before the row's {} at {scale}",
            row[0].x
        );
        // Restart's, between the two, stays centered over its button.
        let (l, r) = label_columns(scale, PowerAction::Restart, 0);
        let mid = row[1].x + row[1].width / 2;
        assert!(
            (l + r) / 2 >= mid - 1 && (l + r) / 2 <= mid + 1,
            "{l}..{r} at {scale}"
        );
    }
    // With a lead slot the row starts at the slot: Suspend's label may
    // reach over it, centered.
    let power = PowerActions::new(PowerCan::default());
    let row = layout(afterglow(), 1.0, &power, 60).row;
    let (l, r) = label_columns(1.0, PowerAction::Suspend, 60);
    let mid = row[0].x + row[0].width / 2;
    assert!(
        l < row[0].x && (l + r) / 2 >= mid - 1 && (l + r) / 2 <= mid + 1,
        "{l}..{r}"
    );
}

#[test]
fn the_damage_rect_stays_near_the_anchor() {
    // Not the whole screen: the confirm plus the focus labels' reach.
    let painter = PowerPainter::new(afterglow(), 1.0);
    let d = painter.damage(&text(), RIGHT, BOTTOM);
    assert!(d.width < 420 && d.height < 120, "{d:?}");
}

// Outcome 9d: no allocation per paint.

#[test]
fn painting_the_power_row_allocates_nothing_after_warm_up() {
    let mut t = text();
    let style = afterglow();
    let painter = PowerPainter::new(style, 1.5);
    let mut pixels = canvas_pixels(W, H);
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    let states = every_state();
    for (p, ring, hover, pressed) in &states {
        let v = PowerView {
            power: p,
            ring: *ring,
            hover: *hover,
            pressed: *pressed,
            reduced_motion: false,
        };
        painter.paint(&mut canvas, &mut t, &v, RIGHT, BOTTOM, 60);
    }
    let (_, allocs) = count_allocations(|| {
        for _ in 0..10 {
            for (p, ring, hover, pressed) in &states {
                let v = PowerView {
                    power: p,
                    ring: *ring,
                    hover: *hover,
                    pressed: *pressed,
                    reduced_motion: false,
                };
                painter.paint(&mut canvas, &mut t, &v, RIGHT, BOTTOM, 60);
                let l = painter.layout(&t, p, RIGHT, BOTTOM, 60);
                let _ = l.hit(RIGHT - 10, BOTTOM - 10);
            }
            let _ = painter.damage(&t, RIGHT, BOTTOM);
        }
    });
    assert_eq!(allocs, 0, "the power row's paint owns no heap");
}

// Outcome: absurd input never panics.

#[test]
fn the_power_row_survives_absurd_anchors_scales_and_tiny_canvases() {
    let mut t = text();
    for scale in [f32::NAN, f32::INFINITY, -3.0, 0.0, 1e9, 1.0] {
        let painter = PowerPainter::new(linen(), scale);
        let mut pixels = canvas_pixels(24, 16);
        let mut canvas = Canvas::new(&mut pixels, 24, 16).unwrap();
        for (p, ring, hover, pressed) in every_state() {
            let v = PowerView {
                power: &p,
                ring,
                hover,
                pressed,
                reduced_motion: true,
            };
            for (right, bottom) in [
                (0, 0),
                (23, 15),
                (5, 300),
                (u32::MAX, u32::MAX),
                (u32::MAX, 0),
                (0, u32::MAX),
            ] {
                for lead in [0, 1, u32::MAX] {
                    painter.paint(&mut canvas, &mut t, &v, right, bottom, lead);
                    let l = painter.layout(&t, &p, right, bottom, lead);
                    let _ = l.hit(right, bottom);
                    let _ = l.hit(0, 0);
                }
                let d = painter.damage(&t, right, bottom);
                assert!(d.width > 0 && d.height > 0);
            }
        }
    }
}

// Goldens.

fn hash(pixels: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in pixels {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

// The focus label over the button (the row sits at the screen's bottom).
const GOLDEN_ROW_FOCUSED_LINEN: u64 = 17843865982524175597;
const GOLDEN_CONFIRM_SHUT_DOWN_AFTERGLOW: u64 = 17101559231691010556;

#[test]
fn goldens() {
    let p = PowerActions::new(PowerCan::default());
    let mut v = view(&p);
    v.ring = Some(PowerAction::Restart);
    let row = hash(&paint(linen(), 1.5, &v, 0));
    let p = armed(PowerAction::ShutDown);
    let confirm = hash(&paint(afterglow(), 2.0, &view(&p), 0));
    assert_eq!(
        [row, confirm],
        [GOLDEN_ROW_FOCUSED_LINEN, GOLDEN_CONFIRM_SHUT_DOWN_AFTERGLOW]
    );
}

#[test]
fn a_lead_slot_above_the_row_clears_the_focus_labels_and_lines_up_with_an_end() {
    let power = PowerActions::new(PowerCan {
        suspend: true,
        restart: true,
        shut_down: true,
    });
    let text = text();
    for at_start in [false, true] {
        let mut painter = PowerPainter::new(afterglow(), 1.0);
        painter.set_lead_slot(LeadSlot::Above { at_start });
        // Room above for the slot: the labels and a line more.
        let l = painter.layout(&text, &power, RIGHT, 400, 90);
        let lead = l.lead.expect("a lead slot");
        assert_eq!((lead.width, lead.height), (90, ICON_BUTTON));
        let labels = PowerAction::ALL
            .iter()
            .zip(l.row)
            .map(|(action, r)| {
                IconButtonPainter::new(afterglow(), 1.0)
                    .with_label_above()
                    .damage(&text, action.label(), r.x, r.y)
                    .y
            })
            .min()
            .unwrap();
        assert_eq!(lead.y + lead.height + 12, labels, "12 px over the labels");
        if at_start {
            assert_eq!(lead.x, l.row[0].x);
        } else {
            assert_eq!(lead.x + lead.width, RIGHT);
        }
        // The armed confirm still replaces it.
        let confirm = painter.layout(&text, &armed(PowerAction::Restart), RIGHT, BOTTOM, 90);
        assert!(confirm.lead.is_none());
    }
}

fn paint_with(painter: &PowerPainter, v: &PowerView<'_>) -> Vec<u8> {
    let mut pixels = canvas_pixels(W, H);
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    painter.paint(&mut canvas, &mut text(), v, RIGHT, BOTTOM, 0);
    pixels
}

#[test]
fn the_compact_confirm_is_cancel_and_the_action_without_the_question() {
    let t = text();
    for scale in [1.0, 2.0] {
        let s = scale as u32;
        for action in [PowerAction::Restart, PowerAction::ShutDown] {
            let p = armed(action);
            let mut painter = PowerPainter::new(afterglow(), scale);
            let whole = painter.layout(&t, &p, RIGHT, BOTTOM, 0).confirm.unwrap();
            painter.set_compact_confirm(true);
            let c = painter.layout(&t, &p, RIGHT, BOTTOM, 0).confirm.unwrap();
            assert_eq!(c.capsule.x + 4 * s, c.cancel.x, "nothing before Cancel");
            assert_eq!(c.cancel.width, whole.cancel.width);
            assert_eq!(c.action.width, whole.action.width);
            assert_eq!(c.action.x + c.action.width + 4 * s, RIGHT);
            assert!(c.capsule.width < whole.capsule.width);
            let painted = paint_with(&painter, &view(&p));
            changes_inside(
                &canvas_pixels(W, H),
                &painted,
                painter.confirm_damage(&t, RIGHT, BOTTOM),
                "the compact confirm",
            );
            // The whole confirm reaches further left: the compact one's
            // damage is narrower.
            let compact = painter.confirm_damage(&t, RIGHT, BOTTOM);
            painter.set_compact_confirm(false);
            assert!(painter.confirm_damage(&t, RIGHT, BOTTOM).x < compact.x);
        }
    }
}

#[test]
fn without_labels_a_focused_button_draws_only_its_ring() {
    let t = text();
    let can = PowerCan {
        suspend: true,
        restart: true,
        shut_down: true,
    };
    for scale in [1.0, 2.0] {
        let p = PowerActions::new(can);
        let mut painter = PowerPainter::new(afterglow(), scale);
        let labelled = painter.row_damage(&t, RIGHT, BOTTOM);
        painter.set_row_labels(false);
        let bare = painter.row_damage(&t, RIGHT, BOTTOM);
        assert!(bare.y > labelled.y, "no label over the buttons to repaint");
        let row = painter.layout(&t, &p, RIGHT, BOTTOM, 0).row;
        let (l, top, r, b) = painter.reach();
        for (i, action) in PowerAction::ALL.into_iter().enumerate() {
            let plain = paint_with(&painter, &view(&p));
            let ringed = paint_with(
                &painter,
                &PowerView {
                    ring: Some(action),
                    ..view(&p)
                },
            );
            assert_ne!(plain, ringed, "{action:?}: the ring shows");
            let button = row[i];
            let around = Rect {
                x: button.x - l,
                y: button.y - top,
                width: button.width + l + r,
                height: button.height + top + b,
            };
            changes_inside(&plain, &ringed, around, "a ring without its label");
        }
        let (d, c) = (
            painter.damage(&t, RIGHT, BOTTOM),
            painter.confirm_damage(&t, RIGHT, BOTTOM),
        );
        let (x, y) = (bare.x.min(c.x), bare.y.min(c.y));
        let right = (bare.x + bare.width).max(c.x + c.width);
        let bottom = (bare.y + bare.height).max(c.y + c.height);
        assert_eq!(
            (d.x, d.y, d.x + d.width, d.y + d.height),
            (x, y, right, bottom)
        );
    }
}
