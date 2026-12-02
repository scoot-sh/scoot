//! The user layer's tests: precedence per key, bad values, the table
//! boundaries, and the defaults staying byte-identical.

use std::path::PathBuf;

use super::*;
use crate::look::{CardMark, CardMotion, CardShape, FillStyle, ShadowStyle, parse};
use scootui::motion::Curve;

fn path() -> PathBuf {
    PathBuf::from("/x/notify.toml")
}

/// The look a layer text resolves to, then the user tables of `file`
/// over it, plus the notes the user layer added.
fn resolve(layer: &str, file: &str) -> (Look, Vec<String>) {
    let (mut look, layer_notes) = parse(layer);
    assert!(layer_notes.is_empty(), "{layer_notes:?}");
    let config = crate::config::parse(file.as_bytes()).expect("the file parses");
    let mut notes = Vec::new();
    apply_user(&mut look, &config, &path(), &mut notes);
    (look, notes)
}

const LAYER: &str = "shadow = \"soft\"\nfill = \"gradient\"\nmotion = \"ease-out\"\n\
    motion-duration-ms = 300\nmotion-bounce = 0.2\n\
    [card]\nenter = \"drop\"\nexit = \"scale\"\nmark = \"dot\"\nshape = \"pill\"\n\
    app-accent = true\n[title]\nweight = 700\nspacing = 3\n";

#[test]
fn nothing_set_leaves_the_look_byte_identical() {
    let (layered, _) = parse(LAYER);
    let (look, notes) = resolve(LAYER, "");
    assert_eq!(look, layered);
    assert!(notes.is_empty());
    let (look, notes) = resolve("", "width_px = 300\n");
    assert_eq!(look, Look::default());
    assert!(notes.is_empty());
}

#[test]
fn a_user_key_wins_and_every_other_key_stays_the_looks() {
    let (layered, _) = parse(LAYER);
    let (look, notes) = resolve(LAYER, "[effects]\nmotion = \"spring\"\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.motion.curve, Curve::Spring);
    // Only `motion` moved.
    let mut expected = layered;
    expected.motion.curve = Curve::Spring;
    assert_eq!(look, expected);
}

#[test]
fn each_user_key_wins_over_the_look_and_over_the_built_in() {
    let file = "[effects]\nshadow = \"glow\"\nfill = \"solid\"\nmotion = \"spring\"\n\
        motion-duration-ms = 120\nmotion-bounce = 0.5\n\
        [card]\nenter = \"fade\"\nexit = \"slide\"\nmark = \"badge\"\nshape = \"rounded\"\n\
        app-accent = false\n[title]\nweight = 300\nspacing = -1\n";
    for layer in [LAYER, ""] {
        let (look, notes) = resolve(layer, file);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(look.shadow, ShadowStyle::Glow);
        assert_eq!(look.fill, FillStyle::Solid);
        assert_eq!(look.motion.curve, Curve::Spring);
        assert_eq!(look.motion.duration_ms, 120);
        assert_eq!(look.motion.bounce, 0.5);
        assert_eq!(look.motion.enter, CardMotion::Fade);
        assert_eq!(look.motion.exit, CardMotion::Slide);
        assert_eq!(look.mark, CardMark::Badge);
        assert_eq!(look.shape, CardShape::Rounded);
        assert!(!look.app_accent);
        assert_eq!(look.title_weight, 300);
        assert_eq!(look.title_spacing, -1);
    }
}

#[test]
fn a_bad_value_is_a_note_and_the_look_keeps_its_value() {
    let (look, notes) = resolve(
        LAYER,
        "[effects]\nshadow = \"bogus\"\nmotion-duration-ms = 5000\nmotion-bounce = 7.0\n\
         [card]\nmark = 3\napp-accent = \"yes\"\n[title]\nweight = 50\nspacing = 99\n",
    );
    let (layered, _) = parse(LAYER);
    assert_eq!(look, layered, "every refused key keeps the look's value");
    assert_eq!(notes.len(), 7, "{notes:?}");
    for note in &notes {
        assert!(note.starts_with("/x/notify.toml: "), "{note}");
    }
    assert!(notes.iter().any(|note| note.contains("`shadow` refused")));
    assert!(
        notes
            .iter()
            .any(|note| note.contains("`card.mark` refused"))
    );
    assert!(
        notes
            .iter()
            .any(|note| note.contains("`title.spacing` refused"))
    );
}

#[test]
fn one_bad_key_does_not_stop_its_neighbours() {
    let (look, notes) = resolve("", "[effects]\nshadow = \"bogus\"\nmotion = \"spring\"\n");
    assert_eq!(notes.len(), 1);
    assert_eq!(look.shadow, ShadowStyle::None);
    assert_eq!(look.motion.curve, Curve::Spring);
}

#[test]
fn the_tables_reach_only_the_effect_tokens() {
    for file in [
        "[effects]\nfont-size = 40\n",
        "[effects]\nopacity = 0.5\n",
        "[effects]\nradius = 4\n",
        "[effects]\n\"card.mark\" = \"dot\"\n",
        "[effects]\nenter = \"drop\"\n",
        "[card]\nweight = 700\n",
        "[card]\nmark2 = \"dot\"\n",
        "[title]\nmark = \"dot\"\n",
    ] {
        let error = crate::config::parse(file.as_bytes()).expect_err(file);
        assert!(error.starts_with("config refused: ["), "{file}: {error}");
    }
    // The look's colors and icons are not user tables.
    for file in [
        "[colors]\nsurface = \"#000000\"\n",
        "[icons]\ntheme = \"X\"\n",
    ] {
        assert!(crate::config::parse(file.as_bytes()).is_err(), "{file}");
    }
    // Tables of the wrong shape are refused at the parse, not panicked on.
    for file in ["effects = 3\n", "card = \"dot\"\n", "title = [1]\n"] {
        assert!(crate::config::parse(file.as_bytes()).is_err(), "{file}");
    }
}

#[test]
fn a_hand_built_config_with_a_stray_key_is_noted_not_applied() {
    let mut config = crate::config::Config::default();
    config
        .effects
        .insert(String::from("font-size"), toml::Value::Integer(40));
    let mut look = Look::default();
    let mut notes = Vec::new();
    apply_user(&mut look, &config, &path(), &mut notes);
    assert_eq!(look, Look::default());
    assert_eq!(notes.len(), 1);
}

#[test]
fn the_frosted_backdrop_is_the_look_s_and_the_user_s_effects_win() {
    let layer = "backdrop = \"frosted\"\nbackdrop-tint = 0.8\nbackdrop-blur = 30\n";
    let (look, notes) = resolve(layer, "");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        look.frost,
        scootui::frost::Settings {
            frosted: true,
            tint: 204,
            blur: 30,
        }
    );
    // Off entirely from the user's own file, and a stronger tint.
    let (look, notes) = resolve(layer, "[effects]\nbackdrop = \"none\"\nbackdrop-tint = 1\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert!(!look.frost.frosted);
    assert_eq!(look.frost.tint, 255);
    assert_eq!(look.frost.blur, 30, "the look's blur stays");
    // On from the user's file over a look that never set it.
    let (look, _) = resolve(
        "",
        "[effects]\nbackdrop = \"frosted\"\nbackdrop-blur = 12\n",
    );
    assert!(look.frost.frosted);
    assert_eq!(look.frost.blur, 12);
    assert_eq!(
        look.frost.tint,
        scootui::surface::FROSTED.tint,
        "the shared default"
    );
    // A bad value is a note; the look's value stands.
    let (look, notes) = resolve(layer, "[effects]\nbackdrop = \"glass\"\n");
    assert!(look.frost.frosted);
    assert_eq!(notes.len(), 1, "{notes:?}");
}

#[test]
fn without_a_look_the_cards_stay_flat() {
    assert!(!Look::default().frost.frosted);
}

/// A look's palette, frosted at `tint` (0 to 1), with the user layer
/// applied (which settles the quiet ink last).
fn frosted(foreground: &str, dim: &str, surface: &str, tint: f64) -> Look {
    let layer = format!(
        "backdrop = \"frosted\"\nbackdrop-tint = {tint}\n[colors]\nforeground = \"{foreground}\"\n\
         dim = \"{dim}\"\nsurface = \"{surface}\"\n"
    );
    resolve(&layer, "").0
}

#[test]
fn a_frosted_look_s_quiet_ink_reads_over_the_worst_wallpaper() {
    use scootui::color::Color;
    // Afterglow and Linen as shipped: dim moves toward the foreground by
    // the least that reads 4.5:1 on the fill over white (dark look) or
    // black (light look). The design lab pins the same two colors
    // (lab/tests/surface.test.ts).
    let afterglow = frosted("#f1efea", "#8e918d", "#1b1d1c", 0.82);
    assert_eq!(afterglow.theme.dim, Color::parse("#c6c6c1").unwrap());
    let linen = frosted("#1d2433", "#676b73", "#fffdf8", 0.86);
    assert_eq!(linen.theme.dim, Color::parse("#525660").unwrap());
    for look in [&afterglow, &linen] {
        let worst = look.frost_worst_fill();
        assert!(look.theme.dim.contrast_ratio(worst) >= 4.5);
        assert!(look.theme.foreground.contrast_ratio(worst) >= 4.5);
    }
    // A dim that already reads stays; an unfrosted look is untouched.
    let strong = frosted("#ffffff", "#e0e0e0", "#000000", 0.82);
    assert_eq!(strong.theme.dim, Color::parse("#e0e0e0").unwrap());
    let (plain, _) = resolve("[colors]\ndim = \"#8e918d\"\nsurface = \"#1b1d1c\"\n", "");
    assert_eq!(plain.theme.dim, Color::parse("#8e918d").unwrap());
    // Settling twice is settling once.
    let mut again = afterglow.clone();
    again.settle_frost();
    assert_eq!(again, afterglow);
}
