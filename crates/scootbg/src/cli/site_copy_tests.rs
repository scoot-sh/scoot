//! The help text the docs site checks its `scootbg` examples against:
//! every page `scootbg help` prints, each under its command.

use super::Topic;

#[test]
fn help_text_matches_its_site_copy() {
    let text = scoot_look::site_export::render_pages(
        [
            ("scootbg", Topic::Main),
            ("scootbg daemon", Topic::Daemon),
            ("scootbg set", Topic::Set),
            ("scootbg clear", Topic::Clear),
            ("scootbg query", Topic::Query),
            ("scootbg version", Topic::Version),
            ("scootbg kill", Topic::Kill),
            ("scootbg apply-config", Topic::ApplyConfig),
            ("scootbg check-image", Topic::CheckImage),
            ("scootbg sample-image", Topic::SampleImage),
        ]
        .into_iter()
        .map(|(command, topic)| (command, topic.text())),
    );
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootbg.txt",
        &text,
    );
}
