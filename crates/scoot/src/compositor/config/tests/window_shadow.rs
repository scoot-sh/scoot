//! `[appearance] window_shadow`: parsed, an unknown name falling back for
//! this key alone, merged from the look layer under the user's file, and
//! refused outside the shadow styles in a layer.

use super::*;

fn load(text: &str) -> LoadedConfig {
    let (_dir, path) = write_temp(text);
    load_from(&path, true).expect("the file loads").0
}

#[test]
fn unset_is_no_shadow() {
    assert_eq!(load("").appearance.window_shadow, WindowShadow::None);
}

#[test]
fn each_shadow_style_parses() {
    for style in [
        WindowShadow::None,
        WindowShadow::Soft,
        WindowShadow::Deep,
        WindowShadow::Glow,
    ] {
        let text = format!("[appearance]\nwindow_shadow = \"{}\"\n", style.name());
        assert_eq!(load(&text).appearance.window_shadow, style, "{text}");
    }
}

#[test]
fn an_unknown_shadow_falls_back_without_losing_the_table() {
    let loaded = load("[appearance]\ncorner_radius = 9\nwindow_shadow = \"Soft\"\n");
    assert_eq!(loaded.appearance.window_shadow, WindowShadow::None);
    assert_eq!(loaded.appearance.corner_radius, 9);
}

#[test]
fn the_look_supplies_a_shadow_and_the_users_own_wins() {
    let layer = parse_layer("[appearance]\nwindow_shadow = \"soft\"\n").expect("parses");
    let user: FileConfig = toml::from_str("").unwrap();
    let (merged, shadowed) = merge_layer(user, &layer);
    assert_eq!(
        merged.appearance.and_then(|a| a.window_shadow).as_deref(),
        Some("soft")
    );
    assert!(shadowed.is_empty());
    let user: FileConfig = toml::from_str("[appearance]\nwindow_shadow = \"none\"\n").unwrap();
    let (merged, shadowed) = merge_layer(user, &layer);
    assert_eq!(
        merged.appearance.and_then(|a| a.window_shadow).as_deref(),
        Some("none")
    );
    assert_eq!(shadowed, ["appearance.window_shadow"]);
}

#[test]
fn a_layer_shadow_outside_the_styles_is_refused_by_name() {
    for fragment in [
        "[appearance]\nwindow_shadow = \"huge\"\n",
        "[appearance]\nwindow_shadow = \"Soft\"\n",
    ] {
        let error = parse_layer(fragment).expect_err(fragment);
        assert!(error.contains("window_shadow"), "{fragment}: {error}");
    }
}
