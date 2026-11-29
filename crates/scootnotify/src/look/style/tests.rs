//! The app accent: stable, spread across hues, and readable in every
//! shipped look (the tile on the card, the letter on the tile), with the
//! contrast math pinned against known WCAG pairs and the hash pinned
//! against the design lab's twin.

use super::*;

const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};
const BLACK: Color = Color { r: 0, g: 0, b: 0 };

fn gray(level: u8) -> Color {
    Color {
        r: level,
        g: level,
        b: level,
    }
}

/// Every shipped look's notification surface and foreground:
/// `looks/*/look.toml`'s palette, with the look's `[apps.scootnotify]`
/// color overrides over it, as `scoot look apply` renders the fragment.
pub(crate) fn shipped_looks() -> Vec<(String, Color, Color)> {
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

#[test]
fn the_contrast_math_matches_known_wcag_pairs() {
    // The classic AA line: white on #767676 passes at 4.54, #777777 is just
    // under at 4.48.
    let pass = WHITE.contrast_ratio(gray(0x76));
    let fail = WHITE.contrast_ratio(gray(0x77));
    assert!((pass - 4.54).abs() < 0.01, "{pass}");
    assert!((fail - 4.48).abs() < 0.01, "{fail}");
    assert!(pass >= ACCENT_CONTRAST && fail < ACCENT_CONTRAST);
    assert!((WHITE.contrast_ratio(BLACK) - 21.0).abs() < 1e-9);
    assert!((WHITE.contrast_ratio(WHITE) - 1.0).abs() < 1e-9);
}

#[test]
fn the_hash_matches_the_labs_twin() {
    // lab/tests/signature.test.ts pins the same four values: a change on
    // either side recolors every app, so it is never an accident.
    assert_eq!(name_hash(""), 0xab3e_7c0b);
    assert_eq!(name_hash("firefox"), name_hash("  FireFox "));
    assert_eq!(name_hash("firefox") % 360, 280);
    assert_eq!(name_hash("Screenshot") % 360, 250);
    assert_eq!(name_hash("foot") % 360, 345);
}

#[test]
fn accents_match_the_labs_twin() {
    // lab/tests/signature.test.ts pins the same three: afterglow's card
    // (surface #1b1d1c, foreground #f1efea) and linen's (#fbf8f1, #2a2723).
    let hex = |s: &str| Color::parse(s).unwrap();
    let afterglow = (hex("#1b1d1c"), hex("#f1efea"));
    let linen = (hex("#fbf8f1"), hex("#2a2723"));
    let pin = |app: &str, (surface, fg): (Color, Color)| {
        let a = app_accent(app, surface, fg).unwrap();
        (a.fill.to_string(), a.ink.to_string())
    };
    assert_eq!(
        [
            pin("Screenshot", afterglow),
            pin("foot", afterglow),
            pin("firefox", linen)
        ],
        [
            ("#a96dc3".into(), "#1b1d1c".into()),
            ("#c3639c".into(), "#1b1d1c".into()),
            ("#bb4f5c".into(), "#fbf8f1".into())
        ]
    );
}

#[test]
fn an_accent_is_a_pure_stable_function_of_the_name_and_look() {
    let (surface, fg) = (gray(0x1b), gray(0xf1));
    let a = app_accent("firefox", surface, fg).unwrap();
    assert_eq!(Some(a), app_accent("firefox", surface, fg));
    assert_eq!(Some(a), app_accent("  Firefox ", surface, fg));
    assert_ne!(
        Some(a.fill),
        app_accent("foot", surface, fg).map(|x| x.fill)
    );
}

#[test]
fn a_name_with_nothing_in_it_has_no_accent() {
    let (s, f) = (gray(0x20), WHITE);
    for name in ["", " ", "\t\n"] {
        assert_eq!(app_accent(name, s, f), None, "{name:?}");
    }
    for name in ["·", "日本語", "a\0b", &"x".repeat(10_000)] {
        assert!(app_accent(name, s, f).is_some(), "{name:?}");
    }
}

#[test]
fn every_app_reads_in_every_shipped_look() {
    let names: Vec<String> = (0..360)
        .map(|n| format!("app-{n}"))
        .chain(["Firefox", "Slack", "Screenshot", "foot", "UPower", "x"].map(String::from))
        .collect();
    for (look, surface, fg) in shipped_looks() {
        for name in &names {
            let accent = app_accent(name, surface, fg).unwrap();
            let tile = accent.fill.contrast_ratio(surface);
            let letter = accent.ink.contrast_ratio(accent.fill);
            assert!(
                tile >= TILE_CONTRAST,
                "{look} {name}: tile {} on {surface} is {tile:.2}",
                accent.fill
            );
            assert!(
                letter >= ACCENT_CONTRAST,
                "{look} {name}: ink on {} is {letter:.2}",
                accent.fill
            );
        }
    }
}

#[test]
fn every_hue_reads_in_every_shipped_look() {
    for (look, surface, fg) in shipped_looks() {
        for hue in 0..360 {
            let accent = accent_for_hue(hue, surface, fg);
            let tile = accent.fill.contrast_ratio(surface);
            let letter = accent.ink.contrast_ratio(accent.fill);
            // The first button: the foreground label over the accent at
            // the ladder's selected step, hovered or not.
            let rest = surface.mix(accent.fill, scootui::theme::StateColors::SELECTED);
            let hovered = surface.mix(
                accent.fill,
                scootui::theme::StateColors::SELECTED + scootui::theme::StateColors::HOVER,
            );
            let label = fg.contrast_ratio(rest).min(fg.contrast_ratio(hovered));
            assert!(
                tile >= TILE_CONTRAST && letter >= ACCENT_CONTRAST && label >= ACCENT_CONTRAST,
                "{look} hue {hue}: tile {tile:.2}, letter {letter:.2}, label {label:.2}"
            );
        }
    }
}

#[test]
fn the_search_stays_inside_its_lightness_range_on_a_hopeless_card() {
    // A mid-gray card under mid-gray inks: no lightness meets both bars,
    // and the first candidate (L 0.60) comes back rather than nothing.
    let mid = gray(0x77);
    let accent = app_accent("firefox", mid, mid).unwrap();
    assert_eq!(
        accent.fill,
        oklch(0.60, ACCENT_CHROMA, f64::from(app_hue("firefox")))
    );
}

#[test]
fn oklch_maps_out_of_gamut_colors_by_chroma() {
    // A huge chroma comes back in gamut at the same lightness, never a
    // clipped hue; zero chroma is gray.
    let vivid = oklch(0.6, 0.5, 30.0);
    let gray60 = oklch(0.6, 0.0, 0.0);
    assert_eq!(gray60.r, gray60.g);
    assert_eq!(gray60.g, gray60.b);
    assert!(vivid.r > vivid.b);
    assert_eq!(oklch(1.0, 0.0, 0.0), WHITE);
    assert_eq!(oklch(0.0, 0.0, 0.0), BLACK);
}

#[test]
fn the_hues_spread() {
    let bands: std::collections::BTreeSet<u32> = (0..200)
        .map(|n| name_hash(&format!("app{n}")) % 360 / 30)
        .collect();
    assert_eq!(
        bands.len(),
        12,
        "200 similar names reach every 30-degree band"
    );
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

/// The apps a desktop shows most read apart: their tiles are clearly
/// different colors in every shipped look (no pair of the listed apps
/// within a small RGB distance), while each still meets its contrast.
#[test]
fn common_apps_have_clearly_different_colors_in_every_shipped_look() {
    let apps = [
        "foot",
        "scoot",
        "claude",
        "firefox",
        "thunderbird",
        "spotify",
        "discord",
        "UPower",
        "code",
    ];
    for (name, surface, fg) in shipped_looks() {
        let fills: Vec<Color> = apps
            .iter()
            .map(|app| {
                let accent = app_accent(app, surface, fg).expect("an accent");
                assert!(
                    accent.fill.contrast_ratio(surface) >= TILE_CONTRAST,
                    "{name} {app}"
                );
                accent.fill
            })
            .collect();
        for (i, a) in fills.iter().enumerate() {
            for (j, b) in fills.iter().enumerate().skip(i + 1) {
                let d = |x: u8, y: u8| (f64::from(x) - f64::from(y)).powi(2);
                let distance = (d(a.r, b.r) + d(a.g, b.g) + d(a.b, b.b)).sqrt();
                assert!(
                    distance >= 40.0,
                    "{name}: {} and {} are {distance:.0} apart ({a:?} vs {b:?})",
                    apps[i],
                    apps[j]
                );
            }
        }
    }
}

#[test]
fn listed_apps_take_their_hue_and_others_land_on_thirty_degree_steps() {
    assert_eq!(app_hue("foot"), 345);
    assert_eq!(app_hue(" Claude "), 45);
    assert_eq!(app_hue("org.mozilla.firefox"), 15);
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..400 {
        let hue = app_hue(&format!("app{n}"));
        assert_eq!(hue % 30, HUE_OFFSET, "{hue}");
        assert!(hue < 360);
        seen.insert(hue);
    }
    assert_eq!(seen.len(), HUE_STEPS as usize, "every step is reached");
}

/// An unknown app's hue is never a near miss of a hand-picked one: it is
/// that exact hue (the same color as that app) or at least 30° away, so no
/// app reads as a slightly-off copy of foot or claude.
#[test]
fn fallback_hues_never_land_a_few_degrees_from_a_listed_hue() {
    let distance = |a: u32, b: u32| {
        let d = a.abs_diff(b) % 360;
        d.min(360 - d)
    };
    for step in 0..HUE_STEPS {
        let fallback = step * (360 / HUE_STEPS) + HUE_OFFSET;
        for (app, hue) in KNOWN_HUES {
            let d = distance(fallback, hue);
            assert!(d == 0 || d >= 30, "{fallback}° is {d}° from {app}'s {hue}°");
        }
    }
}

/// Each listed app family has a hue of its own: no two different apps in
/// the table share one, except the terminals and scoot's own pair, which
/// are deliberately one family each.
#[test]
fn listed_apps_do_not_share_hues_across_families() {
    fn family(app: &str) -> &str {
        match app {
            "foot" | "kitty" | "alacritty" | "wezterm" => "terminal",
            "scoot" | "scootnotify" => "scoot",
            other => other,
        }
    }
    for (i, (a, hue_a)) in KNOWN_HUES.iter().enumerate() {
        for (b, hue_b) in KNOWN_HUES.iter().skip(i + 1) {
            if family(a) != family(b) {
                assert_ne!(hue_a, hue_b, "{a} and {b} share {hue_a}°");
            }
        }
    }
}
