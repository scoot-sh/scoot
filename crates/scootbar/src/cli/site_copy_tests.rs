//! The help text the docs site checks its `scootbar` examples against:
//! the main, daemon and msg pages. Pinned for the default build only, the
//! one the site documents (a build without a module drops its text).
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

use super::Topic;

#[test]
fn help_text_matches_its_site_copy() {
    let text = scoot_look::site_export::render_pages([
        ("scootbar", Topic::Main.text()),
        ("scootbar daemon", Topic::Daemon.text()),
        ("scootbar msg", Topic::Msg.text()),
    ]);
    scoot_look::site_export::pin(
        env!("CARGO_MANIFEST_DIR"),
        "site/cli-help/scootbar.txt",
        &text,
    );
}
