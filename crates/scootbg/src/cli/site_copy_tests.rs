//! The help text the docs site checks its `scootbg` examples against:
//! every page `scootbg help` prints, one after another.

use super::Topic;

#[test]
fn help_text_matches_its_site_copy() {
    let text: String = [
        Topic::Main,
        Topic::Daemon,
        Topic::Set,
        Topic::Clear,
        Topic::Query,
        Topic::Version,
        Topic::Kill,
        Topic::ApplyConfig,
        Topic::CheckImage,
        Topic::SampleImage,
    ]
    .into_iter()
    .map(Topic::text)
    .collect();
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootbg.txt",
        &text,
    );
}
