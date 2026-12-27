//! Tests for the schema: the moonrise-shaped minimal look parses, and
//! every refusal is named.

use super::*;

const MINIMAL: &str = r##"
schema = 1
name = "moonrise"
title = "Moonrise"
description = "Slate navy."
polarity = "dark"

[palette]
background = "#2B3648"
foreground = "#F6EEDC"
dim = "#9C8B95"
accent = "#FFA45C"
urgent = "#E87F6A"

[fonts]
ui = "DroidSansM Nerd Font Propo"
sans = "DejaVu Sans"
mono = "FiraCode Nerd Font"
size = 10

[shape]
radius = 14
ring-width = 2

[cursor]
theme = "Mocu"
size = 24
accent = "#FF9A49"

[wallpaper]
image = "wallpaper.png"
mode = "fill"
"##;

pub fn minimal_toml() -> String {
    MINIMAL.to_string()
}

#[test]
fn minimal_look_parses() {
    let raw = parse_look_toml(MINIMAL.as_bytes()).expect("minimal look parses");
    assert_eq!(raw.name, "moonrise");
    assert_eq!(raw.palette.background.as_deref(), Some("#2B3648"));
}

#[test]
fn oversized_file_refused() {
    let big = vec![b'#'; MAX_FILE_BYTES + 1];
    let err = parse_look_toml(&big).expect_err("oversized file parses");
    assert!(err.iter().any(|e| e.field == "look.toml"));
}

#[test]
fn file_cap_is_64kib() {
    assert_eq!(MAX_FILE_BYTES, 64 * 1024);
}

#[test]
fn malformed_toml_refused() {
    let err = parse_look_toml(b"schema = ").expect_err("malformed TOML parses");
    assert_eq!(err[0].field, "look.toml");
}

#[test]
fn unknown_schema_refused() {
    let text = MINIMAL.replacen("schema = 1", "schema = 2", 1);
    let err = parse_look_toml(text.as_bytes()).expect_err("schema 2 parses");
    assert!(err.iter().any(|e| e.field == "schema"));
}

#[test]
fn unknown_top_level_key_refused() {
    let text = MINIMAL.replacen("polarity = ", "gap = 8\npolarity = ", 1);
    assert!(parse_look_toml(text.as_bytes()).is_err());
}

#[test]
fn no_gap_in_v1() {
    // `gap` is layout, not presentation (D7): it must not parse as a look key.
    let text = MINIMAL.replacen("[shape]", "[shape]\ngap = 8", 1);
    assert!(parse_look_toml(text.as_bytes()).is_err());
}

#[test]
fn ring_tint_is_a_fraction() {
    let with = |tint: &str| MINIMAL.replacen("[shape]", &format!("[shape]\nring-tint = {tint}"), 1);
    for ok in ["0.0", "0.25", "1.0"] {
        assert!(parse_look_toml(with(ok).as_bytes()).is_ok(), "{ok}");
    }
    for bad in ["1.5", "-0.1", "nan", "inf"] {
        let err = parse_look_toml(with(bad).as_bytes()).expect_err(bad);
        assert!(
            err.iter().any(|e| e.field == "shape.ring-tint"),
            "{bad}: {err:?}"
        );
    }
}

#[test]
fn ring_glow_is_a_fraction() {
    let with = |glow: &str| MINIMAL.replacen("[shape]", &format!("[shape]\nring-glow = {glow}"), 1);
    for ok in ["0.0", "0.35", "1.0"] {
        assert!(parse_look_toml(with(ok).as_bytes()).is_ok(), "{ok}");
    }
    for bad in ["1.5", "-0.1", "nan", "inf"] {
        let err = parse_look_toml(with(bad).as_bytes()).expect_err(bad);
        assert!(
            err.iter().any(|e| e.field == "shape.ring-glow"),
            "{bad}: {err:?}"
        );
    }
}

#[test]
fn bad_colors_refused() {
    let text = MINIMAL.replacen("#2B3648", "blue", 1);
    let err = parse_look_toml(text.as_bytes()).expect_err("named color parses");
    assert!(err.iter().any(|e| e.field == "palette.background"));
}

#[test]
fn terminal_needs_sixteen() {
    let text = MINIMAL.replacen(
        "[cursor]",
        "[terminal]\ncolors = [\"#000000\"]\n[cursor]",
        1,
    );
    let err = parse_look_toml(text.as_bytes()).expect_err("one terminal color parses");
    assert!(err.iter().any(|e| e.field == "terminal.colors"));
}

#[test]
fn wallpaper_image_and_color_are_exclusive() {
    let text = MINIMAL.replacen(
        "image = \"wallpaper.png\"",
        "image = \"wallpaper.png\"\ncolor = \"#2B3648\"",
        1,
    );
    let err = parse_look_toml(text.as_bytes()).expect_err("image+color parses");
    assert!(err.iter().any(|e| e.field == "wallpaper"));
}

#[test]
fn url_wallpaper_needs_pin() {
    let text = MINIMAL.replacen(
        "image = \"wallpaper.png\"",
        "image = \"https://example.com/w.png\"",
        1,
    );
    let err = parse_look_toml(text.as_bytes()).expect_err("unpinned URL parses");
    assert!(err.iter().any(|e| e.field == "wallpaper.sha256"));
}

#[test]
fn nested_carrier_paths_check_basename() {
    // The suffix check runs on the basename, so a nested legal path passes and
    // a nested illegal suffix refuses.
    let ok = MINIMAL.replacen(
        "[cursor]",
        "[fonts.files]\nui = \"fonts/DroidSansM-Regular.otf\"\n[cursor]",
        1,
    );
    assert!(parse_look_toml(ok.as_bytes()).is_ok());
    let bad = MINIMAL.replacen(
        "[cursor]",
        "[fonts.files]\nui = \"fonts/evil.so\"\n[cursor]",
        1,
    );
    assert!(parse_look_toml(bad.as_bytes()).is_err());
}

#[test]
fn preview_is_preview_png_and_bundled_fonts_need_a_license() {
    // The design fixes `preview` as `preview.png` and demands a license for
    // bundled fonts.
    let bad = MINIMAL.replacen("[palette]", "preview = \"other.png\"\n[palette]", 1);
    let err = parse_look_toml(bad.as_bytes()).expect_err("free-form preview parses");
    assert!(err.iter().any(|e| e.field == "preview"), "{err:?}");
    let ok = MINIMAL.replacen("[palette]", "preview = \"preview.png\"\n[palette]", 1);
    assert!(parse_look_toml(ok.as_bytes()).is_ok());

    let fonts = MINIMAL.replacen(
        "[cursor]",
        "[fonts.files]\nui = \"fonts/DroidSansM-Regular.otf\"\n[cursor]",
        1,
    );
    let raw = parse_look_toml(fonts.as_bytes()).expect("bundled fonts parse");
    for origin in [
        Origin::User,
        Origin::Declared,
        Origin::Shipped,
        Origin::Installed,
    ] {
        assert!(
            validate_for_origin(&raw, origin)
                .iter()
                .any(|e| e.field == "license"),
            "{origin:?} with bundled fonts needs no license"
        );
    }
    let licensed = fonts.replacen("[palette]", "license = \"MIT\"\n[palette]", 1);
    let raw = parse_look_toml(licensed.as_bytes()).expect("licensed parses");
    assert!(validate_for_origin(&raw, Origin::User).is_empty());
}

#[test]
fn license_required_for_shipped_and_installed() {
    let raw = parse_look_toml(MINIMAL.as_bytes()).unwrap();
    assert!(
        validate_for_origin(&raw, Origin::Shipped)
            .iter()
            .any(|e| e.field == "license")
    );
    assert!(
        validate_for_origin(&raw, Origin::Installed)
            .iter()
            .any(|e| e.field == "license")
    );
    assert!(validate_for_origin(&raw, Origin::User).is_empty());
    assert!(validate_for_origin(&raw, Origin::Declared).is_empty());
}

#[test]
fn apps_allowlist_is_enforced_by_parse() {
    // The allowlist is enforced inside `parse_look_toml`, so a library caller
    // cannot skip it.
    let bad = MINIMAL.replacen(
        "[cursor]",
        "[apps.scoot]\n\"binds.foo\" = \"x\"\n[cursor]",
        1,
    );
    let err = parse_look_toml(bad.as_bytes()).expect_err("non-allowlisted key parses");
    assert!(
        err.iter().any(|e| e.reason.contains("allowlist")),
        "unnamed allowlist refusal: {err:?}"
    );
    let bad = MINIMAL.replacen(
        "[cursor]",
        "[apps.evil]\n\"colors.accent\" = \"#FFA45C\"\n[cursor]",
        1,
    );
    assert!(parse_look_toml(bad.as_bytes()).is_err());
}

#[test]
fn app_values_are_checked_per_key() {
    // Values are checked per key: `nothex` colors and negative sizes must not
    // parse.
    for (app, key, value) in [
        ("scootbar", "colors.accent", "\"nothex\""),
        ("scootbar", "bar.radius", "-5"),
        ("scootbar", "bar.font-size", "0"),
        ("scootbar", "bar.opacity", "1.5"),
        ("scootbar", "workspaces.display", "\"grid\""),
        ("scootbar", "window-title.icon", "\"a=b\""),
        ("scoot", "appearance.background_color", "\"nothex\""),
        ("scoot", "appearance.cursor_size", "3"),
        ("scoot", "wallpaper.mode", "\"spin\""),
        ("scootnotify", "colors.accent", "\"nothex\""),
    ] {
        let bad = MINIMAL.replacen(
            "[cursor]",
            &format!("[apps.{app}]\n\"{key}\" = {value}\n[cursor]"),
            1,
        );
        assert!(
            parse_look_toml(bad.as_bytes()).is_err(),
            "{app}[{key}] = {value} parses"
        );
    }
    for (app, key, value) in [
        ("scootbar", "colors.accent", "\"#000000\""),
        ("scootbar", "bar.radius", "3"),
        ("scootbar", "bar.font-size", "13"),
        ("scootbar", "bar.opacity", "0.8"),
        ("scootbar", "workspaces.display", "\"dots\""),
        ("scootbar", "window-title.icon", "\"●\""),
        ("scoot", "appearance.background_color", "\"#000000\""),
        ("scoot", "appearance.cursor_size", "24"),
        ("scoot", "wallpaper.mode", "\"tile\""),
        ("scootnotify", "colors.accent", "\"#000000\""),
    ] {
        let ok = MINIMAL.replacen(
            "[cursor]",
            &format!("[apps.{app}]\n\"{key}\" = {value}\n[cursor]"),
            1,
        );
        assert!(
            parse_look_toml(ok.as_bytes()).is_ok(),
            "{app}[{key}] = {value} refused"
        );
    }
}

#[test]
fn name_must_match_the_directory() {
    let raw = parse_look_toml(MINIMAL.as_bytes()).expect("minimal parses");
    assert!(check_name_matches_dir(&raw, "moonrise").is_none());
    let err = check_name_matches_dir(&raw, "other").expect("mismatch passes");
    assert_eq!(err.field, "name");
}

#[test]
fn wallpaper_image_must_be_an_image() {
    for bad in [
        "look.toml",
        "README.md",
        "LICENSE-MIT",
        "font.ttf",
        "notes.txt",
    ] {
        let text = MINIMAL.replacen(
            "image = \"wallpaper.png\"",
            &format!("image = \"{bad}\""),
            1,
        );
        let err = parse_look_toml(text.as_bytes())
            .expect_err(&format!("{bad} parses as wallpaper image"));
        assert!(
            err.iter().any(|e| e.field == "wallpaper.image"),
            "wrong field for {bad}: {err:?}"
        );
    }
}

#[test]
fn scootbar_font_keys_refuse_at_parse() {
    // `bar.font` / `bar.fallback-fonts` are file paths the tool resolves,
    // never overrides an author writes.
    for key_value in [
        "\"bar.font\" = \"DejaVu Sans\"",
        "\"bar.fallback-fonts\" = [\"DejaVu Sans\"]",
    ] {
        let text = MINIMAL.replacen(
            "[cursor]",
            &format!("[apps.scootbar]\n{key_value}\n[cursor]"),
            1,
        );
        assert!(
            parse_look_toml(text.as_bytes()).is_err(),
            "{key_value} parses"
        );
    }
}

#[test]
fn override_image_leaf_refuses_at_parse() {
    // Per-output/workspace `image` overrides have no resolved absolute path to
    // render, so they refuse loudly instead of yielding no wallpaper.
    for key in [
        "wallpaper.output.DP-1.image",
        "wallpaper.workspace.2.image",
        "wallpaper.output.DP-1.workspace.2.image",
    ] {
        let text = MINIMAL.replacen(
            "[cursor]",
            &format!("[apps.scoot]\n\"{key}\" = \"a.png\"\n[cursor]"),
            1,
        );
        assert!(parse_look_toml(text.as_bytes()).is_err(), "{key} parses");
    }
}

#[test]
fn nested_workspace_refuses_at_parse() {
    let text = MINIMAL.replacen(
        "[cursor]",
        "[apps.scoot]\n\"wallpaper.workspace.a.workspace.b.image\" = \"a.png\"\n[cursor]",
        1,
    );
    assert!(parse_look_toml(text.as_bytes()).is_err());
}

#[test]
fn i32_overflow_override_refuses_at_parse() {
    // scoot reads `appearance.corner_radius` as an `i32`, so an `i64` past its
    // range would discard the whole file there.
    let text = MINIMAL.replacen(
        "[cursor]",
        "[apps.scoot]\n\"appearance.corner_radius\" = 9223372036854775807\n[cursor]",
        1,
    );
    assert!(parse_look_toml(text.as_bytes()).is_err());
}

#[test]
fn effects_parse_and_default_to_unset() {
    let none = parse_look_toml(minimal_toml().as_bytes()).expect("parses");
    assert!(none.effects.shadow.is_none() && none.effects.fill.is_none());
    let text = minimal_toml().replacen(
        "[cursor]",
        "[effects]\nshadow = \"deep\"\nfill = \"gradient\"\n[cursor]",
        1,
    );
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    assert_eq!(raw.effects.shadow.as_deref(), Some("deep"));
    assert_eq!(raw.effects.fill.as_deref(), Some("gradient"));
}

#[test]
fn effects_refuse_an_unknown_value_or_key_by_name() {
    for (extra, field) in [
        ("shadow = \"huge\"", "effects.shadow"),
        ("fill = \"rainbow\"", "effects.fill"),
        ("shadow = \"Soft\"", "effects.shadow"),
    ] {
        let text = minimal_toml().replacen("[cursor]", &format!("[effects]\n{extra}\n[cursor]"), 1);
        let errors = parse_look_toml(text.as_bytes()).expect_err("refused");
        assert!(
            errors.iter().any(|e| e.to_string().contains(field)),
            "{extra}: {errors:?}"
        );
    }
    let text = minimal_toml().replacen("[cursor]", "[effects]\nblur = 3\n[cursor]", 1);
    assert!(
        parse_look_toml(text.as_bytes()).is_err(),
        "an unknown [effects] key refuses"
    );
}

#[test]
fn motion_tokens_parse_and_default_to_unset() {
    let none = parse_look_toml(minimal_toml().as_bytes()).expect("parses");
    assert!(none.effects.motion.is_none());
    assert!(none.effects.motion_duration_ms.is_none() && none.effects.motion_bounce.is_none());
    let text = minimal_toml().replacen(
        "[cursor]",
        "[effects]\nmotion = \"spring\"\nmotion-duration-ms = 380\nmotion-bounce = 0.12\n[cursor]",
        1,
    );
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    assert_eq!(raw.effects.motion.as_deref(), Some("spring"));
    assert_eq!(raw.effects.motion_duration_ms, Some(380));
    assert_eq!(raw.effects.motion_bounce, Some(0.12));
}

#[test]
fn a_bad_motion_value_refuses_by_name() {
    for (extra, field) in [
        ("motion = \"bouncy\"", "effects.motion"),
        ("motion-duration-ms = 1001", "effects.motion-duration-ms"),
        ("motion-duration-ms = -5", "effects.motion-duration-ms"),
        ("motion-bounce = 1.5", "effects.motion-bounce"),
        ("motion-bounce = -0.5", "effects.motion-bounce"),
    ] {
        let text = minimal_toml().replacen("[cursor]", &format!("[effects]\n{extra}\n[cursor]"), 1);
        let errors = parse_look_toml(text.as_bytes()).expect_err("refused");
        assert!(
            errors.iter().any(|e| e.to_string().contains(field)),
            "{extra}: {errors:?}"
        );
    }
}

#[test]
fn a_whole_number_bounce_parses_as_a_bounce() {
    for (value, want) in [("0", 0.0), ("1", 1.0)] {
        let text = minimal_toml().replacen(
            "[cursor]",
            &format!("[effects]\nmotion-bounce = {value}\n[cursor]"),
            1,
        );
        let raw = parse_look_toml(text.as_bytes()).expect("a whole 0 or 1 parses");
        assert_eq!(raw.effects.motion_bounce, Some(want));
    }
    let text = minimal_toml().replacen("[cursor]", "[effects]\nmotion-bounce = 2\n[cursor]", 1);
    assert!(parse_look_toml(text.as_bytes()).is_err());
}

#[test]
fn backdrop_tokens_parse_and_bad_ones_refuse_by_name() {
    let none = parse_look_toml(minimal_toml().as_bytes()).expect("parses");
    assert!(none.effects.backdrop.is_none());
    let text = minimal_toml().replacen(
        "[cursor]",
        "[effects]\nbackdrop = \"frosted\"\nbackdrop-tint = 0.8\nbackdrop-blur = 30\n[cursor]",
        1,
    );
    let raw = parse_look_toml(text.as_bytes()).expect("parses");
    assert_eq!(raw.effects.backdrop.as_deref(), Some("frosted"));
    assert_eq!(raw.effects.backdrop_tint, Some(0.8));
    assert_eq!(raw.effects.backdrop_blur, Some(30));
    for (extra, field) in [
        ("backdrop = \"glass\"", "effects.backdrop"),
        ("backdrop-tint = 1.5", "effects.backdrop-tint"),
        ("backdrop-tint = -0.1", "effects.backdrop-tint"),
        ("backdrop-blur = 65", "effects.backdrop-blur"),
        ("backdrop-blur = -1", "effects.backdrop-blur"),
    ] {
        let text = minimal_toml().replacen("[cursor]", &format!("[effects]\n{extra}\n[cursor]"), 1);
        let errors = parse_look_toml(text.as_bytes()).expect_err("refused");
        assert!(
            errors.iter().any(|e| e.to_string().contains(field)),
            "{extra}: {errors:?}"
        );
    }
}

/// MINIMAL with `extra` appended after its `[wallpaper]` table.
fn with_variants(extra: &str) -> String {
    format!("{MINIMAL}{extra}")
}

#[test]
fn a_wallpaper_variant_beside_a_file_image_parses() {
    let text = with_variants(
        "\n[wallpaper.variant.night]\nimage = \"wallpaper.night.webp\"\ntime = \"night\"\n\
         \n[wallpaper.variant.light]\nimage = \"wallpaper.light.webp\"\nscheme = \"light\"\n",
    );
    let raw = parse_look_toml(text.as_bytes()).expect("variants parse");
    let variants = raw
        .wallpaper
        .as_ref()
        .and_then(|w| w.variant.as_ref())
        .expect("variants kept");
    assert_eq!(
        variants.keys().map(String::as_str).collect::<Vec<_>>(),
        ["light", "night"]
    );
    assert_eq!(variants["night"].time, Some(VariantTime::Night));
    assert_eq!(variants["light"].scheme, Some(VariantScheme::Light));
}

#[test]
fn a_wallpaper_variant_is_refused_by_name_when_malformed() {
    let refused = |extra: &str, field: &str| {
        let err =
            parse_look_toml(with_variants(extra).as_bytes()).expect_err(&format!("{extra} parses"));
        assert!(
            err.iter().any(|e| e.field == field),
            "{extra}: wanted {field}, got {err:?}"
        );
    };
    // Neither condition: it would always show.
    refused(
        "\n[wallpaper.variant.night]\nimage = \"wallpaper.night.webp\"\n",
        "wallpaper.variant.night",
    );
    // A path, not a bare file beside the base.
    refused(
        "\n[wallpaper.variant.night]\nimage = \"night/wallpaper.webp\"\ntime = \"night\"\n",
        "wallpaper.variant.night.image",
    );
    refused(
        "\n[wallpaper.variant.night]\nimage = \"../wallpaper.webp\"\ntime = \"night\"\n",
        "wallpaper.variant.night.image",
    );
    refused(
        "\n[wallpaper.variant.night]\nimage = \"https://example.com/a.webp\"\ntime = \"night\"\n",
        "wallpaper.variant.night.image",
    );
    refused(
        "\n[wallpaper.variant.night]\nimage = \"wallpaper.night.txt\"\ntime = \"night\"\n",
        "wallpaper.variant.night.image",
    );
    // A name the selection and the file name cannot carry.
    refused(
        "\n[wallpaper.variant.Night]\nimage = \"wallpaper.night.webp\"\ntime = \"night\"\n",
        "wallpaper.variant.Night",
    );
    // Two variants that could never both show.
    refused(
        "\n[wallpaper.variant.night]\nimage = \"a.webp\"\ntime = \"night\"\n\
         \n[wallpaper.variant.late]\nimage = \"b.webp\"\ntime = \"night\"\n",
        "wallpaper.variant.night",
    );
}

#[test]
fn a_wallpaper_variant_with_an_unknown_time_or_key_does_not_parse() {
    for extra in [
        "\n[wallpaper.variant.night]\nimage = \"a.webp\"\ntime = \"noon\"\n",
        "\n[wallpaper.variant.night]\nimage = \"a.webp\"\nscheme = \"auto\"\n",
        "\n[wallpaper.variant.night]\nimage = \"a.webp\"\nseason = \"winter\"\n",
        "\n[wallpaper.variant.night]\ntime = \"night\"\n",
        "\n[wallpaper.times]\nnight = \"21:00\"\n",
        "\n[wallpaper]\n",
    ] {
        assert!(
            parse_look_toml(with_variants(extra).as_bytes()).is_err(),
            "{extra} parses"
        );
    }
}

#[test]
fn wallpaper_variants_need_a_file_base_image() {
    let base = |table: &str| {
        MINIMAL.replacen(
            "[wallpaper]\nimage = \"wallpaper.png\"\nmode = \"fill\"",
            &format!(
                "{table}\n[wallpaper.variant.night]\nimage = \"wallpaper.night.webp\"\ntime = \"night\"\n"
            ),
            1,
        )
    };
    let color = base("[wallpaper]\ncolor = \"#101014\"\n");
    let err = parse_look_toml(color.as_bytes()).expect_err("variants on a color parse");
    assert!(
        err.iter().any(|e| e.field == "wallpaper.variant"),
        "{err:?}"
    );
    let url = base(&format!(
        "[wallpaper]\nimage = \"https://example.com/w.webp\"\nsha256 = \"{}\"\n",
        "a".repeat(64)
    ));
    let err = parse_look_toml(url.as_bytes()).expect_err("variants on a URL parse");
    assert!(
        err.iter().any(|e| e.field == "wallpaper.variant"),
        "{err:?}"
    );
}

#[test]
fn at_most_eight_wallpaper_variants() {
    let times = ["dawn", "day", "dusk", "night"];
    let table = |n: usize| {
        (0..n)
            .map(|i| {
                let scheme = if i < 4 { "dark" } else { "light" };
                format!(
                    "\n[wallpaper.variant.v{i}]\nimage = \"v{i}.webp\"\ntime = \"{}\"\nscheme = \"{scheme}\"\n",
                    times[i % 4]
                )
            })
            .collect::<String>()
    };
    assert!(parse_look_toml(with_variants(&table(8)).as_bytes()).is_ok());
    let nine = format!(
        "{}\n[wallpaper.variant.extra]\nimage = \"x.webp\"\nscheme = \"dark\"\n",
        table(8)
    );
    let err = parse_look_toml(with_variants(&nine).as_bytes()).expect_err("nine parse");
    assert!(
        err.iter().any(|e| e.field == "wallpaper.variant"),
        "{err:?}"
    );
}

/// MINIMAL with `aspects` set in its `[wallpaper]` table.
fn with_aspects(value: &str) -> String {
    MINIMAL.replacen(
        "mode = \"fill\"\n",
        &format!("mode = \"fill\"\naspects = {value:?}\n"),
        1,
    )
}

#[test]
fn wallpaper_aspects_beside_a_file_image_parse() {
    let raw =
        parse_look_toml(with_aspects("16:9,16:10,21:9,9:16").as_bytes()).expect("aspects parse");
    assert_eq!(
        raw.wallpaper.as_ref().and_then(|w| w.aspects.as_deref()),
        Some("16:9,16:10,21:9,9:16")
    );
}

#[test]
fn wallpaper_aspects_follow_the_shared_grammar() {
    // The cases scootbg and the lab test too: a look refuses what scootbg
    // would refuse, so a look never ships a section scootbg turns away.
    #[derive(serde::Deserialize)]
    struct Cases {
        parse: Vec<Case>,
    }
    #[derive(serde::Deserialize)]
    struct Case {
        text: String,
        #[serde(default)]
        error: Option<String>,
    }
    let cases: Cases = serde_json::from_str(include_str!(
        "../../../../lab/tests/fixtures/wallpaper-aspects.json"
    ))
    .unwrap();
    for case in cases.parse {
        let got = parse_look_toml(with_aspects(&case.text).as_bytes());
        match (&got, &case.error) {
            (Ok(_), None) => {}
            (Err(errors), Some(_)) => assert!(
                errors.iter().any(|e| e.field == "wallpaper.aspects"),
                "{:?}: {errors:?}",
                case.text
            ),
            _ => panic!(
                "{:?}: got {:?}, want error {:?}",
                case.text,
                got.is_ok(),
                case.error
            ),
        }
    }
}

#[test]
fn wallpaper_aspects_beside_a_color_or_url_are_refused() {
    let color = MINIMAL.replacen(
        "image = \"wallpaper.png\"\nmode = \"fill\"\n",
        "color = \"#101014\"\naspects = \"16:9,21:9\"\n",
        1,
    );
    let err = parse_look_toml(color.as_bytes()).expect_err("aspects beside a color");
    assert!(
        err.iter().any(|e| e.field == "wallpaper.aspects"),
        "{err:?}"
    );
}

#[test]
fn ring_chroma_and_ring_edge_are_fractions() {
    for field in ["ring-chroma", "ring-edge"] {
        let with = |v: &str| MINIMAL.replacen("[shape]", &format!("[shape]\n{field} = {v}"), 1);
        for ok in ["0.0", "0.14", "1.0"] {
            assert!(parse_look_toml(with(ok).as_bytes()).is_ok(), "{field} {ok}");
        }
        for bad in ["1.5", "-0.1", "nan", "inf"] {
            let err = parse_look_toml(with(bad).as_bytes()).expect_err(bad);
            assert!(
                err.iter().any(|e| e.field == format!("shape.{field}")),
                "{field} {bad}: {err:?}"
            );
        }
    }
}
