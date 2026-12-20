//! The text and icon buttons' paint: fills, ladder steps, disabled and
//! busy, the glyphs, the keyboard-focus ring and label, read back from
//! pixels; the damage rects cover every pixel a change moves at
//! fractional scales; nothing allocates per paint; and absurd input never
//! panics.

use ab_glyph::{FontArc, FontVec};
use scootbg_mem::count_allocations;

use super::button::{ButtonKind, ButtonPainter, ButtonView, ControlState, busy_turn};
use super::field::FieldStyle;
use super::field_tests::{afterglow, linen};
use super::icon_button::{IconButtonPainter, IconButtonView};
use super::icon_glyph::AuthIcon;
use super::ring::FocusRing;
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::region::Rect;
use crate::surface::FROSTED;
use crate::surface::auth::{
    BUSY_STOP_MS, BUTTON_HEIGHT, BUTTON_PAD, ICON_BUTTON, ICON_LABEL, ICON_LABEL_GAP, RING,
    SPINNER_FPS, SPINNER_REV_MS,
};
use crate::testfont;
use crate::text::{Face, Text};
use crate::theme::StateColors;

const W: u32 = 320;
const H: u32 = 140;
/// The control's top-left.
const X: u32 = 40;
const Y: u32 = 30;
const BACKDROP: Color = Color {
    r: 40,
    g: 60,
    b: 80,
};

fn text() -> Text {
    // The font's bytes are the same every time; building and parsing them
    // once leaves each caller a fresh `Text` (its own glyph cache) for
    // the cost of an `Arc` clone. Render helpers call this per frame.
    static FONT: std::sync::OnceLock<FontArc> = std::sync::OnceLock::new();
    Text::new(
        FONT.get_or_init(|| FontArc::new(FontVec::try_from_vec(testfont::build()).unwrap()))
            .clone(),
    )
}

fn rgb(c: Color) -> [u8; 3] {
    [c.r, c.g, c.b]
}

fn near(p: [u8; 3], c: Color, tol: u8) -> bool {
    let c = rgb(c);
    (0..3).all(|k| p[k].abs_diff(c[k]) <= tol)
}

fn button(kind: ButtonKind, state: ControlState) -> ButtonView<'static> {
    ButtonView {
        kind,
        state,
        label: "Cancel",
        focus_visible: false,
        elapsed_ms: 0,
        reduced_motion: false,
    }
}

fn icon(state: ControlState) -> IconButtonView<'static> {
    IconButtonView {
        icon: AuthIcon::ShutDown,
        label: "Shut down",
        state,
        focus_visible: false,
        reduced_motion: false,
    }
}

/// A canvas of `w` x `h` washed with the backdrop.
fn canvas_pixels(w: u32, h: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    canvas.fill_rect(Span { x: 0, width: w }, 0, h, BACKDROP);
    pixels
}

fn paint_button(style: FieldStyle, scale: f32, view: &ButtonView<'_>, w: u32, h: u32) -> Vec<u8> {
    let painter = ButtonPainter::new(style, scale);
    let mut pixels = canvas_pixels(w, h);
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    painter.paint(&mut canvas, &mut text(), view, X, Y);
    pixels
}

fn paint_icon(style: FieldStyle, scale: f32, view: &IconButtonView<'_>, w: u32, h: u32) -> Vec<u8> {
    let painter = IconButtonPainter::new(style, scale);
    let mut pixels = canvas_pixels(w, h);
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    painter.paint(&mut canvas, &mut text(), view, X, Y);
    pixels
}

fn at(pixels: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * w + x) * 4) as usize;
    [pixels[i + 2], pixels[i + 1], pixels[i]]
}

/// Whether any pixel in `b` is within `tol` of `c`.
fn any_near(pixels: &[u8], w: u32, b: Rect, c: Color, tol: u8) -> bool {
    (b.y..b.y + b.height).any(|y| (b.x..b.x + b.width).any(|x| near(at(pixels, w, x, y), c, tol)))
}

/// A fill of `solid` at `alpha` over the backdrop.
fn over(solid: Color, alpha: u8) -> Color {
    BACKDROP.mix(solid, alpha)
}

/// A pixel inside the button's pad, left of the label, on its middle row.
fn pad_pixel(pixels: &[u8]) -> [u8; 3] {
    at(pixels, W, X + 8, Y + BUTTON_HEIGHT / 2)
}

// Outcome: each kind fills with its washed role at the frosted tint.

#[test]
fn each_kind_fills_with_its_washed_role_at_the_frosted_tint() {
    for style in [afterglow(), linen()] {
        let s = style;
        for (kind, solid) in [
            (
                ButtonKind::Primary,
                s.surface.mix(s.accent, StateColors::PRESSED),
            ),
            (
                ButtonKind::Danger,
                s.surface.mix(s.urgent, StateColors::PRESSED),
            ),
            (ButtonKind::Quiet, s.surface),
        ] {
            let pixels = paint_button(style, 1.0, &button(kind, ControlState::Rest), W, H);
            let want = over(solid, FROSTED.tint);
            assert!(
                near(pad_pixel(&pixels), want, 2),
                "{kind:?}: {:?} want {want:?}",
                pad_pixel(&pixels)
            );
        }
    }
}

#[test]
fn a_button_is_a_forty_pixel_capsule_padded_around_its_label() {
    let text = text();
    let painter = ButtonPainter::new(afterglow(), 1.0);
    let label = text.measure_face(None, "Cancel", 14.0, Face::weight(500));
    let (w, h) = painter.size(&text, "Cancel");
    assert_eq!(h, BUTTON_HEIGHT);
    // The label's width (less a hair of tracking) plus the pad each side.
    assert!(w.abs_diff(label + 2 * BUTTON_PAD) <= 1, "{w} vs {label}");
    // Never narrower than tall.
    assert_eq!(painter.size(&text, ""), (BUTTON_HEIGHT, BUTTON_HEIGHT));
    // The label is foreground ink inside the box.
    let style = afterglow();
    let pixels = paint_button(
        style,
        1.0,
        &button(ButtonKind::Quiet, ControlState::Rest),
        W,
        H,
    );
    let inner = Rect {
        x: X + BUTTON_PAD,
        y: Y + 8,
        width: w - 2 * BUTTON_PAD,
        height: h - 16,
    };
    assert!(any_near(&pixels, W, inner, style.foreground, 40));
    // The capsule's top-left corner is cut: the backdrop shows there.
    assert!(!near(
        at(&pixels, W, X, Y),
        over(style.surface, FROSTED.tint),
        2
    ));
}

#[test]
fn a_dark_look_lights_the_top_edge_and_casts_the_contact_shadow() {
    let style = afterglow();
    let pixels = paint_button(
        style,
        1.0,
        &button(ButtonKind::Quiet, ControlState::Rest),
        W,
        H,
    );
    let mid = X + 20;
    let top = at(&pixels, W, mid, Y);
    let inside = at(&pixels, W, mid, Y + 4);
    assert!(top[0] > inside[0], "lit edge {top:?} over {inside:?}");
    let below = at(&pixels, W, mid, Y + BUTTON_HEIGHT + 2);
    assert!(below[2] < BACKDROP.b, "shadow {below:?}");
    // High contrast drops the lit edge.
    let mut hc = style;
    hc.high_contrast = true;
    let pixels = paint_button(
        hc,
        1.0,
        &button(ButtonKind::Quiet, ControlState::Rest),
        W,
        H,
    );
    let (top, inside) = (at(&pixels, W, mid, Y), at(&pixels, W, mid, Y + 4));
    let inside = Color {
        r: inside[0],
        g: inside[1],
        b: inside[2],
    };
    // The top row is the 30 % hairline over the fill, and nothing lighter.
    assert!(near(top, inside.mix(hc.foreground, 77), 2), "{top:?}");
}

// Outcome: hover and pressed lay foreground over the fill at the ladder
// steps; bare draws nothing at rest.

#[test]
fn hover_and_pressed_lay_foreground_over_the_fill_at_the_ladder_steps() {
    let s = afterglow();
    for kind in [ButtonKind::Primary, ButtonKind::Quiet, ButtonKind::Danger] {
        let base = match kind {
            ButtonKind::Primary => s.surface.mix(s.accent, StateColors::PRESSED),
            ButtonKind::Danger => s.surface.mix(s.urgent, StateColors::PRESSED),
            _ => s.surface,
        };
        for (state, step) in [
            (ControlState::Hover, StateColors::HOVER),
            (ControlState::Pressed, StateColors::PRESSED),
        ] {
            let pixels = paint_button(s, 1.0, &button(kind, state), W, H);
            let want = over(base.mix(s.foreground, step), FROSTED.tint);
            assert!(near(pad_pixel(&pixels), want, 2), "{kind:?} {state:?}");
        }
    }
}

#[test]
fn a_bare_button_draws_nothing_at_rest_and_only_its_fill_when_hovered() {
    let s = afterglow();
    let rest = paint_button(s, 1.0, &button(ButtonKind::Bare, ControlState::Rest), W, H);
    assert_eq!(pad_pixel(&rest), rgb(BACKDROP));
    // No hairline, no shadow.
    assert_eq!(at(&rest, W, X + 20, Y), rgb(BACKDROP));
    assert_eq!(at(&rest, W, X + 20, Y + BUTTON_HEIGHT + 2), rgb(BACKDROP));
    // Its label still shows.
    let text = text();
    let (w, _) = ButtonPainter::new(s, 1.0).size(&text, "Cancel");
    let inner = Rect {
        x: X,
        y: Y,
        width: w,
        height: BUTTON_HEIGHT,
    };
    assert!(any_near(&rest, W, inner, s.foreground, 40));
    let hover = paint_button(s, 1.0, &button(ButtonKind::Bare, ControlState::Hover), W, H);
    let want = over(
        s.surface.mix(s.foreground, StateColors::HOVER),
        FROSTED.tint,
    );
    assert!(near(pad_pixel(&hover), want, 2));
    assert_eq!(at(&hover, W, X + 20, Y + BUTTON_HEIGHT + 2), rgb(BACKDROP));
}

// Outcome: disabled at 45 %, no shadow.

#[test]
fn a_disabled_button_draws_at_45_percent_with_no_shadow() {
    let s = afterglow();
    let pixels = paint_button(
        s,
        1.0,
        &button(ButtonKind::Primary, ControlState::Disabled),
        W,
        H,
    );
    let solid = s.surface.mix(s.accent, StateColors::PRESSED);
    let want = over(solid, (u32::from(FROSTED.tint) * 45 / 100) as u8);
    assert!(
        near(pad_pixel(&pixels), want, 2),
        "{:?}",
        pad_pixel(&pixels)
    );
    assert_eq!(at(&pixels, W, X + 20, Y + BUTTON_HEIGHT + 3), rgb(BACKDROP));
    // The label is no longer full foreground.
    let text = text();
    let (w, _) = ButtonPainter::new(s, 1.0).size(&text, "Cancel");
    let inner = Rect {
        x: X,
        y: Y,
        width: w,
        height: BUTTON_HEIGHT,
    };
    assert!(!any_near(&pixels, W, inner, s.foreground, 12));
}

// Outcome: busy keeps the width, hides the label, turns a bounded spinner.

#[test]
fn a_busy_button_keeps_its_width_hides_its_label_and_shows_the_spinner() {
    let s = afterglow();
    let text = text();
    let painter = ButtonPainter::new(s, 1.0);
    let (w, h) = painter.size(&text, "Cancel");
    let pixels = paint_button(
        s,
        1.0,
        &button(ButtonKind::Primary, ControlState::Busy),
        W,
        H,
    );
    let spin = painter.spinner_damage(&text, "Cancel", X, Y);
    assert_eq!((spin.width, spin.height), (16, 16));
    assert!(any_near(&pixels, W, spin, s.foreground, 40), "the spinner");
    // Left of the spinner, where the label's first letters sat: no ink.
    let left = Rect {
        x: X + BUTTON_PAD,
        y: Y + 8,
        width: spin.x - X - BUTTON_PAD - 2,
        height: h - 16,
    };
    assert!(!any_near(&pixels, W, left, s.foreground, 60));
    // The box is the same width: its right pad still holds the fill.
    let solid = s.surface.mix(s.accent, StateColors::PRESSED);
    let right = at(&pixels, W, X + w - 8, Y + h / 2);
    assert!(near(right, over(solid, FROSTED.tint), 2));
}

#[test]
fn the_busy_spinner_steps_at_thirty_fps_and_stops_at_busy_stop() {
    let frames = (SPINNER_REV_MS * SPINNER_FPS).div_ceil(1000);
    let step = 360.0 / frames as f32;
    assert_eq!(busy_turn(0, false), 0.0);
    let mut seen = std::collections::BTreeSet::new();
    for ms in (0..SPINNER_REV_MS).step_by(5) {
        let turn = busy_turn(ms, false);
        let k = turn / step;
        assert!((k - k.round()).abs() < 1e-3, "{turn} is a whole frame");
        seen.insert(k.round() as u32);
    }
    assert_eq!(seen.len() as u32, frames, "every frame of a turn shows");
    assert_ne!(
        busy_turn(BUSY_STOP_MS - 50, false),
        busy_turn(BUSY_STOP_MS - 100, false)
    );
    for ms in [BUSY_STOP_MS, BUSY_STOP_MS + 1, u32::MAX] {
        assert_eq!(busy_turn(ms, false), 0.0, "static at {ms}");
    }
    for ms in [0, 450, 5000] {
        assert_eq!(busy_turn(ms, true), 0.0, "reduced motion holds still");
    }
}

// Outcome: icon buttons.

#[test]
fn an_icon_button_is_a_frosted_forty_pixel_circle_with_its_glyph() {
    let s = afterglow();
    let painter = IconButtonPainter::new(s, 1.0);
    assert_eq!(painter.side(), ICON_BUTTON);
    let pixels = paint_icon(s, 1.0, &icon(ControlState::Rest), W, H);
    // The fill near the circle's edge, inside it.
    let inside = at(&pixels, W, X + 4, Y + ICON_BUTTON / 2);
    assert!(near(inside, over(s.surface, FROSTED.tint), 3), "{inside:?}");
    // The glyph is foreground ink in its 20 px box.
    let glyph = Rect {
        x: X + 10,
        y: Y + 10,
        width: 20,
        height: 20,
    };
    assert!(any_near(&pixels, W, glyph, s.foreground, 40));
    // A circle: its box's corner is not the fill.
    assert!(!near(
        at(&pixels, W, X + 1, Y + 1),
        over(s.surface, FROSTED.tint),
        3
    ));
}

#[test]
fn each_icon_draws_its_own_glyph() {
    let s = linen();
    let icons = [
        AuthIcon::Suspend,
        AuthIcon::Restart,
        AuthIcon::ShutDown,
        AuthIcon::SwitchUser,
        AuthIcon::Back,
    ];
    let drawn: Vec<Vec<u8>> = icons
        .iter()
        .map(|&i| {
            let mut v = icon(ControlState::Rest);
            v.icon = i;
            paint_icon(s, 2.0, &v, W, H)
        })
        .collect();
    for (a, pa) in drawn.iter().enumerate() {
        for pb in drawn.iter().skip(a + 1) {
            assert_ne!(pa, pb);
        }
        let glyph = Rect {
            x: X + 20,
            y: Y + 20,
            width: 40,
            height: 40,
        };
        assert!(any_near(pa, W, glyph, s.foreground, 30), "{:?}", icons[a]);
    }
}

#[test]
fn hovering_and_pressing_an_icon_button_step_its_fill() {
    let s = afterglow();
    for (state, step) in [
        (ControlState::Hover, StateColors::HOVER),
        (ControlState::Pressed, StateColors::PRESSED),
    ] {
        let pixels = paint_icon(s, 1.0, &icon(state), W, H);
        let want = over(s.surface.mix(s.foreground, step), FROSTED.tint);
        assert!(
            near(at(&pixels, W, X + 4, Y + ICON_BUTTON / 2), want, 3),
            "{state:?}"
        );
    }
    let disabled = paint_icon(s, 1.0, &icon(ControlState::Disabled), W, H);
    let want = over(s.surface, (u32::from(FROSTED.tint) * 45 / 100) as u8);
    assert!(near(at(&disabled, W, X + 4, Y + ICON_BUTTON / 2), want, 3));
    // Busy is not an icon button's state: it draws as rest.
    assert_eq!(
        paint_icon(s, 1.0, &icon(ControlState::Busy), W, H),
        paint_icon(s, 1.0, &icon(ControlState::Rest), W, H)
    );
}

/// How much ink the glyph box holds: the sum of how far each pixel sits
/// from the pressed fill toward foreground.
fn ink(pixels: &[u8], s: &FieldStyle) -> u32 {
    let fill = over(
        s.surface.mix(s.foreground, StateColors::PRESSED),
        FROSTED.tint,
    );
    let mut sum = 0;
    for y in Y + 8..Y + 32 {
        for x in X + 8..X + 32 {
            let p = at(pixels, W, x, y);
            sum += u32::from(p[0].abs_diff(fill.r));
        }
    }
    sum
}

#[test]
fn pressing_an_icon_button_shrinks_its_glyph_except_under_reduced_motion() {
    let s = linen();
    let pressed = paint_icon(s, 1.0, &icon(ControlState::Pressed), W, H);
    let mut still = icon(ControlState::Pressed);
    still.reduced_motion = true;
    let still = paint_icon(s, 1.0, &still, W, H);
    assert_ne!(pressed, still);
    assert!(
        ink(&pressed, &s) < ink(&still, &s),
        "the pressed glyph is smaller"
    );
}

#[test]
fn a_pressed_glyph_thins_its_line_with_it_as_the_labs_scale_does() {
    // The lab's scale(0.96) shrinks the line with the glyph, so its ink
    // falls to about 0.96² of the still glyph's; a line kept at full width
    // would leave it near 0.96.
    let s = linen();
    for icon_kind in [AuthIcon::ShutDown, AuthIcon::SwitchUser, AuthIcon::Back] {
        let mut view = icon(ControlState::Pressed);
        view.icon = icon_kind;
        let pressed = ink(&paint_icon(s, 1.0, &view, W, H), &s) as f32;
        view.reduced_motion = true;
        let still = ink(&paint_icon(s, 1.0, &view, W, H), &s) as f32;
        let ratio = pressed / still;
        assert!(
            (0.90..0.94).contains(&ratio),
            "{icon_kind:?}: pressed ink is {ratio:.3} of the still glyph's"
        );
    }
}

/// The glyph box's ink-weighted centre, relative to the button's centre.
fn ink_centre(pixels: &[u8], s: &FieldStyle) -> (f32, f32) {
    let fill = rgb(over(
        s.surface.mix(s.foreground, StateColors::PRESSED),
        FROSTED.tint,
    ));
    let (mut sum, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32);
    for y in Y + 6..Y + 34 {
        for x in X + 6..X + 34 {
            let p = at(pixels, W, x, y);
            let w: f32 = (0..3).map(|k| f32::from(p[k].abs_diff(fill[k]))).sum();
            sum += w;
            sx += w * (x as f32 + 0.5);
            sy += w * (y as f32 + 0.5);
        }
    }
    let centre = (X + ICON_BUTTON / 2) as f32;
    let middle = (Y + ICON_BUTTON / 2) as f32;
    (sx / sum - centre, sy / sum - middle)
}

#[test]
fn a_pressed_glyph_shrinks_about_the_buttons_centre() {
    let s = linen();
    for icon_kind in [AuthIcon::ShutDown, AuthIcon::SwitchUser, AuthIcon::Back] {
        let mut view = icon(ControlState::Pressed);
        view.icon = icon_kind;
        let pressed = ink_centre(&paint_icon(s, 1.0, &view, W, H), &s);
        view.reduced_motion = true;
        let still = ink_centre(&paint_icon(s, 1.0, &view, W, H), &s);
        // Scaled to 96 % about the centre, the ink's centre moves to 96 %
        // of its offset: not half a pixel off it.
        let want = (still.0 * 0.96, still.1 * 0.96);
        assert!(
            (pressed.0 - want.0).abs() < 0.1 && (pressed.1 - want.1).abs() < 0.1,
            "{icon_kind:?}: {pressed:?} against {want:?}"
        );
    }
}

#[test]
fn a_keyboard_focused_icon_button_shows_its_label_under_it() {
    let s = afterglow();
    let label = Rect {
        x: X - 20,
        y: Y + ICON_BUTTON + ICON_LABEL_GAP,
        width: ICON_BUTTON + 40,
        height: ICON_LABEL,
    };
    let mut focused = icon(ControlState::Rest);
    focused.focus_visible = true;
    let pixels = paint_icon(s, 1.0, &focused, W, H);
    assert!(any_near(&pixels, W, label, s.foreground, 50), "the label");
    // Unfocused (or focused by the pointer, which is the same view): none,
    // past the button's own shadow.
    let pixels = paint_icon(s, 1.0, &icon(ControlState::Rest), W, H);
    let clear = Rect {
        y: label.y + 4,
        height: label.height - 4,
        ..label
    };
    for y in clear.y..clear.y + clear.height {
        for x in clear.x..clear.x + clear.width {
            assert_eq!(at(&pixels, W, x, y), rgb(BACKDROP), "({x}, {y})");
        }
    }
    // An empty label draws no capsule.
    let mut empty = focused;
    empty.label = "";
    let pixels = paint_icon(s, 1.0, &empty, W, H);
    assert!(!any_near(&pixels, W, clear, s.surface, 30));
}

// Outcome: the focus ring.

#[test]
fn keyboard_focus_rings_a_button_two_pixels_out_with_a_gap_and_a_halo() {
    for style in [afterglow(), linen()] {
        let s = style;
        let mut v = button(ButtonKind::Primary, ControlState::Rest);
        v.focus_visible = true;
        let pixels = paint_button(s, 1.0, &v, W, H);
        let cy = Y + BUTTON_HEIGHT / 2;
        let solid = s.surface.mix(s.accent, StateColors::PRESSED);
        // Left of the box: the gap (the opaque fill), the ring, the halo.
        assert!(near(at(&pixels, W, X - 1, cy), solid, 24), "gap");
        assert!(near(at(&pixels, W, X - 2, cy), solid, 24), "gap");
        assert!(near(at(&pixels, W, X - 3, cy), s.accent, 24), "ring");
        assert!(near(at(&pixels, W, X - 4, cy), s.accent, 24), "ring");
        let halo = at(&pixels, W, X - 5, cy);
        assert!(!near(halo, s.accent, 24), "halo {halo:?}");
        // Unfocused: no ring.
        let pixels = paint_button(
            s,
            1.0,
            &button(ButtonKind::Primary, ControlState::Rest),
            W,
            H,
        );
        assert!(!near(at(&pixels, W, X - 3, cy), s.accent, 40));
    }
}

#[test]
fn high_contrast_widens_the_ring_to_three_pixels() {
    let mut s = afterglow();
    s.high_contrast = true;
    let mut v = icon(ControlState::Rest);
    v.focus_visible = true;
    let pixels = paint_icon(s, 1.0, &v, W, H);
    let cy = Y + ICON_BUTTON / 2;
    for dx in 3..=5 {
        assert!(
            near(at(&pixels, W, X - dx, cy), s.accent, 24),
            "ring at -{dx}"
        );
    }
    assert!(!near(at(&pixels, W, X - 6, cy), s.accent, 24), "halo");
}

#[test]
fn the_ring_reaches_offset_plus_the_widest_ring_plus_the_halo() {
    assert_eq!(
        FocusRing::reach(1.0),
        RING.offset + crate::surface::auth::RING_WIDTH_HIGH_CONTRAST + RING.halo
    );
    assert_eq!(FocusRing::reach(2.0), 2 * FocusRing::reach(1.0));
    assert_eq!(FocusRing::reach(f32::NAN), FocusRing::reach(1.0));
}

// Outcome: text scale.

#[test]
fn text_scale_multiplies_every_size() {
    let text = text();
    let at15 = ButtonPainter::new(afterglow(), 1.5);
    assert_eq!(at15.size(&text, "").1, 60);
    assert_eq!(IconButtonPainter::new(afterglow(), 1.5).side(), 60);
    assert_eq!(ButtonPainter::new(afterglow(), 9.0).size(&text, "").1, 160);
}

// Outcome: damage.

/// Every pixel that differs between `a` and `b` lies inside `r`.
fn changes_inside(a: &[u8], b: &[u8], w: u32, r: Rect, what: &str) {
    for (i, (pa, pb)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
        if pa != pb {
            let (x, y) = (i as u32 % w, i as u32 / w);
            assert!(
                x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height,
                "{what}: ({x}, {y}) changed outside {r:?}"
            );
        }
    }
}

const SCALES: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];

#[test]
fn every_button_state_change_repaints_inside_its_damage_rect() {
    let (w, h) = (560, 260);
    let states = [
        ControlState::Rest,
        ControlState::Hover,
        ControlState::Pressed,
        ControlState::Disabled,
        ControlState::Busy,
    ];
    let kinds = [
        ButtonKind::Primary,
        ButtonKind::Quiet,
        ButtonKind::Danger,
        ButtonKind::Bare,
    ];
    let blank = canvas_pixels(w, h);
    for style in [afterglow(), linen()] {
        for scale in SCALES {
            let text = text();
            let painter = ButtonPainter::new(style, scale);
            let damage = painter.damage(&text, "Cancel", X, Y);
            for kind in kinds {
                for state in states {
                    for focus in [false, true] {
                        let mut v = button(kind, state);
                        v.focus_visible = focus;
                        let drawn = paint_button(style, scale, &v, w, h);
                        // Against an empty backdrop: every pixel the button
                        // draws in any state is inside, so every change is.
                        changes_inside(
                            &blank,
                            &drawn,
                            w,
                            damage,
                            &format!("{kind:?} {state:?} {scale}"),
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_spinner_frame_repaints_only_the_spinners_square() {
    let (w, h) = (560, 260);
    let text = text();
    for scale in SCALES {
        let painter = ButtonPainter::new(afterglow(), scale);
        let square = painter.spinner_damage(&text, "Cancel", X, Y);
        let mut prev: Option<Vec<u8>> = None;
        for ms in [0, 40, 450, 900, BUSY_STOP_MS] {
            let mut v = button(ButtonKind::Primary, ControlState::Busy);
            v.elapsed_ms = ms;
            let drawn = paint_button(afterglow(), scale, &v, w, h);
            if let Some(prev) = &prev {
                changes_inside(prev, &drawn, w, square, &format!("{ms} ms at {scale}"));
            }
            prev = Some(drawn);
        }
    }
}

#[test]
fn every_icon_button_change_repaints_inside_its_damage_rect() {
    let (w, h) = (560, 300);
    let blank = canvas_pixels(w, h);
    for style in [afterglow(), linen()] {
        for scale in SCALES {
            let text = text();
            let painter = IconButtonPainter::new(style, scale);
            let damage = painter.damage(&text, "Shut down", X, Y);
            for state in [
                ControlState::Rest,
                ControlState::Hover,
                ControlState::Pressed,
                ControlState::Disabled,
            ] {
                for focus in [false, true] {
                    let mut v = icon(state);
                    v.focus_visible = focus;
                    let drawn = paint_icon(style, scale, &v, w, h);
                    changes_inside(&blank, &drawn, w, damage, &format!("{state:?} {scale}"));
                }
            }
        }
    }
}

// Outcome: no allocation per paint.

#[test]
fn painting_buttons_allocates_nothing_after_warm_up() {
    let mut text = text();
    let style = afterglow();
    let buttons = ButtonPainter::new(style, 1.5);
    let icons = IconButtonPainter::new(style, 1.5);
    let mut pixels = canvas_pixels(W * 2, H * 2);
    let mut canvas = Canvas::new(&mut pixels, W * 2, H * 2).unwrap();
    let mut views = Vec::new();
    for kind in [
        ButtonKind::Primary,
        ButtonKind::Quiet,
        ButtonKind::Danger,
        ButtonKind::Bare,
    ] {
        for state in [
            ControlState::Rest,
            ControlState::Hover,
            ControlState::Pressed,
            ControlState::Disabled,
            ControlState::Busy,
        ] {
            for focus in [false, true] {
                let mut v = button(kind, state);
                v.focus_visible = focus;
                views.push(v);
            }
        }
    }
    let mut focused = icon(ControlState::Pressed);
    focused.focus_visible = true;
    // Warm the glyph caches.
    for v in &views {
        buttons.paint(&mut canvas, &mut text, v, X, Y);
    }
    icons.paint(&mut canvas, &mut text, &focused, X, Y);
    let (_, allocs) = count_allocations(|| {
        for i in 0..20u32 {
            for v in &views {
                let mut v = *v;
                v.elapsed_ms = i * 33;
                buttons.paint(&mut canvas, &mut text, &v, X, Y);
            }
            icons.paint(&mut canvas, &mut text, &focused, X, Y);
            let _ = buttons.damage(&text, "Cancel", X, Y);
            let _ = icons.damage(&text, "Shut down", X, Y);
        }
    });
    assert_eq!(allocs, 0, "button paint owns no heap");
}

// Outcome: absurd input never panics.

#[test]
fn buttons_survive_absurd_positions_scales_and_labels() {
    let long = "W".repeat(500);
    let mut text = text();
    for scale in [f32::NAN, f32::INFINITY, -3.0, 0.0, 1e9, 1.0] {
        let buttons = ButtonPainter::new(afterglow(), scale);
        let icons = IconButtonPainter::new(linen(), scale);
        let mut pixels = canvas_pixels(64, 32);
        let mut canvas = Canvas::new(&mut pixels, 64, 32).unwrap();
        for label in ["", "x", long.as_str(), "\u{202e}evil\u{0}"] {
            for (x, y) in [
                (0, 0),
                (63, 31),
                (60, 0),
                (u32::MAX, u32::MAX),
                (u32::MAX - 3, 0),
                (0, u32::MAX - 3),
            ] {
                for state in [
                    ControlState::Rest,
                    ControlState::Busy,
                    ControlState::Disabled,
                ] {
                    let mut v = button(ButtonKind::Danger, state);
                    v.label = label;
                    v.focus_visible = true;
                    v.elapsed_ms = u32::MAX;
                    buttons.paint(&mut canvas, &mut text, &v, x, y);
                    let mut iv = icon(state);
                    iv.label = label;
                    iv.focus_visible = true;
                    icons.paint(&mut canvas, &mut text, &iv, x, y);
                }
                let d = buttons.damage(&text, label, x, y);
                let _ = buttons.spinner_damage(&text, label, x, y);
                let i = icons.damage(&text, label, x, y);
                assert!(d.width > 0 && i.width > 0);
            }
        }
    }
}

#[test]
fn a_button_wholly_off_the_canvas_draws_nothing() {
    let (w, h) = (120, 60);
    let blank = canvas_pixels(w, h);
    let mut text = text();
    let buttons = ButtonPainter::new(afterglow(), 1.0);
    let icons = IconButtonPainter::new(afterglow(), 1.0);
    let mut pixels = blank.clone();
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    let mut v = button(ButtonKind::Primary, ControlState::Rest);
    v.focus_visible = true;
    buttons.paint(&mut canvas, &mut text, &v, w + 40, 0);
    buttons.paint(&mut canvas, &mut text, &v, 0, h + 40);
    icons.paint(
        &mut canvas,
        &mut text,
        &icon(ControlState::Rest),
        w + 40,
        h + 40,
    );
    assert_eq!(pixels, blank);
}

#[test]
fn a_focused_icon_button_just_off_the_canvas_still_draws_its_label() {
    let (w, h) = (160, 120);
    let s = afterglow();
    let mut text = text();
    let icons = IconButtonPainter::new(s, 1.0);
    let mut view = icon(ControlState::Rest);
    view.focus_visible = true;
    view.label = "Shut down and power off";
    // Past the right edge by more than the button's own ring and shadow,
    // but its label, wider than the button, reaches back onto the canvas.
    let x = w + 30;
    let damage = icons.damage(&text, view.label, x, 0);
    assert!(damage.x < w, "the premise: the label reaches the canvas");
    let blank = canvas_pixels(w, h);
    let mut pixels = blank.clone();
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    icons.paint(&mut canvas, &mut text, &view, x, 0);
    assert_ne!(pixels, blank, "the label's left end");
    // A text button whose drawing starts at the canvas's right edge draws
    // nothing; one whose box starts on the last column draws.
    let buttons = ButtonPainter::new(s, 1.0);
    let mut v = button(ButtonKind::Primary, ControlState::Rest);
    v.focus_visible = true;
    let left = w - buttons.damage(&text, v.label, w, 0).x;
    for (x, drawn) in [(w + left, false), (w - 1, true)] {
        let mut pixels = blank.clone();
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        buttons.paint(&mut canvas, &mut text, &v, x, 0);
        assert_eq!(pixels != blank, drawn, "at {x}");
    }
}

// Goldens: the pixels of one view per control, pinned.

fn hash(pixels: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in pixels {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

const GOLDEN_PRIMARY_FOCUSED_AFTERGLOW: u64 = 2756568158834956582;
const GOLDEN_DANGER_PRESSED_LINEN: u64 = 13061166526836642986;
const GOLDEN_QUIET_BUSY_AFTERGLOW: u64 = 17818720454176119596;
const GOLDEN_ICON_FOCUSED_LINEN: u64 = 17198024252810499117;

#[test]
fn goldens() {
    let mut v = button(ButtonKind::Primary, ControlState::Rest);
    v.focus_visible = true;
    let primary = hash(&paint_button(afterglow(), 1.0, &v, W, H));
    let danger = hash(&paint_button(
        linen(),
        1.25,
        &button(ButtonKind::Danger, ControlState::Pressed),
        W,
        H,
    ));
    let mut busy = button(ButtonKind::Quiet, ControlState::Busy);
    busy.elapsed_ms = 450;
    let busy = hash(&paint_button(afterglow(), 2.0, &busy, W, H));
    let mut iv = icon(ControlState::Hover);
    iv.focus_visible = true;
    let icon = hash(&paint_icon(linen(), 1.5, &iv, W, H));
    assert_eq!(
        [primary, danger, busy, icon],
        [
            GOLDEN_PRIMARY_FOCUSED_AFTERGLOW,
            GOLDEN_DANGER_PRESSED_LINEN,
            GOLDEN_QUIET_BUSY_AFTERGLOW,
            GOLDEN_ICON_FOCUSED_LINEN
        ]
    );
}

/// Renders the buttons' states in afterglow and linen to PNGs, for the
/// side-by-side with the lab's auth kit sheet: rows of primary, quiet and
/// danger in each state, the icon button in each state, every glyph, and
/// a bare Cancel beside a danger confirm on their capsule. Not a check: run it by hand with
/// `SCOOTUI_PREVIEW_DIR` set (and `SCOOTUI_PREVIEW_FONT` to a font file,
/// else the first well-known one; `SCOOTUI_PREVIEW_FONT_MEDIUM` to its
/// 500 face).
#[cfg(feature = "png")]
#[test]
#[ignore = "writes preview PNGs; run by hand"]
fn write_buttons_previews() {
    use std::path::PathBuf;
    let Ok(dir) = std::env::var("SCOOTUI_PREVIEW_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let font = std::env::var_os("SCOOTUI_PREVIEW_FONT").map(PathBuf::from);
    let mut text = crate::font::text(font.as_deref(), &[]).unwrap();
    // The labels' 500 face, when `SCOOTUI_PREVIEW_FONT_MEDIUM` names one.
    if let Some(medium) = std::env::var_os("SCOOTUI_PREVIEW_FONT_MEDIUM") {
        let medium = crate::font::load(std::path::Path::new(&medium)).unwrap();
        text = text.with_face(500, false, medium.face);
    }
    const SCALE: f32 = 2.0;
    let px = |n: u32| (n as f32 * SCALE) as u32;
    let (w, h) = (px(620), px(580));
    let mut contrast = afterglow();
    contrast.high_contrast = true;
    let looks = [
        (
            "afterglow",
            afterglow(),
            Color::parse("#2b2522").unwrap(),
            Color::parse("#141615").unwrap(),
        ),
        (
            "linen",
            linen(),
            Color::parse("#e9e1d4").unwrap(),
            Color::parse("#d9cfbf").unwrap(),
        ),
        (
            "afterglow-high-contrast",
            contrast,
            Color::parse("#2b2522").unwrap(),
            Color::parse("#141615").unwrap(),
        ),
    ];
    let states: [(&str, ControlState, bool); 6] = [
        ("Rest", ControlState::Rest, false),
        ("Hover", ControlState::Hover, false),
        ("Pressed", ControlState::Pressed, false),
        ("Focus", ControlState::Rest, true),
        ("Disabled", ControlState::Disabled, false),
        ("Busy", ControlState::Busy, false),
    ];
    for (name, style, top, bottom) in looks {
        let buttons = ButtonPainter::new(style, SCALE);
        let icons = IconButtonPainter::new(style, SCALE);
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        {
            let mut canvas = Canvas::new(&mut sheet, w, h).unwrap();
            for y in 0..h {
                let c = top.mix(bottom, (y * 255 / h) as u8);
                canvas.fill_rect(Span { x: 0, width: w }, y, y + 1, c);
            }
            // Buttons: a column per kind, a row per state.
            for (row, (label, state, focus)) in states.iter().enumerate() {
                for (col, kind) in [ButtonKind::Primary, ButtonKind::Quiet, ButtonKind::Danger]
                    .into_iter()
                    .enumerate()
                {
                    let v = ButtonView {
                        kind,
                        state: *state,
                        label,
                        focus_visible: *focus,
                        elapsed_ms: 450,
                        reduced_motion: false,
                    };
                    buttons.paint(
                        &mut canvas,
                        &mut text,
                        &v,
                        px(30 + col as u32 * 130),
                        px(24 + row as u32 * 56),
                    );
                }
            }
            // Icon buttons: shut down in each state.
            for (i, (_, state, focus)) in states.iter().take(5).enumerate() {
                let v = IconButtonView {
                    icon: AuthIcon::ShutDown,
                    label: "Shut down",
                    state: *state,
                    focus_visible: *focus,
                    reduced_motion: false,
                };
                icons.paint(&mut canvas, &mut text, &v, px(440), px(24 + i as u32 * 84));
            }
            // Every glyph, at rest.
            for (i, glyph) in [
                AuthIcon::Suspend,
                AuthIcon::Restart,
                AuthIcon::ShutDown,
                AuthIcon::SwitchUser,
                AuthIcon::Back,
            ]
            .into_iter()
            .enumerate()
            {
                let v = IconButtonView {
                    icon: glyph,
                    label: "",
                    state: ControlState::Rest,
                    focus_visible: false,
                    reduced_motion: false,
                };
                icons.paint(&mut canvas, &mut text, &v, px(30 + i as u32 * 56), px(450));
            }
            // The armed confirm on its group's capsule, as the lab's
            // PowerActions lays it out: 18 px before the question, 10 px
            // after it plus the group's 4 px gap, a bare Cancel
            // (keyboard-focused) and the danger action 4 px apart, 4 px
            // inside the capsule's other sides. PowerPainter draws the
            // real one (auth_previews' power sheet).
            let cancel = ButtonView {
                kind: ButtonKind::Bare,
                state: ControlState::Rest,
                label: "Cancel",
                focus_visible: true,
                elapsed_ms: 0,
                reduced_motion: false,
            };
            let confirm = ButtonView {
                kind: ButtonKind::Danger,
                label: "Shut down",
                focus_visible: false,
                ..cancel
            };
            let question = "Shut down now?";
            let em = 14.0 * SCALE;
            let asked = text.measure_face(None, question, em, Face::BODY);
            let (cancel_w, _) = buttons.size(&text, cancel.label);
            let (confirm_w, _) = buttons.size(&text, confirm.label);
            let left = px(30);
            let group = Rect {
                x: left,
                y: px(516),
                width: px(18) + asked + px(14) + cancel_w + px(4) + confirm_w + px(4),
                height: px(BUTTON_HEIGHT + 8),
            };
            let radius = group.height / 2;
            canvas.fill_rounded_gradient(
                group,
                radius,
                style.surface,
                style.surface,
                super::button::control_alpha(&style),
            );
            canvas.stroke_rounded(
                group,
                radius,
                px(1),
                style.foreground,
                super::button::hairline_alpha(&style),
            );
            let baseline = i64::from(group.y) + text.metrics(em).baseline(group.height);
            text.draw_tracked(
                &mut canvas,
                None,
                question,
                (em, Face::BODY, 0.0),
                i64::from(left + px(18)),
                baseline,
                style.foreground,
                Span { x: 0, width: w },
            );
            let at = left + px(18) + asked + px(14);
            buttons.paint(&mut canvas, &mut text, &cancel, at, px(520));
            let next = at + cancel_w + px(4);
            buttons.paint(&mut canvas, &mut text, &confirm, next, px(520));
        }
        let rgb: Vec<u8> = sheet
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0]])
            .collect();
        let path = dir.join(format!("{name}-buttons-sheet.png"));
        let file = std::fs::File::create(&path).unwrap();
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
}

/// Paint cost per frame for what a lock or greeter screen repaints of its
/// buttons, at 1x and 2x: a timing, not a check. Run by hand in release
/// with `--run-ignored only buttons_paint_timing --no-capture`.
#[test]
#[ignore = "timing; run by hand in release"]
fn buttons_paint_timing() {
    let mut text = text();
    for scale in [1.0f32, 2.0] {
        let buttons = ButtonPainter::new(afterglow(), scale);
        let icons = IconButtonPainter::new(afterglow(), scale);
        let (w, h) = ((W as f32 * scale) as u32, (H as f32 * scale) as u32);
        let mut pixels = canvas_pixels(w, h);
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        let (x, y) = ((X as f32 * scale) as u32, (Y as f32 * scale) as u32);
        let mut focused = button(ButtonKind::Primary, ControlState::Hover);
        focused.focus_visible = true;
        let busy = button(ButtonKind::Quiet, ControlState::Busy);
        let mut icon_focused = icon(ControlState::Rest);
        icon_focused.focus_visible = true;
        let n = 2000u32;
        for (name, v) in [
            ("button, hover + ring", focused),
            ("button, busy frame", busy),
        ] {
            buttons.paint(&mut canvas, &mut text, &v, x, y);
            let start = std::time::Instant::now();
            for i in 0..n {
                let mut v = v;
                v.elapsed_ms = i * 33;
                buttons.paint(&mut canvas, &mut text, &v, x, y);
            }
            eprintln!("scale {scale}: {name}: {:?} per frame", start.elapsed() / n);
        }
        for (name, v) in [
            ("icon, rest", icon(ControlState::Rest)),
            ("icon, ring + label", icon_focused),
        ] {
            icons.paint(&mut canvas, &mut text, &v, x, y);
            let start = std::time::Instant::now();
            for _ in 0..n {
                icons.paint(&mut canvas, &mut text, &v, x, y);
            }
            eprintln!("scale {scale}: {name}: {:?} per frame", start.elapsed() / n);
        }
    }
}
