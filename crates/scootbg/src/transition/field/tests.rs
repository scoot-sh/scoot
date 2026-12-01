//! Tests for the arrival field: exact endpoints for every kind and size,
//! incremental frames equal to full ones (the tile skipping is invisible),
//! damage covering every changed pixel within the rect cap, each kind's
//! shape (bloom from its origin and toward the light, curtain from its
//! edge, dawn and dusk by the light), the glow, the light itself, and
//! hostile sizes.

use super::*;
use crate::transition::Spec;

/// A spec as a request without parameters gets it (a curtain from the
/// top, a bloom finding its own origin), eased linearly.
fn spec(kind: Kind) -> Spec {
    crate::transition::assemble(
        Some(kind),
        None,
        Some("linear"),
        None,
        None,
        None,
        None,
        str::to_owned,
    )
    .unwrap()
}

const FIELD_KINDS: [Kind; 6] = [
    Kind::Bloom,
    Kind::Curtain,
    Kind::Dawn,
    Kind::Dusk,
    Kind::Wipe,
    Kind::Grow,
];

/// An `XRGB8888` buffer of `dims` from `f(x, y) -> [r, g, b]`.
fn picture(dims: (u32, u32), f: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut out = vec![0u8; dims.0 as usize * dims.1 as usize * 4];
    for y in 0..dims.1 {
        for x in 0..dims.0 {
            let [r, g, b] = f(x, y);
            let o = (y as usize * dims.0 as usize + x as usize) * 4;
            out[o..o + 4].copy_from_slice(&[b, g, r, 0xff]);
        }
    }
    out
}

/// Two distinct pictures, so every pixel differs between them, and a
/// textured one's light.
fn endpoints(dims: (u32, u32)) -> (Vec<u8>, Vec<u8>) {
    let old = picture(dims, |x, y| [(x % 251) as u8, (y % 241) as u8, 40]);
    let new = picture(dims, |x, y| {
        [255 - (x % 199) as u8, 200, ((x / 3 + y * 7) % 256) as u8]
    });
    (old, new)
}

fn field_for(spec: &Spec, dims: (u32, u32), new: &[u8]) -> Field {
    let light = Light::of_xrgb(new, dims, dims.0 as usize * 4);
    Field::build(spec, dims, light.as_ref()).expect("a field kind")
}

fn full(field: &mut Field, front: i32, old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; old.len()];
    field.render(front, None, Src::Full(old), Src::Full(new), &mut out);
    out
}

const SIZES: [(u32, u32); 6] = [(1, 1), (7, 5), (8, 8), (17, 9), (64, 40), (97, 61)];

#[test]
fn the_weight_table_is_exact_at_both_ends_and_monotonic() {
    assert_eq!(WEIGHT[0], 0);
    assert_eq!(WEIGHT[255], 256);
    for i in 0..256 {
        let sum = i32::from(WEIGHT[i]) + i32::from(WEIGHT[255 - i]);
        assert!((sum - 256).abs() <= 1, "smoothstep is symmetric: {i}");
    }
    for pair in WEIGHT.windows(2) {
        assert!(pair[0] <= pair[1]);
    }
}

#[test]
fn which_specs_use_the_field() {
    assert!(!uses_field(&spec(Kind::None)));
    assert!(!uses_field(&spec(Kind::Fade)));
    for kind in FIELD_KINDS {
        assert!(uses_field(&spec(kind)), "{kind:?}");
    }
    for kind in [Kind::Wipe, Kind::Grow] {
        let hard = Spec {
            feather: Some(0),
            ..spec(kind)
        };
        assert!(!uses_field(&hard), "a zero feather keeps {kind:?} hard");
        assert!(Field::build(&hard, (64, 40), None).is_none());
    }
    // A zero feather means nothing to the kinds with their own.
    let bloom = Spec {
        feather: Some(0),
        ..spec(Kind::Bloom)
    };
    assert!(uses_field(&bloom));
}

#[test]
fn every_kind_is_all_old_at_the_start_and_all_new_at_the_end() {
    for dims in SIZES {
        let (old, new) = endpoints(dims);
        for kind in FIELD_KINDS {
            let spec = spec(kind);
            let mut field = field_for(&spec, dims, &new);
            let start = field.front(0.0);
            let end = field.front(1.0);
            assert_eq!(
                full(&mut field, start, &old, &new),
                old,
                "{kind:?} {dims:?} at 0"
            );
            assert_eq!(
                full(&mut field, end, &old, &new),
                new,
                "{kind:?} {dims:?} at 1"
            );
        }
    }
}

#[test]
fn a_frame_drawn_over_an_older_one_equals_one_drawn_fresh() {
    // Two buffers in rotation, each remembering its own front: what the
    // skipped tiles leave must be exactly what a full draw writes.
    for dims in [(17, 9), (97, 61), (200, 120)] {
        let (old, new) = endpoints(dims);
        for kind in FIELD_KINDS {
            let spec = Spec {
                glow: Some(Color {
                    r: 250,
                    g: 140,
                    b: 90,
                }),
                ..spec(kind)
            };
            let mut field = field_for(&spec, dims, &new);
            let mut buffers = [vec![0u8; old.len()], vec![0u8; old.len()]];
            let mut since = [None, None];
            for step in 0..=24 {
                let eased = f64::from(step) / 24.0;
                let front = field.front(eased);
                let b = step as usize % 2;
                field.render(
                    front,
                    since[b],
                    Src::Full(&old),
                    Src::Full(&new),
                    &mut buffers[b],
                );
                since[b] = Some(front);
                let fresh = full(&mut field, front, &old, &new);
                assert!(
                    buffers[b] == fresh,
                    "{kind:?} {dims:?} step {step}: the incremental frame differs"
                );
            }
        }
    }
}

#[test]
fn every_pixel_is_blended_by_its_own_weight() {
    // Black to white: each output byte is the pixel's weight, as the
    // per-pixel formula (`Field::weight`) says it.
    for dims in [(1, 1), (9, 7), (97, 61)] {
        let black = picture(dims, |_, _| [0, 0, 0]);
        let white = picture(dims, |_, _| [255, 255, 255]);
        let (_, textured) = endpoints(dims);
        for kind in FIELD_KINDS {
            let light = Light::of_xrgb(&textured, dims, dims.0 as usize * 4);
            let mut field = Field::build(&spec(kind), dims, light.as_ref()).unwrap();
            for eased in [0.1, 0.35, 0.5, 0.8] {
                let front = field.front(eased);
                let out = full(&mut field, front, &black, &white);
                for y in 0..dims.1 {
                    for x in 0..dims.0 {
                        let weight = u32::from(field.weight(x, y, front));
                        let expected = ((255 * weight + 128) >> 8) as u8;
                        let o = (y as usize * dims.0 as usize + x as usize) * 4;
                        assert_eq!(
                            out[o..o + 4],
                            [expected, expected, expected, 0xff],
                            "{kind:?} {dims:?} t {eased} at ({x},{y})"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_solid_row_endpoint_draws_like_a_full_buffer_of_it() {
    let dims = (40, 24);
    let row: Vec<u8> = [30u8, 60, 90, 0xff].repeat(dims.0 as usize);
    let solid = row.repeat(dims.1 as usize);
    let (_, new) = endpoints(dims);
    let mut field = field_for(&spec(Kind::Bloom), dims, &new);
    let front = field.front(0.4);
    let mut a = vec![0u8; solid.len()];
    let mut b = vec![0u8; solid.len()];
    field.render(front, None, Src::Row(&row), Src::Full(&new), &mut a);
    field.render(front, None, Src::Full(&solid), Src::Full(&new), &mut b);
    assert_eq!(a, b);
}

#[test]
fn damage_covers_every_changed_pixel_within_the_rect_cap() {
    for dims in [(17, 9), (97, 61), (333, 187)] {
        let (old, new) = endpoints(dims);
        for kind in FIELD_KINDS {
            for angle in [0.0, 30.0, 90.0, 225.0] {
                let spec = Spec {
                    angle_deg: angle,
                    pos: Some((0.2, 0.8)),
                    ..spec(kind)
                };
                let mut field = field_for(&spec, dims, &new);
                let steps = 16;
                let mut prev_front = field.front(0.0);
                let mut previous = full(&mut field, prev_front, &old, &new);
                for step in 1..=steps {
                    let front = field.front(f64::from(step) / f64::from(steps));
                    let now = full(&mut field, front, &old, &new);
                    let damage = field.damage(prev_front, front);
                    assert!(usize::from(damage.n) <= MAX_RECTS);
                    for rect in damage.iter() {
                        assert!(rect.w > 0 && rect.h > 0);
                        assert!(rect.x + rect.w <= dims.0 && rect.y + rect.h <= dims.1);
                    }
                    for y in 0..dims.1 {
                        for x in 0..dims.0 {
                            let o = (y as usize * dims.0 as usize + x as usize) * 4;
                            if now[o..o + 3] != previous[o..o + 3] {
                                assert!(
                                    damage.iter().any(|r| x >= r.x
                                        && x < r.x + r.w
                                        && y >= r.y
                                        && y < r.y + r.h),
                                    "{kind:?} {dims:?} {angle} step {step}: ({x},{y}) changed, \
                                     not damaged"
                                );
                            }
                        }
                    }
                    previous = now;
                    prev_front = front;
                }
            }
        }
    }
}

#[test]
fn damage_is_empty_for_an_unchanged_front_and_partial_mid_way() {
    let dims = (640, 360);
    let (_, new) = endpoints(dims);
    let mut field = field_for(&spec(Kind::Curtain), dims, &new);
    let front = field.front(0.5);
    assert!(field.damage(front, front).is_empty());
    let next = field.front(0.52);
    let damage = field.damage(front, next);
    let area: u64 = damage.iter().map(|r| u64::from(r.w) * u64::from(r.h)).sum();
    assert!(
        area < u64::from(dims.0) * u64::from(dims.1) / 2,
        "a small step of a curtain damages a band, not the screen: {area}"
    );
}

#[test]
fn every_pixel_turns_over_monotonically() {
    let dims = (97, 61);
    let (_, new) = endpoints(dims);
    for kind in FIELD_KINDS {
        let field = field_for(&spec(kind), dims, &new);
        for y in (0..dims.1).step_by(5) {
            for x in (0..dims.0).step_by(5) {
                let mut last = 0;
                for step in 0..=40 {
                    let weight = field.weight(x, y, field.front(f64::from(step) / 40.0));
                    assert!(weight >= last, "{kind:?} ({x},{y}) step {step}");
                    last = weight;
                }
                assert_eq!(last, 256);
            }
        }
    }
}

#[test]
fn bloom_opens_from_its_position_and_follows_the_light() {
    let dims = (320, 200);
    // Flat light: plain distance from the position.
    let placed = Spec {
        pos: Some((0.25, 0.75)),
        ..spec(Kind::Bloom)
    };
    let field = Field::build(&placed, dims, None).unwrap();
    assert_eq!(field.origin(), Some((80.0, 150.0)));
    let (i, j) = (80 / CELL, 150 / CELL);
    assert!(field.value(i, j) < 0.05);
    assert!(field.value(cells(dims).0 - 1, 0) > 0.95);
    // A bright stripe at equal distance arrives before the dark side.
    let stripe = picture(dims, |x, _| {
        if x > 200 {
            [255, 255, 255]
        } else {
            [10, 10, 10]
        }
    });
    let light = Light::of_xrgb(&stripe, dims, dims.0 as usize * 4).unwrap();
    let centered = Spec {
        pos: Some((0.5, 0.5)),
        ..spec(Kind::Bloom)
    };
    let field = Field::build(&centered, dims, Some(&light)).unwrap();
    let (gw, gh) = cells(dims);
    let left = field.value(2, gh / 2);
    let right = field.value(gw - 3, gh / 2);
    assert!(
        right < left,
        "the bright side turns first: {right} vs {left}"
    );
}

#[test]
fn bloom_without_a_position_opens_from_the_brightest_region_else_the_center() {
    let dims = (480, 270);
    let blob = picture(dims, |x, y| {
        let d = (f64::from(x) - 360.0).hypot(f64::from(y) - 70.0);
        let v = if d < 40.0 { 250 } else { 30 };
        [v, v, v]
    });
    let light = Light::of_xrgb(&blob, dims, dims.0 as usize * 4).unwrap();
    let field = Field::build(&spec(Kind::Bloom), dims, Some(&light)).unwrap();
    let (x, y) = field.origin().unwrap();
    assert!(
        (x - 360.0).abs() < 40.0 && (y - 70.0).abs() < 40.0,
        "{x},{y}"
    );
    // Noise with no bright region: the center.
    let noise = picture(dims, |x, y| {
        let v = ((x * 7919 + y * 104_729) % 61) as u8 + 90;
        [v, v, v]
    });
    let light = Light::of_xrgb(&noise, dims, dims.0 as usize * 4).unwrap();
    let field = Field::build(&spec(Kind::Bloom), dims, Some(&light)).unwrap();
    assert_eq!(field.origin(), Some((240.0, 135.0)));
    // A solid color (no light): the center too.
    let field = Field::build(&spec(Kind::Bloom), dims, None).unwrap();
    assert_eq!(field.origin(), Some((240.0, 135.0)));
}

#[test]
fn curtain_drops_from_the_top_by_default_and_follows_its_angle() {
    let dims = (160, 120);
    let (gw, gh) = cells(dims);
    let top = Field::build(&spec(Kind::Curtain), dims, None).unwrap();
    assert!(top.value(gw / 2, 0) < top.value(gw / 2, gh - 1));
    let from_left = Spec {
        angle_deg: 0.0,
        ..spec(Kind::Curtain)
    };
    let left = Field::build(&from_left, dims, None).unwrap();
    assert!(left.value(0, gh / 2) < left.value(gw - 1, gh / 2));
    let assembled = crate::transition::assemble(
        Some(Kind::Curtain),
        None,
        None,
        None,
        None,
        None,
        None,
        str::to_owned,
    )
    .unwrap();
    assert_eq!(assembled.angle_deg, 90.0);
}

#[test]
fn dawn_turns_the_light_first_and_dusk_the_dark_each_evenly() {
    let dims = (320, 200);
    // Bright on the left, dark on the right, flat vertically.
    let split = picture(dims, |x, _| {
        let v = (255 - x * 255 / 320) as u8;
        [v, v, v]
    });
    let light = Light::of_xrgb(&split, dims, dims.0 as usize * 4).unwrap();
    let (gw, gh) = cells(dims);
    let dawn = Field::build(&spec(Kind::Dawn), dims, Some(&light)).unwrap();
    let dusk = Field::build(&spec(Kind::Dusk), dims, Some(&light)).unwrap();
    assert!(dawn.value(1, gh / 2) < dawn.value(gw - 2, gh / 2));
    assert!(dusk.value(1, gh / 2) > dusk.value(gw - 2, gh / 2));
    // Equalized: about a quarter of the cells under a quarter of the range.
    for field in [&dawn, &dusk] {
        let mut under = 0;
        for j in 0..gh {
            for i in 0..gw {
                if field.value(i, j) < 0.25 {
                    under += 1;
                }
            }
        }
        let share = f64::from(under) / f64::from(gw * gh);
        assert!((0.18..0.32).contains(&share), "{share}");
    }
    // A flat picture still has a front: top first for dawn.
    let flat = Field::build(&spec(Kind::Dawn), dims, None).unwrap();
    assert!(flat.value(gw / 2, 0) < flat.value(gw / 2, gh - 1));
}

#[test]
fn the_glow_brightens_the_band_only() {
    let dims = (200, 40);
    let grey = picture(dims, |_, _| [100, 100, 100]);
    let plain = Spec {
        feather: Some(40),
        ..spec(Kind::Wipe)
    };
    let glowing = Spec {
        glow: Some(Color { r: 255, g: 0, b: 0 }),
        ..plain
    };
    let mut a = Field::build(&plain, dims, None).unwrap();
    let mut b = Field::build(&glowing, dims, None).unwrap();
    let front = a.front(0.5);
    assert_eq!(front, b.front(0.5));
    let one = full(&mut a, front, &grey, &grey);
    let two = full(&mut b, front, &grey, &grey);
    // Grey to grey: no glow is grey everywhere; the glow reddens the band
    // (red only: blue and green stay) and nothing outside it.
    assert!(one.chunks(4).all(|px| px[..3] == [100, 100, 100]));
    let mut reddened = 0;
    for (p, q) in one.chunks(4).zip(two.chunks(4)) {
        assert_eq!(q[0], p[0]);
        assert_eq!(q[1], p[1]);
        assert!(q[2] >= p[2]);
        if q[2] > p[2] {
            reddened += 1;
        }
    }
    assert!(reddened > 0);
    assert!(reddened < dims.0 * dims.1 / 2);
    // At the ends the glow is gone.
    let end = b.front(1.0);
    assert_eq!(full(&mut b, end, &grey, &grey), grey);
}

#[test]
fn the_wipe_and_grow_feather_is_in_pixels() {
    let dims = (1920, 1080);
    assert_eq!(feather_px(&spec(Kind::Wipe), dims), 32);
    assert_eq!(feather_px(&spec(Kind::Wipe), (1, 1)), 1);
    let given = Spec {
        feather: Some(96),
        ..spec(Kind::Wipe)
    };
    assert_eq!(feather_px(&given, dims), 96);
    let field = Field::build(&given, dims, None).unwrap();
    assert!((field.feather() - 96.0 / 1920.0).abs() < 1e-4);
    // A huge feather clamps to the widest.
    let huge = Spec {
        feather: Some(100_000),
        ..spec(Kind::Grow)
    };
    let field = Field::build(&huge, dims, None).unwrap();
    assert!((field.feather() - f64::from(MAX_FEATHER)).abs() < 1e-4);
}

#[test]
fn light_is_the_mean_luma_per_cell() {
    let dims = (12, 9);
    let pixels = picture(dims, |x, _| if x < 8 { [255, 255, 255] } else { [0, 0, 0] });
    let light = Light::of_xrgb(&pixels, dims, 48).unwrap();
    assert_eq!(light.cells(), (2, 2));
    assert_eq!(light.at(0, 0), 255);
    assert_eq!(light.at(1, 0), 0);
    assert_eq!(light.at(0, 1), 255);
    // Rec.709-ish weights: pure green is brightest, blue darkest.
    for (rgb, expected) in [([0, 255, 0], 182), ([255, 0, 0], 54), ([0, 0, 255], 19)] {
        let pixels = picture((8, 8), |_, _| rgb);
        let light = Light::of_xrgb(&pixels, (8, 8), 32).unwrap();
        assert_eq!(light.at(0, 0), expected, "{rgb:?}");
    }
    // A wider stride is skipped over.
    let mut padded = vec![0u8; 9 * 64];
    for y in 0..9 {
        for x in 0..12 {
            let o = y * 64 + x * 4;
            padded[o..o + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }
    let light = Light::of_xrgb(&padded, dims, 64).unwrap();
    assert_eq!(light.at(1, 1), 255);
}

#[test]
fn light_refuses_a_short_buffer_or_a_zero_size() {
    assert!(Light::of_xrgb(&[0; 16], (4, 4), 16).is_none());
    assert!(Light::of_xrgb(&[], (0, 4), 0).is_none());
    assert!(Light::of_xrgb(&[0; 64], (4, 4), 8).is_none());
    // A light of another size reads as flat rather than being misread.
    let light = Light::of_xrgb(&[0; 64 * 4], (8, 8), 32).unwrap();
    let field = Field::build(&spec(Kind::Bloom), (64, 64), Some(&light)).unwrap();
    assert_eq!(field.origin(), Some((32.0, 32.0)));
}

#[test]
fn hostile_sizes_and_progress() {
    assert!(Field::build(&spec(Kind::Bloom), (0, 10), None).is_none());
    assert!(Field::build(&spec(Kind::Bloom), (10, 0), None).is_none());
    let field = Field::build(&spec(Kind::Dawn), (1, 1), None).unwrap();
    assert_eq!(field.front(f64::NAN), 0);
    assert_eq!(field.front(-3.0), 0);
    assert_eq!(field.front(7.0), field.front(1.0));
    assert!(field.feather() > 0.0);
}

#[test]
fn equalize_ranks_and_flattens() {
    let mut flat = vec![0.3f32; 10];
    equalize(&mut flat);
    assert!(flat.iter().all(|&x| x == 0.0));
    let mut one = vec![0.7f32];
    equalize(&mut one);
    assert_eq!(one, [0.0]);
    // Skewed input comes out evenly spread, order kept.
    let mut skewed: Vec<f32> = (0..100).map(|k| (k as f32 / 100.0).powi(6)).collect();
    equalize(&mut skewed);
    assert_eq!(skewed[0], 0.0);
    assert_eq!(skewed[99], 1.0);
    for pair in skewed.windows(2) {
        assert!(pair[0] <= pair[1]);
    }
    assert!((skewed[50] - 0.5).abs() < 0.2, "{}", skewed[50]);
}

#[test]
fn blur_matches_the_sliding_box_and_keeps_a_constant() {
    let mut constant = vec![0.25f32; 6 * 4];
    let mut scratch = vec![0f32; 6];
    blur(&mut constant, 6, 4, 2, 3, &mut scratch);
    assert!(constant.iter().all(|&x| (x - 0.25).abs() < 1e-6));
    // One row, radius 1: each value the mean of itself and its clamped
    // neighbors.
    let mut row = vec![0.0f32, 3.0, 6.0];
    let mut scratch = vec![0f32; 3];
    blur(&mut row, 3, 1, 1, 1, &mut scratch);
    assert_eq!(row, [1.0, 3.0, 5.0]);
}

/// The memory bound the module doc states, counted from the field itself:
/// 196,680 B at 1080p and 782,160 B at 4K, 1,536 B more with a glow.
#[test]
fn the_memory_bound_is_as_documented() {
    let glow = Color {
        r: 0xfd,
        g: 0x8c,
        b: 0x60,
    };
    for (dims, bytes) in [((1920, 1080), 196_680), ((3840, 2160), 782_160)] {
        let field = Field::build(&spec(Kind::Bloom), dims, None).unwrap();
        assert_eq!(field.heap_bytes(), bytes, "{dims:?}");
        let glowing = Spec {
            glow: Some(glow),
            ..spec(Kind::Bloom)
        };
        let field = Field::build(&glowing, dims, None).unwrap();
        assert_eq!(field.heap_bytes(), bytes + 1_536, "{dims:?}");
    }
}
