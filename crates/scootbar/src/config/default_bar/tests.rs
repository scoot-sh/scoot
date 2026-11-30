//! The built-in default parses whole in the default build, places what
//! the design says, and degrades (rather than refuses) in a smaller build.

use super::*;

/// The full layout, in a build with every module the default names.
#[cfg(all(
    feature = "workspaces",
    feature = "minimap",
    feature = "window-title",
    feature = "network",
    feature = "volume",
    feature = "battery",
    feature = "bluetooth",
    feature = "media",
    feature = "brightness",
    feature = "tray",
    feature = "push"
))]
#[test]
fn the_built_in_default_parses_and_places_the_three_sections() {
    let config = super::super::config_from_value(value(), Path::new(PATH))
        .expect("the built-in default is a valid config");
    let layout = &config.layout;
    assert_eq!(layout.left, ["workspaces", "minimap", "window-title"]);
    assert!(
        layout.center.is_empty(),
        "the activities slot is reserved, empty"
    );
    assert_eq!(
        layout.right,
        [
            "network",
            "volume",
            "battery",
            "bluetooth",
            "media",
            "brightness",
            "tray",
            "notifications",
            "clock"
        ]
    );
    assert_eq!(config.radius, 14, "a pill on the default 28 px bar");
    assert!(config.opacity < u8::MAX, "frosted: a translucent fill");
    assert_eq!(config, super::config());
}

/// In any build, however small, the default parses: what the build lacks
/// is left out, never refused.
#[test]
fn the_default_parses_in_this_build() {
    if let Err(error) = super::super::config_from_value(value(), Path::new(PATH)) {
        panic!("the built-in default is refused in this build: {error}");
    }
}

#[test]
fn every_module_the_default_places_is_one_it_names() {
    let table: toml::Table = SOURCE.parse().expect("the source is TOML");
    for list in ["left", "center", "right"] {
        for item in table[list].as_array().expect("a list") {
            let id = item.as_str().expect("a name");
            assert!(
                PLACED.contains(&id) || id == BELL,
                "{id} is placed but not listed in PLACED"
            );
        }
    }
}

#[test]
fn every_icon_path_is_fills_with_m_l_c_z_only() {
    let table: toml::Table = SOURCE.parse().expect("the source is TOML");
    for (id, value) in &table {
        let Some(table) = value.as_table() else {
            continue;
        };
        for (key, path) in table {
            if !key.starts_with("icon") || !key.ends_with("path") {
                continue;
            }
            let path = path.as_str().expect("path data is a string");
            assert!(
                path.chars()
                    .all(|c| c.is_ascii_digit() || " .-MLCZz".contains(c)),
                "{id}.{key}: only M, L, C and z with numbers"
            );
        }
    }
}

#[cfg(feature = "network")]
#[test]
fn a_network_state_takes_a_glyph_or_a_path_not_both() {
    let parse = |text: &str| {
        super::super::config_from_value(
            toml::Value::Table(text.parse::<toml::Table>().unwrap()),
            Path::new("bar.toml"),
        )
    };
    assert!(parse("[network]\nicon-offline-path = \"M0 0L24 0 24 24z\"\n").is_ok());
    let both = parse("[network]\nicon-offline = \"x\"\nicon-offline-path = \"M0 0L24 0 24 24z\"\n")
        .expect_err("one form per state");
    assert!(
        both.to_string().contains("network.icon-offline-path"),
        "{both}"
    );
    let bad = parse("[network]\nicon-vpn-path = \"not a path\"\n").expect_err("bad path data");
    assert!(bad.to_string().contains("network.icon-vpn-path"), "{bad}");
}
