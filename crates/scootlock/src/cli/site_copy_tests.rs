//! The help text the docs site checks its `scootlock` examples against.

#[test]
fn help_text_matches_its_site_copy() {
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootlock.txt",
        super::HELP,
    );
}
