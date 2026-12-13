//! `apply --wallpaper`: a look wearing another look's wallpaper, bound to
//! the recorded choice.

use std::path::Path;

use super::super::{WallpaperChoice, wallpaper_to_wear, wear_motion};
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
    worn_key(state, "color")
        .expect("a wallpaper color")
        .to_ascii_lowercase()
}

/// A key of the `[wallpaper]` section the compositor fragment carries,
/// unquoted (`None`: the section does not set it).
fn worn_key(state: &Path, key: &str) -> Option<String> {
    let record = record_of(state);
    let scoot = std::fs::read_to_string(Path::new(&record.rendered).join("scoot.toml"))
        .expect("scoot.toml");
    let section = scoot
        .split("[wallpaper]")
        .nth(1)
        .expect("a wallpaper section");
    let section = section.split("\n[").next().unwrap_or("");
    let prefix = format!("{key} = ");
    section
        .lines()
        .find_map(|line| line.trim().strip_prefix(prefix.as_str()))
        .map(|value| value.trim_matches('"').to_owned())
}

/// A shipped look's own resolved `[wallpaper]`.
fn shipped_wallpaper(name: &str) -> scoot_look::schema::Wallpaper {
    let path = format!(
        "{}/../../looks/{name}/look.toml",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read(&path).expect("the shipped look");
    let raw = scoot_look::parse_look_toml(&text).expect("parses");
    let map = std::collections::BTreeMap::from([(name.to_owned(), (raw, Origin::User))]);
    scoot_look::resolve(&map, name)
        .expect("resolves")
        .wallpaper
        .expect("a shipped look has a wallpaper")
}

/// `wearer` wearing `lender`'s shipped wallpaper.
fn shipped_worn(wearer: &str, lender: &str) -> scoot_look::schema::Wallpaper {
    let own = shipped_wallpaper(wearer);
    let mut unit = shipped_wallpaper(lender);
    wear_motion(&mut unit, Some(&own));
    unit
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

#[test]
fn linen_wearing_afterglow_keeps_its_motion_and_takes_the_pictures_subject() {
    let linen = shipped_wallpaper("linen");
    let afterglow = shipped_wallpaper("afterglow");
    // The premise: the two differ in every field the split decides.
    assert_ne!(linen.transition, afterglow.transition);
    assert_ne!(linen.duration_ms, afterglow.duration_ms);
    assert_ne!(linen.glow, afterglow.glow);
    assert!(afterglow.position.is_some() && linen.position.is_none());
    let worn = shipped_worn("linen", "afterglow");
    // Linen's motion: its curtain at its own 700 ms, with no glow, not
    // afterglow's 1100 ms gold bloom.
    assert_eq!(worn.transition, linen.transition);
    assert_eq!(worn.duration_ms, Some(700));
    assert_eq!(worn.feather, linen.feather);
    assert_eq!(worn.glow, None);
    // Afterglow's picture, and where its subject (the sun) sits.
    assert_eq!(worn.image, afterglow.image);
    assert_eq!(worn.fill, afterglow.fill);
    assert_eq!(worn.mode, afterglow.mode);
    assert_eq!(worn.sha256, afterglow.sha256);
    assert_eq!(worn.position, afterglow.position);
}

#[test]
fn afterglow_wearing_linen_keeps_its_bloom_and_glow_and_takes_no_position() {
    let afterglow = shipped_wallpaper("afterglow");
    let linen = shipped_wallpaper("linen");
    let worn = shipped_worn("afterglow", "linen");
    assert_eq!(worn.transition, afterglow.transition);
    assert_eq!(worn.duration_ms, Some(1100));
    assert_eq!(worn.feather, afterglow.feather);
    assert_eq!(worn.glow.as_deref(), afterglow.glow.as_deref());
    assert_eq!(worn.glow.as_deref(), Some("#f2b35c"));
    assert_eq!(worn.image, linen.image);
    assert_eq!(worn.fill, linen.fill);
    // Linen names no subject, so afterglow's bloom opens from linen's
    // brightest region (scootbg's default) rather than from afterglow's sun.
    assert_eq!(worn.position, None);
}

#[test]
fn a_wearer_that_does_not_animate_takes_no_tunable_from_the_lender() {
    let afterglow = shipped_wallpaper("afterglow");
    let still = |transition| {
        let mut own = shipped_wallpaper("linen");
        own.transition = transition;
        own.duration_ms = None;
        own
    };
    for own in [
        None,
        Some(still(None)),
        Some(still(Some(scoot_look::schema::WallpaperTransition::None))),
    ] {
        let mut unit = afterglow.clone();
        wear_motion(&mut unit, own.as_ref());
        assert!(
            matches!(
                unit.transition,
                None | Some(scoot_look::schema::WallpaperTransition::None)
            ),
            "{own:?}"
        );
        // scootbg refuses a tunable beside no transition.
        assert_eq!(unit.duration_ms, None, "{own:?}");
        assert_eq!(unit.position, None, "{own:?}");
        assert_eq!(unit.feather, None, "{own:?}");
        assert_eq!(unit.glow, None, "{own:?}");
        assert_eq!(unit.image, afterglow.image, "{own:?}");
    }
}

#[test]
fn the_rendered_fragment_splits_motion_and_subject_both_ways() {
    let fixture = wardrobe("motion");
    let sources = fixture._root.join("looks");
    let set = |name: &str, table: &str| {
        let path = sources.join(name).join("look.toml");
        let text = std::fs::read_to_string(&path).expect("a look.toml");
        std::fs::write(&path, text.replace("mode = \"fill\"\n", table)).expect("rewritten");
    };
    // look-a: a curtain, no subject, no glow. look-c: a feathered bloom
    // from its subject with a glow.
    set(
        "look-a",
        "mode = \"fill\"\ntransition = \"curtain\"\nduration-ms = 700\n",
    );
    set(
        "look-c",
        "mode = \"fill\"\ntransition = \"bloom\"\nduration-ms = 1200\n\
         position = \"0.7,0.3\"\nfeather = 40\nglow = \"#7da6ff\"\n",
    );
    let mut fixture = fixture;
    fixture.catalog = discover_ordered(&[(sources, Origin::User)]);
    assert_eq!(
        fixture.catalog.entries.len(),
        4,
        "{:?}",
        fixture.catalog.notes
    );
    let key = |key: &str| worn_key(&fixture.state, key);

    apply(
        &fixture,
        "look-a",
        WallpaperChoice::Look("look-c".to_owned()),
    )
    .expect("look-a wearing look-c's");
    assert_eq!(worn_color(&fixture.state), "#112233");
    assert_eq!(key("transition").as_deref(), Some("curtain"));
    assert_eq!(key("duration-ms").as_deref(), Some("700"));
    assert_eq!(key("feather"), None);
    assert_eq!(key("glow"), None);
    assert_eq!(key("position").as_deref(), Some("0.7,0.3"));

    apply(
        &fixture,
        "look-c",
        WallpaperChoice::Look("look-a".to_owned()),
    )
    .expect("look-c wearing look-a's");
    assert_eq!(worn_color(&fixture.state), "#2b3648");
    assert_eq!(key("transition").as_deref(), Some("bloom"));
    assert_eq!(key("duration-ms").as_deref(), Some("1200"));
    assert_eq!(key("feather").as_deref(), Some("40"));
    assert_eq!(key("glow").as_deref(), Some("#7da6ff"));
    assert_eq!(key("position"), None);

    // A wearer with no transition at all carries none of look-c's tunables.
    apply(
        &fixture,
        "look-b",
        WallpaperChoice::Look("look-c".to_owned()),
    )
    .expect("look-b wearing look-c's");
    assert_eq!(key("transition").as_deref(), Some("none"));
    for tunable in ["duration-ms", "position", "feather", "glow"] {
        assert_eq!(key(tunable), None, "{tunable}");
    }
}
