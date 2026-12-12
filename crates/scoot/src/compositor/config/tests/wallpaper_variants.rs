//! A look's wallpaper variants and the user's `[wallpaper.times]`: the
//! layer carries the variants and the scheme, never the times; a user
//! `[wallpaper]` holding only `times` keeps the look's section and lays the
//! user's times over it; any other user key wins the unit whole, as before.

use super::*;

const LAYER: &str = r#"
[wallpaper]
image = "/looks/afterglow/wallpaper.webp"
mode = "fill"
scheme = "dark"
variant.night.image = "/looks/afterglow/wallpaper.night.webp"
variant.night.time = "night"
"#;

fn user(text: &str) -> FileConfig {
    toml::from_str(text).expect("a valid test user file parses")
}

#[test]
fn a_look_layer_carries_its_variants_and_scheme() {
    let layer = parse_layer(LAYER).expect("a layer with variants parses");
    let (merged, shadowed) = merge_layer(user(""), &layer);
    let wallpaper = merged.wallpaper.expect("the look's section passes through");
    assert_eq!(wallpaper.scheme.as_deref(), Some("dark"));
    let variants = wallpaper.variants.expect("the variants pass through");
    assert_eq!(
        variants["night"].get("image").map(String::as_str),
        Some("/looks/afterglow/wallpaper.night.webp")
    );
    assert!(shadowed.is_empty());
}

#[test]
fn a_user_section_of_only_times_keeps_the_look_section() {
    let layer = parse_layer(LAYER).expect("parses");
    let (merged, shadowed) = merge_layer(user("[wallpaper.times]\nnight = \"21:30\"\n"), &layer);
    let wallpaper = merged.wallpaper.expect("a merged section");
    assert_eq!(
        wallpaper.top.image.as_deref(),
        Some("/looks/afterglow/wallpaper.webp"),
        "the look's image stands"
    );
    assert!(wallpaper.variants.is_some(), "the look's variants stand");
    let times = wallpaper.times.expect("the user's times are laid over it");
    assert_eq!(times.get("night").map(String::as_str), Some("21:30"));
    assert!(shadowed.is_empty(), "nothing of the look's is shadowed");
}

#[test]
fn a_user_section_with_any_other_key_wins_the_unit_whole_times_included() {
    let layer = parse_layer(LAYER).expect("parses");
    let (merged, shadowed) = merge_layer(
        user("[wallpaper]\ncolor = \"#112233\"\n[wallpaper.times]\nnight = \"21:30\"\n"),
        &layer,
    );
    let wallpaper = merged.wallpaper.expect("a merged section");
    assert_eq!(wallpaper.top.color.as_deref(), Some("#112233"));
    assert_eq!(wallpaper.top.image, None);
    assert!(
        wallpaper.variants.is_none(),
        "the look's variants do not leak"
    );
    assert!(
        wallpaper.scheme.is_none(),
        "the look's scheme does not leak"
    );
    assert_eq!(
        wallpaper
            .times
            .as_ref()
            .and_then(|t| t.get("night"))
            .map(String::as_str),
        Some("21:30"),
        "the user's own times stay theirs"
    );
    assert_eq!(shadowed, ["wallpaper"]);
}

#[test]
fn a_user_section_of_only_times_without_a_look_stays_as_written() {
    let file = user("[wallpaper.times]\nnight = \"21:30\"\n");
    let wallpaper = file.wallpaper.expect("the section parses");
    assert!(wallpaper.top.image.is_none());
    assert!(wallpaper.problems.is_empty(), "{:?}", wallpaper.problems);
}

#[test]
fn a_look_layer_never_carries_times() {
    let err = parse_layer(&format!("{LAYER}times.night = \"21:00\"\n"))
        .expect_err("a layer with times parses");
    assert!(err.contains("wallpaper.times"), "{err}");
}

#[test]
fn a_look_layer_variant_is_checked_like_the_image() {
    for (bad, key) in [
        (
            "variant.dusk.image = \"wallpaper.dusk.webp\"\nvariant.dusk.time = \"dusk\"\n",
            "wallpaper.variant.dusk.image",
        ),
        (
            "variant.dusk.image = \"/a.webp\"\nvariant.dusk.time = \"noon\"\n",
            "wallpaper.variant.dusk.time",
        ),
        (
            "variant.dusk.image = \"/a.webp\"\nvariant.dusk.scheme = \"dim\"\n",
            "wallpaper.variant.dusk.scheme",
        ),
    ] {
        let err = parse_layer(&format!("{LAYER}{bad}")).expect_err(bad);
        assert!(err.contains(key), "{bad}: {err}");
    }
    let err = parse_layer(&LAYER.replace("scheme = \"dark\"", "scheme = \"dim\""))
        .expect_err("a bad scheme parses");
    assert!(err.contains("wallpaper.scheme"), "{err}");
}

#[test]
fn a_bad_user_time_under_a_look_keeps_the_look_wallpaper_and_is_reported() {
    let layer = parse_layer(LAYER).expect("parses");
    let (merged, shadowed) = merge_layer(
        user("[wallpaper.times]\ndusk = \"17:30\"\nnight = \"8pm\"\n"),
        &layer,
    );
    let wallpaper = merged.wallpaper.clone().expect("a merged section");
    assert_eq!(
        wallpaper.top.image.as_deref(),
        Some("/looks/afterglow/wallpaper.webp"),
        "the look's image stands"
    );
    assert!(wallpaper.variants.is_some(), "the look's variants stand");
    let times = wallpaper.times.expect("the good time stays");
    assert_eq!(times.get("dusk").map(String::as_str), Some("17:30"));
    assert_eq!(times.get("night"), None, "the bad one is left out");
    assert!(shadowed.is_empty());
    let loaded = LoadedConfig::from_file(merged);
    assert!(
        matches!(loaded.wallpaper, WallpaperSetting::Section(_)),
        "the wallpaper is usable: {:?}",
        loaded.wallpaper
    );
    assert_eq!(
        loaded.wallpaper_left_out.len(),
        1,
        "{:?}",
        loaded.wallpaper_left_out
    );
    assert!(loaded.wallpaper_left_out[0].contains("8pm"));
}

#[test]
fn an_unknown_time_key_or_a_non_string_time_under_a_look_is_reported_not_dropped() {
    let layer = parse_layer(LAYER).expect("parses");
    for (text, needle) in [
        (
            "[wallpaper.times]\nnite = \"21:00\"\n",
            "wallpaper.times.nite",
        ),
        ("[wallpaper.times]\nnight = 2100\n", "wallpaper.times.night"),
        (
            "[wallpaper.times]\nnite = \"21:00\"\ndusk = \"17:30\"\n",
            "wallpaper.times.nite",
        ),
    ] {
        let (merged, shadowed) = merge_layer(user(text), &layer);
        assert!(shadowed.is_empty(), "{text}: {shadowed:?}");
        let loaded = LoadedConfig::from_file(merged);
        match &loaded.wallpaper {
            WallpaperSetting::Section(section) => assert!(
                section.json.contains("wallpaper.night.webp"),
                "{text}: the look's wallpaper and variants stand: {}",
                section.json
            ),
            other => panic!("{text}: the look's wallpaper stays usable, got {other:?}"),
        }
        assert_eq!(
            loaded.wallpaper_left_out.len(),
            1,
            "{text}: {:?}",
            loaded.wallpaper_left_out
        );
        assert!(
            loaded.wallpaper_left_out[0].contains(needle),
            "{text}: {:?}",
            loaded.wallpaper_left_out
        );
    }
}

#[test]
fn a_look_layer_carries_its_aspects() {
    let layer = parse_layer(&format!("{LAYER}aspects = \"16:9,16:10,21:9,9:16\"\n"))
        .expect("a layer with aspects parses");
    let (merged, shadowed) = merge_layer(user(""), &layer);
    let wallpaper = merged.wallpaper.expect("the look's section passes through");
    assert_eq!(wallpaper.aspects.as_deref(), Some("16:9,16:10,21:9,9:16"));
    assert!(shadowed.is_empty());
}

#[test]
fn a_user_section_with_only_aspects_wins_the_unit_whole() {
    // `aspects` is the user's own key like any other: it takes the unit,
    // so the look's image does not show with a user's list it was never
    // baked for.
    let layer = parse_layer(LAYER).expect("parses");
    let (merged, shadowed) = merge_layer(
        user("[wallpaper]\nimage = \"/me/w.webp\"\naspects = \"16:9,21:9\"\n"),
        &layer,
    );
    let wallpaper = merged.wallpaper.expect("a merged section");
    assert_eq!(wallpaper.top.image.as_deref(), Some("/me/w.webp"));
    assert_eq!(wallpaper.aspects.as_deref(), Some("16:9,21:9"));
    assert!(wallpaper.variants.is_none());
    assert_eq!(shadowed, ["wallpaper"]);
}
