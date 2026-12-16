//! The state ladder in a popup: without one every paint path writes the
//! bytes it always did; with one the frame is the hairline, the rows'
//! fills follow hover, press and selection as the shared surface
//! language's inset rounded rows, and the top edge is lit. A danger row
//! (the power menu's confirm) takes the card's danger fill either way.

use ab_glyph::{FontArc, FontVec};

use super::{Content, Interaction, Layout, Round, paint, paint_depth};
use crate::color::Color;
use crate::paint::{Canvas, Shadow, ShadowSpec};
use crate::testfont;
use crate::text::Text;
use crate::theme::{StateColors, Theme, Tint};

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
    // Recorded at 2542a060e, before `Theme::state` existed, with this exact
    // harness.
    assert_eq!(
        fingerprints(&Theme::default()),
        [0xc5f9_4dee_6a58_d428, 0xfee0_6570_edf1_6320]
    );
}

fn gray(v: u8) -> Color {
    Color { r: v, g: v, b: v }
}

/// The default theme with an opaque ladder whose every color is distinct
/// and none of the theme's own, so a probe names what painted it.
fn laddered() -> Theme {
    Theme {
        state: Some(StateColors {
            hover: Tint::opaque(gray(0x31)),
            pressed: Tint::opaque(gray(0x52)),
            selected: Tint::opaque(gray(0x43)),
            hairline: Tint::opaque(gray(0x24)),
            highlight: Tint::opaque(gray(0x65)),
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

    /// A probe inside row `row`, clear of its label: the middle of the
    /// row, well inside the rounded fill a laddered row takes.
    fn row(&self, row: usize) -> Color {
        let r = self.layout.rows()[row];
        self.at(self.layout.width / 2, r.y0 + (r.y1 - r.y0) / 2)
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
    for (x, y) in [(w / 2, 0), (0, h / 2), (w - 1, h / 2), (w / 2, h - 1)] {
        assert_eq!(shot.at(x, y), state.hairline.color, "frame ({x}, {y})");
    }
    for x in [FRAME, w / 2, w - 1 - FRAME] {
        assert_eq!(
            shot.at(x, FRAME),
            state.highlight.color,
            "lit ({x}, {FRAME})"
        );
    }
    assert_eq!(shot.at(w / 2, FRAME + 1), theme.background);
}

#[test]
fn a_rounded_frame_keeps_its_corners_cut_and_fades_the_lit_edge() {
    let theme = laddered();
    let state = theme.state.unwrap();
    let shot = shoot(&theme, |_, _| Interaction::default(), 10);
    let (w, h) = (shot.layout.width, shot.layout.height);
    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        assert_eq!(alpha(&shot.pixels, w, x, y), 0, "corner ({x}, {y})");
    }
    assert_eq!(shot.at(w / 2, 0), state.hairline.color);
    assert_eq!(shot.at(w / 2, FRAME), state.highlight.color);
    // Past the inner arc (radius 9 inside a 1 px frame) the edge is whole;
    // inside the corner square it fades: an opaque pixel there sits
    // strictly between the background and the light.
    assert_eq!(shot.at(FRAME + 9, FRAME), state.highlight.color);
    let faded = (FRAME..FRAME + 9).any(|x| {
        let c = shot.at(x, FRAME).r;
        alpha(&shot.pixels, w, x, FRAME) == 255
            && c > theme.background.r
            && c < state.highlight.color.r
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
    assert_eq!(rest.row(3), state.selected.color, "the current choice");
    assert_eq!(rest.row(4), theme.background);

    let hovered = shoot(&theme, hover_on(2), 0);
    assert_eq!(hovered.row(2), state.hover.color);
    assert_eq!(hovered.row(4), theme.background);

    // A hovered selected row keeps the stronger step.
    let both = shoot(&theme, hover_on(3), 0);
    assert_eq!(both.row(3), state.selected.color);

    let pressed = shoot(&theme, press_on(4), 0);
    assert_eq!(pressed.row(4), state.pressed.color);
    let pressed = shoot(&theme, press_on(3), 0);
    assert_eq!(pressed.row(3), state.pressed.color);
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
    assert_eq!(slid.row(2), state.hover.color);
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
        assert_eq!(at(w / 2, 0), state.hairline.color, "r{radius} frame");
        assert_eq!(at(0, h / 2), state.hairline.color, "r{radius} side");
        assert_eq!(at(w / 2, FRAME), state.highlight.color, "r{radius} lit");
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
        assert_eq!(
            at(w / 2, r.y0 + (r.y1 - r.y0) / 2),
            state.hover.color,
            "r{radius} hover"
        );
        assert_eq!(alpha(&pixels, w, w / 2, h / 2), 255);
    }
}

/// `under` (premultiplied alpha byte) after a source-over blend at
/// `alpha` of an opaque source: what `Canvas::blend` does to the alpha.
fn over_alpha(under: u8, alpha: u8) -> u8 {
    ((255 * u32::from(alpha) + u32::from(under) * (255 - u32::from(alpha)) + 127) / 255) as u8
}

#[test]
fn a_translucent_ladder_on_a_translucent_popup_is_a_tint_layer_on_the_fill() {
    let theme = Theme {
        state: Some(StateColors::ladder(Theme::default().foreground)),
        ..Theme::default()
    };
    let state = theme.state.unwrap();
    let content = sample();
    let mut layout = Layout::default();
    layout.compute(&content, &text(), EM, PAD, FRAME);
    let (w, h) = (layout.width, layout.height);
    for radius in [0, 10] {
        let round = Round::new(radius, FRAME, w, h);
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
        // The fill keeps the popup's own alpha; the frame and the lit row
        // are their tint over it, each blended once at its own alpha: never
        // opaque, never less opaque than the fill.
        let fill = alpha(&pixels, w, w / 2, h / 2);
        assert_eq!(fill, 200, "r{radius} fill");
        assert_eq!(
            alpha(&pixels, w, w / 2, 0),
            over_alpha(200, state.hairline.alpha),
            "r{radius} frame"
        );
        assert_eq!(
            alpha(&pixels, w, w / 2, FRAME),
            over_alpha(200, state.highlight.alpha),
            "r{radius} lit row"
        );
    }
}

/// A list of plain buttons (none selected), so every row can be hovered.
fn buttons() -> Content {
    let mut content = Content::default();
    for i in 0..8 {
        assert!(content.button(format_args!("a{i}"), "pick", Some(i), false, false));
    }
    content
}

/// `content` painted on the depth path with a gradient fill `fill` and
/// the default ladder of `fg`, hovering `hovered`.
fn gradient_shot(
    content: &Content,
    layout: &Layout,
    background: Color,
    fg: Color,
    fill: (Color, Color),
    hovered: Option<usize>,
) -> Vec<u8> {
    let theme = Theme {
        background,
        foreground: fg,
        state: Some(StateColors::ladder(fg)),
        ..Theme::default()
    };
    let (w, h) = (layout.width, layout.height);
    let interaction = match hovered {
        Some(row) => hover_on(row)(content, layout),
        None => Interaction::default(),
    };
    let round = Round::new(8, FRAME, w, h);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    paint_depth(
        &mut canvas,
        &mut text(),
        &theme,
        content,
        layout,
        &interaction,
        EM,
        &round,
        (0, 0),
        None,
        fill,
        255,
    );
    pixels
}

/// A dark look and a light one, each with the gradient `FillStyle` paints.
fn gradient_looks() -> [(&'static str, Color, Color, (Color, Color)); 2] {
    let dark = Color {
        r: 0x2b,
        g: 0x36,
        b: 0x48,
    };
    let light = gray(0xf0);
    [
        ("dark", dark, gray(0xf6), (dark.mix(gray(255), 26), dark)),
        ("light", light, gray(0x20), (light, light.mix(gray(0), 20))),
    ]
}

#[test]
fn on_a_gradient_hover_moves_every_row_toward_the_foreground() {
    let content = buttons();
    let mut layout = Layout::default();
    layout.compute(&content, &text(), EM, PAD, FRAME);
    let w = layout.width;
    for (name, background, fg, fill) in gradient_looks() {
        let rest = gradient_shot(&content, &layout, background, fg, fill, None);
        for row in 0..content.widgets().len() {
            let hovered = gradient_shot(&content, &layout, background, fg, fill, Some(row));
            let r = layout.rows()[row];
            // The top and bottom of the row's rounded fill, in its middle.
            for y in [r.y0 + 2, r.y1 - 3] {
                let (before, after) = (rgb(&rest, w, w / 2, y), rgb(&hovered, w, w / 2, y));
                let toward = |c: Color| i32::from(fg.r).abs_diff(i32::from(c.r));
                assert!(
                    toward(after) < toward(before),
                    "{name} row {row} y {y}: {before:?} -> {after:?}"
                );
            }
        }
    }
}

#[test]
fn on_a_gradient_the_lit_edge_is_lighter_than_the_row_under_it() {
    let content = buttons();
    let mut layout = Layout::default();
    layout.compute(&content, &text(), EM, PAD, FRAME);
    let w = layout.width;
    for (name, background, fg, fill) in gradient_looks() {
        let pixels = gradient_shot(&content, &layout, background, fg, fill, None);
        let (lit, under) = (
            rgb(&pixels, w, w / 2, FRAME),
            rgb(&pixels, w, w / 2, FRAME + 1),
        );
        assert!(lit.r > under.r, "{name}: lit {lit:?} over {under:?}");
    }
}

#[test]
fn the_default_ladder_is_the_foreground_at_each_step() {
    let fg = Theme::default().foreground;
    let ladder = StateColors::ladder(fg);
    let at = |alpha| Tint { color: fg, alpha };
    assert_eq!(ladder.hover, at(20));
    assert_eq!(ladder.pressed, at(56));
    assert_eq!(ladder.selected, at(46));
    assert_eq!(ladder.hairline, at(26));
    assert_eq!(
        ladder.highlight,
        Tint {
            color: gray(255),
            alpha: 15
        }
    );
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
fn a_tint_parses_six_or_eight_digits_strictly() {
    let c = Color {
        r: 0xcd,
        g: 0xd6,
        b: 0xf4,
    };
    assert_eq!(Tint::parse("#cdd6f4"), Ok(Tint::opaque(c)));
    assert_eq!(
        Tint::parse("#CDD6F414"),
        Ok(Tint {
            color: c,
            alpha: 0x14
        })
    );
    assert_eq!(Tint::parse("#cdd6f414").unwrap().to_string(), "#cdd6f414");
    assert_eq!(Tint::opaque(c).to_string(), "#cdd6f4");
    for bad in [
        "",
        "#",
        "#cdd6f",
        "#cdd6f41",
        "#cdd6f4141",
        "cdd6f414",
        "#cdd6f4g4",
        " #cdd6f4",
        "#cdd6féé",
        "#cdé6f414",
    ] {
        assert!(Tint::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_warm_laddered_popup_allocates_nothing() {
    // Translucent tints: the blended row, frame and lit-edge paths.
    let theme = Theme {
        state: Some(StateColors::ladder(Theme::default().foreground)),
        ..Theme::default()
    };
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

/// Where a laddered button row's fill stops: the shape the row takes.
/// Probes at its edge and inside it, on row `row` of `shot`.
fn edges(shot: &Shot, row: usize) -> (Color, Color, Color, Color) {
    let r = shot.layout.rows()[row];
    let mid = r.y0 + (r.y1 - r.y0) / 2;
    let w = shot.layout.width;
    (
        // Just inside the frame: the popup's own fill, not the row's.
        shot.at(FRAME, mid),
        // The middle of the row: the step.
        shot.at(w / 2, mid),
        // The row's first and last pixel rows: one logical pixel of the
        // popup's fill keeps neighbouring fills apart.
        shot.at(w / 2, r.y0),
        shot.at(w / 2, r.y1 - 1),
    )
}

#[test]
fn with_a_ladder_a_row_fill_is_a_rounded_shape_inset_from_the_frame() {
    let theme = laddered();
    let state = theme.state.unwrap();
    for (name, shot, row, step) in [
        ("hover", shoot(&theme, hover_on(2), 0), 2, state.hover.color),
        (
            "pressed",
            shoot(&theme, press_on(4), 0),
            4,
            state.pressed.color,
        ),
        (
            "selected",
            shoot(&theme, |_, _| Interaction::default(), 0),
            3,
            state.selected.color,
        ),
    ] {
        let (edge, middle, top, bottom) = edges(&shot, row);
        assert_eq!(middle, step, "{name}: the step fills the row");
        assert_eq!(
            edge, theme.background,
            "{name}: the frame side stays the fill"
        );
        assert_eq!(top, theme.background, "{name}: a pixel of fill above");
        assert_eq!(bottom, theme.background, "{name}: a pixel of fill below");
        // The shape's corner is rounded: its corner pixel is not the step.
        let r = shot.layout.rows()[row];
        let reach = crate::surface::ROW_INSET;
        let corner_x = (FRAME + PAD).saturating_sub(reach);
        assert_ne!(
            shot.at(corner_x, r.y0 + 1),
            step,
            "{name}: a rounded corner, not a square"
        );
        // Along the row's middle the shape reaches exactly ROW_INSET past
        // the label's clip on each side (the lab's rows draw the same).
        let mid = r.y0 + (r.y1 - r.y0) / 2;
        let left = FRAME + PAD - reach;
        let right = shot.layout.width - FRAME - PAD + reach;
        assert_eq!(shot.at(left, mid), step, "{name}: the left reach");
        assert_eq!(
            shot.at(left - 1, mid),
            theme.background,
            "{name}: no further"
        );
        assert_eq!(shot.at(right - 1, mid), step, "{name}: the right reach");
        assert_eq!(shot.at(right, mid), theme.background, "{name}: no further");
    }
}

#[test]
fn without_a_ladder_a_hovered_row_keeps_the_edge_to_edge_dim_band() {
    let theme = Theme::default();
    let shot = shoot(&theme, hover_on(2), 0);
    let (edge, middle, top, _) = edges(&shot, 2);
    assert_eq!(middle, theme.dim);
    assert_eq!(edge, theme.dim, "the band reaches the frame");
    assert_eq!(top, theme.dim, "the band fills the row's height");
}

/// One plain row and one danger row, labels short so the middle is clear.
fn with_danger() -> Content {
    let mut content = Content::default();
    assert!(content.button(format_args!("a"), "lock", None, false, true));
    assert!(content.danger(format_args!("p"), "poweroff", true));
    content
}

fn shoot_danger(theme: &Theme, hover: Option<usize>) -> Shot {
    let content = with_danger();
    let mut layout = Layout::default();
    layout.compute(&content, &text(), EM, PAD, FRAME);
    let (w, h) = (layout.width, layout.height);
    let interaction = match hover {
        Some(row) => hover_on(row)(&content, &layout),
        None => Interaction::default(),
    };
    let round = Round::new(0, FRAME, w, h);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    paint(
        &mut canvas,
        &mut text(),
        theme,
        &content,
        &layout,
        &interaction,
        EM,
        &round,
    );
    Shot { layout, pixels }
}

#[test]
fn a_danger_row_is_urgent_over_the_fill_at_the_pressed_step_with_or_without_a_ladder() {
    for (name, theme) in [("plain", Theme::default()), ("laddered", laddered())] {
        let danger = theme.background.mix(theme.urgent, StateColors::PRESSED);
        let rest = shoot_danger(&theme, None);
        let (edge, middle, top, _) = edges(&rest, 1);
        assert_eq!(middle, danger, "{name}: the card's danger fill");
        assert_eq!(edge, theme.background, "{name}: inset from the frame");
        assert_eq!(top, theme.background, "{name}: a pixel of fill above");
        assert_eq!(
            rest.row(0),
            theme.background,
            "{name}: the plain row beside it is unfilled"
        );
        // Under the pointer the ladder's hover step lies over the danger
        // fill (the default ladder of the foreground without one).
        let ladder = theme
            .state
            .unwrap_or_else(|| StateColors::ladder(theme.foreground));
        let hovered = shoot_danger(&theme, Some(1));
        assert_eq!(
            hovered.row(1),
            danger.mix(ladder.hover.color, ladder.hover.alpha),
            "{name}: hover over danger"
        );
    }
}
