//! Tests for carrying a base's colors onto a generated palette.

use super::*;
use crate::from_image::oklab::Lch;

fn roles() -> Roles {
    Roles {
        background: "#0a1725".into(),
        surface: "#142131".into(),
        foreground: "#e1e9f2".into(),
        dim: "#7f8d9e".into(),
        border: "#4d5f73".into(),
        accent: "#67b3ff".into(),
        accent_fg: "#0a1725".into(),
        urgent: "#f66d67".into(),
        accent_source: super::super::AccentSource::Foreground,
    }
}

/// Afterglow's palette from before it wore a photo: a fixed base for the
/// carry cases (lab/tests/from-image.test.ts holds the same literal).
fn afterglow() -> Palette {
    Palette {
        background: "#141615".into(),
        foreground: "#f1efea".into(),
        dim: "#8e918d".into(),
        accent: "#fd8c60".into(),
        urgent: "#ff5f6d".into(),
        surface: "#1b1d1c".into(),
        hover: "#f2b35c".into(),
        focus: "#fd8c60".into(),
        border: "#2a2d2b".into(),
        accent_fg: "#141615".into(),
        selection: "#2a2c2b".into(),
        selection_text: "#f1efea".into(),
        r#match: "#fd8c60".into(),
    }
}

#[test]
fn a_palette_color_becomes_the_role_it_was() {
    let (base, r) = (afterglow(), roles());
    assert_eq!(carry("inactive-color", "#8e918d", &base, &r), r.dim);
    assert_eq!(carry("background", "#F1EFEA", &base, &r), r.foreground);
    assert_eq!(carry("active-color", "#fd8c60", &base, &r), r.accent);
    // accent-fg and background share a value in afterglow: the key's own
    // role name picks which.
    assert_eq!(carry("accent-fg", "#141615", &base, &r), r.accent_fg);
}

#[test]
fn a_quiet_neutral_stays_quiet_and_a_key_name_does_not_make_it_the_ring() {
    // Afterglow's `colors.focus` (#2c2f2d) is a raised gray, not the palette's
    // focus ring: carried by name it would turn the launcher's border and
    // selected row the full accent.
    let (base, r) = (afterglow(), roles());
    let carried = carry("focus", "#2c2f2d", &base, &r);
    assert_ne!(carried, r.accent);
    let (now, bg, fg) = (
        Lch::from_hex(&carried),
        Lch::from_hex(&r.background),
        Lch::from_hex(&r.foreground),
    );
    let t_old = (Lch::from_hex("#2c2f2d").l - Lch::from_hex(&base.background).l)
        / (Lch::from_hex(&base.foreground).l - Lch::from_hex(&base.background).l);
    let t_new = (now.l - bg.l) / (fg.l - bg.l);
    assert!(
        (t_new - t_old).abs() < 0.03,
        "placed at {t_new}, was {t_old}"
    );
    assert!(
        now.c <= bg.c + 0.005,
        "tinted like the background: {carried}"
    );
    assert!(
        ratio(&carried, &r.background) < 2.0,
        "still quiet: {carried}"
    );
}

#[test]
fn a_carried_neutral_keeps_its_contrast_up_to_the_text_bar() {
    // Linen's inactive workspaces (#8f887f) read at 3.14 on its background.
    let linen = Palette {
        background: "#f7f2ea".into(),
        foreground: "#1d2433".into(),
        dim: "#676b73".into(),
        accent: "#2f5596".into(),
        urgent: "#c0392b".into(),
        surface: "#fffdf8".into(),
        hover: "#24467f".into(),
        focus: "#2f5596".into(),
        border: "#e2d9cb".into(),
        accent_fg: "#ffffff".into(),
        selection: "#ebe4d8".into(),
        selection_text: "#1d2433".into(),
        r#match: "#2f5596".into(),
    };
    let r = Roles {
        background: "#eef3ee".into(),
        surface: "#f6fbf6".into(),
        foreground: "#18221f".into(),
        dim: "#5d6c68".into(),
        border: "#a0aca8".into(),
        accent: "#1d5618".into(),
        accent_fg: "#ffffff".into(),
        urgent: "#b3261e".into(),
        accent_source: super::super::AccentSource::Foreground,
    };
    let was = ratio("#8f887f", &linen.background);
    let carried = carry("inactive-color", "#8f887f", &linen, &r);
    assert!(
        ratio(&carried, &r.background) >= was.min(KEEP_CONTRAST_MAX) - 1e-9,
        "{carried}"
    );
}

#[test]
fn a_tint_that_is_no_palette_color_takes_the_role_it_is_closest_to() {
    let (base, r) = (afterglow(), roles());
    // Afterglow's amber hover sits beside its coral accent.
    assert_eq!(carry("hover", "#f2b35c", &base, &r), r.accent);
    // A muted olive (chroma 0.047) beside `dim` stays a quiet ink, never the accent: an
    // inactive workspace label must not read like the active one.
    assert_eq!(carry("inactive-color", "#9a8f6f", &base, &r), r.dim);
}

#[test]
fn a_base_with_a_quiet_selection_keeps_one() {
    let (base, r) = (afterglow(), roles());
    let w = Written::from_base(&base, &r);
    assert_eq!(w.focus, r.accent);
    assert_eq!(w.r#match, r.accent);
    assert_eq!(w.hover, r.accent);
    assert_ne!(
        w.selection, r.accent,
        "a quiet selected row, as afterglow's"
    );
    assert!(ratio(&w.selection, &r.background) < 1.6, "{}", w.selection);
    assert!(ratio(&w.selection_text, &w.selection) >= 4.5);
    let d = Written::defaults(&r);
    assert_eq!(
        (d.selection.as_str(), d.selection_text.as_str()),
        (r.accent.as_str(), r.accent_fg.as_str())
    );
}
