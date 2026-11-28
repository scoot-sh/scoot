//! The fringe images and the element that draws them: what each pixel holds,
//! how the four corners mirror, the shared cache, and the per-window
//! identity the damage tracker sees.

use std::sync::Arc;

use smithay::backend::renderer::element::Element;
use smithay::backend::renderer::element::utils::{Relocate, RelocateRenderElement};
use smithay::backend::renderer::pixman::PixmanRenderer;

use super::*;

/// An opaque ring color, premultiplied `Argb8888` bytes.
const RING: [u8; 4] = [0xfa, 0xa6, 0x6b, 0xff];

fn painted(radius: i32, profile: CornerProfile, corner: Corner) -> (CornerMask, Vec<u8>) {
    let mask = CornerMask::new(radius, profile);
    let mut pixels = vec![0xAB; (radius * radius * 4) as usize];
    paint_fringe(&mut pixels, &mask, RING, corner);
    (mask, pixels)
}

fn at(pixels: &[u8], radius: i32, x: i32, y: i32) -> [u8; 4] {
    let i = ((y * radius + x) * 4) as usize;
    pixels[i..i + 4].try_into().expect("in bounds")
}

/// Every pixel of the top-left image: transparent where the window does not
/// draw (the ring paints there) and where it covers fully, the ring color at
/// `255 - coverage` on every partly covered pixel in between.
#[test]
fn each_pixel_carries_the_ring_at_the_uncovered_fraction() {
    for profile in [CornerProfile::Circular, CornerProfile::Continuous] {
        for radius in [1, 2, 7, 12, 24] {
            let (mask, pixels) = painted(radius, profile, Corner::TopLeft);
            for y in 0..radius {
                for x in 0..radius {
                    let expected = if x < mask.smooth(y) {
                        [0; 4]
                    } else {
                        scaled(RING, 255 - mask.coverage(x, y))
                    };
                    assert_eq!(
                        at(&pixels, radius, x, y),
                        expected,
                        "{profile:?} r{radius} ({x}, {y})"
                    );
                    if x >= mask.full(y) {
                        assert_eq!(at(&pixels, radius, x, y), [0; 4]);
                    }
                }
            }
        }
    }
}

/// The fringe composites `OVER` an opaque window pixel `w` to
/// `fringe + w * (255 - alpha) / 255`; for an opaque ring that is the ring
/// at `255 - coverage` plus the window at `coverage`: the anti-aliased
/// blend, with the two weights summing to one (no seam toward either
/// color).
#[test]
fn over_an_opaque_window_the_weights_sum_to_one() {
    let (mask, pixels) = painted(12, CornerProfile::Circular, Corner::TopLeft);
    let window = [0x00u8, 0x00, 0xff, 0xff];
    for y in 0..12 {
        for x in mask.smooth(y)..12 {
            let fringe = at(&pixels, 12, x, y);
            let coverage = u32::from(mask.coverage(x, y));
            assert_eq!(u32::from(fringe[3]), 255 - coverage, "({x}, {y}) alpha");
            for channel in 0..3 {
                let blended = u32::from(fringe[channel])
                    + (u32::from(window[channel]) * (255 - u32::from(fringe[3])) + 127) / 255;
                let ideal = (u32::from(RING[channel]) * (255 - coverage)
                    + u32::from(window[channel]) * coverage
                    + 127)
                    / 255;
                assert!(
                    blended.abs_diff(ideal) <= 1,
                    "({x}, {y}) channel {channel}: {blended} vs {ideal}"
                );
            }
        }
    }
}

#[test]
fn the_other_corners_are_mirrors_of_the_top_left() {
    let radius = 13;
    let (_, top_left) = painted(radius, CornerProfile::Continuous, Corner::TopLeft);
    let (_, top_right) = painted(radius, CornerProfile::Continuous, Corner::TopRight);
    let (_, bottom_left) = painted(radius, CornerProfile::Continuous, Corner::BottomLeft);
    let (_, bottom_right) = painted(radius, CornerProfile::Continuous, Corner::BottomRight);
    for y in 0..radius {
        for x in 0..radius {
            let tl = at(&top_left, radius, x, y);
            let (mx, my) = (radius - 1 - x, radius - 1 - y);
            assert_eq!(at(&top_right, radius, mx, y), tl, "top-right ({x}, {y})");
            assert_eq!(
                at(&bottom_left, radius, x, my),
                tl,
                "bottom-left ({x}, {y})"
            );
            assert_eq!(
                at(&bottom_right, radius, mx, my),
                tl,
                "bottom-right ({x}, {y})"
            );
        }
    }
}

#[test]
fn corner_squares_sit_in_the_clips_corners() {
    let clip = Rectangle::<i32, Physical>::new((10, 20).into(), (100, 50).into());
    let squares = Corner::ALL.map(|corner| corner.square(clip, 8));
    assert_eq!(squares[0], Rectangle::new((10, 20).into(), (8, 8).into()));
    assert_eq!(squares[1], Rectangle::new((102, 20).into(), (8, 8).into()));
    assert_eq!(squares[2], Rectangle::new((10, 62).into(), (8, 8).into()));
    assert_eq!(squares[3], Rectangle::new((102, 62).into(), (8, 8).into()));
}

#[test]
fn the_cache_shares_images_per_key_and_refuses_out_of_range_radii() {
    let mut cache = FringeCache::default();
    let mask = CornerMask::new(12, CornerProfile::Circular);
    let key = FringeKey {
        radius: 12,
        profile: CornerProfile::Circular,
        color: RING,
    };
    let a = cache.get(key, &mask).expect("in range");
    let b = cache.get(key, &mask).expect("in range");
    assert!(Arc::ptr_eq(&a, &b), "one key, one set of images");
    let other = cache
        .get(
            FringeKey {
                color: [0, 0, 0, 0xff],
                ..key
            },
            &mask,
        )
        .expect("in range");
    assert!(!Arc::ptr_eq(&a, &other), "a different color paints its own");
    assert_eq!(cache.len(), 2);

    let zero = CornerMask::new(0, CornerProfile::Circular);
    assert!(cache.get(FringeKey { radius: 0, ..key }, &zero).is_none());
    let huge = CornerMask::new(MAX_FRINGE_RADIUS + 1, CornerProfile::Circular);
    assert!(
        cache
            .get(
                FringeKey {
                    radius: MAX_FRINGE_RADIUS + 1,
                    ..key
                },
                &huge
            )
            .is_none()
    );
    assert_eq!(cache.len(), 2, "refusals cache nothing");
}

#[test]
fn the_cache_is_bounded() {
    let mut cache = FringeCache::default();
    for radius in 1..=40 {
        let mask = CornerMask::new(radius, CornerProfile::Circular);
        let key = FringeKey {
            radius,
            profile: CornerProfile::Circular,
            color: RING,
        };
        assert!(cache.get(key, &mask).is_some());
    }
    assert_eq!(cache.len(), FRINGE_CACHE_ENTRIES);
}

#[test]
fn the_commit_moves_only_when_the_image_changes() {
    let mut ids = FringeIds::default();
    let key = FringeKey {
        radius: 12,
        profile: CornerProfile::Circular,
        color: RING,
    };
    ids.update(key);
    let first = ids.commit;
    ids.update(key);
    assert_eq!(ids.commit, first, "the same image must not read as damage");
    ids.update(FringeKey {
        color: [0, 0, 0, 0xff],
        ..key
    });
    assert_ne!(ids.commit, first, "a recolor must read as damage");
}

/// The element the damage tracker sees: the window's own `Id` (not the
/// shared buffer's), the window's commit, the exact square as geometry at
/// every scale, nothing opaque, and the whole square as damage whenever the
/// commit moved. Relocation moves the geometry and nothing else.
#[test]
fn the_element_carries_the_windows_identity_and_exact_square() {
    let mut renderer = PixmanRenderer::new().expect("pixman renderer");
    let mut cache = FringeCache::default();
    let mask = CornerMask::new(12, CornerProfile::Circular);
    let key = FringeKey {
        radius: 12,
        profile: CornerProfile::Circular,
        color: RING,
    };
    let images = cache.get(key, &mask).expect("in range");
    let square = Rectangle::<i32, Physical>::new((37, 51).into(), (12, 12).into());
    let mut ids = FringeIds::default();
    ids.update(key);
    let element = Fringe::new(
        &mut renderer,
        &images[0],
        square,
        ids.ids[0].clone(),
        ids.commit,
    )
    .expect("pixman imports memory");
    assert_eq!(element.id(), &ids.ids[0]);
    assert_eq!(element.current_commit(), ids.commit);
    for scale in [1.0, 1.25, 1.5, 2.0] {
        assert_eq!(element.geometry(scale.into()), square, "scale {scale}");
        assert!(element.opaque_regions(scale.into()).is_empty());
    }
    assert!(
        element
            .damage_since(1.0.into(), Some(ids.commit))
            .is_empty(),
        "an unchanged fringe damages nothing"
    );
    let damage: Vec<_> = element.damage_since(1.0.into(), None).into_iter().collect();
    assert_eq!(damage, vec![Rectangle::from_size(square.size)]);
    let src = element.src();
    assert_eq!(
        (src.size.w, src.size.h),
        (12.0, 12.0),
        "the whole image, 1:1"
    );

    // Two windows sharing the images are still two elements to the tracker.
    let other = FringeIds::default();
    let second = Fringe::new(
        &mut renderer,
        &images[0],
        square,
        other.ids[0].clone(),
        other.commit,
    )
    .expect("pixman imports memory");
    assert_ne!(element.id(), second.id());

    let moved = RelocateRenderElement::from_element(element, (5, -7), Relocate::Relative);
    assert_eq!(
        moved.geometry(1.0.into()),
        Rectangle::new((42, 44).into(), (12, 12).into())
    );
}
