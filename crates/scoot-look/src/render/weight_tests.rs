//! `fonts.ui-weight`: rendered as the bar's `font-weight` and the
//! launcher's, never the notifier's or the greeter's; absent when unset;
//! refused out of range; overridable per app within the same range.

use std::collections::BTreeMap;

use super::*;
use crate::resolve::resolve;
use crate::schema::{Origin, parse_look_toml};

/// The minimal look with `extra` after its `[fonts]` header's keys.
fn look_with_fonts(extra: &str) -> Result<ResolvedLook, String> {
    let text = crate::schema::tests::minimal_toml().replacen(
        "[fonts]\n",
        &format!("[fonts]\n{extra}\n"),
        1,
    );
    let raw = parse_look_toml(text.as_bytes()).map_err(|e| format!("{e:?}"))?;
    let map = BTreeMap::from([("moonrise".to_string(), (raw, Origin::Shipped))]);
    resolve(&map, "moonrise").map_err(|e| format!("{e:?}"))
}

fn inputs() -> RenderInputs {
    RenderInputs {
        wallpaper_abs: Some("/cache/wallpaper.png".to_string()),
        scoot_image_abs: None,
        wallpaper_composition: None,
        wallpaper_from: None,
        ui_font_file: None,
        bar_popup: true,
        bar_drop_sections: Vec::new(),
        omit_cursor: false,
        foot_legacy: false,
        mono_installed: false,
    }
}

#[test]
fn a_ui_weight_renders_for_the_bar_and_the_launcher_only() {
    let look = look_with_fonts("ui-weight = 500").expect("parses");
    assert_eq!(look.fonts.ui_weight, Some(500));
    let bar = render_bar(&look, &inputs()).unwrap();
    let section = bar.split("\n[bar]\n").nth(1).expect("a [bar] table");
    assert!(section.contains("font-weight = 500\n"), "{bar}");
    let launch = render_launch(&look, &inputs()).unwrap();
    let top = launch.split("\n[colors]").next().unwrap();
    assert!(top.contains("font-weight = 500\n"), "{launch}");
    // The notifier keeps a regular body under its own title weight; the
    // greeter reads no weight.
    assert!(
        !render_notify(&look, &inputs())
            .unwrap()
            .contains("font-weight")
    );
    assert!(
        !render_greet(&look, &crate::render::RenderInputs::default())
            .unwrap()
            .contains("font-weight")
    );
}

#[test]
fn an_unset_ui_weight_renders_nothing() {
    let look = look_with_fonts("").expect("parses");
    assert_eq!(look.fonts.ui_weight, None);
    assert!(
        !render_bar(&look, &inputs())
            .unwrap()
            .contains("font-weight")
    );
    assert!(
        !render_launch(&look, &inputs())
            .unwrap()
            .contains("font-weight")
    );
}

#[test]
fn a_ui_weight_out_of_range_is_refused() {
    for bad in [
        "ui-weight = 99",
        "ui-weight = 901",
        "ui-weight = -400",
        "ui-weight = 500.0",
        "ui-weight = \"500\"",
    ] {
        assert!(look_with_fonts(bad).is_err(), "{bad}");
    }
    for good in ["ui-weight = 100", "ui-weight = 900"] {
        assert!(look_with_fonts(good).is_ok(), "{good}");
    }
    // A hand-built look skips the schema: the renderer checks again.
    let mut look = look_with_fonts("").unwrap();
    look.fonts.ui_weight = Some(950);
    assert!(render_bar(&look, &inputs()).is_err());
    assert!(render_launch(&look, &inputs()).is_err());
}

#[test]
fn per_app_weights_override_the_look_and_are_checked() {
    use crate::allowlist::check_app_value;
    let int = |n: i64| toml::Value::Integer(n);
    assert!(check_app_value("scootbar", "bar.font-weight", &int(600)).is_none());
    assert!(check_app_value("scootbar", "bar.font-weight", &int(1000)).is_some());
    assert!(check_app_value("scootlaunch", "font-weight", &int(300)).is_none());
    assert!(check_app_value("scootlaunch", "font-weight", &int(50)).is_some());
    assert!(check_app_value("scootnotify", "font-weight", &int(500)).is_some());
    assert!(check_app_value("scootgreet", "font-weight", &int(500)).is_some());
}
