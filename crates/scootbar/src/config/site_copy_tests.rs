//! The keys the docs site checks its `bar.toml` snippets against. Pinned
//! for the default build only, the one the site documents (a build without
//! a module refuses its table).
#![cfg(all(
    feature = "clock",
    feature = "workspaces",
    feature = "window-title",
    feature = "minimap",
    feature = "volume",
    feature = "microphone",
    feature = "network",
    feature = "brightness",
    feature = "battery",
    feature = "tray",
    feature = "media",
    feature = "bluetooth",
    feature = "button",
    feature = "push",
    feature = "exec",
    feature = "popup",
    feature = "power",
    feature = "looks"
))]

use super::File;

#[test]
fn bar_toml_keys_match_their_site_copy() {
    let paths = scoot_look::site_export::key_paths::<File>();
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/config-keys/bar.toml.txt",
        &scoot_look::site_export::render_key_paths(&paths),
    );
}
