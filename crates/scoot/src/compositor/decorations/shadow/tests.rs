//! The shadow's pure parts: the config spelling, the presets it reads, the
//! glow style's color, the tile geometry and where the tiles go.

use smithay::utils::{Physical, Rectangle};

use super::*;
use crate::compositor::decorations::Color;

fn key(style: WindowShadow, radius: i32, scale: f64) -> ShadowKey {
    ShadowKey {
        radius,
        profile: CornerProfile::Circular,
        scale_bits: scale.to_bits(),
        style,
        color: [0, 0, 0, 0xff],
    }
}

#[test]
fn the_four_shadow_names_parse_and_nothing_else_does() {
    for style in [
        WindowShadow::None,
        WindowShadow::Soft,
        WindowShadow::Deep,
        WindowShadow::Glow,
    ] {
        assert_eq!(WindowShadow::parse(style.name()), Some(style));
    }
    for bad in ["", "Soft", "huge", " soft", "glow "] {
        assert_eq!(WindowShadow::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn every_style_but_none_reads_the_looks_shared_preset() {
    assert_eq!(WindowShadow::None.preset(), None);
    for style in [WindowShadow::Soft, WindowShadow::Deep, WindowShadow::Glow] {
        assert_eq!(
            style.preset(),
            scoot_look::shadow::preset(style.name()),
            "{style:?}"
        );
        assert!(style.preset().is_some(), "{style:?}");
    }
}

#[test]
fn soft_and_deep_are_black_and_glow_takes_the_focused_rings_active_color() {
    let appearance = Appearance {
        focus_ring_active_color: Color::new(1.0, 0.5, 0.0, 1.0),
        ..Appearance::default()
    };
    for style in [WindowShadow::Soft, WindowShadow::Deep] {
        assert_eq!(shadow_color(style, &appearance), [0, 0, 0, 0xff]);
    }
    assert_eq!(
        shadow_color(WindowShadow::Glow, &appearance),
        appearance.focus_ring_active_color.to_argb8888()
    );
}

#[test]
fn the_soft_geometry_reaches_its_blur_past_the_offset_shape() {
    let geometry = key(WindowShadow::Soft, 12, 1.0)
        .geometry()
        .expect("soft draws");
    assert_eq!(geometry.offset, (0, 4));
    assert_eq!(geometry.blur, 12.0);
    // Top, right, bottom, left: the 4 px drop moves 4 px of reach from the
    // top to the bottom.
    assert_eq!(geometry.pad, [8, 12, 16, 12]);
    // The top corners reach 4 px further in, where the offset shape's
    // corner still curves.
    assert_eq!(geometry.inset, [16, 12, 12, 12]);
}

#[test]
fn the_geometry_scales_with_the_output() {
    let one = key(WindowShadow::Deep, 0, 1.0).geometry().expect("deep");
    let two = key(WindowShadow::Deep, 0, 2.0).geometry().expect("deep");
    assert_eq!(two.offset, (one.offset.0 * 2, one.offset.1 * 2));
    assert_eq!(two.blur, one.blur * 2.0);
    assert_eq!(two.pad, one.pad.map(|pad| pad * 2));
}

#[test]
fn none_and_a_transparent_color_have_no_geometry() {
    assert!(key(WindowShadow::None, 12, 1.0).geometry().is_none());
    let mut clear = key(WindowShadow::Glow, 12, 1.0);
    clear.color = [0, 0, 0, 0];
    assert!(clear.geometry().is_none());
}

fn area(rect: Rectangle<i32, Physical>) -> i64 {
    i64::from(rect.size.w) * i64::from(rect.size.h)
}

#[test]
fn the_tiles_cover_the_shadows_reach_once_and_leave_the_body_alone() {
    for (style, radius, scale) in [
        (WindowShadow::Soft, 12, 1.0),
        (WindowShadow::Deep, 16, 1.0),
        (WindowShadow::Glow, 10, 2.0),
        (WindowShadow::Soft, 0, 1.0),
    ] {
        let geometry = key(style, radius, scale).geometry().expect("draws");
        let clip = Rectangle::<i32, Physical>::new((100, 80).into(), (300, 200).into());
        let rects = tile_rects(clip, &geometry).expect("big enough");
        let tiles: Vec<_> = rects.iter().flatten().copied().collect();
        // No two tiles overlap: a pixel is composited once.
        for (i, a) in tiles.iter().enumerate() {
            for b in &tiles[i + 1..] {
                assert!(!a.overlaps(*b), "{style:?}: {a:?} overlaps {b:?}");
            }
        }
        // Together they are the reach rect minus what the window keeps to
        // itself (all of it but its four corner insets): nothing missing,
        // nothing extra.
        let [pad_t, pad_r, pad_b, pad_l] = geometry.pad;
        let [in_t, in_r, in_b, in_l] = geometry.inset;
        let outer = i64::from(300 + pad_l + pad_r) * i64::from(200 + pad_t + pad_b);
        let kept = 300 * 200 - i64::from(in_l + in_r) * i64::from(in_t + in_b);
        let covered: i64 = tiles.iter().map(|t| area(*t)).sum();
        assert_eq!(
            covered,
            outer - kept,
            "{style:?} at radius {radius}, scale {scale}"
        );
        for tile in &tiles {
            let middle = Rectangle::<i32, Physical>::new(
                (100 + in_l, 80 + in_t).into(),
                (300 - in_l - in_r, 200 - in_t - in_b).into(),
            );
            assert!(
                !tile.overlaps(middle),
                "{style:?}: {tile:?} is under the body"
            );
        }
    }
}

#[test]
fn a_window_smaller_than_its_corner_tiles_casts_none() {
    let geometry = key(WindowShadow::Soft, 12, 1.0).geometry().expect("soft");
    // 12 + 12 wide is enough; 12 + 4 + 12 tall is the least height.
    let fits = Rectangle::<i32, Physical>::new((0, 0).into(), (24, 28).into());
    assert!(tile_rects(fits, &geometry).is_some());
    for (w, h) in [(23, 28), (24, 27), (1, 1)] {
        let small = Rectangle::<i32, Physical>::new((0, 0).into(), (w, h).into());
        assert!(tile_rects(small, &geometry).is_none(), "{w}x{h}");
    }
}

#[test]
fn a_tile_rect_at_the_end_of_i32_saturates_rather_than_wrapping() {
    let geometry = key(WindowShadow::Deep, 12, 1.0).geometry().expect("deep");
    // Every tile stays at the clip's own end of `i32`: a wrapped edge would
    // land at the other end, with the opposite sign.
    let far =
        Rectangle::<i32, Physical>::new((i32::MAX - 50, i32::MAX - 50).into(), (200, 300).into());
    let tiles = tile_rects(far, &geometry).expect("the window is larger than its corners");
    for tile in tiles.into_iter().flatten() {
        assert!(tile.loc.x > 0 && tile.loc.y > 0, "{tile:?} wrapped");
    }
    let near = Rectangle::<i32, Physical>::new((i32::MIN, i32::MIN).into(), (200, 300).into());
    let tiles = tile_rects(near, &geometry).expect("the window is larger than its corners");
    for tile in tiles.into_iter().flatten() {
        assert!(tile.loc.x < 0 && tile.loc.y < 0, "{tile:?} wrapped");
    }
}

#[test]
fn the_edge_strips_hold_the_straight_falloff_outward() {
    let key = key(WindowShadow::Soft, 12, 1.0);
    let geometry = key.geometry().expect("soft");
    for side in [TOP, RIGHT, BOTTOM, LEFT] {
        let pad = geometry.pad[side];
        let mut pixels = vec![0; pad as usize * 4];
        paint_edge(&mut pixels, key, &geometry, side);
        let inward = [4, 0, -4, 0][side];
        let alphas: Vec<u8> = pixels.chunks(4).map(|p| p[3]).collect();
        for step in 0..pad {
            let index = if side == TOP || side == LEFT {
                pad - 1 - step
            } else {
                step
            } as usize;
            let want =
                (255.0 * (92.0 / 255.0) * falloff(f64::from(step) + 0.5 + f64::from(inward), 12.0))
                    .round() as u8;
            assert_eq!(alphas[index], want, "side {side}, step {step}");
        }
    }
}

#[test]
fn a_corner_tile_is_clear_under_the_windows_fully_covered_corner() {
    let key = key(WindowShadow::Deep, 12, 1.0);
    let geometry = key.geometry().expect("deep");
    let mask = CornerMask::new(12, CornerProfile::Circular);
    for flips in CORNER_FLIPS {
        let (w, h) = corner_size(&geometry, flips);
        let mut pixels = vec![0; w as usize * h as usize * 4];
        paint_corner(&mut pixels, key, &geometry, &mask, flips);
        let (pad_x, pad_y) = (
            geometry.pad[if flips.0 { RIGHT } else { LEFT }],
            geometry.pad[if flips.1 { BOTTOM } else { TOP }],
        );
        for ty in 0..h {
            for tx in 0..w {
                let (x, y) = (tx - pad_x, ty - pad_y);
                if x < 0 || y < 0 || mask.coverage(x, y) != 255 {
                    continue;
                }
                let bx = if flips.0 { w - 1 - tx } else { tx };
                let by = if flips.1 { h - 1 - ty } else { ty };
                let index = ((by * w + bx) * 4) as usize;
                assert_eq!(
                    &pixels[index..index + 4],
                    &[0, 0, 0, 0],
                    "{flips:?}: ({x}, {y}) is under the window"
                );
            }
        }
    }
}
