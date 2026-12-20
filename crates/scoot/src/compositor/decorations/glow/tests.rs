//! The glow's tables, gates and placement (`decorations/glow.rs`).

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::backend::renderer::element::{Element, Id, Kind};
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::utils::{Physical, Rectangle};

use super::*;
use crate::compositor::decorations::Decorations;

const OUTPUT: OutputId = OutputId(1);

fn key(radius: i32, scale: f64) -> GlowKey {
    GlowKey {
        radius,
        scale_bits: scale.to_bits(),
        color: [255, 255, 255, 255],
        strength_bits: 1.0f32.to_bits(),
    }
}

/// The trimmed reach of an opaque ring color's glow at `strength`.
fn trimmed(strength: f32, scale: f64) -> i32 {
    GlowKey {
        strength_bits: strength.to_bits(),
        ..key(0, scale)
    }
    .reach()
}

/// The alpha bytes of a painted corner tile, row-major.
fn corner_alpha(key: GlowKey, flip_x: bool, flip_y: bool) -> Vec<u8> {
    let side = (key.reach() + key.radius) as usize;
    let mut pixels = vec![0; side * side * 4];
    paint_corner(&mut pixels, key, key.reach(), GLOW_PEAK, flip_x, flip_y);
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| pixel[3])
        .collect()
}

fn edge_alpha(key: GlowKey, outward_first: bool) -> Vec<u8> {
    let mut pixels = vec![0; key.reach() as usize * 4];
    paint_edge(&mut pixels, key, key.reach(), GLOW_PEAK, outward_first);
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| pixel[3])
        .collect()
}

#[test]
fn the_falloff_is_half_at_the_grown_edge_and_none_past_the_blur() {
    let (spread, blur) = (1.0, 12.0);
    // Half strength exactly at the grown edge (and the window does not
    // cover a pixel that far out).
    assert!((falloff(spread, spread, blur) - 0.5).abs() < 1e-12);
    assert_eq!(falloff(spread + blur, spread, blur), 0.0);
    assert_eq!(falloff(spread + blur + 5.0, spread, blur), 0.0);
    // Inside the window it is cut to nothing.
    assert_eq!(falloff(-0.5, spread, blur), 0.0);
    assert_eq!(falloff(-40.0, spread, blur), 0.0);
}

#[test]
fn the_falloff_never_rises_outward() {
    for scale in [1.0, 1.5, 2.0, 3.0] {
        let (spread, blur) = (GLOW_SPREAD * scale, GLOW_BLUR * scale);
        let mut previous = f64::INFINITY;
        // From the first pixel center outside the window outward.
        for step in 0..200 {
            let value = falloff(0.5 + f64::from(step) * 0.25, spread, blur);
            assert!(value <= previous, "rose at step {step}, scale {scale}");
            assert!((0.0..=1.0).contains(&value));
            previous = value;
        }
    }
}

#[test]
fn an_edge_strip_stops_at_its_last_visible_pixel() {
    for scale in [1.0, 1.25, 2.0, 3.0] {
        let key = key(16, scale);
        let inward = edge_alpha(key, false);
        assert_eq!(inward.len() as i32, key.reach());
        assert!(inward[0] > 0, "lit next to the window at scale {scale}");
        assert!(key.reach() <= full_reach(scale));
        assert!(
            *inward.last().unwrap() > 0,
            "last pixel visible, scale {scale}"
        );
        // One pixel further would be fully transparent: nothing is cut.
        let (spread, blur) = (GLOW_SPREAD * scale, GLOW_BLUR * scale);
        let next = 255.0 * GLOW_PEAK * falloff(f64::from(key.reach()) + 0.5, spread, blur);
        assert_eq!(next.round(), 0.0, "scale {scale}");
        assert!(
            inward.windows(2).all(|pair| pair[0] >= pair[1]),
            "monotonic at scale {scale}: {inward:?}"
        );
        // The outward-first strip is the same table reversed.
        let mut outward = edge_alpha(key, true);
        outward.reverse();
        assert_eq!(outward, inward);
    }
}

#[test]
fn the_peak_is_the_labs_alpha_at_the_grown_edge() {
    // One logical pixel past the window, at scale 1, a full-strength glow
    // sits about halfway down its falloff: 0.55 × ~0.5 of white.
    let first = edge_alpha(key(0, 1.0), false)[0];
    let expected = (255.0 * GLOW_PEAK * falloff(0.5, GLOW_SPREAD, GLOW_BLUR)).round() as u8;
    assert_eq!(first, expected);
    assert!((70..=90).contains(&first), "{first}");
}

#[test]
fn the_corners_mirror_each_other_and_meet_the_edges() {
    for (radius, scale) in [(0, 1.0), (16, 1.0), (32, 2.0), (3, 1.5)] {
        let key = key(radius, scale);
        let side = (key.reach() + radius) as usize;
        let top_left = corner_alpha(key, false, false);
        let top_right = corner_alpha(key, true, false);
        let bottom_left = corner_alpha(key, false, true);
        let bottom_right = corner_alpha(key, true, true);
        for y in 0..side {
            for x in 0..side {
                let tl = top_left[y * side + x];
                assert_eq!(tl, top_right[y * side + side - 1 - x]);
                assert_eq!(tl, bottom_left[(side - 1 - y) * side + x]);
                assert_eq!(tl, bottom_right[(side - 1 - y) * side + side - 1 - x]);
                // Symmetric about the diagonal too.
                assert_eq!(tl, top_left[x * side + y], "({x}, {y}) r{radius} s{scale}");
            }
        }
        // On a rounded corner the tile's last column (inside the window's
        // straight top edge band) continues the top strip without a seam:
        // the strip is the same distances from the edge. (A square corner's
        // last column is outside the window, diagonal to its corner.)
        let top = edge_alpha(key, true);
        for (row, want) in top.iter().enumerate().filter(|_| radius > 0) {
            let got = top_left[row * side + side - 1];
            assert!(
                got.abs_diff(*want) <= 1,
                "row {row}: corner {got} vs strip {want} (r{radius} s{scale})"
            );
        }
        // Nothing under the window: a rounded corner's inside is dark.
        if radius > 0 {
            assert_eq!(top_left[(side - 1) * side + side - 1], 0);
        }
        // Dark at the tile's outer corner, diagonally past the reach.
        assert_eq!(top_left[0], 0);
    }
}

#[test]
fn a_rounded_corner_glows_inside_the_cut_but_not_under_the_window() {
    let key = key(16, 1.0);
    let reach = key.reach() as usize;
    let side = reach + 16;
    let alpha = corner_alpha(key, false, false);
    // The window's own corner pixel (outside its arc) glows: the window
    // does not draw there.
    assert!(alpha[reach * side + reach] > 0);
    // Deep inside the arc (the circle's center region) it does not.
    assert_eq!(alpha[(reach + 12) * side + reach + 12], 0);
}

#[test]
fn shading_scales_a_premultiplied_color_without_overflow() {
    assert_eq!(shade([10, 20, 30, 40], 0.0), [0; 4]);
    assert_eq!(shade([255; 4], 1.0), [255; 4]);
    assert_eq!(shade([200, 100, 50, 200], 0.5), [100, 50, 25, 100]);
}

#[test]
fn the_tiles_ring_the_clip_without_overlap() {
    let clip = Rectangle::<i32, Physical>::new((100, 50).into(), (300, 200).into());
    let (radius, reach) = (16, 13);
    let rects = tile_rects(clip, radius, reach);
    let rects: Vec<_> = rects.into_iter().map(|r| r.expect("every tile")).collect();
    // Corners at the clip's corners, grown by the reach outward.
    assert_eq!(rects[0], Rectangle::new((87, 37).into(), (29, 29).into()));
    assert_eq!(rects[3], Rectangle::new((384, 234).into(), (29, 29).into()));
    // Edges between them, `reach` thick, outside the clip.
    assert_eq!(rects[4], Rectangle::new((116, 37).into(), (268, 13).into()));
    assert_eq!(
        rects[5],
        Rectangle::new((116, 250).into(), (268, 13).into())
    );
    assert_eq!(rects[6], Rectangle::new((87, 66).into(), (13, 168).into()));
    assert_eq!(rects[7], Rectangle::new((400, 66).into(), (13, 168).into()));
    for (index, a) in rects.iter().enumerate() {
        for b in &rects[index + 1..] {
            assert!(!a.overlaps(*b), "{a:?} overlaps {b:?}");
        }
        assert!(!a.overlaps(Rectangle::new((116, 66).into(), (268, 168).into())));
    }
    // Their union is the grown rect minus the clip, except the clip's four
    // corner squares (where the window's arc leaves pixels to glow).
    let area: i32 = rects.iter().map(|r| r.size.w * r.size.h).sum();
    let grown = (300 + 2 * reach) * (200 + 2 * reach);
    assert_eq!(area, grown - (300 * 200 - 4 * radius * radius));
}

#[test]
fn a_window_no_wider_than_two_radii_has_no_side_strip() {
    let clip = Rectangle::<i32, Physical>::new((0, 0).into(), (32, 100).into());
    let rects = tile_rects(clip, 16, 13);
    assert!(rects[4].is_none() && rects[5].is_none());
    assert!(rects[6].is_some() && rects[7].is_some());
}

#[test]
fn tiles_at_the_far_end_of_i32_saturate_instead_of_wrapping() {
    let clip =
        Rectangle::<i32, Physical>::new((i32::MAX - 10, i32::MIN + 5).into(), (100, 100).into());
    let rects = tile_rects(clip, 16, 26);
    // The right edge (`x + w`) and the top (`y - reach`) pin at the ends of
    // `i32`; the corners are 16 + 26 square.
    let at = |x: i32, y: i32, w: i32, h: i32| Some(Rectangle::new((x, y).into(), (w, h).into()));
    assert_eq!(rects[0], at(i32::MAX - 36, i32::MIN, 42, 42));
    assert_eq!(rects[1], at(i32::MAX - 16, i32::MIN, 42, 42));
    assert_eq!(rects[3], at(i32::MAX - 16, i32::MIN + 89, 42, 42));
    assert_eq!(rects[4], at(i32::MAX, i32::MIN, 68, 26));
    assert_eq!(rects[7], at(i32::MAX, i32::MIN + 21, 26, 68));
}

#[test]
fn clamp_glow_keeps_the_range_and_turns_nan_off() {
    assert_eq!(clamp_glow(f32::NAN), 0.0);
    assert_eq!(clamp_glow(-1.0), 0.0);
    assert_eq!(clamp_glow(0.35), 0.35);
    assert_eq!(clamp_glow(7.0), 1.0);
    assert_eq!(clamp_glow(f32::INFINITY), 1.0);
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

fn arrangement(placements: Vec<Placement>, focused: Option<u64>) -> Arrangement {
    Arrangement {
        placements,
        focused: focused.map(WindowId),
        focused_output: Some(OUTPUT),
    }
}

fn glowing(radius: i32, glow: f32) -> Appearance {
    Appearance {
        focus_ring_width: 2,
        focus_ring_glow: glow,
        corner_radius: radius,
        ..Appearance::default()
    }
}

/// What a glow call reports: the glowing window and whether it floats.
type Glowed = Option<(WindowId, bool)>;

/// The glow's tiles for one frame: their geometry, and what the call said.
fn frame(
    decorations: &mut Decorations,
    arrangement: &Arrangement,
    appearance: &Appearance,
    scale: f64,
) -> (Vec<Rectangle<i32, Physical>>, Glowed) {
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut tiles = Vec::new();
    let result = decorations.glow_elements(
        arrangement,
        appearance,
        OUTPUT,
        Rect::new(0, 0, 800, 600),
        scale,
        |p| p.rect,
        &mut renderer,
        |tile| tiles.push(tile.geometry),
    );
    (tiles, result)
}

fn two_windows(focused: Option<u64>) -> Arrangement {
    arrangement(
        vec![
            placement(1, Rect::new(20, 20, 300, 400)),
            placement(2, Rect::new(340, 20, 300, 400)),
        ],
        focused,
    )
}

#[test]
fn off_is_no_tiles_and_no_cache() {
    let mut decorations = Decorations::default();
    let (tiles, result) = frame(
        &mut decorations,
        &two_windows(Some(1)),
        &glowing(12, 0.0),
        1.0,
    );
    assert!(tiles.is_empty());
    assert_eq!(result, None);
    assert_eq!(decorations.glow_cached(), 0);
}

#[test]
fn the_focused_window_glows_on_eight_tiles_around_its_rect() {
    let mut decorations = Decorations::default();
    let (tiles, result) = frame(
        &mut decorations,
        &two_windows(Some(2)),
        &glowing(12, 0.35),
        1.0,
    );
    assert_eq!(result, Some((WindowId(2), false)));
    assert_eq!(tiles.len(), 8);
    let reach = trimmed(0.35, 1.0);
    // Top-left corner tile at the focused window's corner, grown outward.
    assert_eq!(tiles[0].loc, (340 - reach, 20 - reach).into());
    // Bounding box of all tiles is the window grown by the reach.
    let union = tiles.iter().copied().reduce(|a, b| a.merge(b)).unwrap();
    assert_eq!(
        union,
        Rectangle::new(
            (340 - reach, 20 - reach).into(),
            (300 + 2 * reach, 400 + 2 * reach).into()
        )
    );
}

#[test]
fn a_square_session_glows_too() {
    let mut decorations = Decorations::default();
    let (tiles, _) = frame(
        &mut decorations,
        &two_windows(Some(1)),
        &glowing(0, 0.35),
        1.0,
    );
    assert_eq!(tiles.len(), 8);
    let reach = trimmed(0.35, 1.0);
    assert_eq!(tiles[0].size, (reach, reach).into());
}

#[test]
fn no_focus_no_ring_fullscreen_hidden_or_elsewhere_is_no_glow() {
    let mut decorations = Decorations::default();
    let on = glowing(12, 0.35);
    assert!(
        frame(&mut decorations, &two_windows(None), &on, 1.0)
            .0
            .is_empty()
    );
    let ringless = Appearance {
        focus_ring_width: 0,
        ..on.clone()
    };
    assert!(
        frame(&mut decorations, &two_windows(Some(1)), &ringless, 1.0)
            .0
            .is_empty()
    );
    // An inactive ring alone does not make a glow: it is the focused ring's.
    let inactive_only = Appearance {
        focus_ring_inactive_width: Some(2),
        ..ringless
    };
    assert!(
        frame(&mut decorations, &two_windows(Some(1)), &inactive_only, 1.0)
            .0
            .is_empty()
    );
    let mut fullscreen = two_windows(Some(1));
    fullscreen.placements[0].fullscreen = true;
    assert!(frame(&mut decorations, &fullscreen, &on, 1.0).0.is_empty());
    let mut hidden = two_windows(Some(1));
    hidden.placements[0].visible = false;
    assert!(frame(&mut decorations, &hidden, &on, 1.0).0.is_empty());
    let mut elsewhere = two_windows(Some(1));
    elsewhere.placements[0].output = OutputId(2);
    assert!(frame(&mut decorations, &elsewhere, &on, 1.0).0.is_empty());
    let transparent = Appearance {
        focus_ring_active_color: Color::new(1.0, 0.0, 0.0, 0.0),
        ..on.clone()
    };
    assert!(
        frame(&mut decorations, &two_windows(Some(1)), &transparent, 1.0)
            .0
            .is_empty()
    );
    let empty = arrangement(vec![placement(1, Rect::new(0, 0, 0, 0))], Some(1));
    assert!(frame(&mut decorations, &empty, &on, 1.0).0.is_empty());
    let none = arrangement(Vec::new(), None);
    assert!(frame(&mut decorations, &none, &on, 1.0).0.is_empty());
}

#[test]
fn a_floating_focused_window_is_reported_as_floating() {
    let mut decorations = Decorations::default();
    let mut arranged = two_windows(Some(2));
    arranged.placements[1].floating = true;
    let (tiles, result) = frame(&mut decorations, &arranged, &glowing(12, 0.35), 1.0);
    assert_eq!(tiles.len(), 8);
    assert_eq!(result, Some((WindowId(2), true)));
}

#[test]
fn a_move_reuses_the_tiles_and_a_reload_or_scale_change_repaints_them() {
    let mut decorations = Decorations::default();
    let on = glowing(12, 0.35);
    frame(&mut decorations, &two_windows(Some(1)), &on, 1.0);
    let commit = decorations.glow.commit;
    // Focus moving to a same-sized, same-colored window: same tiles, same
    // commit (only the geometry moved).
    frame(&mut decorations, &two_windows(Some(2)), &on, 1.0);
    assert_eq!(decorations.glow_cached(), 1);
    assert_eq!(decorations.glow.commit, commit);
    // A stronger glow (a reload) paints a new set and bumps the commit.
    frame(
        &mut decorations,
        &two_windows(Some(2)),
        &glowing(12, 0.6),
        1.0,
    );
    assert_eq!(decorations.glow_cached(), 2);
    assert_ne!(decorations.glow.commit, commit);
    // A scale change does too, and its tiles reach twice as far.
    let (tiles, _) = frame(&mut decorations, &two_windows(Some(2)), &on, 2.0);
    assert_eq!(decorations.glow_cached(), 3);
    assert_eq!(tiles[4].size.h, trimmed(0.35, 2.0));
    assert!(trimmed(0.35, 2.0) > trimmed(0.35, 1.0));
    // Turning it off frees every set.
    frame(
        &mut decorations,
        &two_windows(Some(2)),
        &glowing(12, 0.0),
        2.0,
    );
    assert_eq!(decorations.glow_cached(), 0);
}

#[test]
fn the_cache_is_bounded() {
    let mut decorations = Decorations::default();
    for step in 0..20 {
        let appearance = Appearance {
            focus_ring_active_color: Color::new(f32::from(step as u8) / 20.0, 0.5, 0.5, 1.0),
            ..glowing(12, 0.35)
        };
        frame(&mut decorations, &two_windows(Some(1)), &appearance, 1.0);
    }
    assert_eq!(decorations.glow_cached(), GLOW_CACHE_ENTRIES);
}

#[test]
fn a_corner_past_the_cap_draws_no_glow() {
    let mut decorations = Decorations::default();
    let huge = arrangement(vec![placement(1, Rect::new(0, 0, 4000, 4000))], Some(1));
    let (tiles, result) = frame(&mut decorations, &huge, &glowing(1000, 0.35), 1.0);
    assert!(tiles.is_empty());
    assert_eq!(result, None);
    assert_eq!(decorations.glow_cached(), 0);
}

#[test]
fn the_reach_is_trimmed_to_what_shows() {
    // The shipped strength at scale 1: 12 of the 13 pixels carry alpha.
    assert_eq!(full_reach(1.0), 13);
    assert_eq!(trimmed(0.35, 1.0), 12);
    assert!(trimmed(1.0, 1.0) >= trimmed(0.35, 1.0));
    assert!(trimmed(0.05, 1.0) < trimmed(0.35, 1.0));
    assert!(trimmed(1.0, 1.0) <= full_reach(1.0));
    // A translucent ring color glows less far.
    let faint = GlowKey {
        color: [20, 20, 20, 40],
        strength_bits: 0.35f32.to_bits(),
        ..key(0, 1.0)
    };
    assert!(faint.reach() < trimmed(0.35, 1.0));
}

#[test]
fn a_glow_too_faint_to_show_draws_nothing() {
    let mut decorations = Decorations::default();
    let (tiles, result) = frame(
        &mut decorations,
        &two_windows(Some(1)),
        &glowing(12, 0.0005),
        1.0,
    );
    assert!(tiles.is_empty());
    assert_eq!(result, None);
}

/// Step `step` of a 30-step fade from a white ring at 0.35 to an orange one
/// at 0.6: every step a new key.
fn fade_step(step: u32) -> Appearance {
    let v = step as f32 / 30.0;
    Appearance {
        focus_ring_active_color: Color::new(1.0, 1.0 - v * 0.5, 1.0 - v, 1.0),
        ..glowing(12, 0.35 + 0.25 * v)
    }
}

/// One frame's glow on a renderer that outlives it, as the real loop's
/// does (a fresh renderer would import every texture anew): the tiles are
/// pushed into `tiles` and dropped with it, as a frame's element list is.
fn frame_on(
    decorations: &mut Decorations,
    renderer: &mut PixmanRenderer,
    tiles: &mut Vec<GlowTile<PixmanRenderer>>,
    appearance: &Appearance,
) -> Glowed {
    tiles.clear();
    decorations.glow_elements(
        &two_windows(Some(1)),
        appearance,
        OUTPUT,
        Rect::new(0, 0, 800, 600),
        1.0,
        |p| p.rect,
        renderer,
        |tile| tiles.push(tile),
    )
}

/// The buffer ids behind the scratch set's eight images.
fn scratch_ids(decorations: &Decorations, renderer: &mut PixmanRenderer) -> Vec<Id> {
    let scratch = decorations.glow.scratch.as_ref().expect("a scratch set");
    scratch
        .corners
        .iter()
        .chain(scratch.edges.iter())
        .map(|image| {
            MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                (0.0, 0.0),
                image,
                None,
                None,
                None,
                Kind::Unspecified,
            )
            .expect("pixman imports memory")
            .id()
            .clone()
        })
        .collect()
}

/// A fade's steps never touch the cache: the sets cached before it (the
/// colors focus moves between) are all still there after it, and every
/// step is painted over one scratch set's own buffers. The first frame
/// after it is back on the cache, at the landed key, and drops the scratch.
///
/// Before the scratch (every step through `Glow::images`), the 30 steps
/// filled the cache to its bound and evicted all three warm sets.
#[test]
fn a_fade_repaints_one_scratch_set_and_leaves_the_cache_alone() {
    let mut decorations = Decorations::default();
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut tiles = Vec::new();
    let warm: Vec<Appearance> = [0.2, 0.5, 0.8]
        .into_iter()
        .map(|g| Appearance {
            focus_ring_active_color: Color::new(g, 0.3, 0.3, 1.0),
            ..glowing(12, 0.35)
        })
        .collect();
    for appearance in &warm {
        frame_on(&mut decorations, &mut renderer, &mut tiles, appearance);
    }
    assert_eq!(decorations.glow_cached(), 3);

    decorations.set_chrome_fading(true);
    frame_on(&mut decorations, &mut renderer, &mut tiles, &fade_step(1));
    let ids = scratch_ids(&decorations, &mut renderer);
    for step in 2..30 {
        let commit = decorations.glow.commit;
        let glowed = frame_on(
            &mut decorations,
            &mut renderer,
            &mut tiles,
            &fade_step(step),
        );
        assert_eq!(glowed, Some((WindowId(1), false)), "step {step}");
        assert_eq!(tiles.len(), GLOW_TILES, "step {step}");
        assert_ne!(decorations.glow.commit, commit, "step {step} is new image");
        assert_eq!(decorations.glow_cached(), 3, "step {step} cached nothing");
        assert_eq!(
            scratch_ids(&decorations, &mut renderer),
            ids,
            "step {step} repainted the same buffers"
        );
        // The untrimmed reach, whatever the step's trim.
        assert_eq!(tiles[4].geometry.size.h, full_reach(1.0));
    }
    // A cached key mid-fade is drawn from the cache, not repainted.
    let commit = decorations.glow.commit;
    frame_on(&mut decorations, &mut renderer, &mut tiles, &warm[1]);
    assert_ne!(decorations.glow.commit, commit, "the source changed");
    assert_eq!(tiles[4].geometry.size.h, trimmed(0.35, 1.0));
    for appearance in &warm {
        let key = GlowKey {
            radius: 12,
            scale_bits: 1.0f64.to_bits(),
            color: appearance.focus_ring_active_color.to_argb8888(),
            strength_bits: 0.35f32.to_bits(),
        };
        assert!(
            decorations.glow.cached_images(key).is_some(),
            "{key:?} survived the fade"
        );
    }

    decorations.set_chrome_fading(false);
    frame_on(&mut decorations, &mut renderer, &mut tiles, &fade_step(30));
    assert_eq!(decorations.glow_cached(), 4, "the landed key is cached");
    assert!(!decorations.glow.has_scratch(), "the scratch is dropped");
}

/// A fade step allocates a bounded handful of small blocks, the same count
/// every step: two one-rect damage lists per tile, which the pinned
/// smithay's `RenderContext::draw` requires (the closure returns a `Vec`,
/// and `DamageBag::add` collects it into another, a `FIXME` there), and
/// nothing else. No pixel buffer, no texture, no `Arc`, no
/// cache entry, which a step painted through the cache allocates.
#[test]
fn a_fade_step_allocates_only_the_damage_lists() {
    let mut decorations = Decorations::default();
    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut tiles = Vec::with_capacity(GLOW_TILES);
    let steady = glowing(12, 0.35);
    frame_on(&mut decorations, &mut renderer, &mut tiles, &steady);
    let (_, hit) = scootbg_mem::count_allocations(|| {
        frame_on(&mut decorations, &mut renderer, &mut tiles, &steady)
    });
    let (_, miss) = scootbg_mem::count_allocations(|| {
        frame_on(&mut decorations, &mut renderer, &mut tiles, &fade_step(3))
    });

    decorations.set_chrome_fading(true);
    // The first step builds the scratch; the rest repaint it. Smithay's
    // per-buffer damage history (a bounded `VecDeque`) grows to its limit
    // over the first few repaints, once; count after it has.
    for step in 4..12 {
        frame_on(
            &mut decorations,
            &mut renderer,
            &mut tiles,
            &fade_step(step),
        );
    }
    let steps: Vec<usize> = (12..30)
        .map(|step| {
            scootbg_mem::count_allocations(|| {
                frame_on(
                    &mut decorations,
                    &mut renderer,
                    &mut tiles,
                    &fade_step(step),
                )
            })
            .1
        })
        .collect();
    println!("glow allocations: cache hit {hit}, cache miss {miss}, fade steps {steps:?}");
    assert!(
        steps.iter().all(|&count| count == steps[0]),
        "every step allocates the same: {steps:?}"
    );
    assert!(
        steps[0] <= hit + 2 * GLOW_TILES,
        "a step adds at most two damage lists per tile to a cache hit's \
         {hit}: {steps:?}"
    );
    assert!(
        steps[0] < miss,
        "a step allocates less than painting a set: {} vs {miss}",
        steps[0]
    );
}
