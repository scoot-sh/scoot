//! The lock screen's keys in `greet.toml`: `text-side` from the look's
//! `[apps.scootlock] text-side` or the worn scene, `display-font` from
//! `fonts.display`.

use std::collections::BTreeMap;

use crate::render::{RenderInputs, render_greet};
use crate::scene::Composition;
use crate::schema::{Origin, parse_look_toml};
use crate::{ResolvedLook, resolve};

fn look_with(extra: &str, before: &str) -> Result<ResolvedLook, String> {
    let text =
        crate::schema::tests::minimal_toml().replacen(before, &format!("{extra}\n{before}"), 1);
    let raw = parse_look_toml(text.as_bytes()).map_err(|errors| format!("{errors:?}"))?;
    let map = BTreeMap::from([("x".to_string(), (raw, Origin::User))]);
    resolve(&map, "x").map_err(|error| error.to_string())
}

fn with_side(side: &str) -> ResolvedLook {
    look_with(
        &format!("[apps.scootlock]\ntext-side = \"{side}\""),
        "[cursor]",
    )
    .expect("look")
}

fn greet(look: &ResolvedLook, composition: Option<Composition>) -> toml::Table {
    let inputs = RenderInputs {
        wallpaper_composition: composition,
        ..RenderInputs::default()
    };
    let frag = render_greet(look, &inputs).expect("renders");
    toml::from_str(&frag).expect("reparses")
}

fn side(table: &toml::Table) -> Option<&str> {
    table.get("text-side").and_then(toml::Value::as_str)
}

#[test]
fn the_looks_text_side_key_sets_the_lock_side_whatever_the_scene() {
    for key in ["left", "right", "center"] {
        let look = with_side(key);
        for composition in [
            None,
            Some(Composition::Left),
            Some(Composition::Right),
            Some(Composition::Center),
        ] {
            assert_eq!(
                side(&greet(&look, composition)),
                Some(key),
                "{key} {composition:?}"
            );
        }
    }
}

#[test]
fn without_the_key_the_text_takes_the_third_opposite_the_scenes_subject() {
    let look = look_with("", "[cursor]").expect("look");
    assert_eq!(side(&greet(&look, Some(Composition::Left))), Some("right"));
    assert_eq!(side(&greet(&look, Some(Composition::Right))), Some("left"));
    assert_eq!(
        side(&greet(&look, Some(Composition::Center))),
        Some("center")
    );
}

#[test]
fn no_key_and_no_scene_renders_no_side() {
    let look = look_with("", "[cursor]").expect("look");
    let table = greet(&look, None);
    assert_eq!(side(&table), None);
    assert!(!table.contains_key("display-font"));
}

#[test]
fn the_side_is_a_top_level_key() {
    let look = with_side("right");
    let frag = render_greet(&look, &RenderInputs::default()).expect("renders");
    let at = frag.find("text-side").expect("a text-side key");
    assert!(at < frag.find("[colors]").expect("colors"), "{frag}");
}

#[test]
fn a_text_side_outside_left_right_center_is_refused() {
    for bad in ["top", "", "Left", "middle"] {
        let error = look_with(
            &format!("[apps.scootlock]\ntext-side = \"{bad}\""),
            "[cursor]",
        )
        .expect_err(bad);
        assert!(error.contains("text-side"), "{bad}: {error}");
    }
    let error = look_with("[apps.scootlock]\ntext-side = 1", "[cursor]").expect_err("a number");
    assert!(error.contains("text-side"), "{error}");
}

#[test]
fn scootlock_takes_no_other_look_key() {
    for key in [
        "\"colors.accent\" = \"#000000\"",
        "radius = 3",
        "font = \"Inter\"",
    ] {
        let error = look_with(&format!("[apps.scootlock]\n{key}"), "[cursor]").expect_err(key);
        assert!(error.contains("scootlock"), "{key}: {error}");
    }
}

#[test]
fn fonts_display_names_the_clocks_family() {
    let base = crate::schema::tests::minimal_toml();
    assert!(base.contains("[fonts]"), "{base}");
    let text = base.replacen("[fonts]", "[fonts]\ndisplay = \"Inter Display\"", 1);
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    let map = BTreeMap::from([("x".to_string(), (raw, Origin::User))]);
    let look = resolve(&map, "x").expect("resolves");
    assert_eq!(look.fonts.display.as_deref(), Some("Inter Display"));
    assert_eq!(
        greet(&look, None)
            .get("display-font")
            .and_then(toml::Value::as_str),
        Some("Inter Display")
    );
}

#[test]
fn a_fonts_display_that_is_not_a_family_name_is_refused() {
    let base = crate::schema::tests::minimal_toml();
    for bad in ["", "-dash", "a\\nb", "../x"] {
        let text = base.replacen("[fonts]", &format!("[fonts]\ndisplay = \"{bad}\""), 1);
        let errors = parse_look_toml(text.as_bytes()).expect_err(bad);
        assert!(
            errors
                .iter()
                .any(|e| e.to_string().contains("fonts.display")),
            "{bad}: {errors:?}"
        );
    }
}
