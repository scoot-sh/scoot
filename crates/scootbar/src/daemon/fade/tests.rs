use std::time::{Duration, Instant};

use scoot_rt::fade::{Easing, Fade};
use scootui::color::Color;
use scootui::theme::Theme;

use super::{Fading, STEP};

fn dark() -> Theme {
    Theme::default()
}

fn light() -> Theme {
    Theme {
        background: Color {
            r: 0xf4,
            g: 0xef,
            b: 0xe6,
        },
        foreground: Color {
            r: 0x2a,
            g: 0x26,
            b: 0x21,
        },
        ..Theme::default()
    }
}

fn fade(ms: u32) -> Option<Fade> {
    Fade::new(ms, Easing::EaseOut)
}

#[test]
fn an_idle_bar_has_no_timeout() {
    let mut fading = Fading::default();
    let now = Instant::now();
    assert_eq!(fading.timeout(now), None);
    assert_eq!(fading.step(now), None);
    assert!(!fading.running());
}

#[test]
fn a_fade_shows_what_showed_first_then_steps_and_lands_with_no_timeout_left() {
    let mut fading = Fading::default();
    let start = Instant::now();
    assert_eq!(fading.start(dark(), light(), fade(100), start), dark());
    assert!(fading.running());
    assert_eq!(
        fading.timeout(start),
        Some(Duration::ZERO),
        "the first step is due"
    );
    let first = fading.step(start).expect("a step is due");
    assert_eq!(first, dark());
    assert_eq!(fading.timeout(start), Some(STEP));
    assert_eq!(fading.step(start + STEP / 2), None, "not due yet");
    let mut now = start;
    let mut steps = 1;
    while fading.running() {
        now += STEP;
        if let Some(theme) = fading.step(now) {
            steps += 1;
            if !fading.running() {
                assert_eq!(theme, light(), "the last step is the target");
            }
        }
        assert!(steps < 100, "the fade never landed");
    }
    assert_eq!(fading.timeout(now), None, "nothing wakes the bar after it");
    // About duration / STEP steps: 100 ms at 16 ms is 7, plus the first.
    assert!((7..=9).contains(&steps), "{steps} steps");
}

#[test]
fn the_landing_step_is_never_later_than_the_end() {
    let mut fading = Fading::default();
    let start = Instant::now();
    fading.start(dark(), light(), fade(20), start);
    fading.step(start);
    // The next step is due at the end (20 ms), not at 16 + 16.
    fading.step(start + STEP);
    assert_eq!(fading.timeout(start + STEP), Some(Duration::from_millis(4)));
}

#[test]
fn no_timing_or_nothing_to_fade_lands_at_once_and_stops_a_running_fade() {
    let mut fading = Fading::default();
    let now = Instant::now();
    fading.start(dark(), light(), fade(500), now);
    assert!(fading.running());
    assert_eq!(fading.start(dark(), light(), None, now), light());
    assert!(!fading.running());
    assert_eq!(fading.timeout(now), None);
    assert_eq!(fading.start(light(), light(), fade(500), now), light());
    assert!(!fading.running());
}

#[test]
fn a_reload_mid_fade_starts_from_what_shows() {
    let mut fading = Fading::default();
    let start = Instant::now();
    fading.start(dark(), light(), fade(400), start);
    let shown = fading
        .step(start + Duration::from_millis(100))
        .expect("the first step is due");
    assert_ne!(shown, dark());
    assert_ne!(shown, light());
    // Back to the dark look, from the mix on screen.
    let later = start + Duration::from_millis(101);
    assert_eq!(fading.start(shown, dark(), fade(400), later), shown);
    assert_eq!(fading.step(later), Some(shown));
}
