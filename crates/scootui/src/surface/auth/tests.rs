//! The auth tokens: the derived sizes and the shake curve. The same
//! tables are pinned in `lab/tests/auth.test.ts`, so the lab's twin
//! computes the same numbers.

use super::*;

#[test]
fn the_clock_follows_the_output_height_on_the_step() {
    // (output height, clock px): the brief's 1080 → 160, 800 → 120,
    // 1440 → capped at 200, and the small-output scale below 720.
    for (height, clock) in [
        (1080, 160),
        (800, 120),
        (1440, 200),
        (2160, 200),
        (900, 136),
        (768, 112),
        (719, 88),
        (600, 72),
        (480, 72),
        (0, 72),
    ] {
        assert_eq!(clock_px(height), clock, "output {height}");
    }
    // Never past the cap, never under the floor, never a panic.
    assert_eq!(clock_px(u32::MAX), CLOCK_MAX);
    for h in (0..4000).step_by(7) {
        let c = clock_px(h);
        assert!((CLOCK_MIN..=CLOCK_MAX).contains(&c));
        assert_eq!(c % crate::surface::STEP, 0);
    }
}

#[test]
fn the_date_is_a_seventh_of_the_clock() {
    assert_eq!(date_px(160), 22);
    assert_eq!(date_px(120), 17);
    assert_eq!(date_px(200), 28);
    assert_eq!(date_px(0), 0);
    let _ = date_px(u32::MAX);
}

#[test]
fn the_column_sits_eight_percent_in_on_the_step_and_caps() {
    assert_eq!(column_x(1920), 152);
    assert_eq!(column_x(1280), 104);
    assert_eq!(column_x(3440), COLUMN_X_MAX);
    assert_eq!(column_x(0), 0);
    assert_eq!(column_x(u32::MAX), COLUMN_X_MAX);
}

#[test]
fn compact_outputs_take_the_small_field() {
    assert!(compact(800));
    assert!(!compact(1080));
    assert!(!compact(u32::MAX));
    assert!(compact(0));
}

#[test]
fn the_shake_starts_and_ends_at_rest_and_never_passes_its_amplitude() {
    assert_eq!(shake_offset(0), 0.0);
    assert_eq!(shake_offset(SHAKE.ms), 0.0);
    assert_eq!(shake_offset(u32::MAX), 0.0);
    let a = SHAKE.amplitude as f32;
    let mut sign_changes = 0;
    let mut last = 0.0f32;
    for ms in 1..SHAKE.ms {
        let x = shake_offset(ms);
        assert!(x.abs() < a, "{ms} ms: {x}");
        if x != 0.0 && last != 0.0 && x.signum() != last.signum() {
            sign_changes += 1;
        }
        if x != 0.0 {
            last = x;
        }
    }
    // Three oscillations cross zero five times between the ends.
    assert_eq!(sign_changes, 2 * SHAKE.oscillations - 1);
    // The first swing goes right and is the largest.
    let first = shake_offset(SHAKE.ms / 12);
    assert!(first > 7.0 && first < 8.0, "{first}");
    // The same samples the lab's test pins.
    for (ms, want) in [(30, 7.66), (90, -4.49), (150, 2.64), (210, -1.55)] {
        assert!((shake_offset(ms) - want).abs() < 0.01, "{ms} ms");
    }
}
