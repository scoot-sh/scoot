//! The focus tint: off at 0, the accent's hue turned toward the app's when on, recomputed only
//! when its inputs change, and never a crash on hostile input.

use scoot_core::WindowId;

use super::super::{Appearance, Color, Decorations};
use super::{clamp_tint, tinted_ring_color};

fn appearance(tint: f32) -> Appearance {
    Appearance {
        focus_ring_active_color: Color::new(47.0 / 255.0, 85.0 / 255.0, 150.0 / 255.0, 1.0),
        background_color: Color::new(247.0 / 255.0, 242.0 / 255.0, 234.0 / 255.0, 1.0),
        focus_ring_app_tint: tint,
        ..Appearance::default()
    }
}

fn bytes(color: Color) -> [u8; 3] {
    let byte = |v: f32| (v * 255.0).round() as u8;
    [byte(color.r), byte(color.g), byte(color.b)]
}

#[test]
fn no_tint_keeps_the_plain_active_color() {
    let mut decorations = Decorations::default();
    decorations.refresh_focus_tint(&appearance(0.0), Some((WindowId(1), "firefox")));
    assert_eq!(decorations.focus_color(WindowId(1)), None);
}

#[test]
fn a_tint_turns_the_accent_hue_toward_the_app_like_the_lab() {
    let look = appearance(0.25);
    let tinted = tinted_ring_color(&look, "firefox").expect("firefox has a hue");
    let hue = f64::from(scoot_look::app_color::app_hue("firefox"));
    assert_eq!(
        bytes(tinted),
        scoot_look::app_color::rotate_toward_hue([47, 85, 150], hue, 0.25)
    );
    assert_eq!(tinted.a, 1.0, "the active color's alpha is kept");
}

/// The reason for the rotation: a hue opposite the accent (Afterglow's
/// coral against code's teal, Linen's ink blue against Nautilus's) turns
/// the ring instead of mixing it toward gray.
#[test]
fn an_opposite_hue_turns_the_ring_and_never_grays_it() {
    let chroma = |rgb: [u8; 3]| {
        let lin = rgb.map(scoot_look::from_image::oklab::srgb_to_linear);
        let [_, a, b] = scoot_look::from_image::oklab::linear_to_oklab(lin[0], lin[1], lin[2]);
        a.hypot(b)
    };
    for (accent, app) in [
        ([253u8, 140, 96], "code"),
        ([253, 140, 96], "discord"),
        ([47, 85, 150], "org.gnome.Nautilus"),
        ([47, 85, 150], "gimp"),
    ] {
        let look = Appearance {
            focus_ring_active_color: Color::new(
                f32::from(accent[0]) / 255.0,
                f32::from(accent[1]) / 255.0,
                f32::from(accent[2]) / 255.0,
                1.0,
            ),
            focus_ring_app_tint: 0.5,
            ..Appearance::default()
        };
        let ring = bytes(tinted_ring_color(&look, app).expect("a hue"));
        assert!(
            chroma(ring) > chroma(accent) * 0.6,
            "{app} grayed {accent:?} to {ring:?}"
        );
    }
}

#[test]
fn only_the_focused_window_takes_the_tint() {
    let mut decorations = Decorations::default();
    decorations.refresh_focus_tint(&appearance(0.5), Some((WindowId(7), "foot")));
    assert!(decorations.focus_color(WindowId(7)).is_some());
    assert_eq!(decorations.focus_color(WindowId(8)), None);
}

#[test]
fn an_empty_app_id_or_no_focus_is_the_plain_color() {
    let mut decorations = Decorations::default();
    decorations.refresh_focus_tint(&appearance(0.5), Some((WindowId(1), "  ")));
    assert_eq!(decorations.focus_color(WindowId(1)), None);
    decorations.refresh_focus_tint(&appearance(0.5), None);
    assert_eq!(decorations.focus_color(WindowId(1)), None);
}

#[test]
fn the_tint_follows_focus_app_id_and_appearance_changes() {
    let mut decorations = Decorations::default();
    let look = appearance(0.5);
    decorations.refresh_focus_tint(&look, Some((WindowId(1), "foot")));
    let foot = decorations.focus_color(WindowId(1)).unwrap();
    // The same window retitled to another app recomputes.
    decorations.refresh_focus_tint(&look, Some((WindowId(1), "firefox")));
    let firefox = decorations.focus_color(WindowId(1)).unwrap();
    assert_ne!(bytes(foot), bytes(firefox));
    // Focus moves: the new window takes it, the old one loses it.
    decorations.refresh_focus_tint(&look, Some((WindowId(2), "firefox")));
    assert_eq!(decorations.focus_color(WindowId(1)), None);
    assert_eq!(
        bytes(decorations.focus_color(WindowId(2)).unwrap()),
        bytes(firefox)
    );
    // A reload that changes the active color recomputes too.
    let mut reloaded = look.clone();
    reloaded.focus_ring_active_color = Color::new(1.0, 0.0, 0.0, 1.0);
    decorations.refresh_focus_tint(&reloaded, Some((WindowId(2), "firefox")));
    assert_ne!(
        bytes(decorations.focus_color(WindowId(2)).unwrap()),
        bytes(firefox)
    );
}

#[test]
fn an_out_of_range_tint_is_clamped_and_nan_is_none() {
    assert_eq!(clamp_tint(f32::NAN), 0.0);
    assert_eq!(clamp_tint(-1.0), 0.0);
    assert_eq!(clamp_tint(7.0), 1.0);
    assert_eq!(clamp_tint(f32::INFINITY), 1.0);
    assert_eq!(clamp_tint(0.25), 0.25);
    let clamped = Appearance {
        focus_ring_app_tint: f32::NAN,
        ..Appearance::default()
    }
    .clamped(12);
    assert_eq!(clamped.focus_ring_app_tint, 0.0);
}
