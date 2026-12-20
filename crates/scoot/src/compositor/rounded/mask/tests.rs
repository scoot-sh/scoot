//! The corner tables: each cut against a brute-force per-pixel oracle, the
//! coverage estimate against a supersampled area, the continuous profile's
//! sizing rule, and the cache's sharing and bound.

use std::f64::consts::{FRAC_1_SQRT_2, PI};
use std::sync::Arc;

use super::*;
use crate::compositor::rounded::cut_width;

const PROFILES: [CornerProfile; 2] = [CornerProfile::Circular, CornerProfile::Continuous];

/// The superellipse exponent each profile's curve uses.
fn exponent(profile: CornerProfile) -> f64 {
    match profile {
        CornerProfile::Circular => 2.0,
        CornerProfile::Continuous => continuous_exponent(),
    }
}

/// Whether the corner-local point `(px, py)` (pixels from the outer corner)
/// lies inside the curve of a corner `radius` on a side: the oracle every
/// cut is checked against, written from the curve's equation directly.
fn inside(px: f64, py: f64, radius: i32, profile: CornerProfile) -> bool {
    let r = f64::from(radius);
    let (u, v) = ((r - px) / r, (r - py) / r);
    if u <= 0.0 || v <= 0.0 {
        return true;
    }
    let n = exponent(profile);
    u.powf(n) + v.powf(n) < 1.0
}

#[test]
fn the_circular_staircase_is_cut_width() {
    for radius in 0..=64 {
        let mask = CornerMask::new(radius, CornerProfile::Circular);
        for row in 0..radius {
            assert_eq!(
                mask.staircase(row),
                cut_width(radius, row),
                "radius {radius}, row {row}"
            );
        }
    }
}

#[test]
fn the_continuous_staircase_is_the_pixel_center_rule() {
    for radius in 1..=64 {
        let mask = CornerMask::new(radius, CornerProfile::Continuous);
        for row in 0..radius {
            let expected = (0..radius)
                .take_while(|&x| {
                    !inside(
                        f64::from(x) + 0.5,
                        f64::from(row) + 0.5,
                        radius,
                        CornerProfile::Continuous,
                    )
                })
                .count() as i32;
            assert_eq!(mask.staircase(row), expected, "radius {radius}, row {row}");
        }
    }
}

/// The binary searches behind every cut assume coverage never falls moving
/// inward along a row. Checked pixel by pixel here, for both profiles, so a
/// profile that broke the assumption fails loudly instead of cutting a
/// wrong row.
#[test]
fn coverage_never_falls_moving_inward_along_a_row() {
    for profile in PROFILES {
        for radius in 1..=64 {
            let mask = CornerMask::new(radius, profile);
            for row in 0..radius {
                let mut last = 0;
                for x in 0..radius {
                    let coverage = mask.raw_coverage(x, row);
                    assert!(
                        coverage >= last,
                        "{profile:?} radius {radius} row {row}: coverage falls at x {x}"
                    );
                    last = coverage;
                }
            }
        }
    }
}

#[test]
fn the_cuts_nest_and_bound_the_partial_pixels() {
    for profile in PROFILES {
        for radius in 1..=64 {
            let mask = CornerMask::new(radius, profile);
            for row in 0..radius {
                let (smooth, staircase, full) =
                    (mask.smooth(row), mask.staircase(row), mask.full(row));
                assert!(
                    smooth <= staircase && staircase <= full && full <= radius,
                    "{profile:?} radius {radius} row {row}: {smooth} {staircase} {full}"
                );
                for x in 0..radius {
                    let coverage = mask.coverage(x, row);
                    if x < smooth {
                        assert_eq!(coverage, 0, "{profile:?} r{radius} ({x}, {row})");
                    } else if x >= full {
                        assert_eq!(coverage, 255, "{profile:?} r{radius} ({x}, {row})");
                    } else {
                        assert!(
                            coverage > 0 && coverage < 255,
                            "{profile:?} r{radius} ({x}, {row}): {coverage}"
                        );
                    }
                }
            }
        }
    }
}

/// The smooth cut keeps every pixel the curve meaningfully touches: a pixel
/// it cuts is at most a few percent inside the curve. The distance estimate
/// reads a sliver clipped off a pixel's corner as zero, which the 16x16
/// supersampling here still sees, so the bound is not zero.
#[test]
fn the_smooth_cut_keeps_every_pixel_the_curve_covers() {
    for profile in PROFILES {
        for radius in [2, 5, 12, 24, 37] {
            let mask = CornerMask::new(radius, profile);
            for row in 0..radius {
                for x in 0..mask.smooth(row) {
                    let area = supersampled(x, row, radius, profile);
                    assert!(
                        area < 0.05,
                        "{profile:?} r{radius}: cut pixel ({x}, {row}) is {area:.3} covered"
                    );
                }
            }
        }
    }
}

/// The fraction of corner pixel `(x, y)` inside the curve, from a 16x16 grid
/// of samples.
fn supersampled(x: i32, y: i32, radius: i32, profile: CornerProfile) -> f64 {
    const N: i32 = 16;
    let mut hits = 0;
    for sy in 0..N {
        for sx in 0..N {
            let px = f64::from(x) + (f64::from(sx) + 0.5) / f64::from(N);
            let py = f64::from(y) + (f64::from(sy) + 0.5) / f64::from(N);
            if inside(px, py, radius, profile) {
                hits += 1;
            }
        }
    }
    f64::from(hits) / f64::from(N * N)
}

/// The estimate is an anti-aliasing estimate, so check it as one: per pixel
/// it is within a few percent of the true covered area, and summed over
/// the corner it matches the area the curve cuts away.
#[test]
fn coverage_tracks_the_covered_area() {
    for profile in PROFILES {
        for radius in [4, 12, 24, 48] {
            let mask = CornerMask::new(radius, profile);
            let mut estimated = 0.0;
            let mut sampled = 0.0;
            for y in 0..radius {
                for x in 0..radius {
                    let estimate = f64::from(mask.coverage(x, y)) / 255.0;
                    let area = supersampled(x, y, radius, profile);
                    assert!(
                        (estimate - area).abs() < 0.12,
                        "{profile:?} r{radius} ({x}, {y}): estimate {estimate:.3} vs area {area:.3}"
                    );
                    estimated += 1.0 - estimate;
                    sampled += 1.0 - area;
                }
            }
            assert!(
                (estimated - sampled).abs() < 0.02 * sampled + 0.5,
                "{profile:?} r{radius}: cut area {estimated:.2} vs {sampled:.2}"
            );
        }
    }
}

#[test]
fn the_circular_cut_area_is_the_circle_corner() {
    for radius in [12, 24, 48] {
        let mask = CornerMask::new(radius, CornerProfile::Circular);
        let cut: f64 = (0..radius)
            .flat_map(|y| (0..radius).map(move |x| (x, y)))
            .map(|(x, y)| 1.0 - f64::from(mask.coverage(x, y)) / 255.0)
            .sum();
        let expected = (1.0 - PI / 4.0) * f64::from(radius * radius);
        assert!(
            (cut - expected).abs() < 0.02 * expected,
            "radius {radius}: {cut:.2} cut vs {expected:.2}"
        );
    }
}

/// The sizing rule [`CornerProfile::Continuous`] promises: a continuous
/// corner [`CONTINUOUS_EXTENT`] radii long crosses the diagonal where the
/// circle of one radius does.
#[test]
fn a_continuous_corner_crosses_the_diagonal_where_the_circle_does() {
    let n = continuous_exponent();
    let crossing = CONTINUOUS_EXTENT * (1.0 - 2f64.powf(-1.0 / n));
    assert!(
        (crossing - (1.0 - FRAC_1_SQRT_2)).abs() < 1e-12,
        "crossing {crossing} vs {}",
        1.0 - FRAC_1_SQRT_2
    );
    // Above 2, so the curvature falls to zero at the straight edge.
    assert!(n > 2.0, "exponent {n}");
    assert!(CornerProfile::Continuous.extent(10.0) > CornerProfile::Circular.extent(10.0));
    assert_eq!(CornerProfile::Circular.extent(10.0), 10.0);
}

/// Measured on real tables: along the diagonal, a continuous corner of
/// extent `1.528 r` and a circular one of radius `r` cut the same number of
/// pixels, give or take the one the rounding moves.
#[test]
fn continuous_and_circular_corners_cut_the_same_diagonal() {
    for radius in [8, 12, 16, 24] {
        let circle = CornerMask::new(radius, CornerProfile::Circular);
        let extent = (f64::from(radius) * CONTINUOUS_EXTENT).round() as i32;
        let squircle = CornerMask::new(extent, CornerProfile::Continuous);
        let diagonal = |mask: &CornerMask| {
            (0..mask.radius())
                .filter(|&i| mask.coverage(i, i) < 128)
                .count() as i32
        };
        assert!(
            (diagonal(&circle) - diagonal(&squircle)).abs() <= 1,
            "radius {radius}: circle cuts {} diagonal pixels, continuous {}",
            diagonal(&circle),
            diagonal(&squircle)
        );
    }
}

#[test]
fn both_profiles_are_symmetric_about_the_diagonal() {
    for profile in PROFILES {
        let mask = CornerMask::new(20, profile);
        for y in 0..20 {
            for x in 0..20 {
                assert_eq!(
                    mask.coverage(x, y),
                    mask.coverage(y, x),
                    "{profile:?} ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn a_zero_or_negative_radius_cuts_nothing() {
    for radius in [0, -5] {
        for profile in PROFILES {
            let mask = CornerMask::new(radius, profile);
            assert_eq!(mask.radius(), 0);
            assert_eq!(mask.staircase(0), 0);
            assert_eq!(mask.smooth(0), 0);
            assert_eq!(mask.full(0), 0);
            assert_eq!(mask.coverage(0, 0), 255);
        }
    }
}

#[test]
fn out_of_range_lookups_are_full_and_uncut() {
    let mask = CornerMask::new(12, CornerProfile::Circular);
    for row in [-1, 12, 13, i32::MAX, i32::MIN] {
        assert_eq!(mask.staircase(row), 0);
        assert_eq!(mask.smooth(row), 0);
        assert_eq!(mask.full(row), 0);
    }
    assert_eq!(mask.coverage(-1, 0), 255);
    assert_eq!(mask.coverage(0, 12), 255);
    assert_eq!(mask.coverage(i32::MAX, i32::MAX), 255);
}

/// A radius far past anything on a screen builds in a blink (a binary
/// search per row, not a scan), and its tables stay `O(radius)`.
#[test]
fn an_absurd_radius_builds_quickly() {
    let started = std::time::Instant::now();
    let mask = CornerMask::new(100_000, CornerProfile::Continuous);
    assert_eq!(mask.radius(), 100_000);
    assert!(mask.smooth(0) > 0);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}

#[test]
fn profiles_parse_their_own_names_only() {
    for profile in PROFILES {
        assert_eq!(CornerProfile::parse(profile.name()), Some(profile));
    }
    assert_eq!(CornerProfile::parse("Circular"), None);
    assert_eq!(CornerProfile::parse("squircle"), None);
    assert_eq!(CornerProfile::parse(""), None);
    assert_eq!(CornerProfile::default(), CornerProfile::Circular);
}

#[test]
fn the_cache_shares_one_mask_per_radius_and_profile() {
    let mut cache = CornerMasks::default();
    let a = cache.get(12, CornerProfile::Circular);
    let b = cache.get(12, CornerProfile::Circular);
    assert!(Arc::ptr_eq(&a, &b), "a hit must hand out the same tables");
    let c = cache.get(12, CornerProfile::Continuous);
    let d = cache.get(13, CornerProfile::Circular);
    assert!(!Arc::ptr_eq(&a, &c) && !Arc::ptr_eq(&a, &d));
    assert_eq!(cache.len(), 3);
    // Negative radii share the zero entry rather than growing the cache.
    let zero = cache.get(0, CornerProfile::Circular);
    let negative = cache.get(-4, CornerProfile::Circular);
    assert!(Arc::ptr_eq(&zero, &negative));
}

#[test]
fn the_cache_is_bounded_and_keeps_what_is_in_use() {
    let mut cache = CornerMasks::default();
    let hot = cache.get(12, CornerProfile::Circular);
    for radius in 100..200 {
        cache.get(radius, CornerProfile::Circular);
        // The hot entry is used every "frame", so it is never the oldest.
        let again = cache.get(12, CornerProfile::Circular);
        assert!(Arc::ptr_eq(&hot, &again), "the in-use mask was evicted");
    }
    assert_eq!(cache.len(), MASK_CACHE_ENTRIES);
}

/// A dense sampling of the superellipse quarter of extent `e`: the points
/// [`brute_distance`] measures to, sampled once per curve rather than once
/// per query.
fn curve_samples(e: f64, n: f64) -> Vec<(f64, f64)> {
    const SAMPLES: u32 = 40_000;
    (0..=SAMPLES)
        .map(|i| {
            let t = f64::from(i) / f64::from(SAMPLES) * FRAC_PI_2;
            (e * t.cos().powf(2.0 / n), e * t.sin().powf(2.0 / n))
        })
        .collect()
}

/// The distance from `(u, v)` (pixels from the curve's center) to the
/// curve `samples` were taken from (see [`curve_samples`]), by brute force:
/// the oracle `offset_distance`'s bisection is checked against, sharing
/// none of its algebra.
fn brute_distance(u: f64, v: f64, samples: &[(f64, f64)]) -> f64 {
    samples
        .iter()
        .map(|(x, y)| (u - x).hypot(v - y))
        .fold(f64::INFINITY, f64::min)
}

use std::f64::consts::{FRAC_PI_2, SQRT_2};

/// Swept over a grid of the corner square, and densely along the band the
/// tables read (half a pixel either side of the offset), at radii up to
/// 400.
#[test]
fn the_offset_distance_is_the_true_distance_to_the_curve() {
    for (radius, by) in [(3, 1), (10, 2), (24, 3), (37, 8), (49, 12), (400, 16)] {
        let mask = CornerMask::offset(radius, by, CornerProfile::Continuous);
        let (e, n) = (f64::from(radius), continuous_exponent());
        let samples = curve_samples(e, n);
        let side = f64::from(mask.radius());
        // Along the band: points at distance `by +- 0.5` from the curve,
        // reached along the normal from a sweep of curve points.
        for i in 0..=100 {
            let t = f64::from(i) / 100.0 * FRAC_PI_2;
            let (c, s) = (t.cos(), t.sin());
            let (x, y) = (e * c.powf(2.0 / n), e * s.powf(2.0 / n));
            let (gx, gy) = (x.max(1e-12).powf(n - 1.0), y.max(1e-12).powf(n - 1.0));
            let norm = gx.hypot(gy);
            for d in [f64::from(by) - 0.5, f64::from(by), f64::from(by) + 0.5] {
                let (u, v) = (x + d * gx / norm, y + d * gy / norm);
                let got = mask.offset_distance(u, v);
                let want = brute_distance(u, v, &samples);
                assert!(
                    (got - want).abs() < 1e-3,
                    "r{radius}+{by} band at ({u:.2}, {v:.2}): bisection {got:.5}, brute force {want:.5}"
                );
            }
        }
        let mut checked = 0;
        for i in 0..=20 {
            for j in 0..=20 {
                let (u, v) = (side * f64::from(i) / 20.0, side * f64::from(j) / 20.0);
                if (u / e).powf(n) + (v / e).powf(n) <= 1.0 {
                    assert_eq!(mask.offset_distance(u, v), 0.0, "inside ({u}, {v})");
                    continue;
                }
                let got = mask.offset_distance(u, v);
                let want = brute_distance(u, v, &samples);
                // The solve is sized for the distances the tables compare,
                // at least half a pixel (see `offset_distance`): there it is
                // within 1e-3 px. Nearer the curve the error bound is first
                // order, the bracket's arc (under 0.012 px).
                let tolerance = if want >= 0.5 { 1e-3 } else { 0.012 };
                assert!(
                    (got - want).abs() < tolerance,
                    "r{radius}+{by} at ({u:.2}, {v:.2}): bisection {got:.5}, brute force {want:.5}"
                );
                checked += 1;
            }
        }
        assert!(
            checked > 50,
            "r{radius}+{by}: only {checked} points outside"
        );
    }
}

/// Where a corner's curve crosses the diagonal, in pixels from the curve's
/// center along each axis, found from `outside(u)` (true past the curve)
/// by bisection.
fn diagonal_crossing(side: f64, outside: impl Fn(f64) -> bool) -> f64 {
    let (mut lo, mut hi) = (0.0, side);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if outside(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The #998 follow-up: a continuous ring is as thick across the corner's
/// diagonal as along its straight edges. The ring's thickness there is the
/// distance between where the window's curve and the ring's outer curve
/// cross the diagonal (times `sqrt(2)`: the crossings are measured along
/// one axis). Tolerance: 1 % of the thickness, and never more than 0.02 px.
/// The curve scaled to `radius + by`, what the ring drew before, is
/// asserted to be the ~14 % bulge this replaced.
#[test]
fn a_continuous_ring_is_as_thick_across_the_diagonal_as_along_the_edge() {
    let n = continuous_exponent();
    for radius in [2, 4, 12, 24, 37, 49, 92] {
        for by in [1, 2, 3, 4, 6, 8, 12] {
            let mask = CornerMask::offset(radius, by, CornerProfile::Continuous);
            let side = f64::from(mask.radius());
            let inner = diagonal_crossing(side, |u| 2.0 * (u / f64::from(radius)).powf(n) > 1.0);
            let outer = diagonal_crossing(side, |u| mask.offset_distance(u, u) > f64::from(by));
            let thickness = (outer - inner) * SQRT_2;
            let tolerance = (0.01 * f64::from(by)).min(0.02);
            assert!(
                (thickness - f64::from(by)).abs() <= tolerance,
                "r{radius} t{by}: {thickness:.4} px across the diagonal"
            );
            let scaled = diagonal_crossing(side, |u| 2.0 * (u / side).powf(n) > 1.0);
            let bulge = (scaled - inner) * SQRT_2 / f64::from(by);
            assert!(
                bulge > 1.12,
                "r{radius} t{by}: the scaled curve was {bulge:.3}x as thick"
            );
        }
    }
}

/// The same property on the bytes the ring paints: across the diagonal,
/// the outer edge's coverage puts the edge where the true offset does.
/// Pixels on and beside the diagonal step 0.7 px of distance apart, so one
/// of them is partly covered, and its coverage (`0.5 - distance`) places
/// the edge. One coverage byte resolves `1/255` px and the off-diagonal
/// pixel sits 0.7 px off the axis of symmetry, so 0.05 px is loose.
#[test]
fn the_painted_outer_edge_sits_on_the_offset_curve_across_the_diagonal() {
    let n = continuous_exponent();
    for radius in [12, 24, 37] {
        for by in [2, 3, 8] {
            let mask = CornerMask::offset(radius, by, CornerProfile::Continuous);
            let side = f64::from(mask.radius());
            // Normal coordinate: distance from the curve's center along the
            // diagonal.
            let edge = (0..mask.radius())
                .flat_map(|k| [(k, k), (k + 1, k)])
                .find_map(|(x, y)| {
                    let coverage = mask.coverage(x, y);
                    (coverage > 0 && coverage < 255).then(|| {
                        let (u, v) = (side - f64::from(x) - 0.5, side - f64::from(y) - 0.5);
                        (u + v) / SQRT_2 - (0.5 - f64::from(coverage) / 255.0)
                    })
                })
                .expect("the diagonal crosses the outer edge");
            let inner = f64::from(radius) * 2f64.powf(-1.0 / n) * SQRT_2;
            let thickness = edge - inner;
            assert!(
                (thickness - f64::from(by)).abs() < 0.05,
                "r{radius} t{by}: painted {thickness:.3} px across the diagonal"
            );
        }
    }
}

/// A circle's offset is the larger circle: the circular profile's offset
/// mask is the plain mask, table for table, so circular rings paint
/// exactly what they always did.
#[test]
fn a_circular_offset_is_the_plain_larger_circle() {
    for radius in 0..=32 {
        for by in 0..=8 {
            let offset = CornerMask::offset(radius, by, CornerProfile::Circular);
            let plain = CornerMask::new(radius + by, CornerProfile::Circular);
            assert_eq!(offset.radius(), plain.radius());
            assert_eq!(offset.offset_by(), 0);
            for row in 0..plain.radius() {
                assert_eq!(offset.smooth(row), plain.smooth(row));
                assert_eq!(offset.staircase(row), plain.staircase(row));
                assert_eq!(offset.full(row), plain.full(row));
                for x in 0..plain.radius() {
                    assert_eq!(offset.coverage(x, row), plain.coverage(x, row));
                }
            }
        }
    }
}

/// Offset masks keep every invariant the plain ones do: coverage never
/// falls moving inward (the binary searches rely on it), the cuts nest, and
/// the stored partial coverage is the curve's own.
#[test]
fn offset_masks_keep_the_table_invariants() {
    for radius in [0, 1, 2, 5, 12, 24, 37] {
        for by in [1, 2, 3, 8] {
            let mask = CornerMask::offset(radius, by, CornerProfile::Continuous);
            assert_eq!(mask.radius(), radius + by);
            for row in 0..mask.radius() {
                let (smooth, staircase, full) =
                    (mask.smooth(row), mask.staircase(row), mask.full(row));
                assert!(
                    smooth <= staircase && staircase <= full && full <= mask.radius(),
                    "r{radius}+{by} row {row}: {smooth} {staircase} {full}"
                );
                let mut last = 0;
                for x in 0..mask.radius() {
                    let raw = mask.raw_coverage(x, row);
                    assert!(raw >= last, "r{radius}+{by} ({x}, {row}) falls");
                    last = raw;
                    if x >= smooth && x < full {
                        assert_eq!(mask.coverage(x, row), raw, "r{radius}+{by} ({x}, {row})");
                    }
                }
            }
        }
    }
}

/// A square corner (radius 0) offset by `by` is the circle of radius `by`
/// around its point: the Minkowski sum of a corner and a disc.
#[test]
fn a_square_corners_offset_is_a_circle() {
    for by in 1..=12 {
        let offset = CornerMask::offset(0, by, CornerProfile::Continuous);
        let circle = CornerMask::new(by, CornerProfile::Circular);
        for row in 0..by {
            assert_eq!(
                offset.staircase(row),
                circle.staircase(row),
                "t{by} row {row}"
            );
            for x in 0..by {
                let (a, b) = (offset.coverage(x, row), circle.coverage(x, row));
                assert!(a.abs_diff(b) <= 1, "t{by} ({x}, {row}): {a} vs {b}");
            }
        }
    }
}

#[test]
fn the_cache_keys_offset_masks_apart_and_shares_circular_ones() {
    let mut cache = CornerMasks::default();
    let plain = cache.get(27, CornerProfile::Continuous);
    let offset = cache.get_offset(24, 3, CornerProfile::Continuous);
    assert!(
        !Arc::ptr_eq(&plain, &offset),
        "same extent, different curve"
    );
    assert_eq!((offset.radius(), offset.offset_by()), (27, 3));
    let again = cache.get_offset(24, 3, CornerProfile::Continuous);
    assert!(Arc::ptr_eq(&offset, &again));
    let circle = cache.get(27, CornerProfile::Circular);
    let circle_offset = cache.get_offset(24, 3, CornerProfile::Circular);
    assert!(Arc::ptr_eq(&circle, &circle_offset));
    // A zero offset is the plain mask.
    assert!(Arc::ptr_eq(
        &plain,
        &cache.get_offset(27, 0, CornerProfile::Continuous)
    ));
    assert_eq!(cache.len(), 3);
}

/// The row-by-row offset build finds exactly the tables the plain build's
/// per-row binary searches would: the same cuts from the same predicates,
/// for every radius and thickness swept.
#[test]
fn the_offset_build_matches_the_binary_searches() {
    for radius in [0, 1, 2, 3, 7, 15, 24, 37, 64, 120] {
        for by in [1, 2, 3, 5, 8, 12, 24] {
            let mask = CornerMask::offset(radius, by, CornerProfile::Continuous);
            for row in 0..mask.radius() {
                let what = format!("r{radius}+{by} row {row}");
                assert_eq!(
                    mask.smooth(row),
                    mask.first(|x| mask.raw_coverage(x, row) > 0),
                    "{what}: smooth"
                );
                assert_eq!(
                    mask.staircase(row),
                    mask.first(|x| mask.center_inside(x, row)),
                    "{what}: staircase"
                );
                assert_eq!(
                    mask.full(row),
                    mask.first(|x| mask.raw_coverage(x, row) == 255),
                    "{what}: full"
                );
            }
        }
    }
}

/// An offset mask costs a small constant factor of a plain mask with the
/// same extent, not the 20-30x a solve per binary-search probe cost: built
/// row by row, it solves about once per partly covered pixel. Timed as the
/// best of several builds so a busy machine does not flake it; the bound
/// (10x) leaves room over the ~2-3x measured in release, and a debug build
/// slows both sides alike.
#[test]
fn an_offset_mask_builds_within_a_small_factor_of_a_plain_one() {
    let best = |build: &dyn Fn()| {
        (0..5)
            .map(|_| {
                let started = std::time::Instant::now();
                build();
                started.elapsed()
            })
            .min()
            .expect("five runs")
    };
    for (radius, by) in [(50, 6), (200, 12)] {
        let offset = best(&|| {
            std::hint::black_box(CornerMask::offset(radius, by, CornerProfile::Continuous));
        });
        let plain = best(&|| {
            std::hint::black_box(CornerMask::new(radius + by, CornerProfile::Continuous));
        });
        assert!(
            offset < plain * 10,
            "r{radius}+{by}: offset {offset:?} against plain {plain:?}"
        );
    }
}
