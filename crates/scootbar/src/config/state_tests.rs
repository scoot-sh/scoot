//! The state ladder's `[colors]` keys: absent is the old paint, any one
//! set is a whole ladder, and what `scoot-look` renders for a look's
//! `[state]` reads back as the ladder scootui computes by default.

use super::tests::read;
#[cfg(feature = "popup")]
use crate::color::Color;
#[cfg(feature = "popup")]
use crate::theme::{StateColors, Tint};

#[test]
fn without_state_keys_the_theme_has_no_ladder() {
    let config = read("[colors]\nbackground = \"#101010\"\n").unwrap();
    assert_eq!(config.theme.state, None);
}

#[cfg(feature = "popup")]
fn color(text: &str) -> Color {
    Color::parse(text).unwrap()
}

#[test]
#[cfg(feature = "popup")]
fn every_state_key_reads_as_written() {
    let config = read(
        "[colors]\nstate-hover = \"#010101\"\nstate-pressed = \"#02020280\"\nstate-selected = \"#030303\"\nhairline = \"#0404041A\"\nhighlight = \"#05050500\"\n",
    )
    .unwrap();
    let at = |text, alpha| Tint {
        color: color(text),
        alpha,
    };
    assert_eq!(
        config.theme.state,
        Some(StateColors {
            hover: at("#010101", 255),
            pressed: at("#020202", 0x80),
            selected: at("#030303", 255),
            hairline: at("#040404", 0x1a),
            highlight: at("#050505", 0),
        })
    );
}

/// Every name in `scoot-look`'s one list reads into its own step, in the
/// list's order: the bar's field names cannot drift from what `scoot-look`
/// renders.
#[test]
#[cfg(feature = "popup")]
fn each_shared_state_key_reads_into_its_own_step() {
    for (index, key) in scoot_look::ladder::BAR_KEYS.into_iter().enumerate() {
        let config = read(&format!(
            "[colors]\nforeground = \"#e0e0e0\"\n{key} = \"#0a0b0c\"\n"
        ))
        .unwrap_or_else(|e| panic!("{key}: {e}"));
        let state = config.theme.state.expect("a ladder");
        let steps = [
            state.hover,
            state.pressed,
            state.selected,
            state.hairline,
            state.highlight,
        ];
        let written = Tint::opaque(color("#0a0b0c"));
        for (at, step) in steps.into_iter().enumerate() {
            assert_eq!(step == written, at == index, "{key}: step {at}");
        }
    }
}

#[test]
#[cfg(feature = "popup")]
fn one_state_key_fills_the_rest_from_the_ladder_of_this_foreground() {
    let config = read(
        "[colors]\nbackground = \"#202020\"\nforeground = \"#e0e0e0\"\nhairline = \"#ff0000\"\n",
    )
    .unwrap();
    let ladder = StateColors::ladder(color("#e0e0e0"));
    assert_eq!(
        config.theme.state,
        Some(StateColors {
            hairline: Tint::opaque(color("#ff0000")),
            ..ladder
        })
    );
}

#[test]
#[cfg(feature = "popup")]
fn a_bad_state_color_is_refused_by_its_key() {
    for key in scoot_look::ladder::BAR_KEYS {
        for bad in ["grey", "#0101010", "#01010101ff", "#01010g"] {
            let error = read(&format!("[colors]\n{key} = \"{bad}\"\n")).unwrap_err();
            assert!(
                error.to_string().contains(&format!("colors.{key}")),
                "{key} {bad}: {error}"
            );
        }
    }
}

#[test]
#[cfg(not(feature = "popup"))]
fn without_popups_the_state_keys_do_not_parse() {
    for key in scoot_look::ladder::BAR_KEYS {
        assert!(
            read(&format!("[colors]\n{key} = \"#010101\"\n")).is_err(),
            "{key}"
        );
    }
}

/// A look with `[state]` (empty: every default), rendered by `scoot-look`
/// for a bar with popups, read back by this bar: the fragment parses, and
/// what it carries is the ladder scootui computes from the same two
/// colors, so the two crates' defaults and rounding agree byte for byte.
#[test]
#[cfg(feature = "popup")]
fn a_rendered_look_ladder_reads_back_as_scootuis_default_ladder() {
    let look = r##"
schema = 1
name = "probe"
title = "Probe"
description = "Ladder parity."
polarity = "dark"

[palette]
background = "#2B3648"
foreground = "#F6EEDC"
dim = "#9C8B95"
accent = "#FFA45C"
urgent = "#E87F6A"

[fonts]
ui = "DejaVu Sans"
sans = "DejaVu Sans"
mono = "DejaVu Sans Mono"
size = 10

[shape]
ring-width = 2

[state]

[cursor]
theme = "Adwaita"
"##;
    let raw = scoot_look::parse_look_toml(look.as_bytes()).expect("look parses");
    let sources =
        std::collections::BTreeMap::from([("probe".to_string(), (raw, scoot_look::Origin::User))]);
    let resolved = scoot_look::resolve(&sources, "probe").expect("look resolves");
    let inputs = scoot_look::RenderInputs {
        bar_popup: true,
        ..scoot_look::RenderInputs::default()
    };
    let fragment = scoot_look::render_bar(&resolved, &inputs).expect("renders");
    let config = read(&fragment).unwrap_or_else(|e| panic!("{e}\n{fragment}"));
    assert_eq!(
        config.theme.state,
        Some(StateColors::ladder(color("#F6EEDC")))
    );
}
