//! The keys that switch keyboard layouts, named for the hint under the
//! field: the compositor's `grp:` option, which cage takes from
//! `XKB_DEFAULT_OPTIONS` and hands on in the environment.

#[cfg(test)]
mod tests;

/// The `grp:` options people use, by what their keys are called.
const KEYS: [(&str, &str); 14] = [
    ("alt_shift_toggle", "Alt+Shift"),
    ("alt_space_toggle", "Alt+Space"),
    ("caps_toggle", "Caps Lock"),
    ("ctrl_alt_toggle", "Ctrl+Alt"),
    ("ctrl_shift_toggle", "Ctrl+Shift"),
    ("ctrl_space_toggle", "Ctrl+Space"),
    ("lalt_lshift_toggle", "Left Alt+Left Shift"),
    ("lctrl_lshift_toggle", "Left Ctrl+Left Shift"),
    ("menu_toggle", "Menu"),
    ("rctrl_toggle", "Right Ctrl"),
    ("sclk_toggle", "Scroll Lock"),
    ("shift_caps_toggle", "Shift+Caps Lock"),
    ("toggle", "Right Alt"),
    ("win_space_toggle", "Super+Space"),
];

/// The keys `options` (an XKB option list) switches layouts with, when it
/// is a way this knows a name for.
pub fn keys(options: &str) -> Option<&'static str> {
    options
        .split(',')
        .filter_map(|option| option.trim().strip_prefix("grp:"))
        .find_map(|name| {
            KEYS.iter()
                .find(|(option, _)| *option == name)
                .map(|(_, keys)| *keys)
        })
}
