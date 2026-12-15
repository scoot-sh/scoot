//! `save` keeps the user's ring colors exactly: the saved look extends the
//! live look, whose `shape.ring-chroma` calms the focused ring and whose
//! `shape.ring-edge` draws foreground in place of `border`. Applied on its
//! own (the user's `config.toml` gone), the saved look must still render
//! each ring color the user set, and leave a ring color the user did not
//! set to the live look, for each of the four combinations.

use scoot_look::render::{RenderInputs, render_scoot};

use super::super::apply::ProdChecks;
use super::super::save_into;
use super::{catalog, manifest, source_look_raw};

/// The user's focused and unfocused ring colors in `config.toml`.
const ACTIVE: &str = "#FF9A49";
const INACTIVE: &str = "#3A4458";

/// One save onto a ring-calming live look: the saved manifest, the saved
/// look's rendered ring colors (active, inactive) on its own, and the
/// base's, for comparison.
struct Saved {
    _root: tempfile::TempDir,
    manifest: String,
    ring: (String, String),
    base_ring: (String, String),
}

/// Saves `appearance` (the user's `[appearance]` body) and `bar_colors`
/// (the bar's `[colors]` body, or none) onto the ring-calming live look,
/// then renders the saved look and the base on their own.
fn save_onto_calm_base(appearance: &str, bar_colors: Option<&str>) -> Saved {
    let root = tempfile::tempdir().expect("a scratch tree");
    let user = root.path().join("user-looks");
    let base = manifest("live-base").replace(
        "ring-width = 2\n",
        "ring-width = 2\nring-chroma = 0.5\nring-edge = 0.2\n",
    );
    assert!(base.contains("ring-edge = 0.2"), "the base calms its ring");
    source_look_raw(&user, "live-base", &base);
    let state = root.path().join("state");
    std::fs::create_dir_all(&state).expect("a state dir");
    std::fs::write(
        state.join("look.json"),
        r#"{"name": "live-base", "rendered": "/tmp/nowhere", "generation": 1}"#,
    )
    .expect("a record");
    let catalog = catalog(
        &user,
        &root.path().join("installed-looks"),
        &root.path().join("shipped"),
    );
    let config = root.path().join("config");
    std::fs::create_dir_all(config.join("scoot")).expect("a config tree");
    std::fs::write(
        config.join("scoot/config.toml"),
        format!("[appearance]\n{appearance}"),
    )
    .expect("a compositor file");
    if let Some(colors) = bar_colors {
        std::fs::write(config.join("scoot/bar.toml"), format!("[colors]\n{colors}"))
            .expect("a bar file");
    }
    let report = save_into(
        "saved-ring",
        &config,
        &user,
        Some(&state),
        &catalog,
        &ProdChecks::none(),
    )
    .expect("the user's values save");
    let manifest = std::fs::read_to_string(report.dir.join("look.toml")).expect("a saved manifest");
    // On its own: the user's config is gone, so only the look speaks.
    std::fs::remove_dir_all(&config).expect("the user's config goes");
    let after = super::catalog(
        &user,
        &root.path().join("installed-looks"),
        &root.path().join("shipped"),
    );
    let ring = rendered_ring(&after, "saved-ring");
    let base_ring = rendered_ring(&after, "live-base");
    Saved {
        _root: root,
        manifest,
        ring,
        base_ring,
    }
}

/// The `[appearance]` ring colors `render_scoot` writes for `name`.
fn rendered_ring(catalog: &scoot_look::catalog::Catalog, name: &str) -> (String, String) {
    let look = scoot_look::resolve(&catalog.sources(), name).expect("the look resolves");
    let fragment = render_scoot(&look, &RenderInputs::default()).expect("the look renders");
    let parsed: toml::Table = fragment.parse().expect("the fragment is TOML");
    let color = |key: &str| {
        parsed["appearance"][key]
            .as_str()
            .unwrap_or_else(|| panic!("{key} in {fragment}"))
            .to_owned()
    };
    (
        color("focus_ring_active_color"),
        color("focus_ring_inactive_color"),
    )
}

fn same_color(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

#[test]
fn a_saved_look_alone_keeps_both_ring_colors_the_user_set() {
    let saved = save_onto_calm_base(
        &format!(
            "focus_ring_active_color = \"{ACTIVE}\"\nfocus_ring_inactive_color = \"{INACTIVE}\"\n"
        ),
        None,
    );
    assert!(
        same_color(&saved.ring.0, ACTIVE),
        "the focused ring is the user's {ACTIVE}, not calmed: {:?}\n{}",
        saved.ring,
        saved.manifest
    );
    assert!(
        same_color(&saved.ring.1, INACTIVE),
        "the unfocused ring is the user's {INACTIVE}, not the base's edge: {:?}\n{}",
        saved.ring,
        saved.manifest
    );
}

#[test]
fn a_saved_look_alone_keeps_the_focused_ring_and_leaves_the_edge_to_the_base() {
    let saved = save_onto_calm_base(&format!("focus_ring_active_color = \"{ACTIVE}\"\n"), None);
    assert!(
        same_color(&saved.ring.0, ACTIVE),
        "the focused ring is the user's {ACTIVE}, not calmed: {:?}\n{}",
        saved.ring,
        saved.manifest
    );
    assert_eq!(
        saved.ring.1, saved.base_ring.1,
        "the user set no unfocused ring: the base's edge stands\n{}",
        saved.manifest
    );
}

#[test]
fn a_saved_look_alone_keeps_the_unfocused_ring_and_leaves_the_calm_ring_to_the_base() {
    let saved = save_onto_calm_base(
        &format!("focus_ring_inactive_color = \"{INACTIVE}\"\n"),
        None,
    );
    assert!(
        same_color(&saved.ring.1, INACTIVE),
        "the unfocused ring is the user's {INACTIVE}, not the base's edge: {:?}\n{}",
        saved.ring,
        saved.manifest
    );
    assert_eq!(
        saved.ring.0, saved.base_ring.0,
        "the user set no focused ring: the base's calm ring stands\n{}",
        saved.manifest
    );
}

#[test]
fn a_save_with_no_ring_colors_leaves_the_ring_tokens_to_the_base() {
    // The bar's focus and border are palette roles, not the compositor's
    // ring: the live desktop draws the base's calm ring and edge from
    // them, so the saved look must too.
    let saved = save_onto_calm_base(
        "corner_radius = 12\n",
        Some("focus = \"#FFD54A\"\nborder = \"#555555\"\n"),
    );
    assert!(
        !saved.manifest.contains("[apps.scoot]"),
        "no ring override without a ring color in config.toml:\n{}",
        saved.manifest
    );
    assert!(
        !same_color(&saved.ring.0, "#FFD54A"),
        "the base's ring-chroma still calms the bar's focus: {:?}",
        saved.ring
    );
    assert!(
        !same_color(&saved.ring.1, "#555555"),
        "the base's ring-edge still draws the unfocused ring: {:?}",
        saved.ring
    );
}
