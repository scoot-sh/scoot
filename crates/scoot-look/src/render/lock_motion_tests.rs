//! The lock screen's field motion in `greet.toml`: `motion` and
//! `motion-bounce` from the look's `[effects]`, each only when the look
//! sets it, top-level, and checked by the reader's own rules.

use std::collections::BTreeMap;

use crate::allowlist::{check_motion, check_motion_bounce};
use crate::render::{RenderInputs, render_greet};
use crate::schema::{Origin, parse_look_toml};
use crate::{ResolvedLook, resolve};

fn look_with(effects: &str) -> ResolvedLook {
    let text = crate::schema::tests::minimal_toml().replacen(
        "[cursor]",
        &format!("[effects]\n{effects}\n[cursor]"),
        1,
    );
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    let map = BTreeMap::from([("x".to_string(), (raw, Origin::User))]);
    resolve(&map, "x").expect("resolves")
}

fn greet(look: &ResolvedLook) -> (String, toml::Table) {
    let frag = render_greet(look, &RenderInputs::default()).expect("renders");
    let table = toml::from_str(&frag).expect("reparses");
    (frag, table)
}

#[test]
fn the_looks_motion_and_bounce_reach_the_lock_as_top_level_keys() {
    let (frag, table) = greet(&look_with("motion = \"spring\"\nmotion-bounce = 0.15"));
    assert_eq!(
        table.get("motion").and_then(toml::Value::as_str),
        Some("spring")
    );
    assert_eq!(
        table.get("motion-bounce").and_then(toml::Value::as_float),
        Some(0.15)
    );
    let colors = frag.find("[colors]").expect("colors");
    assert!(frag.find("motion").expect("motion") < colors, "{frag}");
    // What the tool writes, the reader takes.
    assert_eq!(check_motion(&table["motion"]), None);
    assert_eq!(check_motion_bounce(&table["motion-bounce"]), None);
}

#[test]
fn a_look_without_motion_renders_neither_key() {
    let (_, table) = greet(&look_with("shadow = \"soft\""));
    assert!(!table.contains_key("motion"));
    assert!(!table.contains_key("motion-bounce"));
    // Nor any other effect: the screens stay opaque and flat.
    assert!(!table.contains_key("shadow"));
    assert!(!table.contains_key("motion-duration-ms"));
}

#[test]
fn every_curve_renders_as_itself() {
    for curve in ["none", "ease-out", "spring"] {
        let (_, table) = greet(&look_with(&format!("motion = \"{curve}\"")));
        assert_eq!(
            table.get("motion").and_then(toml::Value::as_str),
            Some(curve)
        );
    }
}

#[test]
fn a_hand_built_look_with_a_bad_curve_or_bounce_is_refused() {
    let mut look = look_with("motion = \"spring\"");
    look.effects.motion = Some("wobble".to_string());
    let error = render_greet(&look, &RenderInputs::default()).expect_err("curve");
    assert!(error.to_string().contains("effects.motion"), "{error}");
    let mut look = look_with("motion = \"spring\"");
    look.effects.motion_bounce = Some(1.5);
    let error = render_greet(&look, &RenderInputs::default()).expect_err("bounce");
    assert!(
        error.to_string().contains("effects.motion-bounce"),
        "{error}"
    );
}

#[test]
fn the_reader_refuses_what_the_tool_never_writes() {
    for bad in [
        toml::Value::String("wobble".into()),
        toml::Value::String(String::new()),
        toml::Value::Integer(1),
    ] {
        assert!(check_motion(&bad).is_some(), "{bad:?}");
    }
    for bad in [
        toml::Value::Float(1.5),
        toml::Value::Float(-0.1),
        toml::Value::Float(f64::NAN),
        toml::Value::Integer(2),
        toml::Value::String("0.5".into()),
    ] {
        assert!(check_motion_bounce(&bad).is_some(), "{bad:?}");
    }
    for good in [
        toml::Value::Float(0.0),
        toml::Value::Float(1.0),
        toml::Value::Integer(0),
        toml::Value::Integer(1),
    ] {
        assert_eq!(check_motion_bounce(&good), None, "{good:?}");
    }
}
