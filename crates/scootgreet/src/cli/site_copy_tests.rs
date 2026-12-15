//! The help text the docs site checks its `scootgreet` examples against.
//!
//! The pin is written out here rather than taken from
//! `scoot_look::site_export::pin`, which the other apps use: scootgreet's
//! audited dependency set (`scripts/check-scootgreet-unsafe`) stays
//! scoot-rt alone, tests included.

#[test]
fn help_text_matches_its_site_copy() {
    let path = "site/cli-help/scootgreet.txt";
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    if std::env::var_os("SCOOT_UPDATE_SITE").is_some_and(|value| value == "1") {
        std::fs::write(&full, super::HELP)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", full.display()));
        return;
    }
    let committed = std::fs::read_to_string(&full).unwrap_or_default();
    assert!(
        committed == super::HELP,
        "{path} is stale: refresh it with `SCOOT_UPDATE_SITE=1 cargo nextest run --workspace site_copy` and commit the change"
    );
}
