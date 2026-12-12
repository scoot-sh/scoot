//! The add-on looks under `addons/looks/`: looks that ship outside scoot's
//! own catalog because their wallpaper is not free (evergreen wears an
//! Unsplash License photo). Each must hold to the bar an installed look
//! meets, since that is how a non-Nix user adds one (`scoot look install`),
//! and none may be a shipped look.

use std::collections::BTreeMap;
use std::path::PathBuf;

use scoot_look::schema::Polarity;

use scoot_look::{
    Origin, RenderInputs, check_contrast, render_bar, render_greet, render_launch, render_notify,
    render_scoot, resolve,
};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn addon_dir(name: &str) -> PathBuf {
    repo().join("addons").join("looks").join(name)
}

fn resolved(name: &str) -> scoot_look::ResolvedLook {
    let path = addon_dir(name).join("look.toml");
    let bytes =
        std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let raw = scoot_look::parse_look_toml(&bytes)
        .unwrap_or_else(|errors| panic!("{name}/look.toml refuses to parse: {errors:?}"));
    assert!(raw.extends.is_none(), "{name}: an add-on look stands alone");
    if let Some(e) = scoot_look::check_name_matches_dir(&raw, name) {
        panic!("{name}: {e}");
    }
    let errors = scoot_look::validate_for_origin(&raw, Origin::Installed);
    assert!(
        errors.is_empty(),
        "{name}: installed origin adds {errors:?}"
    );
    assert!(
        scoot_look::validate_apps_allowlist(&raw.apps).is_empty(),
        "{name}: non-allowlisted [apps.*] key"
    );
    let map = BTreeMap::from([(name.to_string(), (raw, Origin::Installed))]);
    resolve(&map, name).unwrap_or_else(|e| panic!("{name}: does not resolve: {e}"))
}

fn ratio(look: &scoot_look::ResolvedLook, pair: &str) -> f64 {
    check_contrast(look, Origin::Installed)
        .pairs
        .iter()
        .find(|p| p.name == pair)
        .unwrap_or_else(|| panic!("no contrast pair {pair}"))
        .ratio
}

/// Relative luminance of a `#rrggbb` color (WCAG).
fn luminance(hex: &str) -> f64 {
    let channel = |i: usize| {
        let c = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).expect("hex color")) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

#[test]
fn evergreen_is_an_add_on_and_never_a_shipped_look() {
    assert!(addon_dir("evergreen").join("look.toml").is_file());
    assert!(
        !repo().join("looks").join("evergreen").exists(),
        "evergreen's photo is not free: it must stay out of looks/, the shipped catalog"
    );
}

#[test]
fn evergreen_validates_and_renders_as_an_installed_look() {
    let look = resolved("evergreen");
    let refusals = check_contrast(&look, Origin::Installed).refusals().len();
    assert_eq!(
        refusals, 0,
        "evergreen: an installed look refuses below its contrast bars"
    );
    let dir = addon_dir("evergreen");
    let inputs = RenderInputs {
        wallpaper_abs: Some(
            dir.join("wallpaper.webp")
                .to_str()
                .expect("UTF-8")
                .to_string(),
        ),
        ..RenderInputs::default()
    };
    for (what, out) in [
        ("scoot.toml", render_scoot(&look, &inputs)),
        ("bar.toml", render_bar(&look, &inputs)),
        ("launch.toml", render_launch(&look, &inputs)),
        ("notify.toml", render_notify(&look, &inputs)),
        ("greet.toml", render_greet(&look, &inputs)),
    ] {
        let text = out.unwrap_or_else(|e| panic!("evergreen: {what} does not render: {e}"));
        toml::from_str::<toml::Value>(&text)
            .unwrap_or_else(|e| panic!("evergreen: {what} reparse: {e}"));
    }
}

#[test]
fn evergreen_wears_its_photo_cropped_for_every_output_shape() {
    let look = resolved("evergreen");
    let wallpaper = look.wallpaper.as_ref().expect("evergreen has a wallpaper");
    assert_eq!(wallpaper.image.as_deref(), Some("wallpaper.webp"));
    for file in [
        "wallpaper.webp",
        "wallpaper.16x10.webp",
        "wallpaper.21x9.webp",
        "wallpaper.9x16.webp",
    ] {
        assert!(
            addon_dir("evergreen").join(file).is_file(),
            "missing {file}"
        );
    }
    assert!(
        look.credits.iter().any(|c| c.contains("Cristina Gottardi")),
        "evergreen credits its photographer"
    );
    assert!(
        look.license
            .as_deref()
            .is_some_and(|l| l.contains("Unsplash")),
        "evergreen's license names the photo's licence"
    );
}

#[test]
fn evergreen_is_dark_chrome_over_a_light_photo_with_high_contrast_text() {
    let look = resolved("evergreen");
    // Polarity describes the chrome, never the wallpaper.
    assert_eq!(look.polarity, Polarity::Dark);
    // Near-black chrome: the bar, windows and popups draw `background` and
    // `surface`.
    assert!(
        luminance(&look.palette.background) < 0.01,
        "background is near-black"
    );
    assert!(
        luminance(&look.palette.surface) < 0.015,
        "surface is near-black"
    );
    // The bold, legible one: text at 7:1 or better, on the chrome and on a
    // translucent terminal over the brightest wallpaper behind it.
    assert!(ratio(&look, "foreground/background") >= 7.0);
    assert!(ratio(&look, "accent-fg/accent") >= 7.0);
    assert!(ratio(&look, "foreground/terminal over any wallpaper") >= 7.0);
    // The ring reads against the near-black window it surrounds, and (drawn
    // at full strength) against the brightest snow beside it: #ebebeb, the
    // photo's brightest grey.
    assert!(ratio(&look, "ring/background") >= 3.0);
    let ring = luminance(&look.palette.focus);
    assert!(
        (luminance("#ebebeb") + 0.05) / (ring + 0.05) >= 3.0,
        "ring/brightest snow"
    );
}
