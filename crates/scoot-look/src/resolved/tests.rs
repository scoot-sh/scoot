//! Tests for resolution defaults: optional roles derive from required
//! ones, and the wallpaper fill defaults to the background.

use std::collections::BTreeMap;

use super::pt_to_px;
use crate::resolve::resolve;
use crate::schema::{Origin, parse_look_toml};

#[test]
fn defaults_derive_from_required_roles() {
    let text = crate::schema::tests::minimal_toml();
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    let map = BTreeMap::from([("moonrise".to_string(), (raw, Origin::User))]);
    let look = resolve(&map, "moonrise").expect("resolves");
    assert_eq!(look.palette.surface, look.palette.background);
    assert_eq!(look.palette.hover, look.palette.accent);
    assert_eq!(look.palette.focus, look.palette.accent);
    assert_eq!(look.palette.border, look.palette.dim);
    assert_eq!(look.palette.accent_fg, look.palette.background);
    assert_eq!(look.palette.selection, look.palette.accent);
    assert_eq!(look.palette.selection_text, look.palette.accent_fg);
    assert_eq!(look.palette.r#match, look.palette.hover);
    assert_eq!(look.fonts.popup_size, look.fonts.size);
    assert_eq!(look.fonts.app_size, 12.0);
    assert_eq!(look.fonts.terminal_size, look.fonts.size);
    assert_eq!(look.opacity.bar, 1.0);
    assert_eq!(look.shape.ring_inactive_width, look.shape.ring_width);
    assert_eq!(look.cursor.accent, "#FF9A49");
    assert_eq!(
        look.wallpaper.as_ref().and_then(|w| w.fill.clone()),
        Some(look.palette.background.clone())
    );
    assert_eq!(pt_to_px(look.fonts.size), 13);
}

#[test]
fn effects_inherit_and_a_child_overrides_per_key() {
    let base_text = crate::schema::tests::minimal_toml().replacen(
        "[cursor]",
        "[effects]\nshadow = \"soft\"\nfill = \"gradient\"\n[cursor]",
        1,
    );
    let base = parse_look_toml(base_text.as_bytes()).expect("base parses");
    let child_text =
        "schema = 1\nname = \"child\"\nextends = \"base\"\n[effects]\nshadow = \"none\"\n";
    let child = parse_look_toml(child_text.as_bytes()).expect("child parses");
    let map = BTreeMap::from([
        ("base".to_string(), (base, Origin::User)),
        ("child".to_string(), (child, Origin::User)),
    ]);
    let look = resolve(&map, "child").expect("resolves");
    // `none` is a value, not an absence: the child cancels the parent's
    // shadow and still inherits its fill.
    assert_eq!(look.effects.shadow.as_deref(), Some("none"));
    assert_eq!(look.effects.fill.as_deref(), Some("gradient"));
}

#[test]
fn motion_inherits_and_a_child_overrides_per_key() {
    let base_text = crate::schema::tests::minimal_toml().replacen(
        "[cursor]",
        "[effects]\nmotion = \"spring\"\nmotion-duration-ms = 400\nmotion-bounce = 0.5\n[cursor]",
        1,
    );
    let base = parse_look_toml(base_text.as_bytes()).expect("base parses");
    let child_text = "schema = 1\nname = \"child\"\nextends = \"base\"\n[effects]\nmotion = \"none\"\nmotion-bounce = 0.0\n";
    let child = parse_look_toml(child_text.as_bytes()).expect("child parses");
    let map = BTreeMap::from([
        ("base".to_string(), (base, Origin::User)),
        ("child".to_string(), (child, Origin::User)),
    ]);
    let look = resolve(&map, "child").expect("resolves");
    // `none` and `0.0` are values, not absences.
    assert_eq!(look.effects.motion.as_deref(), Some("none"));
    assert_eq!(look.effects.motion_bounce, Some(0.0));
    assert_eq!(look.effects.motion_duration_ms, Some(400));
}

/// A parent with a credited photo, a licence and a lock side, and a child
/// whose own tables are `child_tail`.
fn credited_parent_and_child(child_tail: &str) -> crate::resolved::ResolvedLook {
    let base_text = crate::schema::tests::minimal_toml()
        .replacen(
            "polarity = \"dark\"",
            "polarity = \"dark\"\nlicense = \"MIT AND CC-BY-4.0\"\ncredits = [\"Wallpaper: a painting, CC BY 4.0\"]",
            1,
        )
        + "\n[apps.scootlock]\ntext-side = \"left\"\n\n[apps.scootbar]\n\"bar.padding\" = 14\n";
    let base = parse_look_toml(base_text.as_bytes()).expect("base parses");
    let child_text = format!("schema = 1\nname = \"child\"\nextends = \"base\"\n{child_tail}");
    let child = parse_look_toml(child_text.as_bytes()).expect("child parses");
    let map = BTreeMap::from([
        ("base".to_string(), (base, Origin::User)),
        ("child".to_string(), (child, Origin::User)),
    ]);
    resolve(&map, "child").expect("resolves")
}

#[test]
fn a_child_that_keeps_the_wallpaper_keeps_its_credits_licence_and_lock_side() {
    let look = credited_parent_and_child("[palette]\naccent = \"#123456\"\n");
    assert_eq!(look.license.as_deref(), Some("MIT AND CC-BY-4.0"));
    assert_eq!(look.credits, ["Wallpaper: a painting, CC BY 4.0"]);
    assert_eq!(
        look.apps["scootlock"]
            .get("text-side")
            .and_then(|v| v.as_str()),
        Some("left")
    );
}

#[test]
fn a_child_that_swaps_the_wallpaper_drops_the_parents_credits_licence_and_lock_side() {
    let look = credited_parent_and_child("[wallpaper]\nimage = \"mine.png\"\n");
    assert_eq!(look.license, None, "the parent's licence named its picture");
    assert!(look.credits.is_empty(), "{:?}", look.credits);
    assert!(!look.apps["scootlock"].contains_key("text-side"));
    // Everything else the child inherits stays.
    assert_eq!(
        look.apps["scootbar"]
            .get("bar.padding")
            .and_then(|v| v.as_integer()),
        Some(14)
    );
}

#[test]
fn a_child_that_swaps_the_wallpaper_keeps_what_it_states_itself() {
    let look = credited_parent_and_child(
        "license = \"MIT\"\ncredits = [\"Wallpaper: my own photo\"]\n\n[wallpaper]\nimage = \"mine.png\"\n\n[apps.scootlock]\ntext-side = \"right\"\n",
    );
    assert_eq!(look.license.as_deref(), Some("MIT"));
    assert_eq!(look.credits, ["Wallpaper: my own photo"]);
    assert_eq!(
        look.apps["scootlock"]
            .get("text-side")
            .and_then(|v| v.as_str()),
        Some("right")
    );
}
