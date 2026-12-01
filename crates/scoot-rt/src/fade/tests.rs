use std::time::Duration;

use super::*;

#[test]
fn every_curve_starts_at_zero_and_lands_exactly_on_one() {
    for easing in Easing::ALL {
        assert_eq!(ease(easing, 0.0), 0.0, "{easing:?} at 0");
        assert_eq!(ease(easing, 1.0), 1.0, "{easing:?} at 1");
        // Out of range clamps, and NaN is the start, never a NaN color.
        assert_eq!(ease(easing, -3.0), 0.0, "{easing:?} below 0");
        assert_eq!(ease(easing, 7.0), 1.0, "{easing:?} past 1");
        assert_eq!(ease(easing, f64::NAN), 0.0, "{easing:?} at NaN");
    }
}

#[test]
fn every_curve_is_monotonic() {
    for easing in Easing::ALL {
        let mut last = 0.0;
        for step in 0..=1000 {
            let value = ease(easing, f64::from(step) / 1000.0);
            assert!(value >= last, "{easing:?} went back at step {step}");
            last = value;
        }
    }
}

#[test]
fn the_curves_are_the_wallpapers_formulas() {
    // The values scootbg's transition pinned before it shared this curve.
    let t = 0.25;
    assert_eq!(ease(Easing::Linear, t), 0.25);
    assert_eq!(ease(Easing::EaseIn, t), 0.015625);
    assert_eq!(ease(Easing::EaseOut, t), 1.0 - 0.75f64.powi(3));
    assert_eq!(ease(Easing::EaseInOut, t), 4.0 * 0.25f64.powi(3));
    assert_eq!(ease(Easing::EaseInOut, 0.75), 1.0 - 0.5f64.powi(3) / 2.0);
    assert_eq!(ease(Easing::Smooth, t), 0.0625 * 2.5);
}

#[test]
fn names_round_trip() {
    for easing in Easing::ALL {
        assert_eq!(Easing::from_name(easing.name()), Some(easing));
    }
    assert_eq!(Easing::from_name("bounce"), None);
    assert_eq!(Easing::default(), Easing::EaseOut);
}

#[test]
fn no_transition_or_none_or_zero_is_instant() {
    assert_eq!(Fade::from_wallpaper(None, None, None), None);
    assert_eq!(Fade::from_wallpaper(Some("none"), Some("800"), None), None);
    assert_eq!(Fade::from_wallpaper(Some(""), None, None), None);
    assert_eq!(Fade::from_wallpaper(Some("fade"), Some("0"), None), None);
    assert_eq!(Fade::new(0, Easing::Linear), None);
}

#[test]
fn every_animated_kind_cross_fades_with_its_timing() {
    for kind in ["fade", "wipe", "grow", "a-kind-added-later"] {
        let fade = Fade::from_wallpaper(Some(kind), Some("800"), Some("smooth"))
            .expect("an animated kind fades the chrome");
        assert_eq!(fade.duration_ms(), 800, "{kind}");
        assert_eq!(fade.easing, Easing::Smooth, "{kind}");
    }
}

#[test]
fn missing_or_unreadable_timing_takes_the_wallpapers_defaults() {
    let default = Fade::new(DEFAULT_DURATION_MS, Easing::EaseOut);
    assert_eq!(Fade::from_wallpaper(Some("fade"), None, None), default);
    for bad in ["", "-5", "1e3", " 500", "60001", "99999999999"] {
        assert_eq!(
            Fade::from_wallpaper(Some("fade"), Some(bad), Some("curly")),
            default,
            "{bad:?}"
        );
    }
    assert_eq!(
        Fade::from_wallpaper(Some("fade"), Some("60000"), None).map(Fade::duration_ms),
        Some(MAX_DURATION_MS)
    );
}

#[test]
fn a_duration_past_the_cap_is_clamped() {
    let fade = Fade::new(u32::MAX, Easing::Linear).expect("non-zero");
    assert_eq!(fade.duration_ms(), MAX_DURATION_MS);
}

#[test]
fn progress_follows_the_clock_and_lands() {
    let fade = Fade::new(400, Easing::Linear).expect("non-zero");
    assert_eq!(fade.progress(Duration::ZERO), 0.0);
    assert_eq!(fade.progress(Duration::from_millis(100)), 0.25);
    assert_eq!(fade.progress(Duration::from_millis(400)), 1.0);
    assert_eq!(fade.progress(Duration::from_secs(9)), 1.0);
    assert!(!fade.is_done(Duration::from_millis(399)));
    assert!(fade.is_done(Duration::from_millis(400)));
}
