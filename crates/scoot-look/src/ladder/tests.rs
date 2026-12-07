//! The state ladder: what `[state]` parses and refuses, how it layers
//! under `extends`, the mix it resolves with, the bar fragment's keys and
//! the contrast pairs it adds. A look without it changes nothing.

use std::collections::BTreeMap;

use super::*;
use crate::contrast::check;
use crate::render::{RenderInputs, render_bar, render_launch, render_notify, render_scoot};
use crate::resolve::resolve;
use crate::resolved::ResolvedLook;
use crate::schema::{Origin, parse_look_toml};

/// The minimal moonrise look with `extra` (TOML tables) before `[cursor]`.
fn toml_with(extra: &str) -> String {
    crate::schema::tests::minimal_toml().replacen("[cursor]", &format!("{extra}[cursor]"), 1)
}

fn look_with(extra: &str) -> ResolvedLook {
    let raw = parse_look_toml(toml_with(extra).as_bytes()).expect("parses");
    let map = BTreeMap::from([("x".to_string(), (raw, Origin::User))]);
    resolve(&map, "x").expect("resolves")
}

fn refusals(extra: &str) -> Vec<String> {
    match parse_look_toml(toml_with(extra).as_bytes()) {
        Ok(_) => Vec::new(),
        Err(errors) => errors.into_iter().map(|e| e.to_string()).collect(),
    }
}

fn popup_inputs() -> RenderInputs {
    RenderInputs {
        bar_popup: true,
        wallpaper_abs: Some("/cache/wallpaper.png".to_string()),
        ..RenderInputs::default()
    }
}

fn bar_colors(look: &ResolvedLook, inputs: &RenderInputs) -> toml::Table {
    let text = render_bar(look, inputs).expect("renders");
    let mut table: toml::Table = toml::from_str(&text).expect("TOML");
    match table.remove("colors") {
        Some(toml::Value::Table(colors)) => colors,
        other => panic!("no [colors]: {other:?}"),
    }
}

/// One source: the allowlist's dotted state keys are the bar keys under
/// `colors.`, in the same order.
#[test]
fn the_allowlists_state_keys_are_the_bar_keys_dotted() {
    let dotted: Vec<String> = BAR_KEYS.iter().map(|key| format!("colors.{key}")).collect();
    assert_eq!(crate::allowlist::BAR_STATE_KEYS, dotted.as_slice());
}

/// The `[state]` table parses exactly the documented keys: each one in
/// [`STATE_KEYS`] is accepted, and nothing else is.
#[test]
fn the_state_table_takes_exactly_the_state_keys() {
    for key in STATE_KEYS {
        let text = format!("{key} = {{ alpha = 0.5 }}\n");
        let state: RawState = toml::from_str(&text).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!(
            state
                .steps()
                .iter()
                .filter(|(_, step)| step.is_some())
                .count(),
            1,
            "{key}"
        );
        assert!(
            state
                .steps()
                .iter()
                .any(|(name, step)| *name == key && step.is_some())
        );
    }
    assert!(toml::from_str::<RawState>("focus = { alpha = 0.5 }\n").is_err());
}

#[test]
fn mixing_matches_the_painters_formula() {
    // `scootui::color::Color::mix`'s own vector.
    assert_eq!(mix("#0064ff", "#ffc800", 128).as_deref(), Some("#80967f"));
    assert_eq!(mix("#2B3648", "#F6EEDC", 0).as_deref(), Some("#2b3648"));
    assert_eq!(mix("#2B3648", "#F6EEDC", 255).as_deref(), Some("#f6eedc"));
    assert_eq!(mix("#2B3648", "nope", 10), None);
    assert_eq!(mix("#2B364", "#000000", 10), None);
    assert_eq!(mix("#2B364G", "#000000", 10), None);
    assert_eq!(mix("#2B36é", "#000000", 10), None);
}

#[test]
fn an_alpha_is_rounded_to_a_byte_and_refused_outside_its_range() {
    assert_eq!(alpha_byte(0.0), Some(0));
    assert_eq!(alpha_byte(1.0), Some(255));
    assert_eq!(alpha_byte(0.08), Some(20));
    assert_eq!(alpha_byte(0.10), Some(26));
    assert_eq!(alpha_byte(0.18), Some(46));
    assert_eq!(alpha_byte(0.22), Some(56));
    assert_eq!(alpha_byte(0.06), Some(15));
    assert_eq!(alpha_byte(-0.01), None);
    assert_eq!(alpha_byte(1.01), None);
    assert_eq!(alpha_byte(f64::NAN), None);
}

#[test]
fn a_look_without_state_resolves_none() {
    assert!(look_with("").state.is_none());
}

#[test]
fn an_empty_state_table_takes_every_default() {
    let state = look_with("[state]\n").state.expect("opted in");
    let step = |role, alpha| Step { role, alpha };
    assert_eq!(
        state,
        State {
            hover: step(Role::Foreground, DEFAULT_HOVER),
            pressed: step(Role::Foreground, DEFAULT_PRESSED),
            selected: step(Role::Foreground, DEFAULT_SELECTED),
            hairline: step(Role::Foreground, DEFAULT_HAIRLINE),
            highlight: step(Role::White, DEFAULT_HIGHLIGHT),
        }
    );
}

#[test]
fn a_key_without_a_role_takes_that_keys_default_role() {
    let state = look_with(
        "[state]\nhover = { role = \"accent\", alpha = 0.3 }\nhighlight = { alpha = 0.1 }\nhairline = { alpha = 0.15 }\n",
    )
    .state
    .expect("opted in");
    assert_eq!(
        state.hover,
        Step {
            role: Role::Accent,
            alpha: 0.3
        }
    );
    assert_eq!(
        state.highlight.role,
        Role::White,
        "highlight defaults white"
    );
    assert_eq!(state.hairline.role, Role::Foreground);
    assert_eq!(state.pressed.alpha, DEFAULT_PRESSED);
}

#[test]
fn state_refuses_bad_alphas_roles_keys_and_shapes() {
    let bad_alpha = refusals("[state]\nhover = { alpha = 1.5 }\npressed = { alpha = -0.1 }\n");
    assert!(
        bad_alpha
            .iter()
            .any(|e| e.contains("state.hover.alpha") && e.contains("0.0 to 1.0")),
        "{bad_alpha:?}"
    );
    assert!(bad_alpha.iter().any(|e| e.contains("state.pressed.alpha")));
    for extra in [
        "[state]\nhover = { role = \"urgent\", alpha = 0.1 }\n",
        "[state]\nrest = { alpha = 0.04 }\n",
        "[state]\nhover = { alpha = 0.1, width = 2 }\n",
        "[state]\nhover = 0.08\n",
        "[state]\nhover = { role = \"foreground\" }\n",
        "[state]\nhover = { alpha = \"8%\" }\n",
        "[state]\nhover = { alpha = nan }\n",
    ] {
        assert!(!refusals(extra).is_empty(), "parsed: {extra}");
    }
}

fn source(name: &str, text: &str) -> (String, (crate::RawLook, Origin)) {
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    (name.to_string(), (raw, Origin::User))
}

#[test]
fn extends_layers_state_key_by_key() {
    let base = toml_with(
        "[state]\nhover = { role = \"accent\", alpha = 0.3 }\nhairline = { alpha = 0.2 }\n",
    )
    .replacen("name = \"moonrise\"", "name = \"base\"", 1);
    let child = "schema = 1\nname = \"child\"\nextends = \"base\"\n\n[state]\nhairline = { alpha = 0.12 }\n";
    let plain = "schema = 1\nname = \"plain\"\nextends = \"base\"\n";
    let map = BTreeMap::from([
        source("base", &base),
        source("child", child),
        source("plain", plain),
    ]);
    let child = resolve(&map, "child")
        .expect("resolves")
        .state
        .expect("inherited");
    assert_eq!(child.hover.role, Role::Accent, "inherited from the base");
    assert_eq!(child.hairline.alpha, 0.12, "the child's own");
    assert_eq!(child.pressed.alpha, DEFAULT_PRESSED);
    let plain = resolve(&map, "plain")
        .expect("resolves")
        .state
        .expect("inherited");
    assert_eq!(plain.hairline.alpha, 0.2);
}

#[test]
fn the_bar_fragment_carries_each_step_as_a_tint() {
    let look = look_with("[state]\n");
    let colors = bar_colors(&look, &popup_inputs());
    // Moonrise's foreground #F6EEDC at 20, 56, 46 and 26 out of 255; white
    // at 15. The bar blends each over what its popup drew.
    for (key, tint) in [
        ("state-hover", "#f6eedc14"),
        ("state-pressed", "#f6eedc38"),
        ("state-selected", "#f6eedc2e"),
        ("hairline", "#f6eedc1a"),
        ("highlight", "#ffffff0f"),
    ] {
        assert_eq!(colors[key].as_str(), Some(tint), "{key}");
        assert!(crate::grammar::is_hex_tint(tint));
    }
    let look = look_with(
        "[state]\nselected = { role = \"accent\", alpha = 1.0 }\nhighlight = { role = \"black\", alpha = 0.0 }\n",
    );
    let colors = bar_colors(&look, &popup_inputs());
    assert_eq!(colors["state-selected"].as_str(), Some("#ffa45cff"));
    assert_eq!(colors["highlight"].as_str(), Some("#00000000"));
}

#[test]
fn a_gradient_fill_or_another_background_changes_no_tint() {
    // The tints are blended over the actual rows at paint time, so the
    // fill style and the surface never enter them.
    let solid = bar_colors(&look_with("[state]\n"), &popup_inputs());
    let gradient = bar_colors(
        &look_with("[effects]\nfill = \"gradient\"\n\n[state]\n"),
        &popup_inputs(),
    );
    let moved = bar_colors(
        &look_with("[state]\n\n[apps.scootbar]\n\"colors.background\" = \"#000000\"\n"),
        &popup_inputs(),
    );
    for key in BAR_KEYS {
        assert_eq!(solid[key], gradient[key], "{key}");
        assert_eq!(solid[key], moved[key], "{key}");
    }
}

#[test]
fn without_popups_or_without_state_only_the_intended_fragments_carry_a_ladder() {
    let laddered = look_with("[state]\n");
    let plain = look_with("");
    for (look, inputs) in [
        (&laddered, RenderInputs::default()),
        (&plain, popup_inputs()),
        (&plain, RenderInputs::default()),
    ] {
        let colors = bar_colors(look, &inputs);
        for key in BAR_KEYS {
            assert!(!colors.contains_key(key), "{key} rendered");
        }
    }
    // A look that opts in renders every other fragment byte for byte as
    // it would without `[state]`; the bar's with only the five keys added,
    // and notify.toml with the card's three.
    for render in [render_launch, render_scoot] {
        assert_eq!(
            render(&laddered, &popup_inputs()).expect("renders"),
            render(&plain, &popup_inputs()).expect("renders")
        );
    }
    let without = render_notify(&plain, &popup_inputs()).expect("renders");
    let with = render_notify(&laddered, &popup_inputs()).expect("renders");
    let extra: Vec<&str> = with.lines().filter(|l| !without.contains(l)).collect();
    assert_eq!(
        extra.len(),
        3,
        "only the card's three keys are added: {extra:?}"
    );
    let kept: Vec<&str> = with
        .lines()
        .filter(|l| {
            !crate::allowlist::NOTIFY_STATE_KEYS
                .iter()
                .any(|k| l.starts_with(&format!("{} =", k.strip_prefix("colors.").unwrap())))
        })
        .collect();
    assert_eq!(kept, without.lines().collect::<Vec<_>>());
    assert_eq!(
        render_bar(&laddered, &RenderInputs::default()).expect("renders"),
        render_bar(&plain, &RenderInputs::default()).expect("renders")
    );
    let without = render_bar(&plain, &popup_inputs()).expect("renders");
    let with = render_bar(&laddered, &popup_inputs()).expect("renders");
    let extra: Vec<&str> = with.lines().filter(|l| !without.contains(l)).collect();
    assert_eq!(extra.len(), 5, "only the five keys are added: {extra:?}");
    let kept: Vec<&str> = with
        .lines()
        .filter(|l| !BAR_KEYS.iter().any(|k| l.starts_with(&format!("{k} ="))))
        .collect();
    assert_eq!(kept, without.lines().collect::<Vec<_>>());
}

#[test]
fn a_hand_built_look_with_a_bad_alpha_or_color_is_refused_at_render() {
    let mut look = look_with("[state]\n");
    if let Some(state) = &mut look.state {
        state.hover.alpha = 2.0;
    }
    assert!(render_bar(&look, &popup_inputs()).is_err());
    let mut look = look_with("[state]\n");
    look.palette.foreground = "navy".to_string();
    assert!(render_bar(&look, &popup_inputs()).is_err());
    // Contrast measures nothing for it rather than inventing a fill.
    let report = check(&look, Origin::Shipped);
    assert!(pair(&report, "foreground/state-hover").is_none());
}

fn pair<'a>(report: &'a crate::ContrastReport, name: &str) -> Option<&'a crate::ContrastPair> {
    report.pairs.iter().find(|p| p.name == name)
}

#[test]
fn contrast_measures_the_labels_on_each_state_fill_only_when_opted_in() {
    let names = [
        "foreground/state-hover",
        "foreground/state-pressed",
        "accent/state-selected",
        "accent/state-pressed",
    ];
    let plain = check(&look_with(""), Origin::Shipped);
    for name in names {
        assert!(pair(&plain, name).is_none(), "{name} without [state]");
    }
    let report = check(&look_with("[state]\n"), Origin::Shipped);
    for name in names {
        let p = pair(&report, name).unwrap_or_else(|| panic!("{name} missing"));
        assert!(p.refuses, "{name} refuses for a shipped look");
        assert!(p.ratio >= p.threshold, "{name} {}", p.ratio);
    }
    let hover = pair(&report, "foreground/state-hover").unwrap();
    assert_eq!(hover.foreground, "#F6EEDC");
    assert_eq!(hover.background, "#3b4454");
    assert_eq!(hover.threshold, 4.5);
    assert_eq!(
        pair(&report, "accent/state-selected").unwrap().threshold,
        3.0
    );
}

#[test]
fn a_ladder_that_drowns_the_labels_refuses_a_shipped_look_and_warns_a_users() {
    let extra = "[state]\npressed = { alpha = 0.9 }\n";
    let shipped = check(&look_with(extra), Origin::Shipped);
    let refused: Vec<&str> = shipped.refusals().iter().map(|p| p.name).collect();
    assert!(refused.contains(&"foreground/state-pressed"), "{refused:?}");
    let user = check(&look_with(extra), Origin::User);
    assert!(user.refusals().is_empty());
    assert!(
        user.warnings()
            .iter()
            .any(|p| p.name == "foreground/state-pressed")
    );
}

#[test]
fn the_tints_and_their_contrast_follow_the_bars_overridden_colors() {
    let look = look_with(
        "[state]\n\n[apps.scootbar]\n\"colors.background\" = \"#000000\"\n\"colors.foreground\" = \"#ffffff\"\n",
    );
    let colors = bar_colors(&look, &popup_inputs());
    assert_eq!(colors["background"].as_str(), Some("#000000"));
    assert_eq!(colors["state-hover"].as_str(), Some("#ffffff14"));
    // Contrast measures the overridden pair: white on white at 20/255
    // over black.
    let report = check(&look, Origin::Shipped);
    let hover = pair(&report, "foreground/state-hover").unwrap();
    assert_eq!(hover.foreground, "#ffffff");
    assert_eq!(hover.background, "#141414");
}

#[test]
fn on_a_gradient_contrast_measures_the_worse_stop() {
    let solid = check(&look_with("[state]\n"), Origin::Shipped);
    let gradient = check(
        &look_with("[effects]\nfill = \"gradient\"\n\n[state]\n"),
        Origin::Shipped,
    );
    let name = "foreground/state-hover";
    let (solid, gradient) = (pair(&solid, name).unwrap(), pair(&gradient, name).unwrap());
    // Moonrise's gradient lightens the top toward its light foreground, so
    // the top stop reads worse than the background alone.
    assert!(
        gradient.ratio < solid.ratio,
        "{} vs {}",
        gradient.ratio,
        solid.ratio
    );
    assert_eq!(
        gradient.background,
        mix(&mix("#2B3648", "#ffffff", 26).unwrap(), "#F6EEDC", 20).unwrap()
    );
}

#[test]
fn a_state_tint_is_never_an_app_override() {
    // Moonrise with the hover tint overridden to the foreground itself (fg on
    // fg, an invisible label): with an empty `[state]` no pair measures the
    // override, and without `[state]` no pair measures the tint at all. Both
    // refuse, naming `[state]`.
    for extra in [
        "[state]\n\n[apps.scootbar]\n\"colors.state-hover\" = \"#F6EEDC\"\n",
        "[apps.scootbar]\n\"colors.state-hover\" = \"#F6EEDC\"\n",
    ] {
        let errors = refusals(extra);
        assert!(
            errors
                .iter()
                .any(|e| e.contains("colors.state-hover") && e.contains("[state]")),
            "{extra}: {errors:?}"
        );
    }
    for key in crate::allowlist::BAR_STATE_KEYS {
        let errors = refusals(&format!("[apps.scootbar]\n\"{key}\" = \"#123456\"\n"));
        assert!(
            errors.iter().any(|e| e.contains("[state]")),
            "{key}: {errors:?}"
        );
        assert!(!crate::allowlist::allows("scootbar", key), "{key}");
    }
    let colors = bar_colors(&look_with("[state]\n"), &popup_inputs());
    for key in BAR_KEYS {
        assert!(colors.contains_key(key), "{key}");
    }
}
