//! The edge blend's pure parts: which rings blend, and the coverage steps.

use super::*;
use crate::compositor::rounded::mask::CornerProfile;

#[test]
fn only_a_translucent_ring_blends_the_edge() {
    assert!(!blends_edge([0x10, 0x20, 0x30, 0xff]));
    assert!(blends_edge([0x0a, 0x06, 0x07, 0x33]));
    assert!(blends_edge([0x01, 0x01, 0x01, 0x01]));
}

/// Every coverage lands within half a step of its own value, the ends are
/// exact, and the steps never go down as coverage goes up (so a sorted
/// pixel list groups into runs).
#[test]
fn a_coverage_is_drawn_within_half_a_step_of_itself() {
    assert_eq!(step(0), 0);
    assert_eq!(step(255), EDGE_LEVELS);
    let mut last = 0;
    for coverage in 0..=255u8 {
        let level = step(coverage);
        assert!(level >= last, "steps are monotonic at {coverage}");
        last = level;
        let drawn = f64::from(level) / f64::from(EDGE_LEVELS) * 255.0;
        assert!(
            (drawn - f64::from(coverage)).abs() <= 255.0 / f64::from(EDGE_LEVELS) / 2.0,
            "{coverage} drawn as {drawn}"
        );
    }
}

/// The mask lists exactly its partly covered pixels, each with its own
/// coverage, ordered by it.
#[test]
fn the_mask_orders_its_partly_covered_pixels_by_coverage() {
    for profile in [CornerProfile::Circular, CornerProfile::Continuous] {
        for radius in [1, 2, 7, 16, 32] {
            let mask = CornerMask::new(radius, profile);
            let listed = mask.by_coverage();
            assert!(
                listed
                    .windows(2)
                    .all(|pair| pair[0].coverage <= pair[1].coverage),
                "{profile:?} r{radius}: ordered"
            );
            let mut expected = 0;
            for y in 0..radius {
                for x in 0..radius {
                    let coverage = mask.coverage(x, y);
                    if coverage > 0 && coverage < u8::MAX {
                        expected += 1;
                        assert!(
                            listed
                                .iter()
                                .any(|p| (p.x, p.y, p.coverage) == (x, y, coverage)),
                            "{profile:?} r{radius}: ({x}, {y}) missing"
                        );
                    }
                }
            }
            assert_eq!(
                listed.len(),
                expected,
                "{profile:?} r{radius}: nothing extra"
            );
        }
    }
    assert!(
        CornerMask::offset(8, 2, CornerProfile::Continuous)
            .by_coverage()
            .is_empty()
    );
}
