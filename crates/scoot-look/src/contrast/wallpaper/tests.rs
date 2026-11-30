//! Tests for text on translucent surfaces over any wallpaper.

use std::collections::BTreeMap;

use super::*;
use crate::resolve::resolve;
use crate::schema::{Origin, parse_look_toml};

fn look(extra: &str, origin: Origin) -> ResolvedLook {
    let text = format!("{}\n{extra}", crate::schema::tests::minimal_toml());
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    let map = BTreeMap::from([("x".to_string(), (raw, origin))]);
    resolve(&map, "x").expect("resolves")
}

fn names(look: &ResolvedLook) -> Vec<&'static str> {
    pairs(look, Origin::Shipped)
        .iter()
        .map(|p| p.name)
        .collect()
}

#[test]
fn over_is_the_eight_bit_blend() {
    // (f·a + u·(255 − a) + 127) / 255, a = round(0.8 · 255) = 204.
    assert_eq!(over([20, 22, 21], 0.8, [255; 3]), [67, 69, 68]);
    assert_eq!(over([20, 22, 21], 1.0, [255; 3]), [20, 22, 21]);
    assert_eq!(over([20, 22, 21], 0.0, [7, 8, 9]), [7, 8, 9]);
    assert_eq!(alpha_byte(0.8), 204);
    assert_eq!(alpha_byte(-1.0), 0);
    assert_eq!(alpha_byte(2.0), 255);
    assert_eq!(alpha_byte(f64::NAN), 255);
}

#[test]
fn a_light_ink_is_worst_over_white_and_a_dark_one_over_black() {
    let (r, on) = worst_over_any_wallpaper("#f1efea", "#141615", 0.8).expect("measures");
    assert_eq!(on, "#434544");
    assert!((r - ratio("#f1efea", "#434544")).abs() < 1e-12);
    let (r, on) = worst_over_any_wallpaper("#1d2433", "#f7f2ea", 0.8).expect("measures");
    assert_eq!(on, "#c6c2bb");
    assert!(r > 4.5, "{r}");
}

#[test]
fn an_ink_inside_the_fills_range_meets_a_wallpaper_of_its_own_lightness() {
    // A mid-gray ink on a half-transparent fill: some gray wallpaper
    // composites to its own lightness.
    let (r, _) = worst_over_any_wallpaper("#808080", "#202020", 0.5).expect("measures");
    assert!(r < 1.05, "{r}");
}

#[test]
fn an_opaque_fill_reads_the_plain_ratio() {
    let (r, on) = worst_over_any_wallpaper("#8e918d", "#141615", 1.0).expect("measures");
    assert_eq!(on, "#141615");
    assert!((r - ratio("#8e918d", "#141615")).abs() < 1e-12);
}

#[test]
fn a_malformed_color_measures_nothing() {
    assert!(worst_over_any_wallpaper("#zzzzzz", "#141615", 0.5).is_none());
    assert!(worst_over_any_wallpaper("#ffffff", "nope", 0.5).is_none());
}

#[test]
fn the_legible_opacity_is_the_least_that_passes() {
    let inks = [("#f1efea", 4.5), ("#8e918d", 3.0)];
    let least = legible_opacity("#141615", &inks).expect("an opaque fill passes");
    let pass = |o: f64| {
        inks.iter().all(|(ink, bar)| {
            worst_over_any_wallpaper(ink, "#141615", o).is_some_and(|(r, _)| r >= *bar)
        })
    };
    assert!(pass(least));
    assert!(!pass(least - 1.0 / 255.0), "{least}");
    // Afterglow's bar (0.8) is already at or past it.
    assert!(least <= 0.8, "{least}");
    // An ink that fails on the opaque fill never passes.
    assert_eq!(legible_opacity("#141615", &[("#151716", 4.5)]), None);
}

#[test]
fn opaque_surfaces_add_no_pairs() {
    let look = look(
        "[opacity]\nbar = 1.0\npopups = 1.0\nterminal = 1.0",
        Origin::Shipped,
    );
    assert!(names(&look).is_empty());
}

#[test]
fn each_translucent_surface_adds_its_pairs() {
    let look = look(
        "[opacity]\nbar = 0.8\npopups = 0.9\nterminal = 0.85",
        Origin::Shipped,
    );
    assert_eq!(
        names(&look),
        [
            "foreground/bar over any wallpaper",
            "dim/bar over any wallpaper",
            "foreground/terminal over any wallpaper",
            "foreground/popup over any wallpaper",
            "dim/popup over any wallpaper",
        ]
    );
    let refusing: Vec<_> = pairs(&look, Origin::Shipped)
        .into_iter()
        .filter(|p| p.refuses)
        .map(|p| p.name)
        .collect();
    assert_eq!(
        refusing,
        [
            "foreground/bar over any wallpaper",
            "foreground/terminal over any wallpaper",
            "foreground/popup over any wallpaper",
        ]
    );
    for origin in [Origin::Installed, Origin::Declared, Origin::User] {
        assert!(
            pairs(&look, origin).iter().all(|p| !p.refuses),
            "{origin:?}"
        );
    }
}

#[test]
fn the_bar_override_and_the_inactive_color_count() {
    // An opaque look whose bar override is translucent is measured; the
    // workspaces' own inactive color gets its pair.
    let look = look(
        "[opacity]\nbar = 1.0\n[apps.scootbar]\n\"bar.opacity\" = 0.5\n\"workspaces.inactive-color\" = \"#777777\"",
        Origin::Shipped,
    );
    assert_eq!(
        names(&look),
        [
            "foreground/bar over any wallpaper",
            "dim/bar over any wallpaper",
            "inactive workspace/bar over any wallpaper",
        ]
    );
    let inactive = pairs(&look, Origin::Shipped)
        .into_iter()
        .last()
        .expect("a pair");
    assert_eq!(inactive.foreground, "#777777");
}

#[test]
fn a_translucent_bar_over_white_refuses_a_shipped_look_and_warns_a_user_one() {
    let extra = "[opacity]\nbar = 0.3";
    let shipped = look(extra, Origin::Shipped);
    let user = look(extra, Origin::User);
    let refused: Vec<_> = crate::contrast::check(&shipped, Origin::Shipped)
        .refusals()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert!(
        refused.contains(&"foreground/bar over any wallpaper"),
        "{refused:?}"
    );
    let report = crate::contrast::check(&user, Origin::User);
    assert!(report.refusals().is_empty());
    assert!(
        report
            .warnings()
            .iter()
            .any(|p| p.name == "foreground/bar over any wallpaper")
    );
}

/// Frostline as it shipped before this check (bar 0.55), resolved under
/// `origin`.
fn frostline_at_055(origin: Origin) -> ResolvedLook {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks/frostline/look.toml");
    let text = std::fs::read_to_string(path).expect("frostline's look.toml");
    let text = text.replacen("\nbar = 0.68\n", "\nbar = 0.55\n", 1);
    assert!(
        text.contains("\nbar = 0.55\n"),
        "the premise: frostline's bar line"
    );
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    let map = BTreeMap::from([("frostline".to_string(), (raw, origin))]);
    resolve(&map, "frostline").expect("resolves")
}

#[test]
fn an_installed_frostline_at_055_warns_with_the_fix_and_a_shipped_one_refuses() {
    let shipped = crate::contrast::check(&frostline_at_055(Origin::Shipped), Origin::Shipped);
    let refused: Vec<_> = shipped.refusals().into_iter().map(|p| p.name).collect();
    assert_eq!(refused, ["foreground/bar over any wallpaper"]);
    for origin in [Origin::Installed, Origin::Declared, Origin::User] {
        let report = crate::contrast::check(&frostline_at_055(origin), origin);
        assert!(report.refusals().is_empty(), "{origin:?}");
        let warned: Vec<_> = report
            .warnings()
            .into_iter()
            .filter(|p| p.name.ends_with("over any wallpaper"))
            .collect();
        assert_eq!(warned.len(), 3, "{origin:?}: foreground, dim and inactive");
        for pair in warned {
            assert_eq!(
                pair.hint(),
                ": raise [opacity] bar to at least 0.68",
                "{origin:?} {}",
                pair.name
            );
        }
    }
}

#[test]
fn the_fix_names_the_key_the_bar_draws_from() {
    let glass = look(
        "[opacity]\nbar = 1.0\n[apps.scootbar]\n\"bar.opacity\" = 0.3",
        Origin::Installed,
    );
    let pair = pairs(&glass, Origin::Installed)
        .into_iter()
        .find(|p| p.name == "foreground/bar over any wallpaper")
        .expect("measured");
    assert!(
        pair.hint()
            .starts_with(": raise [apps.scootbar] \"bar.opacity\" to at least 0."),
        "{}",
        pair.hint()
    );
    // A passing pair names no fix.
    let opaque = look("[opacity]\nbar = 0.99", Origin::Installed);
    assert!(
        pairs(&opaque, Origin::Installed)
            .iter()
            .all(|p| p.ratio < p.threshold || p.fix.is_none())
    );
}
