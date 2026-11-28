//! `--from-image` over the five shipped wallpapers: each generated look
//! validates through the real binary as a shipped look (license added, the
//! one thing a shipped look needs that a generated user look does not
//! carry), and generating twice gives the same bytes.
//!
//! The pixels are decoded here with `png` (a dev-dependency) and
//! area-averaged to at most 256 px a side the way `scootbg sample-image`
//! does; the generator itself never decodes an image.

use std::path::PathBuf;
use std::process::Command;

use scoot_look::from_image::{Emit, Image, MAX_SIDE, build};
use scoot_look::schema::Polarity;

const SHIPPED: &[&str] = &[
    "ginger-night",
    "moonrise",
    "music-desk",
    "radial-burst",
    "vinyl-sunset",
];

fn wallpaper(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../looks")
        .join(name)
        .join("wallpaper.png")
}

/// Decodes a PNG to 8-bit RGB (alpha dropped: the shipped wallpapers are
/// opaque).
fn decode(path: &PathBuf) -> (u32, u32, Vec<u8>) {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().expect("a PNG header");
    let mut buf = vec![0; reader.output_buffer_size().expect("a sized image")];
    let info = reader.next_frame(&mut buf).expect("a PNG frame");
    let channels = info.color_type.samples();
    let rgb = buf[..info.buffer_size()]
        .chunks_exact(channels)
        .flat_map(|px| match channels {
            1 | 2 => [px[0], px[0], px[0]],
            _ => [px[0], px[1], px[2]],
        })
        .collect();
    (info.width, info.height, rgb)
}

/// Area-averages to at most `MAX_SIDE` on the long edge.
fn downsample(w: u32, h: u32, rgb: &[u8]) -> Image {
    let long = w.max(h);
    let scale = |side: u32| {
        if long <= MAX_SIDE {
            side
        } else {
            ((u64::from(side) * u64::from(MAX_SIDE) + u64::from(long) / 2) / u64::from(long)).max(1)
                as u32
        }
    };
    let (tw, th) = (scale(w), scale(h));
    let edge = |t: u32, src: u32, dst: u32| (u64::from(t) * u64::from(src) / u64::from(dst)) as u32;
    let mut out = Vec::with_capacity((tw * th * 3) as usize);
    for ty in 0..th {
        for tx in 0..tw {
            let mut sum = [0u64; 3];
            let mut n = 0u64;
            for y in edge(ty, h, th)..edge(ty + 1, h, th) {
                for x in edge(tx, w, tw)..edge(tx + 1, w, tw) {
                    let i = ((y * w + x) * 3) as usize;
                    for c in 0..3 {
                        sum[c] += u64::from(rgb[i + c]);
                    }
                    n += 1;
                }
            }
            out.extend(sum.map(|s| ((s + n / 2) / n.max(1)) as u8));
        }
    }
    Image::new(tw, th, out).expect("a valid sample")
}

#[test]
fn every_shipped_wallpaper_makes_a_look_that_validates_as_shipped() {
    let bin = env!("CARGO_BIN_EXE_scoot-look");
    let root = tempfile::tempdir().expect("a scratch dir");
    for name in SHIPPED {
        let (w, h, rgb) = decode(&wallpaper(name));
        let image = downsample(w, h, &rgb);
        for polarity in [None, Some(Polarity::Dark), Some(Polarity::Light)] {
            let look = format!("from-{name}");
            let emit = Emit {
                name: &look,
                image: Some("wallpaper.png"),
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
            std::fs::copy(wallpaper(name), dir.join("wallpaper.png")).expect("the wallpaper");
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
fn every_shipped_wallpaper_over_every_shipped_base_validates() {
    use scoot_look::catalog::discover_ordered;
    use scoot_look::from_image::{Base, verify};
    use scoot_look::{Origin, resolve};

    let looks = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = discover_ordered(&[(looks, Origin::Shipped)]);
    let sources = catalog.sources();
    for wall in SHIPPED {
        let (w, h, rgb) = decode(&wallpaper(wall));
        let image = downsample(w, h, &rgb);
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
            // Structure comes from the base: none of it is written.
            for table in ["[fonts]", "[shape]", "[opacity]", "[cursor]", "[state]"] {
                assert!(!text.contains(table), "{wall} over {base} wrote {table}");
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
            for (app, table) in &base_look.apps {
                for (key, value) in table {
                    if let Some(hex) = value
                        .as_str()
                        .filter(|v| v.len() == 7 && v.starts_with('#'))
                    {
                        let now = child.apps[app][key].as_str().unwrap_or_default().to_owned();
                        assert!(
                            palette.iter().any(|c| c.eq_ignore_ascii_case(&now)),
                            "{wall} over {base}: apps.{app}.{key} is {now} (was {hex}), not a new role"
                        );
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
