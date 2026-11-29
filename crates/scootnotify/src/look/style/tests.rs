//! Card typography and markers; the first button's label over every app
//! hue in every shipped look (the app color itself is pinned in
//! `scoot_look::app_color`).

use super::*;
use scootui::app_color::accent_for_hue;
use scootui::color::Color;

/// Every shipped look's notification surface and foreground:
/// `looks/*/look.toml`'s palette, with the look's `[apps.scootnotify]`
/// color overrides over it, as `scoot look apply` renders the fragment.
fn shipped_looks() -> Vec<(String, Color, Color)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let mut out = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .expect("the shipped looks")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("look.toml").is_file())
        .collect();
    dirs.sort();
    for dir in dirs {
        let text = std::fs::read_to_string(dir.join("look.toml")).unwrap();
        let table: toml::Table = text.parse().unwrap();
        let palette = table["palette"].as_table().unwrap();
        let overrides = table
            .get("apps")
            .and_then(|apps| apps.get("scootnotify"))
            .and_then(toml::Value::as_table);
        let role = |name: &str, fallback: &str| {
            let key = format!("colors.{name}");
            let hex = overrides
                .and_then(|o| o.get(&key))
                .or_else(|| palette.get(name))
                .or_else(|| palette.get(fallback))
                .and_then(toml::Value::as_str)
                .unwrap();
            Color::parse(hex).unwrap()
        };
        out.push((
            dir.file_name().unwrap().to_string_lossy().into_owned(),
            role("surface", "background"),
            role("foreground", "foreground"),
        ));
    }
    assert!(out.len() >= 8, "every shipped look read: {}", out.len());
    out
}

/// The first button: the foreground label over the app's color at the
/// ladder's selected step, hovered or not, reads at 4.5:1 for every hue.
#[test]
fn the_first_button_reads_for_every_hue_in_every_shipped_look() {
    for (look, surface, fg) in shipped_looks() {
        for hue in 0..360 {
            let accent = accent_for_hue(hue, surface, fg);
            let rest = surface.mix(accent.fill, scootui::theme::StateColors::SELECTED);
            let hovered = surface.mix(
                accent.fill,
                scootui::theme::StateColors::SELECTED + scootui::theme::StateColors::HOVER,
            );
            let label = fg.contrast_ratio(rest).min(fg.contrast_ratio(hovered));
            assert!(
                label >= ACCENT_CONTRAST,
                "{look} hue {hue}: label {label:.2}"
            );
        }
    }
}

#[test]
fn weights_step_through_one_two_and_three_strikes() {
    for (weight, strikes) in [
        (100, 1),
        (400, 1),
        (500, 1),
        (501, 2),
        (600, 2),
        (700, 2),
        (701, 3),
        (800, 3),
        (900, 3),
        (u16::MAX, 3),
        (0, 1),
    ] {
        assert_eq!(title_strikes(weight), strikes, "{weight}");
    }
    assert_eq!(title_strikes(DEFAULT_TITLE_WEIGHT), 2);
}

#[test]
fn marks_and_shapes_parse_their_names_only() {
    for (name, mark) in [
        ("none", CardMark::None),
        ("stripe", CardMark::Stripe),
        ("dot", CardMark::Dot),
        ("badge", CardMark::Badge),
    ] {
        assert_eq!(CardMark::parse(name), Some(mark));
    }
    for name in ["", "Stripe", "bar", "pill"] {
        assert_eq!(CardMark::parse(name), None, "{name}");
    }
    assert_eq!(CardShape::parse("rounded"), Some(CardShape::Rounded));
    assert_eq!(CardShape::parse("pill"), Some(CardShape::Pill));
    assert_eq!(CardShape::parse("round"), None);
}
