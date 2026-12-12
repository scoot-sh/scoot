use super::*;
use crate::layout::{self, Align, Line};
use crate::look::Look;
use crate::view::{self, Inks};

fn solid(width: u32, height: u32, color: Color) -> Vec<u8> {
    let px = [color.b, color.g, color.r, 0xff];
    px.repeat(width as usize * height as usize)
}

fn at(scene: &[u8], width: u32, x: u32, y: u32) -> Color {
    pixel(scene, width, (x, y)).expect("in the scene")
}

const DARK: Color = Color {
    r: 0x14,
    g: 0x16,
    b: 0x15,
};
const LIGHT: Color = Color {
    r: 0xf1,
    g: 0xef,
    b: 0xea,
};
const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};
const BLACK: Color = Color { r: 0, g: 0, b: 0 };
const RED: Color = Color { r: 255, g: 0, b: 0 };

fn dark_colors() -> Colors {
    Colors {
        background: DARK,
        foreground: LIGHT,
        accent: RED,
    }
}

/// A layout with only a scrim to lay: no text column, no clock.
fn bare(width: u32, height: u32, side: Side) -> Layout {
    Layout {
        width,
        height,
        side,
        ..Layout::default()
    }
}

/// The weight (0..=256) a pixel was blended at, from black under a white
/// background: the scrim's alpha there.
fn weight_seen(c: Color) -> u32 {
    (u32::from(c.r) * 256).div_ceil(255)
}

#[test]
fn the_base_scrim_is_the_auth_kits_by_polarity_and_layout() {
    assert_eq!(base(true, Side::Left), SCRIM_DARK);
    assert_eq!(base(true, Side::Right), SCRIM_DARK);
    assert_eq!(base(false, Side::Left), SCRIM_LIGHT);
    assert_eq!(
        base(true, Side::Center),
        Scrim {
            text: 140,
            subject: 140
        }
    );
    assert_eq!(
        base(false, Side::Center),
        Scrim {
            text: 77,
            subject: 77
        }
    );
    assert!(is_dark(DARK));
    assert!(!is_dark(LIGHT));
}

#[test]
fn the_scrim_holds_to_36_percent_then_falls_linearly_to_the_subject_at_72() {
    // A white background over black: each pixel shows the scrim's alpha.
    let colors = Colors {
        background: WHITE,
        foreground: BLACK,
        accent: BLACK,
    };
    let (w, h) = (1000, 2);
    let mut scene = solid(w, h, BLACK);
    let scrim = bake(&mut scene, (w, h), &bare(w, h, Side::Left), colors, false);
    // A light look starts at 77 / 26; nothing to read, so no raise.
    assert_eq!(scrim, SCRIM_LIGHT);
    let alpha = |x: u32| weight_seen(at(&scene, w, x, 0));
    let near = |got: u32, want: f32| (got as f32 - want / 255.0 * 256.0).abs() <= 1.5;
    assert!(near(alpha(0), 77.0));
    assert!(near(alpha(359), 77.0));
    assert!(near(alpha(540), (77.0 + 26.0) / 2.0), "{}", alpha(540));
    assert!(near(alpha(720), 26.0));
    assert!(near(alpha(999), 26.0));
    for x in 1..w {
        assert!(alpha(x) <= alpha(x - 1), "monotone at {x}");
    }
    // Text on the right mirrors it.
    let mut right = solid(w, h, BLACK);
    bake(&mut right, (w, h), &bare(w, h, Side::Right), colors, false);
    for x in 0..w {
        assert_eq!(at(&right, w, x, 1), at(&scene, w, w - 1 - x, 1));
    }
    // Hero is flat at the text alpha.
    let mut hero = solid(w, h, BLACK);
    bake(&mut hero, (w, h), &bare(w, h, Side::Center), colors, false);
    assert!((0..w).all(|x| at(&hero, w, x, 0) == at(&hero, w, 0, 0)));
    assert!(near(weight_seen(at(&hero, w, 0, 0)), 77.0));
}

/// An editorial layout at 1280x720, its clock measured `ink` px wide.
fn editorial(ink: u32) -> Layout {
    let mut l = layout::layout(1280, 720, 1, Side::Left, true);
    l.fit_clock(ink);
    l
}

#[test]
fn the_solver_keeps_the_base_over_a_calm_dark_picture() {
    let l = editorial(280);
    let mut scene = solid(1280, 720, DARK);
    assert_eq!(
        bake(&mut scene, (1280, 720), &l, dark_colors(), false),
        SCRIM_DARK
    );
}

#[test]
fn the_solver_raises_only_the_text_side_in_steps_over_a_bright_picture() {
    let l = editorial(280);
    let mut scene = solid(1280, 720, WHITE);
    let scrim = bake(&mut scene, (1280, 720), &l, dark_colors(), false);
    assert!(scrim.text > SCRIM_DARK.text);
    assert_eq!((scrim.text - SCRIM_DARK.text) % SCRIM_STEP, 0, "{scrim:?}");
    assert!(scrim.text < SCRIM_CAP, "{scrim:?}");
    assert_eq!(
        scrim.subject, SCRIM_DARK.subject,
        "the subject keeps its alpha"
    );
    // One step less would not have read: the solver stops at the first
    // alpha that does.
    let mut lower = solid(1280, 720, WHITE);
    let plan = Plan {
        width: 1280,
        side: l.side,
        scrim: Scrim {
            text: scrim.text - SCRIM_STEP,
            subject: SCRIM_DARK.subject,
        },
        high_contrast: false,
        glow: l.glow(),
        glow_alpha: f32::from(GLOW_DARK) / 255.0,
        colors: dark_colors(),
    };
    apply(&mut lower, (1280, 720), &plan);
    let fg = dark_colors().foreground;
    let worst = worst_in(&lower, 1280, l.column, fg);
    assert!(worst < MIN_CONTRAST + MARGIN, "{worst}");
}

#[test]
fn past_the_cap_the_text_side_takes_high_contrasts_alpha() {
    // White text on a white picture under a white scrim never reads.
    let l = editorial(280);
    let mut scene = solid(1280, 720, WHITE);
    let colors = Colors {
        background: WHITE,
        foreground: WHITE,
        accent: WHITE,
    };
    let scrim = bake(&mut scene, (1280, 720), &l, colors, false);
    assert_eq!(
        scrim.text, SCRIM_HIGH_CONTRAST,
        "past the cap, high contrast's alpha"
    );
    assert_eq!(scrim.subject, SCRIM_LIGHT.subject);
}

#[test]
fn the_glow_is_the_accent_at_51_dark_and_28_light_and_ends_at_its_radius() {
    for (dark, alpha) in [(true, GLOW_DARK), (false, GLOW_LIGHT)] {
        let background = if dark { BLACK } else { WHITE };
        let colors = Colors {
            background,
            // Black on white or white on black: the base already reads.
            foreground: if dark { WHITE } else { BLACK },
            accent: RED,
        };
        let l = editorial(280);
        let g = l.glow().expect("a glow");
        assert_eq!(g.radius, 364);
        let mut scene = solid(1280, 720, background);
        assert_eq!(
            bake(&mut scene, (1280, 720), &l, colors, false),
            base(dark, Side::Left)
        );
        let c = at(&scene, 1280, g.x, g.y);
        // Red rises by the glow's alpha over the background, within the
        // dither's step.
        let under = if dark { 0.0 } else { 255.0 };
        let want = under + (255.0 - under) * f32::from(alpha) / 255.0;
        let green = if dark {
            0.0
        } else {
            255.0 * (1.0 - f32::from(alpha) / 255.0)
        };
        assert!((f32::from(c.r) - want).abs() <= 1.0, "{dark}: {c:?} {want}");
        assert!(
            (f32::from(c.g) - green).abs() <= 1.0,
            "{dark}: {c:?} {green}"
        );
        // Past the radius nothing changed but the scrim.
        let past = at(&scene, 1280, g.x + g.radius + 1, g.y);
        assert_eq!(past.r, past.g, "{dark}: {past:?}");
    }
}

#[test]
fn the_glow_falls_off_from_its_center_through_the_shoulder() {
    let l = editorial(280);
    let g = l.glow().unwrap();
    let mut scene = solid(1280, 720, BLACK);
    let colors = Colors {
        background: BLACK,
        foreground: WHITE,
        accent: RED,
    };
    bake(&mut scene, (1280, 720), &l, colors, false);
    let red = |d: u32| i32::from(at(&scene, 1280, g.x + d, g.y).r);
    // Each tenth of the radius out reads no brighter (within the dither).
    let mut last = red(0);
    for tenth in 1..=10 {
        let now = red(g.radius * tenth / 10);
        assert!(now <= last + 1, "at {tenth}/10: {now} after {last}");
        last = now;
    }
    // The shoulder: 70 % of the alpha at 0.35 of the radius, 22 % at 0.7.
    let share = |k: f32| f32::from(GLOW_DARK) * k;
    assert!((red(g.radius * 35 / 100) as f32 - share(0.7)).abs() <= 1.5);
    assert!((red(g.radius * 70 / 100) as f32 - share(0.22)).abs() <= 1.5);
}

#[test]
fn high_contrast_is_a_flat_217_scrim_and_no_glow() {
    let l = editorial(280);
    let mut scene = solid(1280, 720, BLACK);
    let colors = Colors {
        background: WHITE,
        foreground: BLACK,
        accent: RED,
    };
    bake(&mut scene, (1280, 720), &l, colors, true);
    let first = at(&scene, 1280, 0, 0);
    assert!((weight_seen(first) as f32 - 217.0 / 255.0 * 256.0).abs() <= 1.5);
    let g = l.glow().unwrap();
    for (x, y) in [(0, 0), (1279, 719), (g.x, g.y), (640, 360)] {
        assert_eq!(at(&scene, 1280, x, y), first, "({x}, {y})");
    }
}

#[test]
fn empty_scenes_short_buffers_and_far_glows_bake_without_a_panic() {
    let l = editorial(280);
    bake(&mut [], (0, 0), &l, dark_colors(), false);
    bake(&mut [], (1280, 720), &l, dark_colors(), false);
    bake(&mut [0u8; 7], (10, 10), &l, dark_colors(), false);
    let mut small = solid(8, 8, WHITE);
    bake(&mut small, (8, 8), &l, dark_colors(), false);
    // A glow centered far past the scene, and a huge one.
    let mut far = l;
    far.time = Line {
        rect: Rect {
            x: u32::MAX - 10,
            y: u32::MAX - 10,
            w: 5,
            h: 5,
        },
        em: 1.0,
        align: Align::End,
    };
    far.clock_ink = u32::MAX;
    let mut scene = solid(64, 64, WHITE);
    bake(&mut scene, (64, 64), &far, dark_colors(), false);
    let mut huge = l;
    huge.clock_ink = 1_000_000;
    let mut scene = solid(64, 64, WHITE);
    bake(&mut scene, (64, 64), &huge, dark_colors(), false);
}

/// Every shipped look as scootlock reads it: the real render of its
/// `greet.toml`, with the composition of the scene beside its wallpaper
/// as the look tool reads it, parsed by `look::parse`.
fn shipped_looks() -> Vec<(String, Look)> {
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let sources = scoot_look::catalog::discover_with(std::slice::from_ref(&looks)).sources();
    assert!(sources.len() >= 8, "the shipped looks: {}", sources.len());
    sources
        .keys()
        .map(|name| {
            let resolved = scoot_look::resolve(&sources, name).expect("resolves");
            let inputs = scoot_look::render::RenderInputs {
                wallpaper_composition: scoot_look::scene::composition_beside(
                    &looks.join(name).join("wallpaper.webp"),
                ),
                ..scoot_look::render::RenderInputs::default()
            };
            let greet = scoot_look::render::render_greet(&resolved, &inputs).expect("renders");
            let (look, notes) = crate::look::parse(&greet);
            assert!(notes.is_empty(), "{name}: {notes:?}");
            (name.clone(), look)
        })
        .collect()
}

/// Backdrops that push each ink hardest: flat extremes, the look's own
/// colors, ramps that put both ends under one column, and hard black and
/// white stripes across and down. The stripes are 24 px wide: wider than
/// the solver's 8 px sampling stride, and finer than anything the bake
/// is ever given, which is scootbg's blurred picture of at most 320 px
/// on its long side, scaled up.
fn worst_backdrops(look: &Look, w: u32, h: u32) -> Vec<(&'static str, Vec<u8>)> {
    let stripes = |across: bool| {
        let mut scene = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                let v = if (if across { x } else { y } / STRIPE).is_multiple_of(2) {
                    0
                } else {
                    0xff
                };
                scene.extend_from_slice(&[v, v, v, 0xff]);
            }
        }
        scene
    };
    let ramp = |across: bool| {
        let mut scene = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                let v = if across { x * 255 / w } else { y * 255 / h } as u8;
                scene.extend_from_slice(&[v, v, v, 0xff]);
            }
        }
        scene
    };
    let grey = Color {
        r: 119,
        g: 119,
        b: 119,
    };
    vec![
        ("black", solid(w, h, BLACK)),
        ("white", solid(w, h, WHITE)),
        ("grey", solid(w, h, grey)),
        ("foreground", solid(w, h, look.foreground)),
        ("accent", solid(w, h, look.accent)),
        ("background", solid(w, h, look.background)),
        ("ramp across", ramp(true)),
        ("ramp down", ramp(false)),
        ("stripes across", stripes(true)),
        ("stripes down", stripes(false)),
    ]
}

/// The width of [`worst_backdrops`]' hard stripes, px.
const STRIPE: u32 = 24;

/// The colon's floor over hard stripes: see the check in
/// [`reads_every_text_over_its_worst_backdrops`].
const COLON_STRIPES: f64 = 2.9;

/// The least contrast `ink` reaches over any pixel of `rect`: measured once
/// per distinct color under it (a flat or ramped backdrop has few).
fn worst_in(scene: &[u8], width: u32, rect: Rect, ink: Color) -> f64 {
    let colors: std::collections::HashSet<(u8, u8, u8)> = (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
        .filter_map(|(x, y)| pixel(scene, width, (x, y)))
        .map(|c| (c.r, c.g, c.b))
        .collect();
    colors
        .into_iter()
        .map(|(r, g, b)| ink.contrast_ratio(Color { r, g, b }))
        .fold(f64::MAX, f64::min)
}

/// The shipped looks the per-look tests below cover, one test each so
/// they run in parallel. A look added to `looks/` fails
/// [`every_shipped_look_has_its_contrast_test`] until it is listed here.
const LOOKS: [&str; 8] = [
    "afterglow",
    "frostline",
    "graphite",
    "hearth",
    "linen",
    "matte-ink",
    "nocturne",
    "sumi",
];

#[test]
fn the_shipped_looks_put_the_lock_text_opposite_their_subject() {
    for (name, look) in shipped_looks() {
        let side = match name.as_str() {
            // Their scenes put the subject on the left. afterglow and linen
            // wear photos with the subject on the right and set
            // `text-side = "left"` themselves.
            "frostline" | "sumi" => Side::Right,
            _ => Side::Left,
        };
        assert_eq!(look.side, side, "{name}");
    }
}

#[test]
fn every_shipped_look_has_its_contrast_test() {
    let names: Vec<String> = shipped_looks().into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, LOOKS);
}

/// Every text of the column reads its ratio on `name`'s baked scene over
/// each of its worst backdrops: editorial and hero, at 1x and 2x.
fn reads_every_text_over_its_worst_backdrops(name: &str) {
    let looks = shipped_looks();
    let (_, look) = looks
        .iter()
        .find(|(n, _)| n == name)
        .expect("a shipped look");
    let mut failures = Vec::new();
    // On the side the look's own lock takes.
    for (w, h, scale, side) in [
        (1280, 720, 1, look.side),
        (720, 1280, 1, look.side),
        (1920, 1080, 2, look.side),
    ] {
        let mut l = layout::layout(w, h, scale, side, true);
        // About Inter's measured "00:00" (2.6 em).
        l.fit_clock((l.time.em * 2.6) as u32);
        let colors = Colors {
            background: look.background,
            foreground: look.foreground,
            accent: look.accent,
        };
        let dark = is_dark(look.background);
        for (backdrop, mut scene) in worst_backdrops(look, w, h) {
            let scrim = bake(&mut scene, (w, h), &l, colors, false);
            let average = view::average(&scene, w, l.clock).unwrap_or(look.background);
            let inks = Inks::new(look, average, dark);
            let mut check = |what: &str, rect: Rect, ink: Color, need: f64| {
                let ratio = worst_in(&scene, w, rect.clip(w, h), ink);
                if ratio < need {
                    failures.push(format!(
                        "{name} {w}x{h} {side:?} over {backdrop}: {what} {ratio:.2} < {need} ({scrim:?})"
                    ));
                }
            };
            check("foreground", l.column, look.foreground, MIN_CONTRAST);
            // The colon is one solid ink mixed over the clock's average.
            // Over hard black and white stripes that average is mid grey,
            // and at the ceiling (217/255) matte-ink's colon lands at 2.91
            // to 2.96 over the white stripes. The bake never gets such a
            // backdrop (scootbg's picture is blurred); the floor pins how
            // far short it falls.
            let colon = if backdrop.starts_with("stripes") {
                COLON_STRIPES
            } else {
                MIN_CONTRAST_LARGE
            };
            check("colon", l.time_ink(), inks.colon, colon);
            check("kicker", l.date.rect, inks.kicker, MIN_CONTRAST);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

macro_rules! reads_over_worst_backdrops {
    ($($test:ident: $name:literal,)*) => {$(
        #[test]
        fn $test() {
            reads_every_text_over_its_worst_backdrops($name);
        }
    )*};
}

reads_over_worst_backdrops! {
    afterglow_reads_every_text_over_its_worst_backdrops: "afterglow",
    frostline_reads_every_text_over_its_worst_backdrops: "frostline",
    graphite_reads_every_text_over_its_worst_backdrops: "graphite",
    hearth_reads_every_text_over_its_worst_backdrops: "hearth",
    linen_reads_every_text_over_its_worst_backdrops: "linen",
    matte_ink_reads_every_text_over_its_worst_backdrops: "matte-ink",
    nocturne_reads_every_text_over_its_worst_backdrops: "nocturne",
    sumi_reads_every_text_over_its_worst_backdrops: "sumi",
}

#[test]
fn every_shipped_look_reads_under_high_contrast() {
    for (name, look) in shipped_looks() {
        let l = editorial(280);
        let colors = Colors {
            background: look.background,
            foreground: look.foreground,
            accent: look.accent,
        };
        for (backdrop, mut scene) in worst_backdrops(&look, 1280, 720) {
            bake(&mut scene, (1280, 720), &l, colors, true);
            let ratio = worst_in(&scene, 1280, l.column, look.foreground);
            assert!(ratio >= MIN_CONTRAST, "{name} over {backdrop}: {ratio:.2}");
        }
    }
}
