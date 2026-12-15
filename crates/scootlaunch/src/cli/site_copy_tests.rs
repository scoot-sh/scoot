//! The help text the docs site checks its `scootlaunch` examples against.

#[test]
fn help_text_matches_its_site_copy() {
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootlaunch.txt",
        super::HELP,
    );
}
