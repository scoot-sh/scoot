//! The state ladder in a popup: without one every paint path writes the
//! bytes it always did; with one the frame is the hairline, the rows'
//! fills follow hover, press and selection, and the top edge is lit.

use ab_glyph::{FontArc, FontVec};

use super::{Content, Interaction, Layout, Round, paint, paint_depth};
use crate::color::Color;
use crate::paint::{Canvas, Shadow, ShadowSpec};
use crate::testfont;
use crate::text::Text;
use crate::theme::{StateColors, Theme};

const EM: f32 = 20.0;
const PAD: u32 = 8;
const FRAME: u32 = 1;

fn text() -> Text {
    Text::new(FontArc::new(
        FontVec::try_from_vec(testfont::build()).unwrap(),
    ))
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn sample() -> Content {
    let mut content = Content::default();
    content.text(format_args!("12 34"));
    content.slider(40, 100, "set");
    content.button(format_args!("a"), "toggle", None, false, false);
    content.button(format_args!("p"), "pick", Some(7), true, false);
    content.button(format_args!("ap"), "pick", Some(8), false, false);
    content
}

/// Every paint path, unthemed, hashed: the hovered row, the pressed row,
/// square and rounded, and the depth path solid, gradient, translucent
/// and shadowed.
fn fingerprints(theme: &Theme) -> [u64; 2] {
    let content = sample();
    let mut layout = Layout::default();
    layout.compute(&content, &text(), EM, PAD, FRAME);
    let (w, h) = (layout.width, layout.height);
    let mid = |row: usize| {
        let r = layout.rows()[row];
        i64::from(r.y0 + (r.y1 - r.y0) / 2)
    };
    let mut hovered = Interaction::default();
    hovered.motion(&content, &layout, i64::from(w / 2), mid(2));
    let mut pressed = Interaction::default();
    pressed.press(&content, &layout, i64::from(w / 2), mid(4));
    let mut plain = 0u64;
    for interaction in [&hovered, &pressed] {
        for radius in [0, 6, 12] {
            let round = Round::new(radius, FRAME, w, h);
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
            paint(
                &mut canvas,
                &mut text(),
                theme,
                &content,
                &layout,
                interaction,
                EM,
                &round,
            );
            plain = plain.wrapping_mul(31).wrapping_add(fnv(&pixels));
        }
    }
    let shadow = Shadow::new(ShadowSpec {
        offset_x: 0,
        offset_y: 4,
        blur: 8,
        alpha: 90,
    });
    let pad = shadow.pad();
    let (sw, sh) = (w + pad.left + pad.right, h + pad.top + pad.bottom);
    let light = theme.background.mix(
        Color {
            r: 255,
            g: 255,
            b: 255,
        },
        26,
    );
    let mut depth = 0u64;
    for interaction in [&hovered, &pressed] {
        for radius in [0, 12] {
            let round = Round::new(radius, FRAME, w, h);
            for (fill, opacity, shadowed) in [
                ((theme.background, theme.background), 255, false),
                ((light, theme.background), 255, false),
                ((theme.background, theme.background), 200, false),
                ((light, theme.background), 230, true),
            ] {
                let mut pixels = vec![0u8; (sw * sh * 4) as usize];
                let mut canvas = Canvas::new(&mut pixels, sw, sh).unwrap();
                let tables = shadowed.then_some((&shadow, Color { r: 0, g: 0, b: 0 }, radius));
                paint_depth(
                    &mut canvas,
                    &mut text(),
                    theme,
                    &content,
                    &layout,
                    interaction,
                    EM,
                    &round,
                    (pad.left, pad.top),
                    tables,
                    fill,
                    opacity,
                );
                depth = depth.wrapping_mul(31).wrapping_add(fnv(&pixels));
            }
        }
    }
    [plain, depth]
}

#[test]
fn without_a_state_ladder_every_paint_path_writes_the_bytes_main_did() {
    // Recorded on `main` at 2542a060e (before `Theme::state`) with this
    // exact harness.
    assert_eq!(
        fingerprints(&Theme::default()),
        [0xc5f9_4dee_6a58_d428, 0xfee0_6570_edf1_6320]
    );
}

fn gray(v: u8) -> Color {
    Color { r: v, g: v, b: v }
}

/// The default theme with a ladder whose every color is distinct and
/// none of the theme's own, so a probe names what painted it.
fn laddered() -> Theme {
    Theme {
        state: Some(StateColors {
            hover: gray(0x31),
            pressed: gray(0x52),
            selected: gray(0x43),
            hairline: gray(0x24),
            highlight: gray(0x65),
        }),
        ..Theme::default()
    }
}

fn rgb(pixels: &[u8], w: u32, x: u32, y: u32) -> Color {
    let at = ((y * w + x) * 4) as usize;
    Color {
        r: pixels[at + 2],
        g: pixels[at + 1],
        b: pixels[at],
    }
}

fn alpha(pixels: &[u8], w: u32, x: u32, y: u32) -> u8 {
    pixels[((y * w + x) * 4 + 3) as usize]
}

struct Shot {
    layout: Layout,
    pixels: Vec<u8>,
}

impl Shot {
    fn at(&self, x: u32, y: u32) -> Color {
        rgb(&self.pixels, self.layout.width, x, y)
    }

    /// A probe inside row `row`, clear of its label (the right side).
    fn row(&self, row: usize) -> Color {
        let r = self.layout.rows()[row];
        self.at(self.layout.width - 3, r.y0 + 1)
    }
}

fn shoot(
    theme: &Theme,
    interaction: impl Fn(&Content, &Layout) -> Interaction,
    radius: u32,
) -> Shot {
    let content = sample();
    let mut layout = Layout::default();
    layout.compute(&content, &text(), EM, PAD, FRAME);
    let (w, h) = (layout.width, layout.height);
    let state = interaction(&content, &layout);
    let round = Round::new(radius, FRAME, w, h);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    paint(
        &mut canvas,
        &mut text(),
        theme,
        &content,
        &layout,
        &state,
        EM,
        &round,
    );
    Shot { layout, pixels }
}

fn mid(layout: &Layout, row: usize) -> i64 {
    let r = layout.rows()[row];
    i64::from(r.y0 + (r.y1 - r.y0) / 2)
}

fn hover_on(row: usize) -> impl Fn(&Content, &Layout) -> Interaction {
    move |content, layout| {
        let mut state = Interaction::default();
        state.motion(
            content,
            layout,
            i64::from(layout.width / 2),
            mid(layout, row),
        );
        state
    }
}

fn press_on(row: usize) -> impl Fn(&Content, &Layout) -> Interaction {
    move |content, layout| {
        let mut state = Interaction::default();
        state.press(
            content,
            layout,
            i64::from(layout.width / 2),
            mid(layout, row),
        );
        state
    }
}

#[test]
fn the_frame_is_the_hairline_and_the_top_edge_is_lit() {
    let theme = laddered();
    let state = theme.state.unwrap();
    let shot = shoot(&theme, |_, _| Interaction::default(), 0);
    let (w, h) = (shot.layout.width, shot.layout.height);
    // The frame, all four sides.
    for (x, y) in [(w / 2, 0), (0, h / 2), (w - 1, h / 2), (w / 2, h - 1)] {
        assert_eq!(shot.at(x, y), state.hairline, "frame ({x}, {y})");
    }
    // The first row inside the frame is lit across, square corners.
    for x in [FRAME, w / 2, w - 1 - FRAME] {
        assert_eq!(shot.at(x, FRAME), state.highlight, "lit ({x}, {FRAME})");
    }
    // Below it, the background.
    assert_eq!(shot.at(w / 2, FRAME + 1), theme.background);
}

#[test]
fn a_rounded_frame_keeps_its_corners_cut_and_fades_the_lit_edge() {
    let theme = laddered();
    let state = theme.state.unwrap();
    let shot = shoot(&theme, |_, _| Interaction::default(), 10);
    let (w, h) = (shot.layout.width, shot.layout.height);
    // Transparent corners, opaque middle, the hairline at the top's middle.
    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        assert_eq!(alpha(&shot.pixels, w, x, y), 0, "corner ({x}, {y})");
    }
    assert_eq!(shot.at(w / 2, 0), state.hairline);
    assert_eq!(shot.at(w / 2, FRAME), state.highlight);
    // Past the inner arc (radius 9 inside a 1 px frame) the edge is whole;
    // inside the corner square it fades: an opaque pixel there sits
    // strictly between the background and the light.
    assert_eq!(shot.at(FRAME + 9, FRAME), state.highlight);
    let faded = (FRAME..FRAME + 9).any(|x| {
        let c = shot.at(x, FRAME).r;
        alpha(&shot.pixels, w, x, FRAME) == 255 && c > theme.background.r && c < state.highlight.r
    });
    assert!(faded, "the lit edge fades across the corner");
}

#[test]
fn hover_press_and_selection_fill_their_rows_with_their_steps() {
    let theme = laddered();
    let state = theme.state.unwrap();
    // Rows: 0 text, 1 slider, 2 button, 3 selected button, 4 button.
    let rest = shoot(&theme, |_, _| Interaction::default(), 0);
    assert_eq!(rest.row(2), theme.background, "a resting row is unfilled");
    assert_eq!(rest.row(3), state.selected, "the current choice");
    assert_eq!(rest.row(4), theme.background);

    let hovered = shoot(&theme, hover_on(2), 0);
    assert_eq!(hovered.row(2), state.hover);
    assert_eq!(hovered.row(4), theme.background);

    // A hovered selected row keeps the stronger step.
    let both = shoot(&theme, hover_on(3), 0);
    assert_eq!(both.row(3), state.selected);

    let pressed = shoot(&theme, press_on(4), 0);
    assert_eq!(pressed.row(4), state.pressed);
    // Pressing the selected row shows the press.
    let pressed = shoot(&theme, press_on(3), 0);
    assert_eq!(pressed.row(3), state.pressed);
}

#[test]
fn a_press_that_slid_off_its_row_is_no_longer_shown_pressed() {
    let theme = laddered();
    let state = theme.state.unwrap();
    let slid = shoot(
        &theme,
        |content, layout| {
            let mut s = Interaction::default();
            let x = i64::from(layout.width / 2);
            s.press(content, layout, x, mid(layout, 4));
            s.motion(content, layout, x, mid(layout, 2));
            assert_eq!(s.pressed(), None);
            s
        },
        0,
    );
    // The armed row is unfilled; the row under the pointer is hovered.
    assert_eq!(slid.row(4), theme.background);
    assert_eq!(slid.row(2), state.hover);
}

#[test]
fn the_depth_path_paints_the_ladder_over_its_gradient() {
    let theme = laddered();
    let state = theme.state.unwrap();
    let content = sample();
    let mut layout = Layout::default();
    layout.compute(&content, &text(), EM, PAD, FRAME);
    let (w, h) = (layout.width, layout.height);
    let top = theme.background.mix(gray(255), 26);
    for radius in [0, 10] {
        let round = Round::new(radius, FRAME, w, h);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
        let interaction = hover_on(2)(&content, &layout);
        paint_depth(
            &mut canvas,
            &mut text(),
            &theme,
            &content,
            &layout,
            &interaction,
            EM,
            &round,
            (0, 0),
            None,
            (top, theme.background),
            255,
        );
        let at = |x, y| rgb(&pixels, w, x, y);
        assert_eq!(at(w / 2, 0), state.hairline, "r{radius} frame");
        assert_eq!(at(0, h / 2), state.hairline, "r{radius} side");
        assert_eq!(at(w / 2, FRAME), state.highlight, "r{radius} lit");
        // The gradient under the frame, not a `dim` ring: the rows inside
        // are the outer shape's gradient.
        let second = at(w / 2, FRAME + 1);
        assert!(
            second.r > theme.background.r && second.r <= top.r,
            "r{radius} {second:?}"
        );
        assert_eq!(
            at(w / 2, h - 1 - FRAME),
            crate::paint::row_color(top, theme.background, h - 1 - FRAME, h),
            "r{radius} bottom"
        );
        let r = layout.rows()[2];
        assert_eq!(at(w - 3, r.y0 + 1), state.hover, "r{radius} hover");
        assert_eq!(alpha(&pixels, w, w / 2, h / 2), 255);
    }
}

#[test]
fn a_translucent_depth_popup_keeps_its_hairline_translucent() {
    let theme = laddered();
    let content = sample();
    let mut layout = Layout::default();
    layout.compute(&content, &text(), EM, PAD, FRAME);
    let (w, h) = (layout.width, layout.height);
    let round = Round::new(0, FRAME, w, h);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    paint_depth(
        &mut canvas,
        &mut text(),
        &theme,
        &content,
        &layout,
        &Interaction::default(),
        EM,
        &round,
        (0, 0),
        None,
        (theme.background, theme.background),
        200,
    );
    // Neither the frame nor the lit edge turns the popup opaque past what
    // the fill's own translucency stacks to.
    for (x, y) in [(w / 2, 0), (w / 2, FRAME), (w / 2, h / 2)] {
        assert!(alpha(&pixels, w, x, y) < 255, "({x}, {y})");
    }
}

#[test]
fn the_default_ladder_is_the_foreground_at_each_step_over_the_surface() {
    let theme = Theme::default();
    let ladder = StateColors::ladder(theme.background, theme.foreground);
    assert_eq!(ladder.hover, theme.background.mix(theme.foreground, 20));
    assert_eq!(ladder.pressed, theme.background.mix(theme.foreground, 56));
    assert_eq!(ladder.selected, theme.background.mix(theme.foreground, 46));
    assert_eq!(ladder.hairline, theme.background.mix(theme.foreground, 26));
    assert_eq!(ladder.highlight, theme.background.mix(gray(255), 15));
    // Each step is the look format's alpha, rounded as scoot-look does.
    for (step, alpha) in [
        (StateColors::HOVER, 0.08),
        (StateColors::PRESSED, 0.22),
        (StateColors::SELECTED, 0.18),
        (StateColors::HAIRLINE, 0.10),
        (StateColors::HIGHLIGHT, 0.06),
    ] {
        assert_eq!(f64::from(step), (alpha * 255.0f64).round(), "{alpha}");
    }
}

#[test]
fn a_warm_laddered_popup_allocates_nothing() {
    let theme = laddered();
    let content = sample();
    let mut text = text();
    let mut layout = Layout::default();
    layout.compute(&content, &text, EM, PAD, FRAME);
    let (w, h) = (layout.width, layout.height);
    let sharp = Round::new(0, FRAME, w, h);
    let arc = Round::new(12, FRAME, w, h);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut state = Interaction::default();
    let x = i64::from(w / 2);
    let frame = |text: &mut Text, state: &Interaction, pixels: &mut Vec<u8>, round: &Round| {
        let mut canvas = Canvas::new(pixels, w, h).unwrap();
        paint(
            &mut canvas,
            text,
            &theme,
            &content,
            &layout,
            state,
            EM,
            round,
        );
        let mut canvas = Canvas::new(pixels, w, h).unwrap();
        paint_depth(
            &mut canvas,
            text,
            &theme,
            &content,
            &layout,
            state,
            EM,
            round,
            (0, 0),
            None,
            (theme.background, theme.background),
            230,
        );
    };
    for round in [&sharp, &arc] {
        frame(&mut text, &state, &mut pixels, round);
    }
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for i in 0..100usize {
            let y = mid(&layout, 2 + i % 3);
            state.motion(&content, &layout, x, y);
            state.press(&content, &layout, x, y);
            let round = if i % 2 == 0 { &sharp } else { &arc };
            frame(&mut text, &state, &mut pixels, round);
            state.release(&content, &layout, x, y);
        }
    });
    assert_eq!(allocations, 0);
}
