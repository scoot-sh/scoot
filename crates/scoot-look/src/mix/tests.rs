use super::*;
use crate::from_image::oklab::{linear_to_oklab, srgb_to_linear};

const AMBER: [u8; 3] = [0xe8, 0x9a, 0x3c];
const BLUE: [u8; 3] = [0x3c, 0x6e, 0xe8];

#[test]
fn both_ends_are_exactly_the_colors_given() {
    let from = Mixable::from_srgb([0.1, 0.2, 0.3], 0.4);
    let to = Mixable::from_srgb([0.9, 0.8, 0.7], 1.0);
    assert_eq!(mix(&from, &to, 0.0), [0.1, 0.2, 0.3, 0.4]);
    assert_eq!(mix(&from, &to, 1.0), [0.9, 0.8, 0.7, 1.0]);
    assert_eq!(mix(&from, &to, -2.0), [0.1, 0.2, 0.3, 0.4]);
    assert_eq!(mix(&from, &to, 5.0), [0.9, 0.8, 0.7, 1.0]);
    assert_eq!(mix(&from, &to, f64::NAN), [0.1, 0.2, 0.3, 0.4]);
}

#[test]
fn a_color_mixed_with_itself_stays_put() {
    let color = Mixable::from_srgb8(AMBER, 255);
    for step in 0..=10 {
        let t = f64::from(step) / 10.0;
        assert_eq!(mix8(&color, &color, t), [AMBER[0], AMBER[1], AMBER[2], 255]);
    }
}

#[test]
fn the_middle_is_the_oklab_midpoint() {
    let (from, to) = (
        Mixable::from_srgb8(AMBER, 255),
        Mixable::from_srgb8(BLUE, 255),
    );
    let [r, g, b, a] = mix8(&from, &to, 0.5);
    assert_eq!(a, 255);
    let lab = |rgb: [u8; 3]| {
        let [r, g, b] = rgb.map(srgb_to_linear);
        linear_to_oklab(r, g, b)
    };
    let (p, q, m) = (lab(AMBER), lab(BLUE), lab([r, g, b]));
    for i in 0..3 {
        let want = (p[i] + q[i]) / 2.0;
        assert!(
            (m[i] - want).abs() < 0.01,
            "component {i}: {} against {want}",
            m[i]
        );
    }
}

#[test]
fn an_oklab_mix_keeps_its_lightness_where_srgb_would_dip() {
    // The point of mixing in OKLab: halfway from amber to blue the
    // lightness sits between the two, where a straight sRGB mix is darker
    // than either end.
    let (from, to) = (
        Mixable::from_srgb8(AMBER, 255),
        Mixable::from_srgb8(BLUE, 255),
    );
    let lightness = |rgb: [u8; 3]| {
        let [r, g, b] = rgb.map(srgb_to_linear);
        linear_to_oklab(r, g, b)[0]
    };
    let [r, g, b, _] = mix8(&from, &to, 0.5);
    let ok = lightness([r, g, b]);
    let srgb = lightness([0, 1, 2].map(|i| ((u16::from(AMBER[i]) + u16::from(BLUE[i])) / 2) as u8));
    let (lo, hi) = (
        lightness(AMBER).min(lightness(BLUE)),
        lightness(AMBER).max(lightness(BLUE)),
    );
    assert!(
        ok >= lo - 1e-3 && ok <= hi + 1e-3,
        "{ok} outside {lo}..{hi}"
    );
    assert!(
        srgb < ok,
        "the sRGB midpoint {srgb} should be darker than OKLab's {ok}"
    );
}

#[test]
fn alpha_mixes_straight() {
    let (from, to) = (
        Mixable::from_srgb8(AMBER, 0),
        Mixable::from_srgb8(AMBER, 200),
    );
    assert_eq!(mix(&from, &to, 0.25)[3], 0.25 * 200.0 / 255.0);
}

#[test]
fn out_of_range_and_nan_inputs_clamp_and_never_leave_gamut() {
    let from = Mixable::from_srgb([f64::NAN, -1.0, 2.0], f64::INFINITY);
    assert_eq!(from.srgb(), [0.0, 0.0, 1.0, 1.0]);
    let to = Mixable::from_srgb([1.0, 1.0, 0.0], f64::NAN);
    for step in 0..=100 {
        for v in mix(&from, &to, f64::from(step) / 100.0) {
            assert!((0.0..=1.0).contains(&v), "{v} at step {step}");
        }
    }
}

#[test]
fn every_step_between_black_and_white_is_monotonic() {
    let (from, to) = (
        Mixable::from_srgb8([0; 3], 255),
        Mixable::from_srgb8([255; 3], 255),
    );
    let mut last = 0u8;
    for step in 0..=255 {
        let [r, g, b, _] = mix8(&from, &to, f64::from(step) / 255.0);
        assert!(r == g && g == b, "a gray mix stays gray");
        assert!(r >= last, "step {step} went back");
        last = r;
    }
    assert_eq!(last, 255);
}

fn hex(text: &str) -> Mixable {
    let v = u32::from_str_radix(text.trim_start_matches('#'), 16).expect("hex");
    Mixable::from_srgb8([(v >> 16) as u8, (v >> 8) as u8, v as u8], 255)
}

fn rgb(m: [f64; 4]) -> [f64; 3] {
    [m[0], m[1], m[2]]
}

/// afterglow's and linen's background and foreground: the opposite-polarity
/// pair a straight mix loses the text on.
const DARK: (&str, &str) = ("#141615", "#f1efea");
const LIGHT: (&str, &str) = ("#f7f2ea", "#1d2433");

#[test]
fn a_straight_mix_loses_the_text_between_opposite_looks() {
    // The premise the ink rule exists for, measured: without it the
    // midpoint is about 1:1.
    let (bg, fg) = ((hex(DARK.0), hex(LIGHT.0)), (hex(DARK.1), hex(LIGHT.1)));
    let paper = rgb(mix(&bg.0, &bg.1, 0.5));
    let ink = rgb(mix(&fg.0, &fg.1, 0.5));
    assert!(contrast(ink, paper) < 1.5, "{}", contrast(ink, paper));
}

#[test]
fn ink_holds_three_to_one_over_every_step_both_ways() {
    for (from, to) in [(DARK, LIGHT), (LIGHT, DARK)] {
        let (bg, fg) = ((hex(from.0), hex(to.0)), (hex(from.1), hex(to.1)));
        assert!(is_ink(&fg.0, &fg.1, &bg.0, &bg.1));
        let mut worst = f64::INFINITY;
        for step in 0..=50 {
            let t = f64::from(step) / 50.0;
            let paper = rgb(mix(&bg.0, &bg.1, t));
            let ink = rgb(mix_on(&fg.0, &fg.1, t, true, paper));
            worst = worst.min(contrast(ink, paper));
        }
        assert!(worst >= 3.0, "{from:?} -> {to:?}: worst {worst:.2}:1");
    }
}

#[test]
fn a_color_moving_with_the_paper_or_barely_is_no_ink() {
    let (bg0, bg1) = (hex(DARK.0), hex(LIGHT.0));
    // Same direction as the paper.
    assert!(!is_ink(&hex("#202020"), &hex("#f0f0f0"), &bg0, &bg1));
    // Against it, but under the threshold: a mid-gray going a little
    // darker mixes as usual.
    let (gray, darker) = (hex("#808080"), hex("#555555"));
    assert!((gray.lightness() - darker.lightness()).abs() < INK_FLIP);
    assert!(!is_ink(&gray, &darker, &bg0, &bg1));
    // A paper that barely moves makes nothing ink.
    assert!(!is_ink(&hex(DARK.1), &hex(LIGHT.1), &bg0, &hex("#303030")));
}

#[test]
fn an_ink_keeps_its_exact_ends() {
    let (a, b) = (hex(DARK.1), hex(LIGHT.1));
    assert_eq!(mix_on(&a, &b, 0.0, true, [0.5; 3]), a.srgb());
    assert_eq!(mix_on(&a, &b, 1.0, true, [0.5; 3]), b.srgb());
}

#[test]
fn the_labs_afterglow_to_linen_verdicts_hold_natively() {
    // `lab/tests/transition.test.ts` ("mixes, rather than flips, colors
    // that do not move against the background"): between afterglow and
    // linen the foreground is ink, the background and the accent are not.
    let (bg0, bg1) = (hex(DARK.0), hex(LIGHT.0));
    assert!(is_ink(&hex(DARK.1), &hex(LIGHT.1), &bg0, &bg1));
    assert!(!is_ink(&bg0, &bg1, &bg0, &bg1));
    let (amber, ink_blue) = (hex("#fd8c60"), hex("#2f5596"));
    assert!(!is_ink(&amber, &ink_blue, &bg0, &bg1));
    // And so the accent mixes: its midpoint is neither end.
    let mid = mix(&amber, &ink_blue, 0.5);
    assert_ne!(mid, amber.srgb());
    assert_ne!(mid, ink_blue.srgb());
}
