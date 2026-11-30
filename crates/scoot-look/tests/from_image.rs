//! `--from-image` over real wallpapers: each generated look validates
//! through the real binary as a shipped look (license added, the one thing
//! a shipped look needs that a generated user look does not carry), over
//! no base and over every shipped base, and generating twice gives the
//! same bytes.
//!
//! The pixels are the design lab's pixel maps (`lab/tests/fixtures/from-image`),
//! which are `scootbg sample-image` of real wallpapers: three from the
//! retired looks (in git history before they retired) and afterglow's. The
//! generator itself never decodes an image.

use std::path::PathBuf;
use std::process::Command;

use scoot_look::from_image::base::NEUTRAL_CHROMA;
use scoot_look::from_image::oklab::Lch;
use scoot_look::from_image::{Emit, Image, MAX_SIDE, build, parse_ppm};
use scoot_look::schema::Polarity;

/// Pixel maps of real wallpapers, by fixture name.
const WALLPAPERS: &[&str] = &["afterglow", "moonrise", "music-desk", "radial-burst"];

/// The shipped looks, each a base the generated look can extend.
const SHIPPED: &[&str] = &[
    "afterglow",
    "frostline",
    "graphite",
    "hearth",
    "linen",
    "matte-ink",
    "nocturne",
    "sumi",
];

fn pixels(name: &str) -> Image {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../lab/tests/fixtures/from-image")
        .join(format!("{name}.ppm"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    parse_ppm(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_wallpaper_makes_a_look_that_validates_as_shipped() {
    let bin = env!("CARGO_BIN_EXE_scoot-look");
    let root = tempfile::tempdir().expect("a scratch dir");
    for name in WALLPAPERS {
        let image = pixels(name);
        assert!(image.width() <= MAX_SIDE && image.height() <= MAX_SIDE);
        for polarity in [None, Some(Polarity::Dark), Some(Polarity::Light)] {
            let look = format!("from-{name}");
            let emit = Emit {
                name: &look,
                image: None,
                source: "wallpaper.png",
                base: None,
            };
            let (generated, text, warnings) =
                build(&image, polarity, &emit).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(warnings.is_empty(), "{name} {polarity:?}: {warnings:?}");
            let (_, again, _) = build(&image, polarity, &emit).expect("builds again");
            assert_eq!(again, text, "{name}: not byte for byte");

            let dir = root.path().join(format!("{look}-{polarity:?}")).join(&look);
            std::fs::create_dir_all(&dir).expect("a look dir");
            // A shipped look needs a license; a generated user look has none.
            let licensed = text.replacen("\npolarity = ", "\nlicense = \"MIT\"\npolarity = ", 1);
            std::fs::write(dir.join("look.toml"), licensed).expect("look.toml");
            let out = Command::new(bin)
                .args(["validate"])
                .arg(&dir)
                .args(["--origin", "shipped"])
                .output()
                .expect("scoot-look runs");
            assert!(
                out.status.success(),
                "{name} {polarity:?} ({}): {}{}",
                generated.roles.accent,
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(!stderr.contains("warning"), "{name} {polarity:?}: {stderr}");
        }
    }
}

#[test]
fn every_wallpaper_over_every_shipped_base_validates() {
    use scoot_look::catalog::discover_ordered;
    use scoot_look::from_image::{Base, verify};
    use scoot_look::{Origin, resolve};

    let looks = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = discover_ordered(&[(looks, Origin::Shipped)]);
    let sources = catalog.sources();
    for wall in WALLPAPERS {
        let image = pixels(wall);
        for base in SHIPPED {
            let base_look = resolve(&sources, base).expect("a shipped base resolves");
            let emit = Emit {
                name: "from-test",
                image: Some("wallpaper.png"),
                source: "wallpaper.png",
                base: Some(Base {
                    name: base,
                    look: &base_look,
                    sources: &sources,
                }),
            };
            let (_, text, warnings) =
                build(&image, None, &emit).unwrap_or_else(|e| panic!("{wall} over {base}: {e}"));
            assert!(warnings.is_empty(), "{wall} over {base}: {warnings:?}");
            assert!(
                text.contains(&format!("\nextends = \"{base}\"\n")),
                "{text}"
            );
            // Structure comes from the base: none of it is written, except
            // an opacity raised so the new text reads over any wallpaper.
            for table in ["[fonts]", "[shape]", "[cursor]", "[state]"] {
                assert!(!text.contains(table), "{wall} over {base} wrote {table}");
            }
            if let Some(at) = text.find("[opacity]") {
                let section = &text[at..];
                let section = &section[..section[1..].find("\n[").map_or(section.len(), |i| i + 1)];
                for line in section.lines().skip(1).filter(|l| !l.is_empty()) {
                    let (key, value) = line.split_once(" = ").expect("key = value");
                    let was = match key {
                        "bar" => scoot_look::from_image::effective_bar_opacity(&base_look),
                        "popups" => base_look.opacity.popups,
                        "terminal" => base_look.opacity.terminal,
                        _ => panic!("{wall} over {base} wrote opacity.{key}"),
                    };
                    let now: f64 = value.parse().expect("a number");
                    assert!(
                        now > was && now <= 1.0,
                        "{wall} over {base}: {key} {was} -> {now}"
                    );
                }
            }
            // Every palette role is written, so none of the base's shows.
            let raw = scoot_look::parse_look_toml(text.as_bytes()).expect("parses");
            let p = &raw.palette;
            for (role, value) in [
                ("hover", &p.hover),
                ("focus", &p.focus),
                ("selection", &p.selection),
                ("selection-text", &p.selection_text),
                ("match", &p.r#match),
            ] {
                assert!(value.is_some(), "{wall} over {base}: no {role}");
            }
            // The base's per-app colors are repointed at the new palette.
            let child = {
                let mut map = sources.clone();
                map.insert("from-test".to_owned(), (raw.clone(), Origin::User));
                resolve(&map, "from-test").expect("the child resolves")
            };
            let palette = [
                &child.palette.background,
                &child.palette.foreground,
                &child.palette.dim,
                &child.palette.accent,
                &child.palette.urgent,
                &child.palette.surface,
                &child.palette.border,
                &child.palette.accent_fg,
            ];
            // A base color that is one of its palette's becomes that role;
            // a neutral it placed between its background and foreground
            // stays a neutral there (scoot_look::from_image::base::carry).
            let old_palette = [
                &base_look.palette.background,
                &base_look.palette.foreground,
                &base_look.palette.dim,
                &base_look.palette.accent,
                &base_look.palette.urgent,
                &base_look.palette.surface,
                &base_look.palette.border,
                &base_look.palette.accent_fg,
            ];
            let lightness = |hex: &str| Lch::from_hex(hex).l;
            for (app, table) in &base_look.apps {
                for (key, value) in table {
                    if let Some(hex) = value
                        .as_str()
                        .filter(|v| v.len() == 7 && v.starts_with('#'))
                    {
                        let now = child.apps[app][key].as_str().unwrap_or_default().to_owned();
                        if old_palette.iter().any(|c| c.eq_ignore_ascii_case(hex)) {
                            assert!(
                                palette.iter().any(|c| c.eq_ignore_ascii_case(&now)),
                                "{wall} over {base}: apps.{app}.{key} is {now} (was {hex}), not a new role"
                            );
                        } else if Lch::from_hex(hex).c < NEUTRAL_CHROMA {
                            let (bg, fg) = (
                                lightness(&child.palette.background),
                                lightness(&child.palette.foreground),
                            );
                            let l = lightness(&now);
                            assert!(
                                Lch::from_hex(&now).c <= 0.05
                                    && l >= bg.min(fg) - 0.02
                                    && l <= bg.max(fg) + 0.02,
                                "{wall} over {base}: apps.{app}.{key} is {now} (was the neutral {hex}): not a neutral between the new background and foreground"
                            );
                        } else {
                            // A tint takes the role its base color is
                            // closest to.
                            assert!(
                                palette.iter().any(|c| c.eq_ignore_ascii_case(&now)),
                                "{wall} over {base}: apps.{app}.{key} is {now} (was the tint {hex}), not a new role"
                            );
                        }
                    }
                }
            }
            // And the text re-verifies against the catalog on its own.
            verify(&text, Some(&sources)).expect("verifies");
        }
    }
}

/// scootbg's `sample-image` writes at most its own `MAX_SIDE` a side and
/// the generator refuses past this crate's: the two must agree, and
/// neither crate depends on the other (scootbg stays free of scoot-look's
/// dependencies), so the value is pinned here against scootbg's source.
/// scootctl's `the_real_scootbg_samples_to_scoot_looks_max_side` checks
/// the same against the built binary.
#[test]
fn scootbg_samples_to_the_same_max_side() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../scootbg/src/sample.rs");
    let text = std::fs::read_to_string(&source).expect("scootbg's sample.rs");
    let want = format!("pub const MAX_SIDE: u32 = {MAX_SIDE};");
    assert!(
        text.lines().any(|line| line.trim() == want),
        "{} no longer has `{want}`: keep scootbg's and scoot-look's MAX_SIDE equal",
        source.display()
    );
}
