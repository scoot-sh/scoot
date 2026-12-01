//! `apply --wallpaper`: a look wearing another look's wallpaper, bound to
//! the recorded choice.

use std::path::Path;

use super::super::{WallpaperChoice, wallpaper_to_wear};
use super::{
    FakeChecks, FakeCompositor, FakeDconf, Fixture, ScriptedLeaves, fixture, options, record_of,
    write_look,
};
use crate::look::apply::{ApplyFailure, ApplyReport, apply_with_live};
use scoot_look::Origin;
use scoot_look::catalog::discover_ordered;

/// The fixture plus `look-c`, whose color wallpaper (`#112233`) differs
/// from the other two (`#2B3648`), and `bare`, which names no wallpaper.
fn wardrobe(tag: &str) -> Fixture {
    let mut fixture = fixture(tag);
    let sources = fixture._root.join("looks");
    write_look(&sources, "look-c", "");
    let c = sources.join("look-c").join("look.toml");
    let text = std::fs::read_to_string(&c).expect("look-c");
    std::fs::write(
        &c,
        text.replace("color = \"#2B3648\"", "color = \"#112233\""),
    )
    .expect("look-c's own color");
    let bare = write_look(&sources, "bare", "");
    let text = std::fs::read_to_string(bare.join("look.toml")).expect("bare");
    let cut = text.find("[wallpaper]").expect("a wallpaper table");
    std::fs::write(bare.join("look.toml"), &text[..cut]).expect("bare has none");
    fixture.catalog = discover_ordered(&[(sources, Origin::User)]);
    assert_eq!(
        fixture.catalog.entries.len(),
        4,
        "{:?}",
        fixture.catalog.notes
    );
    fixture
}

fn apply(
    fixture: &Fixture,
    name: &str,
    wallpaper: WallpaperChoice,
) -> Result<ApplyReport, ApplyFailure> {
    // The font files once per fixture: rewriting them would move their
    // mtimes, which ride the cache key.
    let fonts = fixture._root.join("fonts");
    let checks = if fonts.is_dir() {
        FakeChecks {
            font_dir: Some(fonts.clone()),
            font_refuse: None,
            bar_refuse: None,
            foot_refuse: None,
            foot_version: None,
            old_foot: false,
            popup_only: false,
            minimal_bar: false,
            bar_seen: Default::default(),
            foot_seen: Default::default(),
        }
    } else {
        std::fs::create_dir_all(&fonts).expect("a fonts dir");
        FakeChecks::with_fonts(&fonts)
    };
    let mut compositor = FakeCompositor::not_running();
    let mut options = options();
    options.wallpaper = wallpaper;
    apply_with_live(
        name,
        &options,
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
}

/// The `[wallpaper]` color the compositor fragment carries.
fn worn_color(state: &Path) -> String {
    let record = record_of(state);
    let scoot = std::fs::read_to_string(Path::new(&record.rendered).join("scoot.toml"))
        .expect("scoot.toml");
    let section = scoot
        .split("[wallpaper]")
        .nth(1)
        .expect("a wallpaper section");
    section
        .lines()
        .find_map(|line| line.trim().strip_prefix("color = "))
        .expect("a wallpaper color")
        .trim_matches('"')
        .to_ascii_lowercase()
}

#[test]
fn a_look_wears_another_looks_wallpaper_and_keeps_it_on_reapply() {
    let fixture = wardrobe("wear");
    let own = apply(&fixture, "look-a", WallpaperChoice::Keep).expect("own");
    assert_eq!(own.wallpaper, None);
    assert_eq!(worn_color(&fixture.state), "#2b3648");
    let worn = apply(
        &fixture,
        "look-a",
        WallpaperChoice::Look("look-c".to_owned()),
    )
    .expect("wearing look-c's");
    assert_eq!(worn.wallpaper.as_deref(), Some("look-c"));
    assert_eq!(
        record_of(&fixture.state).wallpaper.as_deref(),
        Some("look-c")
    );
    assert_eq!(worn_color(&fixture.state), "#112233");
    assert_ne!(
        worn.rendered, own.rendered,
        "the two renders never share a directory"
    );
    // The look's own tokens stay: only the picture changes.
    let scoot =
        std::fs::read_to_string(Path::new(&worn.rendered).join("scoot.toml")).expect("scoot.toml");
    let theirs =
        std::fs::read_to_string(Path::new(&own.rendered).join("scoot.toml")).expect("scoot.toml");
    let before_wallpaper = |text: &str| text.split("[wallpaper]").next().unwrap_or("").to_owned();
    assert_eq!(before_wallpaper(&scoot), before_wallpaper(&theirs));
    // Re-applying the recorded look keeps what it wears.
    let again = apply(&fixture, "look-a", WallpaperChoice::Keep).expect("again");
    assert_eq!(again.wallpaper.as_deref(), Some("look-c"));
    assert_eq!(again.rendered, worn.rendered, "the worn render is reused");
    // Another look starts on its own.
    let other = apply(&fixture, "look-b", WallpaperChoice::Keep).expect("look-b");
    assert_eq!(other.wallpaper, None);
    assert_eq!(record_of(&fixture.state).wallpaper, None);
    assert_eq!(worn_color(&fixture.state), "#2b3648");
}

#[test]
fn own_and_naming_the_look_itself_go_back_to_its_own() {
    let fixture = wardrobe("own");
    apply(
        &fixture,
        "look-a",
        WallpaperChoice::Look("look-c".to_owned()),
    )
    .expect("worn");
    let own = apply(&fixture, "look-a", WallpaperChoice::Own).expect("own");
    assert_eq!(own.wallpaper, None);
    assert_eq!(worn_color(&fixture.state), "#2b3648");
    apply(
        &fixture,
        "look-a",
        WallpaperChoice::Look("look-c".to_owned()),
    )
    .expect("worn");
    let itself = apply(
        &fixture,
        "look-a",
        WallpaperChoice::Look("look-a".to_owned()),
    )
    .expect("itself");
    assert_eq!(itself.wallpaper, None);
    assert_eq!(record_of(&fixture.state).wallpaper, None);
}

#[test]
fn an_unknown_or_bare_wallpaper_look_refuses_and_touches_nothing() {
    let fixture = wardrobe("refuse");
    apply(&fixture, "look-a", WallpaperChoice::Keep).expect("own");
    let before = record_of(&fixture.state);
    for from in ["no-such-look", "bare", "BAD NAME"] {
        let failure =
            apply(&fixture, "look-b", WallpaperChoice::Look(from.to_owned())).expect_err("refused");
        assert!(
            failure.message.contains("--wallpaper") || failure.message.contains("look name"),
            "{from}: {}",
            failure.message
        );
        let after = record_of(&fixture.state);
        assert_eq!(after.name, before.name, "{from}");
        assert_eq!(after.generation, before.generation, "{from}");
        assert_eq!(after.rendered, before.rendered, "{from}");
    }
}

#[test]
fn the_choice_to_wear_follows_the_recorded_look_only() {
    let record = scoot_look::state::Record {
        name: "look-a".to_owned(),
        rendered: "/x".to_owned(),
        generation: 1,
        chosen_by: None,
        declared_default: None,
        toolkit: None,
        dconf_wrote: Default::default(),
        dconf_orig: Default::default(),
        dconf_adopted: Default::default(),
        wallpaper: Some("look-c".to_owned()),
    };
    let keep = WallpaperChoice::Keep;
    assert_eq!(
        wallpaper_to_wear("look-a", &keep, Some(&record)).as_deref(),
        Some("look-c")
    );
    assert_eq!(wallpaper_to_wear("look-b", &keep, Some(&record)), None);
    assert_eq!(wallpaper_to_wear("look-a", &keep, None), None);
    assert_eq!(
        wallpaper_to_wear("look-a", &WallpaperChoice::Own, Some(&record)),
        None
    );
    let named = WallpaperChoice::Look("look-b".to_owned());
    assert_eq!(
        wallpaper_to_wear("look-c", &named, None).as_deref(),
        Some("look-b")
    );
    let itself = WallpaperChoice::Look("look-c".to_owned());
    assert_eq!(wallpaper_to_wear("look-c", &itself, None), None);
    // A record naming the look's own wallpaper is its own.
    let mut own = record.clone();
    own.wallpaper = Some("look-a".to_owned());
    assert_eq!(wallpaper_to_wear("look-a", &keep, Some(&own)), None);
}
