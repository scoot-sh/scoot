//! `[apps.scoot] "wallpaper.image"` renders as the absolute path the tool
//! resolved inside the look that declares it (`RenderInputs::
//! scoot_image_abs`), never as the relative value: scoot would resolve a
//! relative path against the rendered file's directory, not the look's.

use std::collections::BTreeMap;

use super::*;
use crate::resolve::resolve;
use crate::schema::{Origin, parse_look_toml};

/// The minimal look with `[apps.scoot] "wallpaper.image" = "alt.png"`.
fn with_app_image() -> ResolvedLook {
    let text = crate::schema::tests::minimal_toml().replacen(
        "[cursor]",
        "[apps.scoot]\n\"wallpaper.image\" = \"alt.png\"\n[cursor]",
        1,
    );
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    let map = BTreeMap::from([("x".to_string(), (raw, Origin::User))]);
    resolve(&map, "x").expect("resolves")
}

fn inputs(scoot_image_abs: Option<&str>) -> RenderInputs {
    RenderInputs {
        wallpaper_abs: Some("/looks/x/wallpaper.png".to_string()),
        scoot_image_abs: scoot_image_abs.map(str::to_owned),
        bar_popup: true,
        ..RenderInputs::default()
    }
}

/// The `[wallpaper] image` the fragment carries.
fn rendered_image(frag: &str) -> Option<String> {
    let parsed: toml::Table = toml::from_str(frag).expect("the fragment reparses");
    parsed
        .get("wallpaper")?
        .get("image")?
        .as_str()
        .map(str::to_owned)
}

#[test]
fn the_app_wallpaper_image_renders_as_its_resolved_absolute_path() {
    let frag = render_scoot(&with_app_image(), &inputs(Some("/looks/x/alt.png"))).expect("renders");
    assert_eq!(
        rendered_image(&frag).as_deref(),
        Some("/looks/x/alt.png"),
        "{frag}"
    );
    assert!(
        !frag.contains("\"alt.png\""),
        "the relative value leaked:\n{frag}"
    );
}

#[test]
fn an_unresolved_app_wallpaper_image_is_left_out_for_the_looks_own() {
    let frag = render_scoot(&with_app_image(), &inputs(None)).expect("renders");
    assert_eq!(
        rendered_image(&frag).as_deref(),
        Some("/looks/x/wallpaper.png"),
        "{frag}"
    );
    assert!(
        !frag.contains("alt.png"),
        "the relative value leaked:\n{frag}"
    );
}

#[test]
fn a_resolved_path_with_no_override_changes_nothing() {
    let look = with_app_image();
    let mut plain = look.clone();
    plain.apps.clear();
    let with = render_scoot(&plain, &inputs(Some("/looks/x/alt.png"))).expect("renders");
    let without = render_scoot(&plain, &inputs(None)).expect("renders");
    assert_eq!(with, without);
}
