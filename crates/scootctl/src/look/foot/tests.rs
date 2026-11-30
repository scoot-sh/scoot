//! The foot note after a swap, by what the user's config holds: nothing
//! (the session default applies), a foot.ini without the include, and one
//! with it.

use std::collections::BTreeMap;

use super::*;

fn afterglow() -> scoot_look::ResolvedLook {
    let text = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../looks/afterglow/look.toml"
    ))
    .expect("the shipped look");
    let raw = scoot_look::parse_look_toml(&text).expect("parses");
    let map = BTreeMap::from([("afterglow".to_string(), (raw, scoot_look::Origin::User))]);
    scoot_look::resolve(&map, "afterglow").expect("resolves")
}

#[test]
fn the_note_follows_what_the_users_foot_config_holds() {
    let look = afterglow();
    assert!(look.terminal.is_some(), "afterglow themes the terminal");
    let config = tempfile::tempdir().unwrap();
    let state = Path::new("/state");
    let note = |config: &Path| foot_notes(&look, state, Some(config)).join("\n");
    assert!(
        note(config.path()).contains("take the look's colors, font and padding"),
        "{}",
        note(config.path())
    );
    std::fs::create_dir_all(config.path().join("foot")).unwrap();
    std::fs::write(config.path().join("foot/foot.ini"), "[main]\nfont=Mine\n").unwrap();
    assert!(
        note(config.path()).contains("once foot.ini includes `/state/look/foot.ini`"),
        "{}",
        note(config.path())
    );
    std::fs::write(
        config.path().join("foot/foot.ini"),
        "[main]\ninclude=/state/look/foot.ini\n",
    )
    .unwrap();
    assert!(
        note(config.path()).contains("new terminals read the look's colors"),
        "{}",
        note(config.path())
    );
}
