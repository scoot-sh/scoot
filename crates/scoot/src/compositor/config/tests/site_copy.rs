//! The config keys the docs site checks its `config.toml` snippets against.

use super::super::FileConfig;

#[test]
fn config_toml_keys_match_their_site_copy() {
    let paths = scoot_look::site_export::key_paths::<FileConfig>();
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/config-keys/config.toml.txt",
        &scoot_look::site_export::render_key_paths(&paths),
    );
}
