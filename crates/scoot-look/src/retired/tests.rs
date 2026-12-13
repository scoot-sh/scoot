use super::*;

/// The looks whose wallpapers agents generated, deleted from the catalog.
const GENERATED: &[&str] = &[
    "frostline",
    "graphite",
    "hearth",
    "matte-ink",
    "nocturne",
    "sumi",
];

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
fn every_look_with_a_generated_wallpaper_is_retired_to_the_default_look() {
    for name in GENERATED {
        assert_eq!(replacement(name), Some("afterglow"), "{name}");
    }
}

#[test]
fn a_name_retired_earlier_goes_straight_to_a_shipped_look() {
    // Their first replacements were generated looks, deleted since: each
    // now goes to the default look in one hop.
    for name in ["ginger-night", "moonrise", "vinyl-sunset"] {
        assert_eq!(replacement(name), Some("afterglow"), "{name}");
    }
    assert_eq!(replacement("music-desk"), Some("linen"));
}

#[test]
fn a_name_the_catalog_holds_is_never_renamed() {
    // A user's own look named like a retired one is theirs.
    assert_eq!(
        migrate("hearth", |n| n == "hearth" || n == "afterglow"),
        None
    );
    assert_eq!(migrate("moonrise", |n| n == "moonrise"), None);
}

#[test]
fn a_missing_retired_name_follows_its_replacement_only_when_that_is_there() {
    assert_eq!(migrate("hearth", |n| n == "afterglow"), Some("afterglow"));
    assert_eq!(
        migrate("vinyl-sunset", |n| n == "afterglow"),
        Some("afterglow")
    );
    // Replacement missing too (a catalog without the shipped looks): no
    // rename, so the caller's unknown-look refusal names the given name.
    assert_eq!(migrate("sumi", |_| false), None);
    assert_eq!(migrate("not-a-look", |_| true), None);
    assert_eq!(migrate("", |_| false), None);
}

#[test]
fn the_note_names_both_looks() {
    let note = note("hearth", "afterglow");
    assert!(
        note.contains("`hearth`") && note.contains("`afterglow`"),
        "{note}"
    );
}

#[test]
fn the_nix_modules_carry_the_same_retired_table() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nix/lib/look-shipped.nix");
    let nix = std::fs::read_to_string(&path).expect("nix/lib/look-shipped.nix");
    let start = nix.find("retired = {").expect("a `retired = {` table");
    let body = &nix[start..];
    let body = &body[..body.find("};").expect("the table closes")];
    let mut pairs: Vec<(String, String)> = body
        .lines()
        .filter_map(|line| {
            let (old, new) = line.trim().strip_suffix(';')?.split_once(" = ")?;
            Some((
                old.trim_matches('"').to_owned(),
                new.trim_matches('"').to_owned(),
            ))
        })
        .collect();
    pairs.sort();
    let mut rust: Vec<(String, String)> = RETIRED
        .iter()
        .map(|(old, new)| ((*old).to_owned(), (*new).to_owned()))
        .collect();
    rust.sort();
    assert_eq!(pairs, rust, "retired.rs and look-shipped.nix disagree");
}
