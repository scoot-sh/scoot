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
    feature = "push",
    feature = "power",
    feature = "popup"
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
            "clock",
            "power"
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

/// The power menu is on by default: last on the right, a path icon (so it
/// takes space with no font glyph), and a click that opens its menu.
#[cfg(all(feature = "power", feature = "popup"))]
#[test]
fn the_power_button_sits_last_with_an_icon_and_a_click_that_opens_its_menu() {
    let config = super::config();
    assert_eq!(config.layout.right.last(), Some(&"power"));
    assert!(
        matches!(
            config.modules.power.icon,
            Some(crate::icon::Icon::Art(crate::icon::Art::Vector(_)))
        ),
        "a path icon, drawn by the bar: {:?}",
        config.modules.power.icon
    );
    let bindings = config.modules.bindings_of("power");
    assert!(
        matches!(
            bindings.get(crate::action::Trigger::Click),
            Some(crate::action::Action::Module(action)) if action.name == crate::action::POPUP
        ),
        "the click opens the menu: {bindings:?}"
    );
    // The confirm stays: no row is hidden and none is given a command, so
    // the menu is the module's own, two clicks for every destructive row.
    assert!(config.modules.power.hidden.iter().all(|hidden| !hidden));
    assert!(config.modules.power.commands.iter().all(Vec::is_empty));
}

/// The file's `[power]` names no icon key: the module draws its own
/// fallback symbol, which the design lab draws too. An icon key here would
/// sit beside a look's `power.icon` (on the look allowlist) when the look
/// merges over this default, and the bar refuses two icon keys, losing
/// the whole look layer.
#[cfg(feature = "power")]
#[test]
fn the_default_power_button_names_no_icon_key_and_draws_the_modules_own_symbol() {
    let table: toml::Table = SOURCE.parse().expect("the source is TOML");
    let power = table["power"].as_table().expect("a [power] table");
    for key in ["icon", "icon-path", "icon-viewbox", "icon-image"] {
        assert!(!power.contains_key(key), "[power] {key}");
    }
    assert_eq!(
        super::config().modules.power.icon,
        crate::modules::power::symbol()
    );
}

/// A build with the power module but no popups leaves the button out
/// (table and place) rather than refusing its own default over an
/// unknown `popup` action or placing a button that cannot open anything.
#[cfg(all(feature = "power", not(feature = "popup")))]
#[test]
fn without_popups_the_power_button_is_left_out_of_the_default() {
    let value = value();
    let table = value.as_table().expect("a table");
    assert!(!table.contains_key(POWER));
    let right = table["right"].as_array().expect("a list");
    assert!(right.iter().all(|item| item.as_str() != Some(POWER)));
    let config = super::super::config_from_value(value.clone(), Path::new(PATH))
        .expect("the reduced default still parses");
    assert!(!config.layout.right.contains(&"power"));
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
