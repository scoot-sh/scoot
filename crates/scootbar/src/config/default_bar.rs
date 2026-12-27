//! The bar with no config file: [`SOURCE`], the built-in default
//! (`resources/default-bar.toml`), parsed exactly as a user's file is,
//! so the look layer merges on top of it the same way.
//!
//! The file names modules this binary may not have (a build with some
//! features off): [`value`] drops those from the lists and drops their
//! tables before the parse (the power menu too in a build without popups,
//! since its click opens one), so a smaller build starts with what it has
//! instead of refusing its own default. [`config`] falls back to the
//! plain [`Config::default`] only if the parse fails, which the tests rule
//! out for the default build.

use std::path::Path;

use super::Config;

#[cfg(test)]
mod tests;

/// The built-in default, as shipped.
pub const SOURCE: &str = include_str!("../../../../resources/default-bar.toml");

/// What a refusal of the built-in default would name as its path.
pub const PATH: &str = "<built-in default>";

/// The built-in modules the default places, by id: each is dropped (its
/// table and its places in the lists) when this build lacks it.
const PLACED: [&str; 12] = [
    "workspaces",
    "minimap",
    "window-title",
    "network",
    "volume",
    "battery",
    "bluetooth",
    "media",
    "brightness",
    "tray",
    "clock",
    POWER,
];

/// The power menu's id. Its table binds the click to `popup`, so a build
/// without popups drops it as one without the module does: a button that
/// cannot open its menu is not placed, and the default never names an
/// action the build refuses.
const POWER: &str = "power";

/// The notification bell's name in the lists, defined by `[bell.notifications]`.
const BELL: &str = "notifications";

/// The default as a table for this build: modules it lacks left out.
pub fn value() -> toml::Value {
    let Ok(mut table) = SOURCE.parse::<toml::Table>() else {
        return toml::Value::Table(toml::Table::new());
    };
    let built = |id: &str| {
        crate::modules::REGISTRY.iter().any(|spec| spec.id == id)
            && (id != POWER || cfg!(feature = "popup"))
    };
    let missing: Vec<&str> = PLACED.iter().copied().filter(|id| !built(id)).collect();
    for id in &missing {
        table.remove(*id);
    }
    let bell = cfg!(feature = "push");
    if !bell {
        table.remove("bell");
    }
    for list in ["left", "center", "right"] {
        if let Some(toml::Value::Array(items)) = table.get_mut(list) {
            items.retain(|item| {
                item.as_str()
                    .is_some_and(|id| !missing.contains(&id) && (bell || id != BELL))
            });
        }
    }
    toml::Value::Table(table)
}

/// The default as a config for this build.
pub fn config() -> Config {
    super::config_from_value(value(), Path::new(PATH)).unwrap_or_default()
}
