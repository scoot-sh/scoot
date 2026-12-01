use std::time::{Duration, Instant};

use scoot_rt::fade::{Easing, Fade};

use super::*;

const AFTERGLOW_BG: Color = Color {
    r: 0x14,
    g: 0x16,
    b: 0x15,
};
const LINEN_BG: Color = Color {
    r: 0xf4,
    g: 0xef,
    b: 0xe6,
};

fn fade(ms: u32) -> Fade {
    Fade::new(ms, Easing::EaseOut).expect("a non-zero fade")
}

fn dark() -> Theme {
    Theme {
        background: AFTERGLOW_BG,
        ..Theme::default()
    }
}

fn light() -> Theme {
    Theme {
        background: LINEN_BG,
        foreground: Color {
            r: 0x2a,
            g: 0x26,
            b: 0x21,
        },
        accent: Color {
            r: 0x3c,
            g: 0x6e,
            b: 0xe8,
        },
        ..Theme::default()
    }
}

#[test]
fn the_same_theme_is_no_fade() {
    assert!(ThemeFade::new(dark(), dark(), fade(500), Instant::now()).is_none());
}

#[test]
fn a_fade_starts_on_what_shows_and_lands_exactly() {
    let start = Instant::now();
    let running = ThemeFade::new(dark(), light(), fade(500), start).expect("a fade");
    assert_eq!(
        running.at(start),
        (dark(), false),
        "the first step is what shows"
    );
    assert_eq!(
        running.at(start + Duration::from_millis(500)),
        (light(), true)
    );
    assert_eq!(running.at(start + Duration::from_secs(60)), (light(), true));
    assert_eq!(running.target(), light());
    assert_eq!(running.end(), start + Duration::from_millis(500));
}

#[test]
fn the_middle_lies_between_and_untouched_tokens_stay_put() {
    let start = Instant::now();
    let running = ThemeFade::new(dark(), light(), fade(400), start).expect("a fade");
    let (mid, landed) = running.at(start + Duration::from_millis(100));
    assert!(!landed);
    assert!(mid.background.r > AFTERGLOW_BG.r && mid.background.r < LINEN_BG.r);
    // `dim` and `urgent` are the same in both themes: every step keeps them.
    assert_eq!(mid.dim, dark().dim);
    assert_eq!(mid.urgent, dark().urgent);
}

#[test]
fn the_state_ladder_fades_when_both_ends_have_one() {
    let from = Theme {
        state: Some(StateColors::ladder(dark().foreground)),
        ..dark()
    };
    let to = Theme {
        state: Some(StateColors::ladder(light().foreground)),
        ..light()
    };
    let start = Instant::now();
    let running = ThemeFade::new(from, to, fade(400), start).expect("a fade");
    let (mid, _) = running.at(start + Duration::from_millis(200));
    let (Some(a), Some(b), Some(m)) = (from.state, to.state, mid.state) else {
        panic!("both ends and the middle have a ladder");
    };
    // The hover tint is the foreground at an alpha: ink on a background
    // that flips polarity, so it is one end or the other, never the gray
    // between. The highlight (white at 6 %) moves with nothing: it mixes.
    assert!(m.hover.color == a.hover.color || m.hover.color == b.hover.color);
    assert_eq!(
        m.hover.alpha, a.hover.alpha,
        "the same alpha on both ends stays"
    );
    assert_eq!(m.highlight, a.highlight, "an unchanged tint stays put");
}

#[test]
fn a_ladder_on_one_end_only_is_the_targets_from_the_start() {
    let to = Theme {
        state: Some(StateColors::ladder(light().foreground)),
        ..light()
    };
    let start = Instant::now();
    let running = ThemeFade::new(dark(), to, fade(400), start).expect("a fade");
    assert_eq!(
        running.at(start + Duration::from_millis(1)).0.state,
        to.state
    );
    let running = ThemeFade::new(to, dark(), fade(400), start).expect("a fade");
    assert_eq!(running.at(start + Duration::from_millis(1)).0.state, None);
}

#[test]
fn a_step_allocates_nothing() {
    let start = Instant::now();
    let from = Theme {
        state: Some(StateColors::ladder(dark().foreground)),
        ..dark()
    };
    let to = Theme {
        state: Some(StateColors::ladder(light().foreground)),
        ..light()
    };
    let running = ThemeFade::new(from, to, fade(500), start).expect("a fade");
    let (_, allocations) = scootbg_mem::count_allocations(|| {
        for step in 0..=60u64 {
            std::hint::black_box(running.at(start + Duration::from_millis(step * 8)));
        }
    });
    assert_eq!(allocations, 0);
}

/// afterglow's and linen's bar palettes (`looks/*/look.toml`).
fn afterglow() -> Theme {
    let c = |r, g, b| Color { r, g, b };
    Theme {
        background: c(0x14, 0x16, 0x15),
        foreground: c(0xf1, 0xef, 0xea),
        accent: c(0xfd, 0x8c, 0x60),
        hover: c(0xf2, 0xb3, 0x5c),
        dim: c(0x8e, 0x91, 0x8d),
        urgent: c(0xff, 0x5f, 0x6d),
        state: None,
    }
}

fn linen() -> Theme {
    let c = |r, g, b| Color { r, g, b };
    Theme {
        background: c(0xf7, 0xf2, 0xea),
        foreground: c(0x1d, 0x24, 0x33),
        accent: c(0x2f, 0x55, 0x96),
        hover: c(0x24, 0x46, 0x7f),
        dim: c(0x67, 0x6b, 0x73),
        urgent: c(0xc0, 0x39, 0x2b),
        state: None,
    }
}

fn ratio(a: Color, b: Color) -> f64 {
    scoot_look::app_color::ratio([a.r, a.g, a.b], [b.r, b.g, b.b])
}

/// The ink rule's floor, the lab's: text on the bar never drops under 3:1
/// at any of 51 steps between afterglow and linen, either way, where a
/// straight mix passes through about 1:1.
#[test]
fn text_holds_three_to_one_on_its_bar_at_every_step_both_ways() {
    for (from, to) in [(afterglow(), linen()), (linen(), afterglow())] {
        let start = Instant::now();
        let running = ThemeFade::new(from, to, fade(500), start).expect("a fade");
        let mut worst = f64::INFINITY;
        for step in 0..=50u64 {
            let (theme, _) = running.at(start + Duration::from_millis(step * 10));
            worst = worst.min(ratio(theme.foreground, theme.background));
        }
        assert!(worst >= 3.0, "worst {worst:.2}:1");
    }
}
