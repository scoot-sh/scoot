//! The help text the docs site checks its `scoot` examples against: every
//! page `scoot help` prints, one after another.

use std::borrow::Cow;

use super::HelpPage;

#[test]
fn help_text_matches_its_site_copy() {
    let mut pages = vec![
        ("scoot", HelpPage::Main),
        ("scoot help", HelpPage::Config),
        ("scoot msg", HelpPage::Client),
        ("scoot look", HelpPage::Look),
    ];
    pages.extend(
        scootctl::help::Topic::names()
            .filter_map(scootctl::help::Topic::parse)
            .map(|topic| ("scoot msg", HelpPage::ClientTopic(topic))),
    );
    let text = scoot_look::site_export::render_pages(
        pages
            .iter()
            .map(|(command, page)| (*command, Cow::Owned(page.text()))),
    );
    scoot_look::site_export::pin(env!("CARGO_MANIFEST_DIR"), "site/cli-help/scoot.txt", &text);
}
