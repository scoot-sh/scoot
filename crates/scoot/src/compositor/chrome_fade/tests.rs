use std::time::{Duration, Instant};

use scoot_rt::fade::{Easing, Fade};

use super::*;

fn chrome(active: [f32; 3], inactive: [f32; 3], tint: f32) -> Chrome {
    let [r, g, b] = active;
    let [ir, ig, ib] = inactive;
    Chrome {
        active: Color::new(r, g, b, 1.0),
        inactive: Color::new(ir, ig, ib, 1.0),
        tint,
        glow: 0.0,
    }
}

/// A background that stays put: nothing is ink on it.
const PAPER: [Color; 2] = [Color::new(0.1, 0.1, 0.1, 1.0); 2];

fn fade(ms: u32, easing: Easing) -> Fade {
    Fade::new(ms, easing).expect("a non-zero fade")
}

#[test]
fn nothing_to_fade_is_no_fade() {
    let same = chrome([0.9, 0.5, 0.2], [0.3, 0.3, 0.3], 0.2);
    assert!(
        ChromeFade::new(same, same, PAPER, fade(500, Easing::Linear), Instant::now()).is_none()
    );
}

#[test]
fn a_fade_starts_on_screen_and_lands_exactly_on_its_target() {
    let from = chrome([0.9, 0.5, 0.2], [0.3, 0.3, 0.3], 0.0);
    let to = chrome([0.2, 0.4, 0.9], [0.8, 0.8, 0.75], 0.6);
    let start = Instant::now();
    let running =
        ChromeFade::new(from, to, PAPER, fade(500, Easing::EaseOut), start).expect("a fade");
    let (first, landed) = running.at(start);
    assert!(!landed);
    assert_eq!(first, from, "the first frame shows what was on screen");
    let (last, landed) = running.at(start + Duration::from_millis(500));
    assert!(landed);
    assert_eq!(last, to, "the last frame is the target, bit for bit");
    let (late, landed) = running.at(start + Duration::from_secs(30));
    assert!(landed && late == to, "a late frame lands too");
    assert_eq!(running.target(), to);
}

#[test]
fn a_clock_behind_the_start_shows_the_start() {
    let from = chrome([0.9, 0.5, 0.2], [0.3, 0.3, 0.3], 0.0);
    let to = chrome([0.2, 0.4, 0.9], [0.8, 0.8, 0.75], 1.0);
    let start = Instant::now() + Duration::from_secs(1);
    let running =
        ChromeFade::new(from, to, PAPER, fade(500, Easing::Linear), start).expect("a fade");
    assert_eq!(running.at(Instant::now()), (from, false));
}

#[test]
fn the_middle_moves_every_channel_between_the_ends() {
    let from = chrome([0.9, 0.5, 0.2], [0.1, 0.1, 0.1], 0.0);
    let to = chrome([0.2, 0.4, 0.9], [0.9, 0.9, 0.9], 1.0);
    let start = Instant::now();
    let running =
        ChromeFade::new(from, to, PAPER, fade(400, Easing::Linear), start).expect("a fade");
    let (mid, landed) = running.at(start + Duration::from_millis(200));
    assert!(!landed);
    assert!(
        (mid.tint - 0.5).abs() < 1e-6,
        "the tint lerps: {}",
        mid.tint
    );
    // A gray to a gray stays gray, and lands between the ends.
    assert!((mid.inactive.r - mid.inactive.g).abs() < 1e-3);
    assert!(mid.inactive.r > 0.1 && mid.inactive.r < 0.9);
    assert!(mid.active != from.active && mid.active != to.active);
    for v in [mid.active.r, mid.active.g, mid.active.b, mid.active.a] {
        assert!((0.0..=1.0).contains(&v));
    }
}

#[test]
fn the_curve_is_the_fades_own() {
    // An ease-out fade is further along at its first quarter than a linear
    // one: the chrome follows the wallpaper's curve, not its own.
    let from = chrome([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], 0.0);
    let to = chrome([1.0, 1.0, 1.0], [1.0, 1.0, 1.0], 1.0);
    let start = Instant::now();
    let quarter = start + Duration::from_millis(100);
    let tint = |easing| {
        ChromeFade::new(from, to, PAPER, fade(400, easing), start)
            .expect("a fade")
            .at(quarter)
            .0
            .tint
    };
    assert!((tint(Easing::Linear) - 0.25).abs() < 1e-6);
    let eased = scoot_rt::fade::ease(Easing::EaseOut, 0.25) as f32;
    assert!((tint(Easing::EaseOut) - eased).abs() < 1e-6);
}

#[test]
fn translucent_ring_colors_fade_their_alpha() {
    let mut from = chrome([0.5, 0.5, 0.5], [0.5, 0.5, 0.5], 0.0);
    from.active.a = 0.0;
    let to = chrome([0.5, 0.5, 0.5], [0.5, 0.5, 0.5], 0.0);
    let start = Instant::now();
    let running =
        ChromeFade::new(from, to, PAPER, fade(100, Easing::Linear), start).expect("a fade");
    let (mid, _) = running.at(start + Duration::from_millis(50));
    assert!((mid.active.a - 0.5).abs() < 1e-6, "{}", mid.active.a);
}

fn hex(text: &str) -> Color {
    let v = u32::from_str_radix(text.trim_start_matches('#'), 16).expect("hex");
    let c = |shift: u32| f32::from((v >> shift) as u8) / 255.0;
    Color::new(c(16), c(8), c(0), 1.0)
}

fn ratio(a: Color, b: Color) -> f64 {
    scoot_look::mix::contrast(
        [a.r, a.g, a.b].map(f64::from),
        [b.r, b.g, b.b].map(f64::from),
    )
}

/// The ink rule's floor on the ring, the lab's: between afterglow and
/// linen (opposite polarity) a ring color that flips against the
/// background (here light on dark going dark on light) is never mixed
/// through the background's gray: at every one of 51 steps it holds 3:1 on
/// the background mixed so far.
#[test]
fn a_ring_moving_against_the_background_never_fades_into_it() {
    let (dark_bg, light_bg) = (hex("#141615"), hex("#f7f2ea"));
    let afterglow = Chrome {
        active: hex("#fd8c60"),
        inactive: hex("#f1efea"),
        tint: 0.0,
        glow: 0.0,
    };
    let linen = Chrome {
        active: hex("#2f5596"),
        inactive: hex("#1d2433"),
        tint: 0.0,
        glow: 0.0,
    };
    for (from, to, paper) in [
        (afterglow, linen, [dark_bg, light_bg]),
        (linen, afterglow, [light_bg, dark_bg]),
    ] {
        let start = Instant::now();
        let running =
            ChromeFade::new(from, to, paper, fade(500, Easing::Linear), start).expect("a fade");
        let bg = [paper[0], paper[1]]
            .map(|c| scoot_look::mix::Mixable::from_srgb([c.r, c.g, c.b].map(f64::from), 1.0));
        let mut worst = f64::INFINITY;
        for step in 0..=50u64 {
            let (chrome, _) = running.at(start + Duration::from_millis(step * 10));
            let [r, g, b, _] = scoot_look::mix::mix(&bg[0], &bg[1], step as f64 / 50.0);
            let under = Color::new(r as f32, g as f32, b as f32, 1.0);
            worst = worst.min(ratio(chrome.inactive, under));
        }
        assert!(worst >= 3.0, "worst {worst:.2}:1");
    }
}

/// The glow's strength steps with the rest of the chrome: a look going
/// from a glowing ring to none fades the glow out over the same curve
/// rather than cutting it off while the ring fades, and lands on exactly 0.
#[test]
fn the_glow_fades_with_the_ring_and_lands_on_its_target() {
    let colors = chrome([0.9, 0.5, 0.2], [0.3, 0.3, 0.3], 0.0);
    let from = Chrome {
        glow: 0.35,
        ..colors
    };
    let to = Chrome {
        glow: 0.0,
        ..colors
    };
    let start = Instant::now();
    let running = ChromeFade::new(from, to, PAPER, fade(400, Easing::Linear), start)
        .expect("a glow change alone is a fade");
    let (mid, landed) = running.at(start + Duration::from_millis(100));
    assert!(!landed);
    assert!((mid.glow - 0.35 * 0.75).abs() < 1e-6, "{}", mid.glow);
    assert!(mid.glow > to.glow && mid.glow < from.glow);
    // The colors held still (give or take the OKLab round trip).
    for (got, want) in [
        (mid.active.r, colors.active.r),
        (mid.active.g, colors.active.g),
        (mid.active.b, colors.active.b),
    ] {
        assert!((got - want).abs() < 1e-4, "{:?}", mid.active);
    }
    let (last, landed) = running.at(start + Duration::from_millis(400));
    assert!(landed);
    assert_eq!(last.glow.to_bits(), 0.0f32.to_bits());
}

/// The glow is one of the fields the chrome reads and writes, so a reload
/// diffs it against the fade's target and a fade frame writes it to the
/// appearance the ring pass draws from.
#[test]
fn the_glow_rides_in_and_out_of_the_appearance() {
    let mut appearance = Appearance {
        focus_ring_glow: 0.35,
        ..Appearance::default()
    };
    assert_eq!(Chrome::of(&appearance).glow, 0.35);
    Chrome {
        glow: 0.6,
        ..Chrome::of(&appearance)
    }
    .write(&mut appearance);
    assert_eq!(appearance.focus_ring_glow, 0.6);
}
