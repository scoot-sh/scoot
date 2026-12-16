//! The keys the docs site checks its `launch.toml` snippets against.

use super::Config;

#[test]
fn launch_toml_keys_match_their_site_copy() {
    let paths = scoot_look::site_export::key_paths::<Config>();
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/config-keys/launch.toml.txt",
        &scoot_look::site_export::render_key_paths(&paths),
    );
}
