//! The keys the docs site checks its `notify.toml` snippets against.

use super::Config;

#[test]
fn notify_toml_keys_match_their_site_copy() {
    let paths = scoot_look::site_export::key_paths::<Config>();
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/config-keys/notify.toml.txt",
        &scoot_look::site_export::render_key_paths(&paths),
    );
}
