//! `--from-image` generation: OKLab, the pixel map, adversarial images
//! (one gray, noise, two colors, black, white, one pixel, the largest
//! sample), polarity, the busy bar band, terminal distinctness and
//! byte-for-byte determinism.

use super::oklab::{self, Lch, delta_e, to_hex};
use super::palette::{ACCENT_MIN_CHROMA, AccentSource};
use super::terminal::MIN_DELTA_E;
use super::{
    BUSY_LOCAL, Emit, Image, MAX_PPM_BYTES, MAX_SIDE, build, generate, look_toml, parse_ppm,
    to_json, verify,
};
use crate::schema::Polarity;

/// A small xorshift: the same "random" images every run.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn byte(&mut self) -> u8 {
        (self.next() >> 24) as u8
    }
}

fn solid(w: u32, h: u32, rgb: [u8; 3]) -> Image {
    Image::new(w, h, rgb.repeat((w * h) as usize)).expect("a valid image")
}

fn from_fn(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Image {
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            rgb.extend_from_slice(&f(x, y));
        }
    }
    Image::new(w, h, rgb).expect("a valid image")
}

fn noise(w: u32, h: u32, seed: u32) -> Image {
    let mut rng = Rng(seed);
    let rgb = (0..w * h * 3).map(|_| rng.byte()).collect();
    Image::new(w, h, rgb).expect("a valid image")
}

const EMIT: Emit<'static> = Emit {
    name: "from-test",
    image: Some("wallpaper.png"),
    source: "test.png",
    base: None,
};

/// Builds a look from `image` and holds it to everything the generator
/// promises: it validates as a shipped look with no reported shortfall
/// either, the accent is vivid, the terminal's hued slots are apart, and
/// a second run is byte for byte the same.
fn check_image(label: &str, image: &Image, polarity: Option<Polarity>) -> super::Generated {
    let (generated, text, warnings) =
        build(image, polarity, &EMIT).unwrap_or_else(|e| panic!("{label}: {e}"));
    assert!(warnings.is_empty(), "{label}: warnings {warnings:?}");
    let accent = Lch::from_hex(&generated.roles.accent);
    if !matches!(generated.roles.accent_source, AccentSource::Foreground) {
        // The hex rounds the kept chroma by up to about half a byte.
        assert!(
            accent.c >= ACCENT_MIN_CHROMA - 0.005,
            "{label}: muddy accent {} (chroma {:.3})",
            generated.roles.accent,
            accent.c
        );
    }
    let t = &generated.terminal;
    for row in [&t[1..7], &t[9..15]] {
        for (i, a) in row.iter().enumerate() {
            for b in &row[i + 1..] {
                let d = delta_e(a, b);
                assert!(
                    d >= MIN_DELTA_E - 1e-9,
                    "{label}: terminal {a} and {b} are {d:.3} apart"
                );
            }
        }
    }
    let (again, text_again, _) = build(image, polarity, &EMIT).expect("builds again");
    assert_eq!(again, generated, "{label}: not deterministic");
    assert_eq!(text_again, text, "{label}: not byte for byte");
    generated
}

#[test]
fn oklab_matches_reference_values() {
    let lab = |r, g, b| {
        oklab::linear_to_oklab(
            oklab::srgb_to_linear(r),
            oklab::srgb_to_linear(g),
            oklab::srgb_to_linear(b),
        )
    };
    let close = |x: f64, y: f64| (x - y).abs() < 1e-4;
    let white = lab(255, 255, 255);
    assert!(close(white[0], 1.0) && close(white[1], 0.0) && close(white[2], 0.0));
    let black = lab(0, 0, 0);
    assert!(close(black[0], 0.0));
    // sRGB red, green, blue (Ottosson's published values).
    let red = lab(255, 0, 0);
    assert!(close(red[0], 0.62796) && close(red[1], 0.22486) && close(red[2], 0.12585));
    let green = lab(0, 255, 0);
    assert!(close(green[0], 0.86644) && close(green[1], -0.23389) && close(green[2], 0.17950));
    let blue = lab(0, 0, 255);
    assert!(close(blue[0], 0.45201) && close(blue[1], -0.03246) && close(blue[2], -0.31153));
}

#[test]
fn quantize_is_integer_oklab() {
    assert_eq!(oklab::quantize(255, 255, 255), [10000, 0, 0]);
    assert_eq!(oklab::quantize(0, 0, 0), [0, 0, 0]);
    assert_eq!(oklab::quantize(255, 0, 0), [6280, 2249, 1258]);
}

#[test]
fn hex_round_trips_through_oklch() {
    let mut rng = Rng(7);
    for _ in 0..2000 {
        let hex = format!("#{:02x}{:02x}{:02x}", rng.byte(), rng.byte(), rng.byte());
        assert_eq!(to_hex(Lch::from_hex(&hex)).0, hex);
    }
}

#[test]
fn gamut_mapping_keeps_lightness_and_hue_and_lowers_chroma() {
    let wanted = Lch {
        l: 0.7,
        c: 0.5,
        h: 250.0,
    };
    let (hex, kept) = to_hex(wanted);
    assert!(kept < 0.5 && kept > 0.05, "{kept}");
    let got = Lch::from_hex(&hex);
    assert!((got.l - 0.7).abs() < 0.01, "{got:?}");
    assert!(oklab::hue_delta(250.0, got.h).abs() < 2.0, "{got:?}");
}

#[test]
fn hue_delta_takes_the_short_way_round() {
    assert_eq!(oklab::hue_delta(350.0, 10.0), 20.0);
    assert_eq!(oklab::hue_delta(10.0, 350.0), -20.0);
    assert_eq!(oklab::hue_delta(0.0, 180.0), 180.0);
    assert_eq!(oklab::wrap_hue(-15.0), 345.0);
    assert_eq!(oklab::wrap_hue(375.0), 15.0);
}

#[test]
fn image_refuses_bad_shapes() {
    assert!(Image::new(0, 1, vec![]).is_err());
    assert!(Image::new(1, 0, vec![]).is_err());
    assert!(Image::new(MAX_SIDE + 1, 1, vec![0; (MAX_SIDE as usize + 1) * 3]).is_err());
    assert!(Image::new(2, 2, vec![0; 11]).is_err());
    assert!(Image::new(2, 2, vec![0; 13]).is_err());
    assert!(Image::new(MAX_SIDE, MAX_SIDE, vec![0; MAX_PPM_BYTES - 32]).is_ok());
}

#[test]
fn ppm_reads_exactly_the_p6_subset() {
    let ok = b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06";
    let image = parse_ppm(ok).expect("a valid map");
    assert_eq!((image.width(), image.height()), (2, 1));
    assert_eq!(image.rgb(), &[1, 2, 3, 4, 5, 6]);
    assert!(parse_ppm(b"P6 1 1 255 \x00\x00\x00").is_ok());
    for (label, bytes) in [
        ("no header", &b"P5\n1 1\n255\n\x00"[..]),
        ("empty", b""),
        ("comment", b"P6\n# hi\n1 1\n255\n\x00\x00\x00"),
        ("16-bit", b"P6\n1 1\n65535\n\x00\x00\x00\x00\x00\x00"),
        ("short", b"P6\n2 1\n255\n\x00\x00\x00"),
        ("long", b"P6\n1 1\n255\n\x00\x00\x00\x00"),
        ("zero", b"P6\n0 1\n255\n"),
        ("oversize", b"P6\n257 1\n255\n"),
        ("huge number", b"P6\n99999999999 1\n255\n"),
        ("no separator", b"P6\n1 1\n255"),
        ("negative", b"P6\n-1 1\n255\n\x00"),
    ] {
        assert!(parse_ppm(bytes).is_err(), "{label} parsed");
    }
}

#[test]
fn one_gray_makes_a_valid_look_with_a_fallback_accent() {
    let g = check_image("gray", &solid(64, 36, [128, 128, 128]), None);
    assert_eq!(g.clusters.len(), 1);
    assert!(matches!(g.roles.accent_source, AccentSource::Hue(_)));
    assert!(!g.bar.busy);
}

#[test]
fn pure_noise_makes_a_valid_look_and_a_busy_bar() {
    let g = check_image("noise", &noise(256, 144, 99), None);
    assert!(g.bar.busy, "noise reads calm: {:?}", g.bar);
    assert!(g.bar.local > BUSY_LOCAL);
}

#[test]
fn two_colors_take_the_vivid_one_as_accent() {
    let image = from_fn(128, 72, |_, y| {
        if (40..50).contains(&y) {
            [240, 120, 30]
        } else {
            [30, 36, 48]
        }
    });
    let g = check_image("two colors", &image, None);
    assert_eq!(g.polarity, Polarity::Dark);
    let accent = Lch::from_hex(&g.roles.accent);
    assert!(
        oklab::hue_delta(accent.h, Lch::from_hex("#f0781e").h).abs() < 6.0,
        "accent {} lost the orange hue",
        g.roles.accent
    );
}

#[test]
fn very_dark_and_very_light_images() {
    let dark = check_image("black", &solid(32, 32, [0, 0, 0]), None);
    assert_eq!(dark.polarity, Polarity::Dark);
    let light = check_image("white", &solid(32, 32, [255, 255, 255]), None);
    assert_eq!(light.polarity, Polarity::Light);
    check_image(
        "black, light",
        &solid(32, 32, [0, 0, 0]),
        Some(Polarity::Light),
    );
    check_image(
        "white, dark",
        &solid(32, 32, [255, 255, 255]),
        Some(Polarity::Dark),
    );
}

#[test]
fn a_single_pixel_is_enough() {
    let g = check_image("1x1", &solid(1, 1, [200, 40, 90]), None);
    assert_eq!(g.bar.rows, 1);
    check_image(
        "1x1 light",
        &solid(1, 1, [200, 40, 90]),
        Some(Polarity::Light),
    );
}

#[test]
fn the_largest_sample_builds() {
    let image = from_fn(MAX_SIDE, MAX_SIDE, |x, y| {
        [(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8]
    });
    check_image("256x256", &image, None);
}

#[test]
fn saturated_hues_in_both_polarities() {
    // Yellow is the hard case on a light background: it must darken to
    // read, and stay a color while it does, or give way to another hue.
    for rgb in [
        [255, 255, 0],
        [0, 255, 255],
        [0, 0, 255],
        [255, 0, 255],
        [255, 0, 0],
        [0, 255, 0],
    ] {
        for polarity in [Polarity::Dark, Polarity::Light] {
            let image = from_fn(64, 64, |x, _| if x < 32 { rgb } else { [128, 128, 128] });
            check_image(&format!("{rgb:?} {polarity:?}"), &image, Some(polarity));
        }
    }
}

#[test]
fn random_images_always_validate() {
    let mut rng = Rng(0x5c007);
    for case in 0..60 {
        let count = 1 + rng.next() % 4;
        let colors: Vec<[u8; 3]> = (0..count)
            .map(|_| [rng.byte(), rng.byte(), rng.byte()])
            .collect();
        let split = 1 + rng.next() % 40;
        let image = from_fn(80, 45, |x, y| {
            colors[((x / split + y / 7) as usize) % colors.len()]
        });
        let polarity = match case % 3 {
            0 => None,
            1 => Some(Polarity::Dark),
            _ => Some(Polarity::Light),
        };
        check_image(&format!("random {case} {colors:?}"), &image, polarity);
    }
}

#[test]
fn polarity_follows_the_image_unless_forced() {
    let dark = generate(&solid(8, 8, [20, 20, 30]), None);
    assert_eq!(dark.polarity, Polarity::Dark);
    assert!(dark.polarity_from_image);
    let light = generate(&solid(8, 8, [235, 235, 225]), None);
    assert_eq!(light.polarity, Polarity::Light);
    let forced = generate(&solid(8, 8, [235, 235, 225]), Some(Polarity::Dark));
    assert_eq!(forced.polarity, Polarity::Dark);
    assert!(!forced.polarity_from_image);
}

#[test]
fn the_bar_band_is_measured_locally() {
    // Fine vertical stripes in the band: busy.
    let stripes = from_fn(128, 72, |x, y| {
        if y < 3 && x % 2 == 0 {
            [255, 255, 255]
        } else {
            [10, 10, 10]
        }
    });
    assert!(generate(&stripes, None).bar.busy);
    // One hard edge across the band (half black, half white): a high
    // global spread, but calm where text sits.
    let edge = from_fn(
        128,
        72,
        |x, _| {
            if x < 64 { [0, 0, 0] } else { [255, 255, 255] }
        },
    );
    let band = generate(&edge, None).bar;
    assert!(band.stdev > 0.4, "{band:?}");
    assert!(!band.busy, "{band:?}");
    let gradient = from_fn(128, 72, |x, _| [(x * 2) as u8; 3]);
    assert!(!generate(&gradient, None).bar.busy);
}

#[test]
fn the_toml_is_a_complete_look_with_state_and_the_wallpaper() {
    let g = generate(&noise(64, 36, 3), None);
    let text = look_toml(&g, &EMIT);
    assert!(text.contains("\n[state]\n"), "{text}");
    assert!(text.contains("image = \"wallpaper.png\"\nmode = \"fill\"\n"));
    assert!(!text.contains("extends"));
    assert!(verify(&text, None).is_ok());
    let raw = crate::parse_look_toml(text.as_bytes()).expect("parses");
    assert_eq!(raw.name, "from-test");
    assert!(raw.state.is_some());
    let text = look_toml(
        &g,
        &Emit {
            image: None,
            ..EMIT
        },
    );
    assert!(text.contains("\n[wallpaper]\ncolor = "));
    assert!(verify(&text, None).is_ok());
}

#[test]
fn a_hostile_source_name_cannot_break_the_toml() {
    let g = generate(&solid(4, 4, [10, 20, 30]), None);
    let long = "x".repeat(500);
    for source in [
        "a\"b.png",
        "line\nbreak.png",
        "back\\slash.png",
        "\u{202e}gnp.exe",
        "[table]=1.png",
        "",
        long.as_str(),
    ] {
        let text = look_toml(&g, &Emit { source, ..EMIT });
        assert!(verify(&text, None).is_ok(), "{source:?}: {text}");
    }
}

#[test]
fn verify_refuses_a_look_under_a_refusing_bar() {
    let g = generate(&solid(4, 4, [10, 20, 30]), None);
    let text = look_toml(&g, &EMIT).replace(
        &format!("foreground = \"{}\"", g.roles.foreground),
        &format!("foreground = \"{}\"", g.roles.background),
    );
    let error = verify(&text, None).expect_err("foreground on itself refuses");
    assert!(error.contains("foreground/background"), "{error}");
}

#[test]
fn json_carries_the_palette_terminal_and_bar() {
    let g = generate(&noise(32, 18, 5), None);
    let json = to_json(&g);
    assert_eq!(json["palette"]["accent"], g.roles.accent);
    assert_eq!(json["terminal"].as_array().map(Vec::len), Some(16));
    assert_eq!(json["bar"]["busy"], g.bar.busy);
    assert!(json["clusters"].as_array().is_some_and(|c| !c.is_empty()));
}

/// The shipped catalog, for generating over a real base.
fn shipped() -> super::Sources {
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    crate::catalog::discover_ordered(&[(looks, crate::Origin::Shipped)]).sources()
}

fn over_base(
    image: &Image,
    base: &str,
    sources: &super::Sources,
) -> (super::Generated, String, crate::ResolvedLook) {
    let base_look = crate::resolve(sources, base).expect("a shipped base resolves");
    let emit = Emit {
        name: "from-test",
        image: Some("wallpaper.png"),
        source: "wallpaper.png",
        base: Some(super::Base {
            name: base,
            look: &base_look,
            sources,
        }),
    };
    let (g, text, warnings) = super::build(image, None, &emit).expect("builds");
    assert!(warnings.is_empty(), "{base}: {warnings:?}");
    let raw = crate::parse_look_toml(text.as_bytes()).expect("parses");
    let mut map = sources.clone();
    map.insert("from-test".to_owned(), (raw, crate::Origin::User));
    let child = crate::resolve(&map, "from-test").expect("resolves");
    (g, text, child)
}

#[test]
fn a_pale_sky_over_green_trees_tints_the_background_like_the_sky() {
    // A near-gray lilac sky over saturated trees: the sky's chroma is too low
    // to keep, so the background borrows the cast of the clusters near its
    // lightness, not the whole image's green.
    let image = from_fn(64, 36, |_, y| {
        if y < 24 {
            [226, 222, 232]
        } else {
            [38, 112, 40]
        }
    });
    let g = generate(&image, None);
    assert_eq!(g.polarity, Polarity::Light);
    let bg = Lch::from_hex(&g.roles.background);
    let green = Lch::from_hex("#267028").h;
    assert!(
        bg.c < 0.006 || oklab::hue_delta(bg.h, green).abs() > 60.0,
        "background {} leans green (hue {:.0}, chroma {:.3})",
        g.roles.background,
        bg.h,
        bg.c
    );
}

#[test]
fn a_gray_image_with_a_warm_lean_takes_a_warm_accent() {
    // A dark, nearly colorless photo of brown rock: no cluster is vivid
    // enough for an accent, so its faint warm lean picks the fallback hue.
    let image = from_fn(64, 36, |x, y| match (x / 16 + y / 12) % 3 {
        0 => [34, 31, 24],
        1 => [58, 54, 45],
        _ => [92, 88, 79],
    });
    let g = generate(&image, None);
    let cast = super::palette::cast(&super::cluster::cluster(
        &image
            .rgb()
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| oklab::quantize(p[0], p[1], p[2]))
            .collect::<Vec<_>>(),
        &vec![1; 64 * 36],
    ));
    assert!(
        cast.c >= super::palette::FAINT_CAST && cast.c < 0.02,
        "the premise: a faint cast ({:.4})",
        cast.c
    );
    match g.roles.accent_source {
        // The generator weights pixels by where they show; this cast is
        // unweighted, so the two agree to a few degrees.
        AccentSource::Hue(h) => assert!(
            oklab::hue_delta(h, cast.h).abs() < 5.0,
            "accent hue {h}, cast {:.0}",
            cast.h
        ),
        other => panic!("not a fallback accent: {other:?}"),
    }
    let accent = Lch::from_hex(&g.roles.accent);
    assert!(
        oklab::hue_delta(accent.h, cast.h).abs() < 35.0,
        "{} is not warm",
        g.roles.accent
    );
}

#[test]
fn over_afterglow_the_launcher_and_cards_keep_afterglows_quiet_fills() {
    // Afterglow draws the launcher's border and the cards' focus fill in a
    // raised gray (`colors.focus = "#2c2f2d"`) and its selected row in another
    // (`selection`). Carried by key name they would become a loud accent.
    let sources = shipped();
    let (g, _, child) = over_base(&noise(64, 36, 11), "afterglow", &sources);
    let r = &g.roles;
    for app in ["scootlaunch", "scootnotify"] {
        let focus = child.apps[app]["colors.focus"].as_str().expect("carried");
        assert_ne!(focus, r.accent, "{app}");
        assert!(
            crate::contrast::ratio(focus, &r.background) < 2.0,
            "{app}: {focus} is not quiet"
        );
    }
    assert_ne!(child.palette.selection, r.accent);
    assert!(crate::contrast::ratio(&child.palette.selection_text, &child.palette.selection) >= 4.5);
    // The launcher's selected-row text is the foreground, as afterglow's.
    assert_eq!(
        child.apps["scootlaunch"]["colors.background"].as_str(),
        Some(r.foreground.as_str())
    );
}

#[test]
fn generated_text_stays_legible_on_every_translucent_surface_over_any_wallpaper() {
    // Over afterglow (bar 0.8) and frostline (bar 0.68, popups 0.92),
    // each generated look raises what its own colors need, and no
    // wallpaper pair warns.
    let sources = shipped();
    for base in ["afterglow", "frostline", "linen"] {
        for seed in 0..12u32 {
            let image = if seed % 3 == 0 {
                noise(48, 27, seed)
            } else {
                from_fn(48, 27, |x, y| {
                    [(x * 5 + seed * 17) as u8, (y * 9) as u8, (seed * 23) as u8]
                })
            };
            let (_, text, child) = over_base(&image, base, &sources);
            assert!(
                !crate::contrast::wallpaper::floors(&child).any(),
                "{base} {seed}: {text}"
            );
            let pairs = crate::contrast::wallpaper::pairs(&child, crate::Origin::Shipped);
            for p in pairs {
                assert!(
                    p.ratio >= p.threshold,
                    "{base} {seed}: {} {:.2}",
                    p.name,
                    p.ratio
                );
            }
        }
    }
}

#[test]
fn a_bases_own_bar_opacity_override_is_raised_where_it_is() {
    // A base whose bar draws at its `[apps.scootbar] "bar.opacity"`: the
    // raised opacity has to land there, or the override would keep the bar
    // as translucent as before.
    let text = format!(
        "{}\n[apps.scootbar]\n\"bar.opacity\" = 0.3\n",
        crate::schema::tests::minimal_toml().replacen(
            "name = \"moonrise\"",
            "name = \"glassy\"",
            1
        )
    );
    let raw = crate::parse_look_toml(text.as_bytes()).expect("the base parses");
    let sources = super::Sources::from([("glassy".to_owned(), (raw, crate::Origin::Shipped))]);
    let (_, written, child) = over_base(&noise(48, 27, 4), "glassy", &sources);
    let bar = super::effective_bar_opacity(&child);
    assert!(bar > 0.3, "{written}");
    assert!(written.contains("\"bar.opacity\" = "), "{written}");
    assert!(
        !crate::contrast::wallpaper::floors(&child).any(),
        "{written}"
    );
}

#[test]
fn a_look_from_an_image_does_not_inherit_the_bases_credit_licence_or_lock_side() {
    // The shipped bases credit their own wallpaper and set the lock text
    // beside its subject; a generated look shows another picture.
    let sources = shipped();
    for base in ["afterglow", "linen"] {
        let base_look = crate::resolve(&sources, base).expect("a shipped base resolves");
        assert!(
            !base_look.credits.is_empty(),
            "the premise: {base} credits its art"
        );
        let (_, text, child) = over_base(&noise(64, 36, 7), base, &sources);
        assert!(
            child.credits.is_empty(),
            "{base}: {:?}\n{text}",
            child.credits
        );
        assert_eq!(child.license, None, "{base}");
        assert!(
            child
                .apps
                .get("scootlock")
                .is_none_or(|lock| !lock.contains_key("text-side")),
            "{base}: {text}"
        );
    }
}
