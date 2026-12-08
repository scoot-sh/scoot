//! The look layer's tests: defaults, the merge, and refusals.

use super::*;

#[test]
fn garbage_is_defaults_with_a_note() {
    let (look, notes) = parse("not toml [[[\n");
    assert_eq!(look, Look::default());
    assert_eq!(notes.len(), 1);
}

#[test]
fn an_empty_fragment_is_the_defaults() {
    let (look, notes) = parse("");
    assert_eq!(look, Look::default());
    assert!(notes.is_empty());
}

#[test]
fn every_key_lands() {
    let (look, notes) = parse(
        "font = \"DejaVu Sans\"\nfont-size = 15\nopacity = 0.8\nradius = 4\n\
         [colors]\nbackground = \"#101010\"\nforeground = \"#f0f0f0\"\ndim = \"#505050\"\n\
         accent = \"#ff0000\"\nurgent = \"#00ff00\"\nsurface = \"#202020\"\n\
         hover = \"#0000ff\"\nfocus = \"#ffff00\"\nborder = \"#123456\"\n\
         accent-fg = \"#654321\"\nselection = \"#00ffff\"\n\
         selection-text = \"#ff00ff\"\nmatch = \"#f0f000\"\n\
         [icons]\ntheme = \"Papirus\"\n",
    );
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.theme.background, Color::parse("#ff00ff").unwrap());
    assert_eq!(look.theme.foreground, Color::parse("#f0f0f0").unwrap());
    assert_eq!(look.theme.dim, Color::parse("#505050").unwrap());
    // Links and the progress fill keep `accent`: `selection` (a row fill
    // elsewhere) draws nothing on a card.
    assert_eq!(look.theme.accent, Color::parse("#ff0000").unwrap());
    assert_eq!(look.theme.urgent, Color::parse("#00ff00").unwrap());
    assert_eq!(look.theme.hover, Color::parse("#f0f000").unwrap());
    assert_eq!(look.surface, Color::parse("#202020").unwrap());
    assert_eq!(look.focus, Color::parse("#ffff00").unwrap());
    assert_eq!(look.border, Color::parse("#123456").unwrap());
    assert_eq!(look.font_size_px, 15.0);
    assert_eq!(look.opacity, 0.8);
    assert_eq!(look.radius, 4);
    assert_eq!(look.font_family, "DejaVu Sans");
    assert_eq!(look.icon_theme, "Papirus");
}

#[test]
fn refused_keys_keep_defaults_and_are_named() {
    // `not-a-key` rides top-level (TOML keys precede the first table);
    // the `[other]` table is one refusal for the whole table.
    let (look, notes) = parse(
        "not-a-key = 1\n[colors]\nbackground = \"red\"\nforeground = \"#gggggg\"\n\
         [other]\nbackground = \"#101010\"\n",
    );
    assert_eq!(look.theme.background, Look::default().theme.background);
    assert_eq!(look.theme.foreground, Look::default().theme.foreground);
    assert_eq!(notes.len(), 4, "{notes:?}");
    assert!(notes.iter().any(|note| note.contains("not-a-key")));
    assert!(notes.iter().any(|note| note.contains("colors.background")));
    assert!(notes.iter().any(|note| note.contains("colors.foreground")));
    assert!(notes.iter().any(|note| note.contains("other")));
}

#[test]
fn hostile_input_never_panics() {
    for hostile in [
        "font-size = -3\nradius = -9\nopacity = 2.5\n",
        "font = \"a\0b\"\n[colors]\nbackground = \"#12345\"\n",
        "[colors]\nbackground = 3\nforeground = [\"#101010\"]\n",
        "[icons]\ntheme = \"../evil\"\ntheme = \".hidden\"\n",
        "opacity = \"opaque\"\nfont-size = 1.5\n",
        "[colors]\nborder = \"#1234567890abcdef\"\n",
    ] {
        let (look, notes) = parse(hostile);
        assert!(!notes.is_empty(), "{hostile:?}");
        let _ = look;
    }
    let (look, notes) = parse("[colors]\n");
    assert_eq!(look, Look::default());
    assert!(notes.is_empty());
}

#[test]
fn a_bom_is_not_hostile() {
    // TOML accepts the byte-order mark: the fragment parses, and the
    // key lands.
    let (look, notes) = parse("\u{feff}[colors]\nbackground = \"#101010\"\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.theme.background, Color::parse("#101010").unwrap());
}

#[test]
fn the_low_border_is_its_own_role() {
    // `border` lands apart from `dim` and `focus`: the low-urgency ring
    // is neither the muted text nor the normal ring.
    let (look, notes) = parse("[colors]\nborder = \"#112233\"\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.border, Color::parse("#112233").unwrap());
    assert_eq!(look.focus, Look::default().focus);
    assert_eq!(look.theme.dim, Look::default().theme.dim);
}

#[test]
fn the_depth_keys_land_and_default_to_off() {
    let defaults = Look::default();
    assert_eq!(defaults.shadow, ShadowStyle::None);
    assert_eq!(defaults.fill, FillStyle::Solid);
    assert!(defaults.shadow.spec().is_none(), "none builds nothing");
    for (name, style) in [
        ("none", ShadowStyle::None),
        ("soft", ShadowStyle::Soft),
        ("deep", ShadowStyle::Deep),
        ("glow", ShadowStyle::Glow),
    ] {
        let (look, notes) = parse(&format!("shadow = \"{name}\"\nfill = \"gradient\"\n"));
        assert!(notes.is_empty(), "{name}: {notes:?}");
        assert_eq!(look.shadow, style);
        assert_eq!(look.fill, FillStyle::Gradient);
        assert_eq!(look.shadow.spec().is_some(), style != ShadowStyle::None);
    }
}

#[test]
fn a_refused_depth_value_is_reported_and_ignored_never_fatal() {
    for text in [
        "shadow = \"huge\"",
        "shadow = 3",
        "shadow = \"Soft\"",
        "fill = \"rainbow\"",
        "fill = true",
    ] {
        let (look, notes) = parse(&format!("radius = 5\n{text}\n"));
        assert_eq!(look.shadow, ShadowStyle::None, "{text}");
        assert_eq!(look.fill, FillStyle::Solid, "{text}");
        assert_eq!(look.radius, 5, "{text}");
        assert_eq!(notes.len(), 1, "{text}: {notes:?}");
        assert!(
            notes[0].contains("shadow") || notes[0].contains("fill"),
            "{notes:?}"
        );
    }
}

#[test]
fn the_shadow_styles_are_ordered_by_weight() {
    let spec = |style: ShadowStyle| style.spec().expect("a shadow");
    let (soft, deep, glow) = (
        spec(ShadowStyle::Soft),
        spec(ShadowStyle::Deep),
        spec(ShadowStyle::Glow),
    );
    assert!(soft.blur < deep.blur && soft.alpha < deep.alpha);
    assert_eq!((glow.offset_x, glow.offset_y), (0, 0), "a glow is centered");
    assert!(
        soft.offset_y > 0 && deep.offset_y > soft.offset_y,
        "shadows fall down"
    );
}

#[test]
fn a_gradient_puts_the_light_at_the_top_for_either_polarity() {
    let mut look = Look {
        surface: Color::parse("#101010").unwrap(),
        ..Look::default()
    };
    assert_eq!(
        look.fill_stops(),
        (look.surface, look.surface),
        "solid is flat"
    );
    look.fill = FillStyle::Gradient;
    let (top, bottom) = look.fill_stops();
    assert_eq!(bottom, look.surface);
    assert!(top.luminance() > bottom.luminance(), "dark: lightened top");
    look.surface = Color::parse("#f0f0f0").unwrap();
    let (top, bottom) = look.fill_stops();
    assert_eq!(top, look.surface);
    assert!(
        top.luminance() > bottom.luminance(),
        "light: darkened bottom"
    );
    // The text keeps its contrast across the card: the shift is small.
    let ink = Color::parse("#f5ead6").unwrap();
    look.surface = Color::parse("#0e0e0e").unwrap();
    let (top, bottom) = look.fill_stops();
    assert!(ink.contrast_ratio(top) > 4.5 && ink.contrast_ratio(bottom) > 4.5);
}

#[test]
fn a_fragment_without_motion_moves_nothing() {
    let (look, notes) = parse("radius = 8\n");
    assert!(notes.is_empty());
    assert_eq!(look.motion, MotionTokens::default());
    assert_eq!(look.motion.curve, Curve::None);
    assert_eq!(look.motion.timing(), Timing::NONE);
}

#[test]
fn every_motion_key_lands() {
    let (look, notes) = parse(
        "motion = \"spring\"\nmotion-duration-ms = 380\nmotion-bounce = 0.25\n\
         [card]\nenter = \"drop\"\nexit = \"scale\"\n",
    );
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.motion.curve, Curve::Spring);
    assert_eq!(look.motion.duration_ms, 380);
    assert_eq!(look.motion.bounce, 0.25);
    assert_eq!(look.motion.enter, CardMotion::Drop);
    assert_eq!(look.motion.exit, CardMotion::Scale);
    assert!(look.motion.timing().active());
}

#[test]
fn an_integer_bounce_is_a_bounce() {
    let (look, notes) = parse("motion-bounce = 1\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.motion.bounce, 1.0);
}

#[test]
fn bad_motion_values_are_named_and_ignored() {
    let (look, notes) = parse(
        "motion = \"bouncy\"\nmotion-duration-ms = 99999\nmotion-bounce = 4.0\n\
         [card]\nenter = \"spin\"\nexit = 3\nleave = \"fade\"\n",
    );
    assert_eq!(look.motion, MotionTokens::default());
    for key in [
        "motion",
        "motion-duration-ms",
        "motion-bounce",
        "card.enter",
        "card.exit",
        "card.leave",
    ] {
        assert!(
            notes.iter().any(|note| note.contains(&format!("`{key}`"))),
            "{key}: {notes:?}"
        );
    }
    assert_eq!(notes.len(), 6, "{notes:?}");
}

#[test]
fn card_that_is_not_a_table_is_skipped() {
    let (look, notes) = parse("card = \"slide\"\n");
    assert_eq!(look.motion, MotionTokens::default());
    assert_eq!(notes.len(), 1, "{notes:?}");
}

#[test]
fn a_zero_duration_or_none_is_no_motion() {
    for text in [
        "motion = \"none\"\nmotion-duration-ms = 300\n",
        "motion = \"spring\"\nmotion-duration-ms = 0\n",
    ] {
        let (look, notes) = parse(text);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(look.motion.timing(), Timing::NONE, "{text}");
    }
}

#[test]
fn motion_tokens_clamp_even_when_built_by_hand() {
    let tokens = MotionTokens {
        curve: Curve::Spring,
        duration_ms: u32::MAX,
        bounce: f32::NAN,
        ..MotionTokens::default()
    };
    let timing = tokens.timing();
    assert_eq!(
        timing.duration(),
        std::time::Duration::from_millis(u64::from(scootui::motion::MAX_DURATION_MS))
    );
}

#[test]
fn a_fragment_without_card_styles_or_a_title_table_styles_nothing() {
    let (look, notes) = parse("radius = 8\n[card]\nenter = \"fade\"\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.mark, CardMark::None);
    assert_eq!(look.shape, CardShape::Rounded);
    assert!(look.app_accent, "app accents are on by default");
    assert_eq!(look.title_weight, 600);
    assert_eq!(look.title_spacing, 0);
    assert_eq!(look.card_radius(Some(8)), 8);
    assert_eq!(look.title_strikes(), 2);
}

#[test]
fn every_card_style_and_title_key_lands() {
    let (look, notes) = parse(
        "[card]\nmark = \"badge\"\nshape = \"pill\"\napp-accent = true\n\
         [title]\nweight = 800\nspacing = 2\n",
    );
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.mark, CardMark::Badge);
    assert_eq!(look.shape, CardShape::Pill);
    assert!(look.app_accent);
    assert_eq!(look.title_weight, 800);
    assert_eq!(look.title_spacing, 2);
    // The pill ignores the configured radius; the paint cuts it to the card.
    assert_eq!(look.card_radius(Some(8)), style::PILL_RADIUS);
    assert_eq!(look.title_strikes(), 3);
    assert_eq!(look.title_tracking(), 2.0);
}

#[test]
fn bad_card_style_and_title_values_are_named_and_ignored() {
    for (text, key) in [
        ("[card]\nmark = \"ribbon\"\n", "card.mark"),
        ("[card]\nmark = 3\n", "card.mark"),
        ("[card]\nshape = \"round\"\n", "card.shape"),
        ("[card]\napp-accent = \"yes\"\n", "card.app-accent"),
        ("[card]\napp-accent = 1\n", "card.app-accent"),
        ("[title]\nweight = 50\n", "title.weight"),
        ("[title]\nweight = 901\n", "title.weight"),
        ("[title]\nweight = \"bold\"\n", "title.weight"),
        ("[title]\nspacing = 9\n", "title.spacing"),
        ("[title]\nspacing = -3\n", "title.spacing"),
        ("[title]\nspacing = 0.5\n", "title.spacing"),
        ("[title]\nfamily = \"x\"\n", "title.family"),
    ] {
        let (look, notes) = parse(text);
        assert_eq!(look, Look::default(), "{text}");
        assert!(
            notes.len() == 1 && notes[0].contains(key),
            "{text}: {notes:?}"
        );
    }
    let (look, notes) = parse("title = 3\n");
    assert_eq!(look, Look::default());
    assert!(notes[0].contains("not a table"), "{notes:?}");
}

#[test]
fn title_numbers_clamp_even_when_the_grammar_is_skipped() {
    let mut look = Look::default();
    let mut notes = Vec::new();
    for (value, weight, spacing) in [(i64::MAX, 900, 8), (i64::MIN, 100, -2)] {
        Slot::TitleWeight(&mut look.title_weight).set(
            &toml::Value::Integer(value),
            "title.weight",
            &mut notes,
        );
        Slot::TitleSpacing(&mut look.title_spacing).set(
            &toml::Value::Integer(value),
            "title.spacing",
            &mut notes,
        );
        assert_eq!((look.title_weight, look.title_spacing), (weight, spacing));
    }
}

#[test]
fn the_card_radius_is_the_files_over_the_looks() {
    let (look, _) = parse("radius = 14\n");
    assert_eq!(look.card_radius(None), 14, "the look's, with no file key");
    assert_eq!(look.card_radius(Some(3)), 3, "the file's key wins");
    assert_eq!(look.card_radius(Some(0)), 0, "a square file key is a key");
    assert_eq!(Look::default().card_radius(None), DEFAULT_RADIUS);
    let (pill, _) = parse("radius = 14\n[card]\nshape = \"pill\"\n");
    assert_eq!(pill.card_radius(None), style::PILL_RADIUS);
    assert_eq!(pill.card_radius(Some(3)), style::PILL_RADIUS);
}

#[test]
fn the_resolved_font_file_lands_as_a_path() {
    let (look, notes) =
        parse("font = \"DejaVu Sans\"\nfont-file = \"/store/fonts/DejaVu Sans.ttf\"\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.font_family, "DejaVu Sans");
    assert_eq!(
        look.font_file.as_deref(),
        Some(std::path::Path::new("/store/fonts/DejaVu Sans.ttf"))
    );
    // Absent: none, and the family is looked for in the directories.
    let (look, notes) = parse("font = \"DejaVu Sans\"\n");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(look.font_file, None);
}

#[test]
fn a_bad_font_file_is_a_note_and_no_file() {
    for hostile in [
        "font-file = \"relative.ttf\"\n",
        "font-file = \"\"\n",
        "font-file = 3\n",
        "font-file = [\"/a.ttf\"]\n",
        "font-file = \"/a\\u0000b.ttf\"\n",
    ] {
        let (look, notes) = parse(hostile);
        assert_eq!(look.font_file, None, "{hostile:?}");
        assert_eq!(notes.len(), 1, "{hostile:?}: {notes:?}");
        assert!(notes[0].contains("font-file"), "{notes:?}");
    }
    let long = format!("font-file = \"/{}\"\n", "a".repeat(5000));
    let (look, notes) = parse(&long);
    assert_eq!(look.font_file, None);
    assert_eq!(notes.len(), 1, "{notes:?}");
}

/// Links and the progress bar, per shipped look, read the way the cards
/// draw them (the rendered `notify.toml` through `parse`): link text
/// (`accent`) clears the 4.5:1 text bar on the card, and the progress fill
/// stands off its track by the 3:1 UI bar.
#[test]
fn links_and_progress_read_in_every_shipped_look() {
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = scoot_look::catalog::discover_ordered(&[(looks, scoot_look::Origin::Shipped)]);
    let sources = catalog.sources();
    assert_eq!(sources.len(), 8, "{:?}", catalog.notes);
    for name in sources.keys() {
        let resolved = scoot_look::resolve(&sources, name).expect("a shipped look resolves");
        let fragment = scoot_look::render_notify(&resolved, &scoot_look::RenderInputs::default())
            .expect("notify.toml renders");
        let (look, notes) = parse(&fragment);
        assert!(notes.is_empty(), "{name}: {notes:?}");
        let link = look.theme.accent.contrast_ratio(look.surface);
        assert!(
            link >= 4.5,
            "{name}: link text on the card is {link:.2}:1 (bar 4.5)"
        );
        let progress = look.theme.accent.contrast_ratio(look.progress_track());
        assert!(
            progress >= 3.0,
            "{name}: progress fill on its track is {progress:.2}:1 (bar 3.0)"
        );
        // The capsule's ring: the track must show on the card (it is all
        // there is at 0%), and the arc must still stand off it.
        let track = look.surface.mix(look.theme.foreground, RING_TRACK_ALPHA);
        let on_card = track.contrast_ratio(look.surface);
        let arc = look.theme.accent.contrast_ratio(track);
        assert!(
            on_card >= 1.5 && arc >= 2.0,
            "{name}: ring track {on_card:.2}:1 on the card (bar 1.5), arc {arc:.2}:1 on it (bar 2.0)"
        );
    }
}

/// The app-color wash keeps every card ink legible in every shipped look,
/// for a spread of app hues: the summary (foreground) at 4.5:1 on the
/// washed top of the fill, and the body ink the card resolves (dim, or the
/// foreground where dim falls short) at 4.5:1 on both stops. The lit edge
/// draws on dark looks only.
#[test]
fn the_wash_and_the_lit_edge_keep_the_text_legible_in_every_shipped_look() {
    use crate::bus::hints::Urgency;
    use crate::view::layout::{
        EDGE_LIGHT_ALPHA, Inks, PAD, TILE_GAP, TILE_PX, card_wash, fill_extremes, wash_at,
    };
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = scoot_look::catalog::discover_ordered(&[(looks, scoot_look::Origin::Shipped)]);
    let sources = catalog.sources();
    let mut dark = 0;
    for name in sources.keys() {
        let resolved = scoot_look::resolve(&sources, name).expect("a shipped look resolves");
        let fragment = scoot_look::render_notify(&resolved, &scoot_look::RenderInputs::default())
            .expect("notify.toml renders");
        let (look, _) = parse(&fragment);
        for app in [
            "foot", "scoot", "claude", "Firefox", "UPower", "Slack", "cargo", "mpv",
        ] {
            let accent = scootui::app_color::app_accent(app, look.surface, look.theme.foreground)
                .map_or(look.theme.accent, |accent| accent.fill);
            let fill = look.fill_stops();
            let wash = card_wash(&look, accent);
            // Where the text column begins, the strongest wash under any text.
            let alpha = wash_at(PAD + TILE_PX + TILE_GAP, 400);
            let inks = Inks::of(&look, Urgency::Normal, fill, fill, (wash, alpha));
            for (stop, color) in ["top", "bottom", "washed text edge"]
                .into_iter()
                .zip(fill_extremes(fill, wash, alpha))
            {
                let title = look.theme.foreground.contrast_ratio(color);
                assert!(title >= 4.5, "{name} {app} {stop}: summary {title:.2}:1");
                let body = inks.body.contrast_ratio(color);
                assert!(body >= 4.5, "{name} {app} {stop}: body {body:.2}:1");
            }
            let is_dark = look.surface.luminance() < crate::view::layout::EDGE_LIGHT_MAX_LUMINANCE;
            assert_eq!(
                inks.edge,
                if is_dark { EDGE_LIGHT_ALPHA } else { 0 },
                "{name}"
            );
            dark += usize::from(is_dark && app == "foot");
        }
    }
    assert!(dark >= 1, "at least one shipped look is dark");
}

/// A notification-center group's block (the panel's fill lifted, the
/// app's wash across its left) keeps every ink legible in every shipped
/// look, for a spread of app hues, normal and critical: the summary and
/// the app name (foreground), the quiet ink the layout resolves (times,
/// the count, the peek) and the body ink, at 4.5:1 on every fill text sits
/// on (either fill stop, bare and washed where the text column starts,
/// plain, hovered and focused, and under a critical row's urgent tint);
/// the critical "!" disc at 3:1 on the ring of block color around it.
#[test]
fn the_center_group_block_keeps_its_text_legible_in_every_shipped_look() {
    use crate::center::layout::{BLOCK_PAD, INDENT, group_bases, quiet_ink};
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = scoot_look::catalog::discover_ordered(&[(looks, scoot_look::Origin::Shipped)]);
    let sources = catalog.sources();
    let mut checked = 0;
    for name in sources.keys() {
        let resolved = scoot_look::resolve(&sources, name).expect("a shipped look resolves");
        let fragment = scoot_look::render_notify(&resolved, &scoot_look::RenderInputs::default())
            .expect("notify.toml renders");
        let (look, _) = parse(&fragment);
        assert!(look.app_accent, "{name}: app accents on by default");
        // The default 400 px panel with a 1 px ring: the block is a gap in
        // from the ring either side, its text column past the tile.
        let block_w = 400 - 2 * (1 + crate::center::layout::GAP);
        let text_at = BLOCK_PAD + INDENT;
        let fg = look.theme.foreground;
        let urgent = scootui::app_color::Accent::on(look.theme.urgent, fg, look.surface);
        for app in [
            "foot", "scoot", "claude", "Firefox", "UPower", "Slack", "cargo", "mpv",
        ] {
            let accent = scootui::app_color::app_accent(app, look.surface, fg).expect("an accent");
            for critical in [false, true] {
                let bases = group_bases(&look, Some(accent.fill), text_at, block_w, critical);
                let quiet = quiet_ink(&look, &bases);
                let body = if bases
                    .iter()
                    .all(|base| look.body_ink().contrast_ratio(*base) >= 4.5)
                {
                    look.body_ink()
                } else {
                    fg
                };
                for base in &bases {
                    let title = fg.contrast_ratio(*base);
                    assert!(
                        title >= 4.5,
                        "{name} {app} {critical}: summary {title:.2}:1 on {base}"
                    );
                    let q = quiet.contrast_ratio(*base);
                    assert!(
                        q >= 4.5,
                        "{name} {app} {critical}: quiet {q:.2}:1 on {base}"
                    );
                    let b = body.contrast_ratio(*base);
                    assert!(b >= 4.5, "{name} {app} {critical}: body {b:.2}:1 on {base}");
                }
                if critical {
                    let block = look
                        .surface
                        .mix(fg, crate::center::layout::block_alpha(&look));
                    let disc = urgent.fill.contrast_ratio(block);
                    assert!(
                        disc >= 3.0,
                        "{name} {app}: badge {disc:.2}:1 on its ring {block}"
                    );
                }
            }
        }
        checked += 1;
    }
    assert!(checked >= 8, "{checked}");
}

/// A critical card's "!" badge reads in every shipped look: the urgent
/// disc at 3:1 on the card it sits on (WCAG's graphical-object bar), and
/// the "!" on it at 4.5:1.
#[test]
fn the_critical_badge_reads_in_every_shipped_look() {
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = scoot_look::catalog::discover_ordered(&[(looks, scoot_look::Origin::Shipped)]);
    let sources = catalog.sources();
    let mut checked = 0;
    for name in sources.keys() {
        let resolved = scoot_look::resolve(&sources, name).expect("a shipped look resolves");
        let fragment = scoot_look::render_notify(&resolved, &scoot_look::RenderInputs::default())
            .expect("notify.toml renders");
        let (look, _) = parse(&fragment);
        let badge =
            scootui::app_color::Accent::on(look.theme.urgent, look.theme.foreground, look.surface);
        for stop in [look.fill_stops().0, look.fill_stops().1] {
            let disc = badge.fill.contrast_ratio(stop);
            assert!(
                disc >= 3.0,
                "{name}: badge {} on {stop} is {disc:.2}:1",
                badge.fill
            );
        }
        let mark = badge.ink.contrast_ratio(badge.fill);
        assert!(
            mark >= 4.5,
            "{name}: \"!\" on {} is {mark:.2}:1",
            badge.fill
        );
        checked += 1;
    }
    assert!(checked >= 8, "{checked}");
}

/// The center's do-not-disturb switch, off: its knob reads at 4.5:1 on
/// its track in every shipped look (the body ink, else the foreground).
#[test]
fn the_center_switch_knob_reads_in_every_shipped_look() {
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = scoot_look::catalog::discover_ordered(&[(looks, scoot_look::Origin::Shipped)]);
    let sources = catalog.sources();
    let mut checked = 0;
    for name in sources.keys() {
        let resolved = scoot_look::resolve(&sources, name).expect("a shipped look resolves");
        let fragment = scoot_look::render_notify(&resolved, &scoot_look::RenderInputs::default())
            .expect("notify.toml renders");
        let (look, _) = parse(&fragment);
        let track = look.over_surface(look.ladder().selected);
        let knob = crate::center::render::switch_knob(&look, false);
        let ratio = knob.contrast_ratio(track);
        assert!(
            ratio >= 4.5,
            "{name}: knob {knob} on {track} is {ratio:.2}:1"
        );
        checked += 1;
    }
    assert!(checked >= 8, "{checked}");
}

#[test]
fn a_frosted_card_s_dim_body_reads_on_the_washed_and_lifted_worst_fill() {
    use crate::bus::hints::Urgency;
    use crate::view::layout::{Inks, fill_extremes};
    // Linen's palette, frosted as shipped: the body is `dim` only where it
    // reads 4.5:1 over every frosted fill the text can sit on (plain,
    // washed at the text column, lifted); else the foreground.
    let (mut look, notes) = parse(
        "backdrop = \"frosted\"\nbackdrop-tint = 0.86\n[colors]\nforeground = \"#1d2433\"\n\
         dim = \"#676b73\"\nsurface = \"#fffdf8\"\nbackground = \"#f7f2ea\"\n",
    );
    assert!(notes.is_empty(), "{notes:?}");
    look.settle_frost();
    let ladder = look.ladder();
    let fill = look.fill_stops();
    let lifted = (
        scootui::surface::lift(fill.0, look.theme.foreground, &ladder),
        scootui::surface::lift(fill.1, look.theme.foreground, &ladder),
    );
    for wash in [None, Some(Color::parse("#c0392b").unwrap())] {
        for alpha in [0_u8, 40, 56] {
            let inks = Inks::of(&look, Urgency::Normal, fill, lifted, (wash, alpha));
            for (top, bottom) in [fill, lifted] {
                let frosted = (look.frost_worst(top), look.frost_worst(bottom));
                for on in fill_extremes(frosted, wash, alpha) {
                    assert!(
                        inks.body.contrast_ratio(on) >= 4.5,
                        "{wash:?} {alpha}: {} on {on}",
                        inks.body
                    );
                }
            }
        }
    }
}

/// A complete `probe` look with `state` as its `[state]` body. The
/// renderers are exercised through `scoot_look::render_notify`, never a
/// hand-written fragment, so a ladder byte that changes in either crate
/// shows up here.
fn probe_look(state: &str) -> String {
    format!(
        r##"
schema = 1
name = "probe"
title = "Probe"
description = "Ladder parity."
polarity = "dark"

[palette]
background = "#2B3648"
foreground = "#F6EEDC"
dim = "#9C8B95"
accent = "#FFA45C"
urgent = "#E87F6A"

[fonts]
ui = "DejaVu Sans"
sans = "DejaVu Sans"
mono = "DejaVu Sans Mono"
size = 10

[shape]
radius = 8
ring-width = 2

[state]
{state}

[cursor]
theme = "Adwaita"
"##
    )
}

fn resolved_probe(state: &str) -> scoot_look::ResolvedLook {
    let raw = scoot_look::parse_look_toml(probe_look(state).as_bytes()).expect("look parses");
    let sources =
        std::collections::BTreeMap::from([("probe".to_string(), (raw, scoot_look::Origin::User))]);
    scoot_look::resolve(&sources, "probe").expect("look resolves")
}

/// A rendered fragment's state ladder: the renderer writes the three steps
/// the card reads as tints, and the daemon reads them back into the ladder
/// the card paints from.
#[test]
fn a_rendered_look_state_ladder_reads_back_as_the_card_draws_it() {
    let resolved = resolved_probe(
        "hover = { alpha = 0.5 }\nselected = { role = \"accent\", alpha = 0.4 }\nhairline = { alpha = 0.2 }\n",
    );
    let fragment = scoot_look::render_notify(&resolved, &scoot_look::RenderInputs::default())
        .expect("notify.toml renders");
    let (parsed, notes) = parse(&fragment);
    assert!(notes.is_empty(), "{notes:?}");
    let state = parsed.theme.state.expect("a ladder");
    // foreground #F6EEDC at 0.5 -> #80; accent #FFA45C at 0.4 -> #66;
    // hairline #F6EEDC at 0.2 -> #33.
    assert_eq!(state.hover, Tint::parse("#f6eedc80").unwrap());
    assert_eq!(state.selected, Tint::parse("#ffa45c66").unwrap());
    assert_eq!(state.hairline, Tint::parse("#f6eedc33").unwrap());
    assert_eq!(
        state.pressed,
        StateColors::ladder(Color::parse("#F6EEDC").unwrap()).pressed
    );
    assert_eq!(
        state.highlight,
        StateColors::ladder(Color::parse("#F6EEDC").unwrap()).highlight
    );
    assert_eq!(parsed.ladder(), state);
}

#[test]
fn the_state_ladder_lands_and_defaults_the_steps_it_omits() {
    let (look, notes) = parse(
        "[colors]\nforeground = \"#f0f0f0\"\nhairline = \"#11223344\"\n\
         state-hover = \"#55667788\"\nstate-selected = \"#99aabbcc\"\n",
    );
    assert!(notes.is_empty(), "{notes:?}");
    let state = look.theme.state.expect("a ladder");
    assert_eq!(state.hairline, Tint::parse("#11223344").unwrap());
    assert_eq!(state.hover, Tint::parse("#55667788").unwrap());
    assert_eq!(state.selected, Tint::parse("#99aabbcc").unwrap());
    let base = StateColors::ladder(Color::parse("#f0f0f0").unwrap());
    assert_eq!(state.pressed, base.pressed);
    assert_eq!(state.highlight, base.highlight);
    assert_eq!(look.ladder(), state);
}

/// An empty `[state]` renders the default ladder's three tints, not a
/// hand-written copy of them: the emitted bytes are pinned, and the daemon
/// reads back exactly `scootui`'s default ladder of the foreground. A
/// default-alpha change in either crate that is not mirrored in the other
/// fails here.
#[test]
fn an_empty_state_table_renders_and_reads_back_as_the_foreground_ladder() {
    let resolved = resolved_probe("");
    let fragment = scoot_look::render_notify(&resolved, &scoot_look::RenderInputs::default())
        .expect("notify.toml renders");
    let table: toml::Table = fragment.parse().expect("TOML");
    let colors = &table["colors"];
    // foreground #F6EEDC: hover 0.08 -> 0x14, selected 0.18 -> 0x2e,
    // hairline 0.10 -> 0x1a.
    assert_eq!(colors["state-hover"].as_str(), Some("#f6eedc14"));
    assert_eq!(colors["state-selected"].as_str(), Some("#f6eedc2e"));
    assert_eq!(colors["hairline"].as_str(), Some("#f6eedc1a"));
    let (look, notes) = parse(&fragment);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        look.theme.state,
        Some(StateColors::ladder(Color::parse("#F6EEDC").unwrap()))
    );
}

#[test]
fn one_state_key_fills_the_rest_from_the_foreground_ladder() {
    let (look, notes) = parse("[colors]\nforeground = \"#123456\"\nstate-hover = \"#01020304\"\n");
    assert!(notes.is_empty(), "{notes:?}");
    let state = look.theme.state.expect("a ladder");
    let base = StateColors::ladder(Color::parse("#123456").unwrap());
    assert_eq!(state.hover, Tint::parse("#01020304").unwrap());
    assert_eq!(state.hairline, base.hairline);
    assert_eq!(state.selected, base.selected);
}

#[test]
fn a_bad_state_tint_is_refused_and_leaves_its_step_to_the_ladder() {
    for (key, bad) in [
        ("hairline", "\"grey\""),
        ("state-hover", "\"#0101010\""),
        ("state-selected", "\"#01010101ff\""),
    ] {
        let (look, notes) = parse(&format!("[colors]\n{key} = {bad}\n"));
        assert_eq!(
            look.theme.state, None,
            "{key}: a single bad key is no ladder"
        );
        assert_eq!(notes.len(), 1, "{key}: {notes:?}");
        assert!(
            notes[0].contains(&format!("colors.{key}")),
            "{key}: {notes:?}"
        );
    }
    // A good key beside a bad one keeps the ladder, with the bad step
    // defaulted to the foreground ladder.
    let (look, notes) = parse(
        "[colors]\nforeground = \"#f0f0f0\"\nhairline = \"grey\"\nstate-hover = \"#01020304\"\n",
    );
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(
        look.theme.state.expect("a ladder").hairline,
        StateColors::ladder(Color::parse("#f0f0f0").unwrap()).hairline
    );
}

/// Each shipped look's fragment carries a ladder exactly when the look opts
/// into `[state]`. No shipped look does today, so the default desktop
/// paints as before; a look that opts in must carry all three keys and
/// pass the daemon's parser. This derives the expectation from the look,
/// so it is not a frozen snapshot of the current eight.
#[test]
fn the_shipped_looks_render_the_ladder_only_where_they_opt_in() {
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../looks");
    let catalog = scoot_look::catalog::discover_ordered(&[(looks, scoot_look::Origin::Shipped)]);
    let sources = catalog.sources();
    let mut checked = 0;
    for name in sources.keys() {
        let resolved = scoot_look::resolve(&sources, name).expect("a shipped look resolves");
        let fragment = scoot_look::render_notify(&resolved, &scoot_look::RenderInputs::default())
            .expect("notify.toml renders");
        let (look, notes) = parse(&fragment);
        assert!(notes.is_empty(), "{name}: {notes:?}");
        let opted_in = resolved.state.is_some();
        assert_eq!(look.theme.state.is_some(), opted_in, "{name}");
        for key in ["state-hover", "state-selected", "hairline"] {
            assert_eq!(
                fragment.contains(&format!("{key} = ")),
                opted_in,
                "{name}: {key} in\n{fragment}"
            );
        }
        checked += 1;
    }
    assert!(checked >= 8, "{checked}");
}
