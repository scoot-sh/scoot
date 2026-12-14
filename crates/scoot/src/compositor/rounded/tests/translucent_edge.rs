//! The corners of a window under a translucent ring: the faint edge every
//! shipped look draws around unfocused windows (`shape.ring-edge`, the
//! look's foreground at a low alpha, 1 px).
//!
//! What is outside such a window's corner is the ring over what lies behind
//! it, not the ring alone, so the corner must anti-alias toward that: each
//! partly covered edge pixel reads `window * coverage + outside * (1 -
//! coverage)`, the same smooth curve an opaque ring of the color the edge
//! shows would give. Two windows side by side, the right one focused; the
//! left one wears the edge. Pinned per pixel against the corner model, at
//! scale 1 (where a hard corner shows) and 2, with the edge and background
//! of afterglow (light edge on dark) and linen (dark edge on light), and
//! once more after the background changes under an unchanged edge. And for
//! an opaque client that sends no alpha channel (`Xrgb8888`), which pixman
//! cannot draw at a partial alpha: there the corner takes the smooth cut,
//! jagged but never dark or see-through.

use super::*;
use crate::cli::RendererKind;
use crate::compositor::decorations::Color;
use crate::compositor::test_support::test_renderer;

/// One shipped look's window chrome: its background, the unfocused edge
/// (`#rrggbbaa`, foreground at `shape.ring-edge`) and its corner radius.
struct Look {
    name: &'static str,
    background: u32,
    edge: u32,
    radius: i32,
}

const AFTERGLOW: Look = Look {
    name: "afterglow",
    background: 0x1513_1aff,
    edge: 0xf1ef_ea24,
    radius: 16,
};

const LINEN: Look = Look {
    name: "linen",
    background: 0xf5f1_f4ff,
    edge: 0x241f_3333,
    radius: 14,
};

fn rgba(hex: u32) -> Color {
    let byte = |shift: u32| f32::from(((hex >> shift) & 0xff) as u8) / 255.0;
    Color::new(byte(24), byte(16), byte(8), byte(0))
}

fn appearance(look: &Look) -> Appearance {
    Appearance {
        corner_radius: look.radius,
        focus_ring_width: 2,
        focus_ring_inactive_width: Some(1),
        focus_ring_inactive_color: rgba(look.edge),
        background_color: rgba(look.background),
        ..Appearance::default()
    }
}

/// Two mapped windows side by side, the right one focused.
fn fixture(look: &Look, scale: f64) -> Fixture {
    let mut fixture = Harness::headless_scaled(appearance(look), CANVAS, scale);
    fixture.spawn(run_client);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    fixture.run(Step::Window { color: WINDOW_BGRA });
    fixture
}

/// Whether this run's renderer can draw an `Xrgb8888` window at a partial
/// alpha: GLES can, pixman cannot (see `rounded/blend.rs`).
fn draws_opaque_buffers_at_alpha() -> bool {
    test_renderer() != RendererKind::Pixman
}

/// The unfocused window's rect, asserted fully on the canvas.
fn unfocused(fixture: &mut Fixture, scale: f64) -> Rect {
    fixture.settle();
    let arrangement = fixture.state.world.arrange();
    assert_eq!(arrangement.placements.len(), 2, "two windows");
    let rect = arrangement
        .placements
        .iter()
        .find(|p| arrangement.focused != Some(p.id))
        .expect("one window is unfocused")
        .rect;
    let logical = (f64::from(CANVAS) / scale).floor() as i32;
    assert!(
        rect.x > 2 && rect.y > 2 && rect.x + rect.w + 2 < logical && rect.y + rect.h + 2 < logical,
        "the unfocused window and its edge must sit on the canvas: {rect:?}"
    );
    rect
}

/// Renders and checks every pixel of the unfocused window's eight corner
/// squares against the model, with the background sampled from the frame.
/// Returns the frame.
fn assert_unfocused_corners(fixture: &mut Fixture, look: &Look, scale: f64, what: &str) -> Vec<u8> {
    assert_unfocused_corners_blending(fixture, look, scale, true, what)
}

/// [`assert_unfocused_corners`] for a window that blends its edge at its
/// coverage when `at_alpha` and takes the smooth cut otherwise.
fn assert_unfocused_corners_blending(
    fixture: &mut Fixture,
    look: &Look,
    scale: f64,
    at_alpha: bool,
    what: &str,
) -> Vec<u8> {
    let rect = unfocused(fixture, scale);
    let pixels = fixture.render();
    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    assert_ne!(bg, WINDOW_BGRA, "{what}: background sample");
    let appearance = &fixture.state.appearance;
    let edge = appearance.focus_ring_inactive_color.to_argb8888();
    assert!(edge[3] < u8::MAX, "{what}: the edge must be translucent");
    let radius = physical_radius(
        look.radius,
        CornerProfile::Circular,
        clip_rect(rect, scale),
        scale,
    );
    assert_corners_match_model_blending(
        &pixels,
        rect,
        scale,
        (radius, 1),
        CornerProfile::Circular,
        (edge, bg),
        at_alpha,
        what,
    );
    pixels
}

/// The ticket's case: an unfocused window under a look's translucent edge,
/// at scale 1 and 2, anti-aliases toward the edge over the background.
#[test]
fn an_unfocused_windows_corners_blend_toward_the_edge_over_the_background() {
    for look in [&AFTERGLOW, &LINEN] {
        for scale in [1.0, 2.0] {
            let mut fixture = fixture(look, scale);
            assert_unfocused_corners(
                &mut fixture,
                look,
                scale,
                &format!("{} at scale {scale}", look.name),
            );
        }
    }
}

/// As smooth as an opaque ring: the unfocused window's corners under the
/// translucent edge match, pixel for pixel, the same window under an
/// opaque ring of the color the edge shows over the background (the
/// pre-edge corner, which was anti-aliased). Within the blend's coverage
/// step (at most 2 levels a channel) on top of the usual rounding.
#[test]
fn a_translucent_edge_anti_aliases_like_an_opaque_ring_of_the_color_it_shows() {
    for look in [&AFTERGLOW, &LINEN] {
        let scale = 1.0;
        let mut fixture = fixture(look, scale);
        let rect = unfocused(&mut fixture, scale);
        let translucent = fixture.render();
        let (edge, bg) = (rgba(look.edge), rgba(look.background));
        let shown = |e: f32, b: f32| e * edge.a + b * (1.0 - edge.a);
        fixture.state.appearance.focus_ring_inactive_color = Color::new(
            shown(edge.r, bg.r),
            shown(edge.g, bg.g),
            shown(edge.b, bg.b),
            1.0,
        );
        fixture.settle();
        let opaque = fixture.render();
        let clip = clip_rect(rect, scale);
        let mut blended = 0;
        for square in corner_squares_of(clip, look.radius) {
            for y in square.loc.y..square.loc.y + square.size.h {
                for x in square.loc.x..square.loc.x + square.size.w {
                    let want = pixel(&opaque, CANVAS, x, y);
                    let got = pixel(&translucent, CANVAS, x, y);
                    assert!(
                        got.iter()
                            .zip(want)
                            .all(|(g, w)| g.abs_diff(w) <= BLEND_TOLERANCE + 2),
                        "{}: translucent edge vs opaque ring at ({x}, {y}): {got:?} vs {want:?}",
                        look.name
                    );
                    let outside = pixel(
                        &opaque,
                        CANVAS,
                        clip.loc.x - 1,
                        clip.loc.y + clip.size.h / 2,
                    );
                    if want != WINDOW_BGRA && want != outside {
                        blended += 1;
                    }
                }
            }
        }
        // A corner of radius r has about 1.4 r partly covered pixels each.
        assert!(
            blended >= 4 * look.radius,
            "{}: only {blended} anti-aliased corner pixels",
            look.name
        );
    }
}

/// The background is part of what the corner blends toward: changing it
/// under an unchanged edge recolors the corners on the next frame.
#[test]
fn changing_the_background_recolors_the_unfocused_corners() {
    let mut fixture = fixture(&LINEN, 1.0);
    assert_unfocused_corners(&mut fixture, &LINEN, 1.0, "linen");
    fixture.state.appearance.background_color = rgba(AFTERGLOW.background);
    let swapped = Look {
        background: AFTERGLOW.background,
        ..LINEN
    };
    assert_unfocused_corners(
        &mut fixture,
        &swapped,
        1.0,
        "linen's edge on afterglow's background",
    );
}

/// The ticket's evidence case: linen's dark edge over dark art, and
/// afterglow's light edge over light art, neither near the look's own
/// background. The corners blend toward the edge over the wallpaper that
/// is really behind them, not over the background color.
#[test]
fn over_art_unlike_the_background_the_corners_blend_toward_the_art() {
    for (look, art) in [
        (&LINEN, [0x10, 0x08, 0x08, 0xFF]),
        (&AFTERGLOW, [0xE8, 0xF0, 0xF4, 0xFF]),
    ] {
        for scale in [1.0, 2.0] {
            let mut fixture = Harness::headless_scaled(appearance(look), CANVAS, scale);
            fixture.spawn(run_client);
            fixture.run(Step::Wallpaper { color: art });
            fixture.run(Step::Window { color: WINDOW_BGRA });
            fixture.run(Step::Window { color: WINDOW_BGRA });
            let pixels = assert_unfocused_corners(
                &mut fixture,
                look,
                scale,
                &format!("{} over art", look.name),
            );
            assert_eq!(
                pixel(&pixels, CANVAS, 0, 0),
                art,
                "{}: the wallpaper must be what the model blends toward",
                look.name
            );
        }
    }
}

/// An opaque client that sends no alpha channel (`Xrgb8888`: most `wl_shm`
/// clients, Xwayland): its unfocused corners keep the right colors, over
/// the background and over art unlike it. GLES blends them exactly; pixman,
/// which would composite such a buffer with `Src` and wipe what is below
/// (dark, see-through specks), takes the smooth cut instead.
#[test]
fn an_opaque_client_with_no_alpha_channel_keeps_its_corner_colors() {
    let at_alpha = draws_opaque_buffers_at_alpha();
    for (look, art) in [
        (&LINEN, None),
        (&AFTERGLOW, None),
        (&LINEN, Some([0x10, 0x08, 0x08, 0xFF])),
        (&AFTERGLOW, Some([0xE8, 0xF0, 0xF4, 0xFF])),
    ] {
        for scale in [1.0, 2.0] {
            let mut fixture = Harness::headless_scaled(appearance(look), CANVAS, scale);
            fixture.spawn(run_client);
            if let Some(color) = art {
                fixture.run(Step::Wallpaper { color });
            }
            fixture.run(Step::OpaqueWindow { color: WINDOW_BGRA });
            fixture.run(Step::OpaqueWindow { color: WINDOW_BGRA });
            assert_unfocused_corners_blending(
                &mut fixture,
                look,
                scale,
                at_alpha,
                &format!(
                    "{} Xrgb8888 at scale {scale}{}",
                    look.name,
                    if art.is_some() { " over art" } else { "" }
                ),
            );
        }
    }
}
