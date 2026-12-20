//! The window shadow on a real renderer and a damage-tracked path.
//!
//! Frames go through a real [`OutputDamageTracker`] on pixman, gathered in
//! the order `render/elements.rs` gathers them (windows, the rings under
//! them, the shadows under the rings), over a white clear so a black shadow
//! shows. Each pixel is checked against the model written out here, and
//! every change is checked to be in the frame's damage against a full
//! repaint read back from a fresh buffer, so a pixel that changed but was
//! left out of the damage fails.
//!
//! The model: the window's rounded rect moved by the preset's offset and
//! blurred by smoothstep across `2 × blur` (scootui's falloff), at the
//! preset's strength, times the share of the pixel the window does not
//! cover, over the white clear.

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::element::{Element, Id, Kind, render_elements};
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{Bind, ExportMem, ImportAll, ImportMem, Offscreen};
use smithay::utils::{Physical, Rectangle, Scale, Transform};

use super::shadow::{ShadowTile, falloff};
use super::{Appearance, Color, Decorations, RingElement, WindowShadow};
use crate::compositor::rounded::mask::{CornerMask, CornerProfile};
use crate::compositor::rounded::{Rounded, clip_rect, physical_radius};

render_elements! {
    Frame<R> where R: ImportAll + ImportMem;
    Solid = SolidColorRenderElement,
    Painted = MemoryRenderBufferRenderElement<R>,
    Window = Rounded<SolidColorRenderElement>,
    Shadow = ShadowTile<R>,
}

const W: i32 = 480;
const H: i32 = 320;
const OUTPUT: OutputId = OutputId(1);
const RADIUS: i32 = 12;
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

thread_local! {
    /// The windows' buffers, per test thread (nextest runs each test in its
    /// own process; `cargo test` gives each its own thread).
    static BUFFERS: std::cell::RefCell<Vec<SolidColorBuffer>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn placement(id: u64, rect: Rect) -> Placement {
    Placement {
        id: WindowId(id),
        output: OUTPUT,
        rect,
        visible: true,
        fullscreen: false,
        maximized: false,
        floating: false,
        requested: Some(rect.size()),
    }
}

/// Two 140 x 140 windows, the first at (40, 60), the second at `second_x`
/// and `second_size`.
fn arrangement(second_x: i32, second_size: i32) -> Arrangement {
    Arrangement {
        placements: vec![
            placement(1, Rect::new(40, 60, 140, 140)),
            placement(2, Rect::new(second_x, 60, second_size, second_size)),
        ],
        focused: Some(WindowId(1)),
        focused_output: Some(OUTPUT),
    }
}

/// No ring, so the shadow is all there is around a window.
fn appearance(style: WindowShadow) -> Appearance {
    Appearance {
        focus_ring_width: 0,
        focus_ring_inactive_width: Some(0),
        corner_radius: RADIUS,
        window_shadow: style,
        ..Appearance::default()
    }
}

/// One frame, front to back: the windows, their rings, then the shadows.
/// `self_decorated` is the caller's CSD verdict for every window.
fn gather(
    decorations: &mut Decorations,
    renderer: &mut PixmanRenderer,
    arrangement: &Arrangement,
    appearance: &Appearance,
    windows: &[[f32; 4]],
    scale: f64,
    self_decorated: bool,
) -> Vec<Frame<PixmanRenderer>> {
    let bounds = Rect::new(
        0,
        0,
        (f64::from(W) / scale) as i32,
        (f64::from(H) / scale) as i32,
    );
    let rings: Vec<Frame<PixmanRenderer>> = decorations
        .elements_rounded(
            arrangement,
            appearance,
            OUTPUT,
            bounds,
            scale,
            |p| p.rect,
            renderer,
            |_| None,
        )
        .into_iter()
        .map(|ring| match ring {
            RingElement::Rect(bar) => Frame::Solid(bar),
            RingElement::Painted(strip) => Frame::Painted(*strip),
        })
        .collect();
    let epoch = Some(decorations.epoch());
    let mut out = Vec::new();
    // One buffer per window for the session, updated in place, so an
    // unchanged window keeps its element and damages nothing.
    BUFFERS.with_borrow_mut(|buffers| {
        buffers.resize_with(arrangement.placements.len(), || {
            SolidColorBuffer::new((1, 1), [0.0, 0.0, 0.0, 0.0])
        });
    });
    for (index, (placement, color)) in arrangement.placements.iter().zip(windows).enumerate() {
        let clip = clip_rect(placement.rect, scale);
        let buffer = BUFFERS.with_borrow_mut(|buffers| {
            buffers[index].update((clip.size.w, clip.size.h), *color);
            buffers[index].clone()
        });
        let surface =
            SolidColorRenderElement::from_buffer(&buffer, clip.loc, 1.0, 1.0, Kind::Unspecified);
        let radius = physical_radius(
            appearance.corner_radius,
            appearance.corner_profile,
            clip,
            scale,
        );
        let corners = decorations.corners(placement.id, epoch, radius, appearance.corner_profile);
        out.push(Frame::Window(
            Rounded::with_mask(surface, clip, corners.mask, corners.smooth)
                .blending(corners.blend)
                .clipped_to(clip),
        ));
    }
    out.extend(rings);
    if decorations.prepare_shadows(arrangement, appearance) {
        for placement in &arrangement.placements {
            decorations.window_shadow(
                placement,
                appearance,
                OUTPUT,
                bounds,
                scale,
                placement.rect,
                self_decorated,
                renderer,
                |tile| out.push(Frame::Shadow(tile)),
            );
        }
    }
    out
}

fn render(
    tracker: &mut OutputDamageTracker,
    renderer: &mut PixmanRenderer,
    age: usize,
    elements: &[Frame<PixmanRenderer>],
) -> Vec<u8> {
    let mut image = renderer
        .create_buffer(Fourcc::Argb8888, (W, H).into())
        .expect("an image");
    let mut framebuffer = renderer.bind(&mut image).expect("a framebuffer");
    tracker
        .render_output(renderer, &mut framebuffer, age, elements, WHITE)
        .expect("a rendered frame");
    let region = Rectangle::new((0, 0).into(), (W, H).into());
    let mapping = renderer
        .copy_framebuffer(&framebuffer, region, Fourcc::Argb8888)
        .expect("a framebuffer readback");
    renderer
        .map_texture(&mapping)
        .expect("mapped pixels")
        .to_vec()
}

fn full(renderer: &mut PixmanRenderer, elements: &[Frame<PixmanRenderer>]) -> Vec<u8> {
    render(
        &mut OutputDamageTracker::new((W, H), 1.0, Transform::Normal),
        renderer,
        0,
        elements,
    )
}

fn at(pixels: &[u8], x: i32, y: i32) -> [u8; 4] {
    let index = ((y * W + x) * 4) as usize;
    pixels[index..index + 4]
        .try_into()
        .expect("four bytes per pixel")
}

const OPAQUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// The shadow tiles of a frame, as `(id, commit, geometry)`.
fn tiles(elements: &[Frame<PixmanRenderer>]) -> Vec<(Id, CommitCounter, Rectangle<i32, Physical>)> {
    elements
        .iter()
        .filter_map(|element| match element {
            Frame::Shadow(tile) => Some((
                tile.id().clone(),
                tile.current_commit(),
                tile.geometry(Scale::from(1.0)),
            )),
            _ => None,
        })
        .collect()
}

/// The coverage the window's own rounded rect gives the physical pixel
/// `(x, y)` (255 inside, 0 outside, the corner mask's curve between).
fn window_coverage(clip: Rectangle<i32, Physical>, mask: &CornerMask, x: i32, y: i32) -> u8 {
    let (x0, y0, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    if x < x0 || y < y0 || x >= x0 + w || y >= y0 + h {
        return 0;
    }
    let cx = (x - x0).min(x0 + w - 1 - x);
    let cy = (y - y0).min(y0 + h - 1 - y);
    mask.coverage(cx, cy)
}

/// Whether the window's staircase cut draws the pixel (its center inside).
fn window_draws(clip: Rectangle<i32, Physical>, mask: &CornerMask, x: i32, y: i32) -> bool {
    let (x0, y0, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    if x < x0 || y < y0 || x >= x0 + w || y >= y0 + h {
        return false;
    }
    let cx = (x - x0).min(x0 + w - 1 - x);
    let cy = (y - y0).min(y0 + h - 1 - y);
    cx >= mask.staircase(cy)
}

/// The rounded box's signed distance (positive outside) at the pixel
/// center `(px, py)`, for a box `(x0, y0, w, h)` rounded by `r`.
fn box_distance(px: f64, py: f64, (x0, y0, w, h): (f64, f64, f64, f64), r: f64) -> f64 {
    let (cx, cy) = (x0 + w / 2.0, y0 + h / 2.0);
    let qx = (px - cx).abs() - (w / 2.0 - r);
    let qy = (py - cy).abs() - (h / 2.0 - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// The model's alpha (0 to 255, before rounding) of the shadow at physical
/// pixel `(x, y)` for a window whose clip is `clip`, rounded by `mask`
/// (the window's corner, built once per frame by the caller rather than per
/// pixel).
fn model_alpha(
    style: WindowShadow,
    scale: f64,
    clip: Rectangle<i32, Physical>,
    mask: &CornerMask,
    x: i32,
    y: i32,
) -> f64 {
    let preset = style.preset().expect("a preset");
    let radius = physical_radius(RADIUS, CornerProfile::Circular, clip, scale);
    let (ox, oy) = (
        (f64::from(preset.offset_x) * scale).round(),
        (f64::from(preset.offset_y) * scale).round(),
    );
    let shape = (
        f64::from(clip.loc.x) + ox,
        f64::from(clip.loc.y) + oy,
        f64::from(clip.size.w),
        f64::from(clip.size.h),
    );
    let d = box_distance(
        f64::from(x) + 0.5,
        f64::from(y) + 0.5,
        shape,
        f64::from(radius),
    );
    let share = falloff(d, f64::from(preset.blur) * scale);
    let uncovered = 1.0 - f64::from(window_coverage(clip, mask, x, y)) / 255.0;
    f64::from(preset.alpha) * share * uncovered
}

#[test]
fn the_soft_and_deep_shadows_follow_the_falloff_model_at_every_pixel() {
    for style in [WindowShadow::Soft, WindowShadow::Deep] {
        for scale in [1.0, 2.0] {
            let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
            let mut decorations = Decorations::default();
            let arrangement = Arrangement {
                placements: vec![placement(1, Rect::new(30, 30, 140, 90))],
                focused: Some(WindowId(1)),
                focused_output: Some(OUTPUT),
            };
            let elements = gather(
                &mut decorations,
                &mut renderer,
                &arrangement,
                &appearance(style),
                &[OPAQUE],
                scale,
                false,
            );
            assert_eq!(tiles(&elements).len(), 8, "{style:?} @{scale}: eight tiles");
            let pixels = full(&mut renderer, &elements);
            let clip = clip_rect(arrangement.placements[0].rect, scale);
            let radius = physical_radius(RADIUS, CornerProfile::Circular, clip, scale);
            let mask = CornerMask::new(radius, CornerProfile::Circular);
            let mut shaded = 0;
            for y in 0..H {
                for x in 0..W {
                    if window_draws(clip, &mask, x, y) {
                        continue;
                    }
                    let alpha = model_alpha(style, scale, clip, &mask, x, y);
                    let want = 255.0 * (1.0 - alpha.round() / 255.0);
                    let got = at(&pixels, x, y);
                    assert!(
                        (f64::from(got[0]) - want).abs() <= 1.5
                            && got[0] == got[1]
                            && got[1] == got[2],
                        "{style:?} @{scale}: ({x}, {y}) is {got:?}, the model {want:.1}"
                    );
                    if got[0] < 255 {
                        shaded += 1;
                    }
                }
            }
            assert!(
                shaded > 1000,
                "{style:?} @{scale}: the shadow shows ({shaded} px)"
            );
            // The drop: more shadow under the window than over it.
            let below = at(
                &pixels,
                (100.0 * scale) as i32,
                clip.loc.y + clip.size.h + 2,
            )[0];
            let above = at(&pixels, (100.0 * scale) as i32, clip.loc.y - 3)[0];
            assert!(
                below < above,
                "{style:?} @{scale}: {below} under, {above} over"
            );
        }
    }
}

#[test]
fn a_translucent_window_never_shows_its_own_shadow_through_its_body() {
    let translucent = [[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 0.0, 0.5]];
    for style in [WindowShadow::Soft, WindowShadow::Deep, WindowShadow::Glow] {
        let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
        let arrangement = arrangement(260, 140);
        let frame = |renderer: &mut PixmanRenderer, style| {
            let mut decorations = Decorations::default();
            let elements = gather(
                &mut decorations,
                renderer,
                &arrangement,
                &appearance(style),
                &translucent,
                1.0,
                false,
            );
            full(renderer, &elements)
        };
        let with = frame(&mut renderer, style);
        let without = frame(&mut renderer, WindowShadow::None);
        let mask = CornerMask::new(RADIUS, CornerProfile::Circular);
        for placement in &arrangement.placements {
            let clip = clip_rect(placement.rect, 1.0);
            for y in clip.loc.y..clip.loc.y + clip.size.h {
                for x in clip.loc.x..clip.loc.x + clip.size.w {
                    if window_coverage(clip, &mask, x, y) == 255 {
                        assert_eq!(
                            at(&with, x, y),
                            at(&without, x, y),
                            "{style:?}: ({x}, {y}) inside window {:?}",
                            placement.id
                        );
                    }
                }
            }
            // And the shadow does show just outside it.
            let below = (clip.loc.x + 70, clip.loc.y + clip.size.h + 1);
            assert_ne!(at(&with, below.0, below.1), at(&without, below.0, below.1));
        }
    }
}

#[test]
fn the_glow_style_is_tinted_with_the_focused_rings_active_color() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let mut appearance = appearance(WindowShadow::Glow);
    appearance.focus_ring_active_color = Color::new(0.0, 0.0, 1.0, 1.0);
    let elements = gather(
        &mut decorations,
        &mut renderer,
        &arrangement(260, 140),
        &appearance,
        &[OPAQUE, OPAQUE],
        1.0,
        false,
    );
    let pixels = full(&mut renderer, &elements);
    // Under the first window's middle, 2 px out: white tinted toward blue,
    // so blue stays full and red and green drop.
    let [b, g, r, _] = at(&pixels, 110, 60 + 140 + 2);
    assert_eq!(b, 255);
    assert!(r < 255 && g < 255 && r == g, "{r} {g} {b}");
}

struct Step {
    what: &'static str,
    second_x: i32,
    second_size: i32,
    appearance: Appearance,
}

#[test]
fn every_shadow_change_is_in_the_frames_damage() {
    let soft = appearance(WindowShadow::Soft);
    let mut glow = appearance(WindowShadow::Glow);
    let mut glow_orange = glow.clone();
    glow.focus_ring_active_color = Color::new(0.0, 0.0, 1.0, 1.0);
    glow_orange.focus_ring_active_color = Color::new(1.0, 0.5, 0.0, 1.0);
    let steps = [
        Step {
            what: "first frame",
            second_x: 260,
            second_size: 140,
            appearance: soft.clone(),
        },
        Step {
            what: "the second window moved",
            second_x: 244,
            second_size: 140,
            appearance: soft.clone(),
        },
        Step {
            what: "the second window grew",
            second_x: 244,
            second_size: 170,
            appearance: soft.clone(),
        },
        Step {
            what: "the style went deep",
            second_x: 244,
            second_size: 170,
            appearance: appearance(WindowShadow::Deep),
        },
        Step {
            what: "the style went glow",
            second_x: 244,
            second_size: 170,
            appearance: glow,
        },
        Step {
            what: "the glow's ring color changed",
            second_x: 244,
            second_size: 170,
            appearance: glow_orange,
        },
        Step {
            what: "the shadow was turned off",
            second_x: 244,
            second_size: 170,
            appearance: appearance(WindowShadow::None),
        },
        Step {
            what: "the shadow came back",
            second_x: 244,
            second_size: 170,
            appearance: soft,
        },
    ];
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let mut tracker = OutputDamageTracker::new((W, H), 1.0, Transform::Normal);
    let mut previous: Option<Vec<u8>> = None;
    for (index, step) in steps.iter().enumerate() {
        let elements = gather(
            &mut decorations,
            &mut renderer,
            &arrangement(step.second_x, step.second_size),
            &step.appearance,
            &[OPAQUE, OPAQUE],
            1.0,
            false,
        );
        let truth = full(&mut renderer, &elements);
        let age = if index == 0 { 0 } else { 1 };
        let tracked = render(&mut tracker, &mut renderer, age, &elements);
        if let Some(before) = &previous {
            let mut changed = 0;
            for y in 0..H {
                for x in 0..W {
                    if at(before, x, y) != at(&truth, x, y) {
                        changed += 1;
                        assert_eq!(
                            at(&tracked, x, y),
                            at(&truth, x, y),
                            "{}: ({x}, {y}) changed but was not repainted",
                            step.what
                        );
                    }
                }
            }
            assert!(changed > 0, "{}: the frame must change", step.what);
        }
        previous = Some(truth);
    }
}

#[test]
fn a_steady_shadowed_frame_redraws_nothing() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let mut tracker = OutputDamageTracker::new((W, H), 1.0, Transform::Normal);
    let appearance = appearance(WindowShadow::Deep);
    for age in [0, 1, 1] {
        let elements = gather(
            &mut decorations,
            &mut renderer,
            &arrangement(260, 140),
            &appearance,
            &[OPAQUE, OPAQUE],
            1.0,
            false,
        );
        let mut image = renderer
            .create_buffer(Fourcc::Argb8888, (W, H).into())
            .expect("an image");
        let mut framebuffer = renderer.bind(&mut image).expect("a framebuffer");
        let rendered = tracker
            .render_output(&mut renderer, &mut framebuffer, age, &elements, WHITE)
            .expect("a rendered frame");
        if age == 1 {
            assert!(
                rendered.damage.is_none(),
                "an unchanged shadow must not damage the frame: {:?}",
                rendered.damage
            );
        }
    }
}

#[test]
fn a_move_or_resize_keeps_the_tiles_ids_and_commit_and_a_style_change_bumps_it() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let mut frame = |second_x, second_size, style| {
        let elements = gather(
            &mut decorations,
            &mut renderer,
            &arrangement(second_x, second_size),
            &appearance(style),
            &[OPAQUE, OPAQUE],
            1.0,
            false,
        );
        tiles(&elements)
    };
    let first = frame(260, 140, WindowShadow::Soft);
    let moved = frame(230, 160, WindowShadow::Soft);
    assert_eq!(first.len(), 16, "eight tiles per window");
    let ids = |tiles: &[(Id, CommitCounter, Rectangle<i32, Physical>)]| {
        tiles
            .iter()
            .map(|(id, commit, _)| (id.clone(), *commit))
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&first), ids(&moved), "the same ids and commits");
    assert_ne!(
        first.iter().map(|t| t.2).collect::<Vec<_>>(),
        moved.iter().map(|t| t.2).collect::<Vec<_>>(),
        "the second window's tiles moved"
    );
    let deep = frame(230, 160, WindowShadow::Deep);
    for ((id, commit, _), (deep_id, deep_commit, _)) in first.iter().zip(&deep) {
        assert_eq!(id, deep_id, "a window keeps its ids");
        assert_ne!(commit, deep_commit, "new images under them bump the commit");
    }
}

#[test]
fn no_shadow_draws_nothing_and_turning_it_off_drops_every_table() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let off = gather(
        &mut decorations,
        &mut renderer,
        &arrangement(260, 140),
        &appearance(WindowShadow::None),
        &[OPAQUE, OPAQUE],
        1.0,
        false,
    );
    assert!(tiles(&off).is_empty());
    assert_eq!(decorations.shadow_state(), (0, 0));
    let on = gather(
        &mut decorations,
        &mut renderer,
        &arrangement(260, 140),
        &appearance(WindowShadow::Soft),
        &[OPAQUE, OPAQUE],
        1.0,
        false,
    );
    assert_eq!(tiles(&on).len(), 16);
    assert_eq!(
        decorations.shadow_state(),
        (1, 2),
        "two windows of one corner share one tile set"
    );
    gather(
        &mut decorations,
        &mut renderer,
        &arrangement(260, 140),
        &appearance(WindowShadow::None),
        &[OPAQUE, OPAQUE],
        1.0,
        false,
    );
    assert_eq!(decorations.shadow_state(), (0, 0));
}

#[test]
fn fullscreen_self_decorated_and_too_small_windows_cast_none() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let soft = appearance(WindowShadow::Soft);
    let mut fullscreen = arrangement(260, 140);
    fullscreen.placements[0].fullscreen = true;
    let elements = gather(
        &mut decorations,
        &mut renderer,
        &fullscreen,
        &soft,
        &[OPAQUE, OPAQUE],
        1.0,
        false,
    );
    assert_eq!(tiles(&elements).len(), 8, "only the windowed one");
    let elements = gather(
        &mut decorations,
        &mut renderer,
        &arrangement(260, 140),
        &soft,
        &[OPAQUE, OPAQUE],
        1.0,
        true,
    );
    assert!(tiles(&elements).is_empty(), "self-decorated windows");
    // 24 x 20: a radius clamped to 10, 10 + 4 + 10 > 20 tall.
    let small = Arrangement {
        placements: vec![placement(1, Rect::new(40, 60, 24, 20))],
        focused: None,
        focused_output: Some(OUTPUT),
    };
    let elements = gather(
        &mut decorations,
        &mut renderer,
        &small,
        &soft,
        &[OPAQUE],
        1.0,
        false,
    );
    assert!(
        tiles(&elements).is_empty(),
        "a window under its corner tiles"
    );
}

#[test]
fn the_shadow_stops_at_the_output_edge() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    // The first window hangs 100 px off the left edge, the second sits
    // entirely past the right one with only its shadow's reach inside.
    let arrangement = Arrangement {
        placements: vec![
            placement(1, Rect::new(-100, 60, 140, 140)),
            placement(2, Rect::new(W + 4, 60, 140, 140)),
        ],
        focused: None,
        focused_output: Some(OUTPUT),
    };
    let elements = gather(
        &mut decorations,
        &mut renderer,
        &arrangement,
        &appearance(WindowShadow::Deep),
        &[OPAQUE, OPAQUE],
        1.0,
        false,
    );
    let output = Rectangle::<i32, Physical>::from_size((W, H).into());
    let cast = tiles(&elements);
    assert!(!cast.is_empty(), "the visible part still casts");
    assert!(
        cast.len() < 16,
        "off-output tiles are dropped: {}",
        cast.len()
    );
    for (_, _, rect) in &cast {
        assert!(rect.overlaps(output), "{rect:?} is off the output");
    }
    // A window wholly past the shadow's reach casts nothing at all.
    let gone = Arrangement {
        placements: vec![placement(1, Rect::new(W + 100, 60, 140, 140))],
        focused: None,
        focused_output: Some(OUTPUT),
    };
    let elements = gather(
        &mut decorations,
        &mut renderer,
        &gone,
        &appearance(WindowShadow::Deep),
        &[OPAQUE],
        1.0,
        false,
    );
    assert!(tiles(&elements).is_empty());
}

#[test]
fn a_closed_window_drops_its_shadow_ids() {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut decorations = Decorations::default();
    let soft = appearance(WindowShadow::Soft);
    gather(
        &mut decorations,
        &mut renderer,
        &arrangement(260, 140),
        &soft,
        &[OPAQUE, OPAQUE],
        1.0,
        false,
    );
    assert_eq!(decorations.shadow_state().1, 2);
    let one = Arrangement {
        placements: vec![placement(1, Rect::new(40, 60, 140, 140))],
        focused: Some(WindowId(1)),
        focused_output: Some(OUTPUT),
    };
    gather(
        &mut decorations,
        &mut renderer,
        &one,
        &soft,
        &[OPAQUE],
        1.0,
        false,
    );
    assert_eq!(decorations.shadow_state().1, 1);
}
