//! The app color: stable, spread across hues, readable in every shipped
//! look, with the contrast math pinned against known WCAG pairs and the
//! hash and accents pinned against the design lab's twin.

use super::*;

const WHITE: Rgb = [255, 255, 255];
const BLACK: Rgb = [0, 0, 0];

fn gray(level: u8) -> Rgb {
    [level; 3]
}

fn hex(text: &str) -> Rgb {
    let byte = |i: usize| u8::from_str_radix(&text[1 + 2 * i..3 + 2 * i], 16).unwrap();
    [byte(0), byte(1), byte(2)]
}

fn to_hex(rgb: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Every (look, app, surface, foreground) an app color is drawn on: each
/// shipped look's palette, then each shell app's `colors.*` overrides over
/// it, as `scoot look apply` renders the fragments.
fn shipped_surfaces() -> Vec<(String, Rgb, Rgb)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .expect("the shipped looks")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("look.toml").is_file())
        .collect();
    dirs.sort();
    let mut out = Vec::new();
    for dir in &dirs {
        let text = std::fs::read_to_string(dir.join("look.toml")).unwrap();
        let table: toml::Table = text.parse().unwrap();
        let palette = table["palette"].as_table().unwrap();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        for app in ["scootnotify", "scootlaunch", "scootbar"] {
            let overrides = table
                .get("apps")
                .and_then(|apps| apps.get(app))
                .and_then(toml::Value::as_table);
            let role = |role: &str, fallback: &str| {
                let key = format!("colors.{role}");
                hex(overrides
                    .and_then(|o| o.get(&key))
                    .or_else(|| palette.get(role))
                    .or_else(|| palette.get(fallback))
                    .and_then(toml::Value::as_str)
                    .unwrap())
            };
            out.push((
                format!("{name}/{app}"),
                role("surface", "background"),
                role("foreground", "foreground"),
            ));
        }
    }
    assert!(dirs.len() >= 8, "every shipped look read: {}", dirs.len());
    out
}

#[test]
fn the_contrast_math_matches_known_wcag_pairs() {
    // The classic AA line: white on #767676 passes at 4.54, #777777 is just
    // under at 4.48.
    let pass = ratio(WHITE, gray(0x76));
    let fail = ratio(WHITE, gray(0x77));
    assert!((pass - 4.54).abs() < 0.01, "{pass}");
    assert!((fail - 4.48).abs() < 0.01, "{fail}");
    assert!(pass >= ACCENT_CONTRAST && fail < ACCENT_CONTRAST);
    assert!((ratio(WHITE, BLACK) - 21.0).abs() < 1e-9);
    assert!((ratio(WHITE, WHITE) - 1.0).abs() < 1e-9);
}

#[test]
fn the_contrast_math_agrees_with_the_look_checks() {
    for (a, b) in [
        ("#1b1d1c", "#f1efea"),
        ("#fbf8f1", "#2a2723"),
        ("#777777", "#ffffff"),
    ] {
        let here = ratio(hex(a), hex(b));
        let there = crate::contrast::ratio(a, b);
        assert!((here - there).abs() < 1e-12, "{a} {b}: {here} vs {there}");
    }
}

#[test]
fn the_hash_matches_the_labs_twin() {
    // lab/tests/signature.test.ts pins the same values: a change on
    // either side recolors every app, so it is never an accident.
    assert_eq!(name_hash(""), 0xab3e_7c0b);
    assert_eq!(name_hash("firefox"), name_hash("  FireFox "));
    assert_eq!(name_hash("firefox") % 360, 280);
    assert_eq!(name_hash("Screenshot") % 360, 250);
    assert_eq!(name_hash("foot") % 360, 345);
}

#[test]
fn accents_match_the_labs_twin() {
    // lab/tests/signature.test.ts pins the same three: afterglow's card
    // (surface #1b1d1c, foreground #f1efea) and linen's (#fbf8f1, #2a2723).
    let afterglow = (hex("#1b1d1c"), hex("#f1efea"));
    let linen = (hex("#fbf8f1"), hex("#2a2723"));
    let pin = |app: &str, (surface, fg): (Rgb, Rgb)| {
        let a = app_accent(app, surface, fg).unwrap();
        (to_hex(a.fill), to_hex(a.ink))
    };
    assert_eq!(
        [
            pin("Screenshot", afterglow),
            pin("foot", afterglow),
            pin("firefox", linen)
        ],
        [
            ("#a96dc3".into(), "#1b1d1c".into()),
            ("#c3639c".into(), "#1b1d1c".into()),
            ("#bb4f5c".into(), "#fbf8f1".into())
        ]
    );
}

#[test]
fn an_accent_is_a_pure_stable_function_of_the_name_and_look() {
    let (surface, fg) = (gray(0x1b), gray(0xf1));
    let a = app_accent("firefox", surface, fg).unwrap();
    assert_eq!(Some(a), app_accent("firefox", surface, fg));
    assert_eq!(Some(a), app_accent("  Firefox ", surface, fg));
    assert_eq!(Some(a), app_accent("org.mozilla.firefox", surface, fg));
    assert_ne!(
        Some(a.fill),
        app_accent("foot", surface, fg).map(|x| x.fill)
    );
}

#[test]
fn a_name_with_nothing_in_it_has_no_accent() {
    let (s, f) = (gray(0x20), WHITE);
    for name in ["", " ", "\t\n"] {
        assert_eq!(app_accent(name, s, f), None, "{name:?}");
    }
    for name in ["·", "日本語", "a\0b", ".", "a.", &"x".repeat(10_000)] {
        assert!(app_accent(name, s, f).is_some(), "{name:?}");
    }
}

#[test]
fn every_app_reads_on_every_shipped_surface() {
    let names: Vec<String> = (0..360)
        .map(|n| format!("app-{n}"))
        .chain(["Firefox", "Slack", "Screenshot", "foot", "UPower", "x"].map(String::from))
        .collect();
    for (look, surface, fg) in shipped_surfaces() {
        for name in &names {
            let accent = app_accent(name, surface, fg).unwrap();
            let tile = ratio(accent.fill, surface);
            let letter = ratio(accent.ink, accent.fill);
            assert!(
                tile >= TILE_CONTRAST && letter >= ACCENT_CONTRAST,
                "{look} {name}: tile {} is {tile:.2} on its surface, ink {letter:.2} on it",
                to_hex(accent.fill)
            );
        }
    }
}

#[test]
fn the_search_stays_inside_its_lightness_range_on_a_hopeless_surface() {
    // A mid-gray surface under mid-gray inks: no lightness meets both
    // bars, and the first candidate (L 0.60) comes back rather than nothing.
    let mid = gray(0x77);
    let accent = app_accent("firefox", mid, mid).unwrap();
    assert_eq!(
        accent.fill,
        oklch(0.60, ACCENT_CHROMA, f64::from(app_hue("firefox")))
    );
}

#[test]
fn oklch_maps_out_of_gamut_colors_by_chroma() {
    // A huge chroma comes back in gamut at the same lightness, never a
    // clipped hue; zero chroma is gray.
    let vivid = oklch(0.6, 0.5, 30.0);
    let gray60 = oklch(0.6, 0.0, 0.0);
    assert_eq!(gray60[0], gray60[1]);
    assert_eq!(gray60[1], gray60[2]);
    assert!(vivid[0] > vivid[2]);
    assert_eq!(oklch(1.0, 0.0, 0.0), WHITE);
    assert_eq!(oklch(0.0, 0.0, 0.0), BLACK);
    assert_eq!(oklch(7.0, 0.0, 0.0), WHITE);
    assert_eq!(oklch(-1.0, 0.0, 0.0), BLACK);
    let _ = oklch(0.5, 0.1, -720.0);
}

#[test]
fn the_hues_spread() {
    let bands: std::collections::BTreeSet<u32> = (0..200)
        .map(|n| name_hash(&format!("app{n}")) % 360 / 30)
        .collect();
    assert_eq!(
        bands.len(),
        12,
        "200 similar names reach every 30-degree band"
    );
}

#[test]
fn listed_apps_take_their_hue_and_others_land_on_thirty_degree_steps() {
    assert_eq!(app_hue("foot"), 345);
    assert_eq!(app_hue(" Claude "), 45);
    assert_eq!(app_hue("org.mozilla.firefox"), 15);
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..400 {
        let hue = app_hue(&format!("app{n}"));
        assert_eq!(hue % 30, HUE_OFFSET, "{hue}");
        assert!(hue < 360);
        seen.insert(hue);
    }
    assert_eq!(seen.len(), HUE_STEPS as usize, "every step is reached");
}

/// The per-look table of twelve accents is exact: every app's hue,
/// listed or not, is a step, and the step round-trips.
#[test]
fn every_hue_is_a_step_and_steps_round_trip() {
    for (app, hue) in KNOWN_HUES {
        assert_eq!(step_hue(hue_step(hue)), hue, "{app}");
    }
    for n in 0..400 {
        let hue = app_hue(&format!("app{n}"));
        assert_eq!(step_hue(hue_step(hue)), hue);
    }
    for index in 0..HUE_STEPS as usize {
        assert_eq!(hue_step(step_hue(index)), index);
    }
    assert_eq!(step_hue(HUE_STEPS as usize), step_hue(0));
    for hue in [0, 1, 14, 16, 359, 360, 720, u32::MAX] {
        assert!(hue_step(hue) < HUE_STEPS as usize, "{hue}");
    }
}

/// An unknown app's hue is never a near miss of a hand-picked one: it is
/// that exact hue (the same color as that app) or at least 30° away, so no
/// app reads as a slightly-off copy of foot or claude.
#[test]
fn fallback_hues_never_land_a_few_degrees_from_a_listed_hue() {
    let distance = |a: u32, b: u32| {
        let d = a.abs_diff(b) % 360;
        d.min(360 - d)
    };
    for step in 0..HUE_STEPS {
        let fallback = step * (360 / HUE_STEPS) + HUE_OFFSET;
        for (app, hue) in KNOWN_HUES {
            let d = distance(fallback, hue);
            assert!(d == 0 || d >= 30, "{fallback}° is {d}° from {app}'s {hue}°");
        }
    }
}

/// Each listed app family has a hue of its own: no two different apps in
/// the table share one, except the terminals and scoot's own pair, which
/// are deliberately one family each.
#[test]
fn listed_apps_do_not_share_hues_across_families() {
    fn family(app: &str) -> &str {
        match app {
            "foot" | "kitty" | "alacritty" | "wezterm" => "terminal",
            "scoot" | "scootnotify" => "scoot",
            other => other,
        }
    }
    for (i, (a, hue_a)) in KNOWN_HUES.iter().enumerate() {
        for (b, hue_b) in KNOWN_HUES.iter().skip(i + 1) {
            if family(a) != family(b) {
                assert_ne!(hue_a, hue_b, "{a} and {b} share {hue_a}°");
            }
        }
    }
}

/// The apps a desktop shows most read apart: their tiles are clearly
/// different colors on every shipped surface (no pair of the listed apps
/// within a small RGB distance).
#[test]
fn common_apps_have_clearly_different_colors_on_every_shipped_surface() {
    let apps = [
        "foot",
        "scoot",
        "claude",
        "firefox",
        "thunderbird",
        "spotify",
        "discord",
        "UPower",
        "code",
    ];
    for (name, surface, fg) in shipped_surfaces() {
        let fills: Vec<Rgb> = apps
            .iter()
            .map(|app| app_accent(app, surface, fg).expect("an accent").fill)
            .collect();
        for (i, a) in fills.iter().enumerate() {
            for (j, b) in fills.iter().enumerate().skip(i + 1) {
                let d = |k: usize| (f64::from(a[k]) - f64::from(b[k])).powi(2);
                let distance = (d(0) + d(1) + d(2)).sqrt();
                assert!(
                    distance >= 40.0,
                    "{name}: {} and {} are {distance:.0} apart",
                    apps[i],
                    apps[j]
                );
            }
        }
    }
}

/// One app, one key: a desktop id, its reverse-DNS form, its short name
/// and a `.desktop` file name all color the same.
#[test]
fn desktop_ids_reverse_dns_and_short_names_agree() {
    let (s, f) = ([0x1b, 0x1d, 0x1c], [0xf1, 0xef, 0xea]);
    for group in [
        &[
            "org.gnome.Nautilus",
            "nautilus",
            "Nautilus",
            "org.gnome.Nautilus.desktop",
            " org.gnome.Nautilus ",
        ][..],
        &["code", "Code", "code.desktop", "com.visualstudio.code"][..],
        &["org.mozilla.firefox", "firefox", "firefox.desktop"][..],
        &["io.element.Element", "element", "Element"][..],
    ] {
        let first = app_accent(group[0], s, f);
        for name in group {
            assert_eq!(app_accent(name, s, f), first, "{name} vs {}", group[0]);
        }
    }
    assert_eq!(app_key("org.gnome.Nautilus.desktop"), "Nautilus");
    assert_eq!(app_key("Visual Studio Code"), "Visual Studio Code");
    assert_eq!(app_key("日本語.desktop"), "日本語");
    assert_eq!(app_key("é.DESKTOP"), "é");
}

/// Only a reverse-DNS id keys on its last segment: whitespace, fewer than
/// three segments, an empty segment or a last segment that does not start
/// with a letter keep the whole name, so a version, a file name or a
/// two-part brand never collapses onto a common word.
#[test]
fn only_reverse_dns_ids_key_on_their_last_segment() {
    for (name, key) in [
        ("Thunderbird 128.3", "Thunderbird 128.3"),
        ("Element.io", "Element.io"),
        ("python3.12", "python3.12"),
        ("notes.txt", "notes.txt"),
        ("app.v2.10", "app.v2.10"),
        ("org..Nautilus", "org..Nautilus"),
        ("org.gnome. Nautilus", "org.gnome. Nautilus"),
        ("foo.", "foo."),
        (".", "."),
        (".desktop", ".desktop"),
        ("a.b.c", "c"),
        ("com.visualstudio.code", "code"),
        ("org.gnome.Nautilus", "Nautilus"),
    ] {
        assert_eq!(app_key(name), key, "{name}");
    }
    let (s, f) = ([0x1b, 0x1d, 0x1c], [0xf1, 0xef, 0xea]);
    // A version suffix never makes Thunderbird share "3"'s color by accident:
    // it keys on its whole name, its own stable color.
    assert_eq!(app_hue("Thunderbird 128.3"), app_hue("thunderbird 128.3"));
    assert_ne!(app_key("python3.12"), "12");
    assert!(app_accent("python3.12", s, f).is_some());
}

/// The ring tint's sweep, pinned against the lab's twin through one shared
/// fixture (`lab/tests/fixtures/ring-tint-sweep.json`, read by
/// `lab/tests/signature.test.ts` too): every one of the twelve hue steps
/// and a few real app ids, for the shipped looks' focus colors, at the
/// tints the looks choose from. `SCOOT_REGEN_RING_SWEEP=1` rewrites it.
#[test]
fn the_ring_tint_sweep_matches_the_lab_fixture() {
    const ACCENTS: [&str; 3] = ["#fd8c60", "#2f5596", "#d97a54"];
    const TINTS: [f64; 5] = [0.25, 0.35, 0.4, 0.5, 1.0];
    const APPS: [&str; 8] = [
        "code",
        "discord",
        "spotify",
        "org.gnome.Nautilus",
        "firefox",
        "foot",
        "steam",
        "gimp",
    ];
    let mut entries = Vec::new();
    for accent in ACCENTS {
        for t in TINTS {
            for step in 0..HUE_STEPS as usize {
                let hue = step_hue(step);
                let ring = rotate_toward_hue(hex(accent), f64::from(hue), t);
                entries.push(serde_json::json!({
                    "accent": accent, "t": t, "hue": hue, "ring": to_hex(ring),
                }));
            }
            for app in APPS {
                let hue = app_hue(app);
                let ring = rotate_toward_hue(hex(accent), f64::from(hue), t);
                entries.push(serde_json::json!({
                    "accent": accent, "t": t, "app": app, "hue": hue, "ring": to_hex(ring),
                }));
            }
        }
    }
    let ours = serde_json::to_string_pretty(&entries).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../lab/tests/fixtures/ring-tint-sweep.json");
    if std::env::var_os("SCOOT_REGEN_RING_SWEEP").is_some() {
        std::fs::write(&path, &ours).unwrap();
    }
    let theirs = std::fs::read_to_string(&path).expect("the shared fixture");
    assert_eq!(
        ours, theirs,
        "regenerate with SCOOT_REGEN_RING_SWEEP=1, then run the lab tests"
    );
}

#[test]
fn rotating_the_hue_keeps_lightness_and_never_goes_gray() {
    let lab = |rgb: Rgb| {
        linear_to_oklab(
            srgb_to_linear(rgb[0]),
            srgb_to_linear(rgb[1]),
            srgb_to_linear(rgb[2]),
        )
    };
    for accent in [hex("#fd8c60"), hex("#2f5596")] {
        let [l0, a0, b0] = lab(accent);
        let c0 = a0.hypot(b0);
        for step in 0..HUE_STEPS as usize {
            for t in [0.25, 0.5, 1.0] {
                let [l, a, b] = lab(rotate_toward_hue(accent, f64::from(step_hue(step)), t));
                assert!((l - l0).abs() < 0.01, "lightness moved: {l0} -> {l}");
                // The gamut map may lower the chroma; it never collapses it.
                assert!(
                    a.hypot(b) > c0 * 0.5,
                    "the ring went gray: {c0} -> {}",
                    a.hypot(b)
                );
            }
        }
    }
}

#[test]
fn rotation_edges_are_the_accent_and_the_hue() {
    let accent = hex("#fd8c60");
    // t = 0 is the accent, up to one byte of round trip.
    let same = rotate_toward_hue(accent, 200.0, 0.0);
    assert!(
        same.iter().zip(accent).all(|(a, b)| a.abs_diff(b) <= 1),
        "{same:?}"
    );
    assert_eq!(rotate_toward_hue(accent, 200.0, f64::NAN), same);
    assert_eq!(
        rotate_toward_hue(accent, 200.0, 7.0),
        rotate_toward_hue(accent, 200.0, 1.0)
    );
    let gray_ring = rotate_toward_hue(gray(128), 200.0, 1.0);
    assert!(
        gray_ring.iter().all(|c| c.abs_diff(128) <= 1),
        "{gray_ring:?}"
    );
}

#[test]
fn a_hue_that_is_not_finite_returns_the_accent() {
    for hue in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(rotate_toward_hue(hex("#fd8c60"), hue, 0.5), hex("#fd8c60"));
    }
}

/// The ring chroma's sweep, pinned against the lab's twin through one
/// shared fixture (`lab/tests/fixtures/ring-chroma-sweep.json`, read by
/// `lab/tests/signature.test.ts` too): the shipped looks' focus colors and
/// a few gamut-edge primaries at the shares a look chooses from.
/// `SCOOT_REGEN_RING_SWEEP=1` rewrites it.
#[test]
fn the_ring_chroma_sweep_matches_the_lab_fixture() {
    const COLORS: [&str; 10] = [
        "#fd8c60", "#ffb199", "#7170ff", "#d97a54", "#2f5596", "#e68e0d", "#7da6ff", "#dcd7ba",
        "#ff00ff", "#0000ff",
    ];
    const SHARES: [f64; 6] = [0.0, 0.25, 0.5, 0.7, 0.85, 1.0];
    let mut entries = Vec::new();
    for color in COLORS {
        for k in SHARES {
            entries.push(serde_json::json!({
                "color": color, "k": k, "ring": to_hex(scale_chroma(hex(color), k)),
            }));
        }
    }
    let ours = serde_json::to_string_pretty(&entries).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../lab/tests/fixtures/ring-chroma-sweep.json");
    if std::env::var_os("SCOOT_REGEN_RING_SWEEP").is_some() {
        std::fs::write(&path, &ours).unwrap();
    }
    let theirs = std::fs::read_to_string(&path).expect("the shared fixture");
    assert_eq!(
        ours, theirs,
        "regenerate with SCOOT_REGEN_RING_SWEEP=1, then run the lab tests"
    );
}

#[test]
fn scaling_the_chroma_keeps_lightness_and_hue_and_one_is_the_color() {
    let lch = |rgb: Rgb| {
        let [l, a, b] = linear_to_oklab(
            srgb_to_linear(rgb[0]),
            srgb_to_linear(rgb[1]),
            srgb_to_linear(rgb[2]),
        );
        (l, a.hypot(b), b.atan2(a))
    };
    for color in [hex("#fd8c60"), hex("#2f5596"), hex("#7170ff")] {
        assert_eq!(scale_chroma(color, 1.0), color);
        assert_eq!(scale_chroma(color, 1.5), color);
        assert_eq!(scale_chroma(color, f64::NAN), color);
        let (l0, c0, h0) = lch(color);
        for k in [0.25, 0.5, 0.7] {
            let (l, c, h) = lch(scale_chroma(color, k));
            assert!((l - l0).abs() < 0.01, "lightness moved: {l0} -> {l}");
            assert!((c - c0 * k).abs() < 0.01, "chroma {c} for {k} of {c0}");
            assert!((h - h0).abs() < 0.05, "hue moved: {h0} -> {h}");
        }
        let (_, gray, _) = lch(scale_chroma(color, -1.0));
        assert!(gray < 0.005, "below 0 is gray: {gray}");
    }
}
