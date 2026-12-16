use super::*;

#[test]
fn the_fragments_text_side_picks_the_column() {
    for (text, side) in [
        ("text-side = \"left\"", Side::Left),
        ("text-side = \"right\"", Side::Right),
        ("text-side = \"center\"", Side::Center),
    ] {
        let (look, notes) = parse(text);
        assert_eq!(look.side, side, "{text}");
        assert!(notes.is_empty(), "{notes:?}");
    }
}

#[test]
fn no_text_side_keeps_the_left() {
    let (look, notes) = parse("radius = 12");
    assert_eq!(look.side, Side::Left);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(Look::default().side, Side::Left);
}

#[test]
fn a_refused_text_side_is_a_note_and_keeps_the_left() {
    for text in [
        "text-side = \"top\"",
        "text-side = \"\"",
        "text-side = 1",
        "text-side = \"Right\"",
    ] {
        let (look, notes) = parse(text);
        assert_eq!(look.side, Side::Left, "{text}");
        assert_eq!(notes.len(), 1, "{text}: {notes:?}");
        assert!(notes[0].contains("text-side"), "{notes:?}");
    }
}

#[test]
fn the_fragments_display_font_names_the_clocks_family() {
    let (look, notes) = parse("display-font = \"Inter Display\"");
    assert_eq!(look.display_family, "Inter Display");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(Look::default().display_family, "");
}

#[test]
fn a_refused_display_font_is_a_note_and_keeps_the_text_family() {
    for text in [
        "display-font = \"\"",
        "display-font = \"../../etc/passwd\"",
        "display-font = \"a\\nb\"",
        "display-font = 3",
    ] {
        let (look, notes) = parse(text);
        assert_eq!(look.display_family, "", "{text}");
        assert_eq!(notes.len(), 1, "{text}: {notes:?}");
    }
}

#[test]
fn the_side_and_the_clock_family_are_not_greeter_overrides() {
    // They are the tool's keys, so the greeter's allowlist does not
    // hold them: an `[apps.scootgreet]` table cannot set them.
    for key in ["text-side", "display-font", "motion", "motion-bounce"] {
        assert!(!scoot_look::allowlist::allows("scootgreet", key), "{key}");
    }
}

#[test]
fn the_fragments_motion_sets_the_fields_curve_and_bounce() {
    for (text, curve, bounce) in [
        (
            "motion = \"spring\"\nmotion-bounce = 0.15",
            Curve::Spring,
            0.15,
        ),
        ("motion = \"spring\"", Curve::Spring, DEFAULT_BOUNCE),
        ("motion = \"ease-out\"", Curve::EaseOut, DEFAULT_BOUNCE),
        ("motion = \"none\"\nmotion-bounce = 1", Curve::None, 1.0),
        ("motion-bounce = 0", Curve::None, 0.0),
    ] {
        let (look, notes) = parse(text);
        assert_eq!((look.motion, look.bounce), (curve, bounce), "{text}");
        assert!(notes.is_empty(), "{text}: {notes:?}");
        assert_eq!(look.reduced_motion(), curve == Curve::None, "{text}");
    }
}

#[test]
fn a_fragment_without_motion_is_reduced_motion_but_no_fragment_is_afterglow() {
    let (look, notes) = parse("radius = 12");
    assert!(notes.is_empty(), "{notes:?}");
    assert!(look.reduced_motion());
    // No look state at all: afterglow's spring.
    let default = Look::default();
    assert_eq!((default.motion, default.bounce), (Curve::Spring, 0.15));
    assert!(!default.reduced_motion());
}

#[test]
fn a_refused_motion_is_a_note_and_stays_still() {
    for text in [
        "motion = \"wobble\"",
        "motion = 1",
        "motion = \"Spring\"",
        "motion = \"spring\"\nmotion-bounce = 1.5",
        "motion = \"spring\"\nmotion-bounce = \"0.5\"",
        "motion = \"spring\"\nmotion-bounce = nan",
    ] {
        let (look, notes) = parse(text);
        assert_eq!(notes.len(), 1, "{text}: {notes:?}");
        assert!(notes[0].contains("motion"), "{notes:?}");
        assert_eq!(look.bounce, DEFAULT_BOUNCE, "{text}");
        if !text.contains("bounce") {
            assert!(look.reduced_motion(), "{text}");
        }
    }
}

#[test]
fn high_contrast_is_black_and_white_and_still() {
    let black = rgb(0, 0, 0);
    let white = rgb(0xff, 0xff, 0xff);
    let dark = Look::default().contrasted();
    assert_eq!((dark.background, dark.foreground), (black, white));
    assert_eq!((dark.dim, dark.accent_fg), (white, black));
    assert!(dark.high_contrast && dark.reduced_motion());
    let (light, _) = parse("[colors]\nbackground = \"#ffffff\"\nforeground = \"#222222\"");
    let light = light.contrasted();
    assert_eq!((light.background, light.foreground), (white, black));
    assert_eq!(light.radius, Look::default().radius, "shapes stay");
}

#[test]
fn an_overlay_changes_only_its_own_keys() {
    let (base, _) = parse("motion = \"spring\"\n[colors]\naccent = \"#102030\"");
    let mut look = base.clone();
    let mut notes = Vec::new();
    let table = "[colors]\nforeground = \"#eeeeee\"\naccent = \"nonsense\""
        .parse()
        .unwrap();
    overlay(&mut look, &table, &mut notes);
    assert_eq!(look.foreground, rgb(0xee, 0xee, 0xee));
    assert_eq!(
        look.accent, base.accent,
        "a refused key keeps what was there"
    );
    assert_eq!(
        look.motion,
        Curve::Spring,
        "an absent key keeps what was there"
    );
    assert_eq!(notes.len(), 1, "{notes:?}");
}
