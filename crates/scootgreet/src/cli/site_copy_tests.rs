//! The help text the docs site checks its `scootgreet` examples against:
//! the one command word it takes, checked against the real parser, then
//! its help page.
//!
//! This is `scoot_look::site_export::pin` and `render_commands` written
//! out by hand: scootgreet's audited dependency set
//! (`scripts/check-scootgreet-unsafe`) stays scoot-rt alone, tests
//! included. Keep the format and `SCOOT_UPDATE_SITE` in step with them.

use super::{Error, parse};

fn argv(words: &[&str]) -> Vec<String> {
    std::iter::once("scootgreet")
        .chain(words.iter().copied())
        .map(str::to_owned)
        .collect()
}

#[test]
fn login_is_its_one_command_word() {
    assert!(!matches!(
        parse(&argv(&["login"])),
        Err(Error::UnknownCommand)
    ));
    assert!(matches!(
        parse(&argv(&["zz-not-a-command"])),
        Err(Error::UnknownCommand)
    ));
}

#[test]
fn help_text_matches_its_site_copy() {
    let text = format!("@@ commands: scootgreet: login\n{}", super::HELP);
    let path = "site/cli-help/scootgreet.txt";
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    if std::env::var_os("SCOOT_UPDATE_SITE").is_some_and(|value| value == "1") {
        std::fs::write(&full, &text)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", full.display()));
        return;
    }
    let committed = std::fs::read_to_string(&full).unwrap_or_default();
    assert!(
        committed == text,
        "{path} is stale: refresh it with `SCOOT_UPDATE_SITE=1 cargo nextest run --workspace site_copy` and commit the change"
    );
}
