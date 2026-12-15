//! The help text the docs site checks its `scoot` examples against: every
//! page `scoot help` prints, one after another.

use super::HelpPage;

#[test]
fn help_text_matches_its_site_copy() {
    let mut pages = vec![
        HelpPage::Main,
        HelpPage::Config,
        HelpPage::Client,
        HelpPage::Look,
    ];
    pages.extend(
        scootctl::help::Topic::names()
            .filter_map(scootctl::help::Topic::parse)
            .map(HelpPage::ClientTopic),
    );
    let text: String = pages.iter().map(HelpPage::text).collect();
    scoot_look::site_export::pin(env!("CARGO_MANIFEST_DIR"), "site/cli-help/scoot.txt", &text);
}
