use super::*;

#[test]
fn every_retired_name_has_a_shipped_replacement_and_no_replacement_is_retired() {
    let shipped = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    for (old, new) in RETIRED {
        assert!(crate::grammar::is_name(old) && crate::grammar::is_name(new));
        assert!(
            shipped.join(new).join("look.toml").is_file(),
            "{old}'s replacement {new} is not a shipped look"
        );
        assert!(
            !shipped.join(old).exists(),
            "{old} is retired but still ships"
        );
        assert_eq!(replacement(new), None, "{new} is itself retired");
    }
}

#[test]
fn a_name_the_catalog_holds_is_never_renamed() {
    // A user's own look named like a retired one is theirs.
    assert_eq!(
        migrate("moonrise", |n| n == "moonrise" || n == "sumi"),
        None
    );
    assert_eq!(migrate("hearth", |n| n == "hearth"), None);
}

#[test]
fn a_missing_retired_name_follows_its_replacement_only_when_that_is_there() {
    assert_eq!(
        migrate("vinyl-sunset", |n| n == "frostline"),
        Some("frostline")
    );
    assert_eq!(migrate("ginger-night", |n| n == "hearth"), Some("hearth"));
    // Replacement missing too (a catalog without the shipped looks): no
    // rename, so the caller's unknown-look refusal names the given name.
    assert_eq!(migrate("vinyl-sunset", |_| false), None);
    // Never retired: never renamed.
    assert_eq!(migrate("not-a-look", |_| true), None);
    assert_eq!(migrate("", |_| false), None);
}

#[test]
fn the_note_names_both_looks() {
    let note = note("moonrise", "sumi");
    assert!(
        note.contains("`moonrise`") && note.contains("`sumi`"),
        "{note}"
    );
}
