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
