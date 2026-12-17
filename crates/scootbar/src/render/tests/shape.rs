//! `bar.shape` and `bar.chrome` on the whole paint path: capsules, chips
//! and hairline separators, read back from the pixels, and every partial
//! repaint byte-identical to a fresh whole one.

use super::{Bar, HEIGHT, WIDTH, alpha, buffer, frame, pixel, read, rgb};
use crate::bar::Edge;
use crate::density::Scale;
use crate::layout::Section;
use crate::modules::{Class, OutputView};
use crate::render::shape::{CHIP_GAP, ladder};
use crate::render::{BarShape, Chrome, Record, damage, dev_room};
use scootui::effects::{FillStyle, ShadowStyle};
use scootui::theme::StateColors;

const SECTIONS: [(Section, &str); 3] = [
    (Section::Left, "1:00"),
    (Section::Center, "2:00"),
    (Section::Right, "3:00"),
];

fn shaped(shape: BarShape, chrome: Chrome, modules: &[(Section, &str)]) -> Bar {
    let mut bar = Bar::new(modules);
    bar.style.shape = shape;
    bar.style.chrome = chrome;
    bar
}

/// Paints `bar` whole, changes module `index` to `text`, paints it again
/// incrementally, and checks the pixels against a fresh whole paint: what
/// a partial repaint leaves must be what the whole one draws.
fn partial_matches_whole(bar: &mut Bar, index: usize, text: &str) {
    let count = bar.placed.len();
    let mut pixels = buffer();
    let mut record = Record::new(count);
    bar.paint(&mut pixels, &mut record);
    bar.set(index, text, Class::Warn);
    bar.paint(&mut pixels, &mut record);
    let mut fresh = buffer();
    bar.paint(&mut fresh, &mut Record::new(count));
    // A rounded translucent corner's antialiased pixels may differ by one
    // level: the slice scales the premultiplied fill by the corner's
    // coverage, the whole fill blends at alpha times coverage, and the two
    // round apart. A capsule's slice redraws its pixels the whole paint's way: exact.
    let slack = u8::from(
        bar.style.shape == BarShape::Span && bar.style.radius > 0 && bar.style.opacity < u8::MAX,
    );
    let differs = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(fresh.as_chunks::<4>().0)
        .position(|(a, b)| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > slack))
        .map(|at| {
            (
                at as u32 % WIDTH,
                at as u32 / WIDTH,
                &pixels[at * 4..at * 4 + 4],
                &fresh[at * 4..at * 4 + 4],
            )
        });
    assert_eq!(
        differs, None,
        "{:?} {:?} radius {} module {index}: first differing pixel",
        bar.style.shape, bar.style.chrome, bar.style.radius
    );
}

#[test]
fn islands_give_each_section_its_own_capsule() {
    let mut bar = shaped(BarShape::Islands, Chrome::None, &SECTIONS);
    let mut pixels = buffer();
    bar.paint(&mut pixels, &mut Record::new(3));
    let islands = *bar.scene.islands();
    let spans = bar.scene.spans().to_vec();
    assert!(islands.iter().all(|island| island.width > 0));
    assert_eq!(islands[0].x, 0, "the left capsule starts at the bar's end");
    assert_eq!(islands[2].end(), WIDTH, "the right one ends at the other");
    let background = rgb(bar.style.theme.background);
    for (island, span) in islands.iter().zip(&spans) {
        assert!(span.x >= island.x && span.end() <= island.end());
        assert_eq!(pixel(&pixels, island.x, HEIGHT / 2), background);
    }
    // Between the capsules: transparent, so the wallpaper shows.
    let between = islands[0].end() + (islands[1].x - islands[0].end()) / 2;
    assert_eq!(alpha(&pixels, between, HEIGHT / 2), 0);
    assert_eq!(read(&pixels, spans[1], background), "2:00");
    assert!(bar.style.translucent());
    assert_eq!(bar.style.opaque_inset(), None);
}

#[test]
fn a_section_that_shows_nothing_draws_nothing() {
    let mut bar = shaped(
        BarShape::Islands,
        Chrome::None,
        &[
            (Section::Left, "1:00"),
            (Section::Center, ""),
            (Section::Right, "3:00"),
        ],
    );
    let mut pixels = buffer();
    bar.paint(&mut pixels, &mut Record::new(3));
    assert_eq!(bar.scene.islands()[1].width, 0);
    assert_eq!(alpha(&pixels, WIDTH / 2, HEIGHT / 2), 0);
    // Nothing anywhere: a fully transparent surface.
    let mut empty = shaped(
        BarShape::Islands,
        Chrome::None,
        &[(Section::Left, ""), (Section::Right, "")],
    );
    let mut pixels = buffer();
    empty.paint(&mut pixels, &mut Record::new(2));
    assert!(pixels.iter().all(|&b| b == 0));
}

#[test]
fn one_island_is_centered_and_holds_every_section_in_order() {
    let mut bar = shaped(BarShape::Island, Chrome::None, &SECTIONS);
    let mut pixels = buffer();
    bar.paint(&mut pixels, &mut Record::new(3));
    let [capsule, rest @ ..] = *bar.scene.islands();
    assert!(rest.iter().all(|island| island.width == 0));
    let middle = capsule.x + capsule.width / 2;
    assert!(middle.abs_diff(WIDTH / 2) <= 1, "{capsule:?}");
    let spans = bar.scene.spans();
    assert!(spans[0].end() <= spans[1].x && spans[1].end() <= spans[2].x);
    assert!(
        spans
            .iter()
            .all(|span| span.x >= capsule.x && span.end() <= capsule.end())
    );
    assert_eq!(alpha(&pixels, 0, HEIGHT / 2), 0);
    assert_eq!(alpha(&pixels, WIDTH - 1, HEIGHT / 2), 0);
    assert_eq!(alpha(&pixels, middle, HEIGHT / 2), u8::MAX);
}

#[test]
fn every_shape_and_chrome_repaints_a_slice_as_the_whole_would() {
    for shape in [BarShape::Span, BarShape::Islands, BarShape::Island] {
        for chrome in [Chrome::None, Chrome::Chips, Chrome::Separators] {
            for (radius, opacity) in [(0, u8::MAX), (20, 200)] {
                for index in 0..3 {
                    let mut bar = shaped(shape, chrome, &SECTIONS);
                    bar.style.radius = radius;
                    bar.style.opacity = opacity;
                    partial_matches_whole(&mut bar, index, "4:44");
                }
            }
            // Capsules under a shadow and a gradient: every module of
            // SECTIONS sits at its capsule's end, inside a corner square.
            if shape == BarShape::Span {
                continue;
            }
            for (shadow, fill) in [
                (ShadowStyle::Soft, FillStyle::Solid),
                (ShadowStyle::Glow, FillStyle::Gradient),
                (ShadowStyle::Deep, FillStyle::Solid),
            ] {
                for index in 0..3 {
                    let mut bar = shaped(shape, chrome, &SECTIONS);
                    (bar.style.radius, bar.style.opacity) = (20, 219);
                    (bar.style.shadow, bar.style.fill) = (shadow, fill);
                    partial_matches_whole(&mut bar, index, "4:44");
                }
            }
        }
    }
}

#[test]
fn a_capsule_repaint_damages_only_its_module() {
    let mut bar = shaped(BarShape::Islands, Chrome::Chips, &SECTIONS);
    bar.style.radius = 20;
    let (mut pixels, mut record, mut shown, mut spans) =
        (buffer(), Record::new(3), Record::new(3), Vec::new());
    bar.paint(&mut pixels, &mut record);
    assert!(damage(&mut shown, &bar.scene, frame(), &mut spans));
    bar.set(2, "3:01", Class::Normal);
    bar.paint(&mut pixels, &mut record);
    assert!(!damage(&mut shown, &bar.scene, frame(), &mut spans));
    assert_eq!(spans, [bar.scene.spans()[2]]);
}

#[test]
fn capsules_with_the_ladders_edges_repaint_whole_and_draw_them() {
    let mut bar = shaped(BarShape::Islands, Chrome::None, &SECTIONS);
    bar.style.radius = 20;
    bar.style.theme.state = Some(StateColors::ladder(bar.style.theme.foreground));
    let mut pixels = buffer();
    bar.paint(&mut pixels, &mut Record::new(3));
    // The hairline along the left capsule's straight top edge: lighter
    // than the fill a row below it.
    let x = bar.scene.islands()[0].x + 25;
    assert_ne!(pixel(&pixels, x, 0), pixel(&pixels, x, HEIGHT / 2));
    for index in 0..3 {
        let mut bar = super::Bar::new(&SECTIONS);
        bar.style.shape = BarShape::Islands;
        bar.style.radius = 20;
        bar.style.theme.state = Some(StateColors::ladder(bar.style.theme.foreground));
        partial_matches_whole(&mut bar, index, "9:99");
    }
}

#[test]
fn chips_sit_under_each_module_in_the_ladder_and_keep_apart() {
    let mut bar = shaped(
        BarShape::Span,
        Chrome::Chips,
        &[(Section::Left, "1:00"), (Section::Left, "2:00")],
    );
    let mut pixels = buffer();
    bar.paint(&mut pixels, &mut Record::new(2));
    let spans = bar.scene.spans().to_vec();
    assert!(spans[1].x - spans[0].end() >= CHIP_GAP, "{spans:?}");
    let background = rgb(bar.style.theme.background);
    let hover = ladder(&bar.style.theme).hover;
    let chip = rgb(bar.style.theme.background.mix(hover.color, hover.alpha));
    // A chip pixel (inside the span, inside the chip's rows, not ink): the
    // ladder's hover step over the fill; the bar's top row is plain fill.
    assert_eq!(pixel(&pixels, spans[0].x + 2, HEIGHT / 2), chip);
    assert_eq!(pixel(&pixels, spans[0].x + 2, 0), background);
    assert_eq!(pixel(&pixels, spans[0].end() + 1, HEIGHT / 2), background);
}

#[test]
fn separators_chrome_draws_a_hairline_in_every_gap() {
    let mut bar = shaped(
        BarShape::Span,
        Chrome::Separators,
        &[(Section::Left, "1:00"), (Section::Left, "2:00")],
    );
    let mut pixels = buffer();
    bar.paint(&mut pixels, &mut Record::new(2));
    let spans = bar.scene.spans().to_vec();
    let gap = spans[1].x - spans[0].end();
    assert_eq!(gap, 1, "spacing 0 opens to the line's width");
    let hairline = ladder(&bar.style.theme).hairline;
    let line = rgb(bar
        .style
        .theme
        .background
        .mix(hairline.color, hairline.alpha));
    assert_eq!(pixel(&pixels, spans[0].end(), HEIGHT / 2), line);
    assert_eq!(
        pixel(&pixels, spans[0].end(), 0),
        rgb(bar.style.theme.background)
    );
}

#[test]
fn one_island_separates_its_sections_too() {
    let mut bar = shaped(BarShape::Island, Chrome::Separators, &SECTIONS);
    let mut pixels = buffer();
    bar.paint(&mut pixels, &mut Record::new(3));
    let spans = bar.scene.spans().to_vec();
    let background = rgb(bar.style.theme.background);
    for pair in spans.windows(2) {
        let (end, next) = (pair[0].end(), pair[1].x);
        let lit = (end..next)
            .filter(|&x| pixel(&pixels, x, HEIGHT / 2) != background)
            .count();
        assert_eq!(lit, 1, "one line between {pair:?}");
    }
}

#[test]
fn capsules_keep_their_shadow_tables_as_they_grow() {
    let mut bar = shaped(BarShape::Islands, Chrome::None, &SECTIONS);
    bar.style.radius = 12;
    bar.style.shadow = ShadowStyle::Soft;
    bar.update();
    let key = bar.scene.shadow_for;
    assert!(key.is_some() && bar.scene.shadow.is_some());
    bar.set(0, "1:00 1:00 1:00", Class::Normal);
    bar.update();
    assert_eq!(
        bar.scene.shadow_for, key,
        "a wider capsule keeps its radius, so its tables"
    );
}

#[test]
fn a_warm_capsule_repaint_allocates_nothing() {
    let mut bar = shaped(BarShape::Islands, Chrome::Chips, &SECTIONS);
    bar.style.radius = 16;
    bar.style.shadow = ShadowStyle::Soft;
    let mut pixels = buffer();
    let mut record = Record::new(3);
    bar.paint(&mut pixels, &mut record);
    bar.set(1, "2:01", Class::Normal);
    bar.paint(&mut pixels, &mut record);
    bar.set(1, "2:02", Class::Normal);
    let ((), allocations) = scootbg_mem::count_allocations(|| bar.paint(&mut pixels, &mut record));
    assert_eq!(allocations, 0);
}

#[test]
fn a_capsule_repaint_paints_only_its_module() {
    // A shadowed bar, the changed module clear of its capsule's corners:
    // the slice path (an end module takes the whole path, tested above).
    let mut bar = shaped(
        BarShape::Islands,
        Chrome::Chips,
        &[
            (Section::Left, "1"),
            (Section::Left, "2:00"),
            (Section::Left, "3"),
            (Section::Right, "4:00"),
        ],
    );
    bar.style.radius = 20;
    bar.style.shadow = ShadowStyle::Soft;
    let mut pixels = buffer();
    let mut record = Record::new(4);
    bar.paint(&mut pixels, &mut record);
    // Scribble inside the right capsule: a slice repaint of the middle
    // left module must leave it alone.
    let right = bar.scene.spans()[3];
    let i = ((HEIGHT / 2 * WIDTH + right.x + 1) * 4) as usize;
    pixels[i..i + 4].copy_from_slice(&[1, 2, 3, 0xff]);
    bar.set(1, "2:01", Class::Normal);
    bar.paint(&mut pixels, &mut record);
    assert_eq!(pixel(&pixels, right.x + 1, HEIGHT / 2), [3, 2, 1]);
}

#[test]
fn a_new_shape_or_chrome_on_a_laid_out_scene_arranges_again() {
    let mut bar = shaped(BarShape::Span, Chrome::None, &SECTIONS);
    bar.update();
    assert!(bar.scene.islands().iter().all(|island| island.width == 0));
    bar.style.shape = BarShape::Islands;
    bar.update();
    assert!(bar.scene.islands().iter().all(|island| island.width > 0));
    let mut pair = shaped(
        BarShape::Span,
        Chrome::None,
        &[(Section::Left, "1:00"), (Section::Left, "2:00")],
    );
    pair.update();
    let before = pair.scene.spans().to_vec();
    pair.style.chrome = Chrome::Chips;
    pair.update();
    assert_eq!(
        pair.scene.spans()[1].x - before[1].x,
        CHIP_GAP,
        "chips widen the spacing"
    );
}

/// A shadowed capsule's corner pixels blend over its shadow: a module
/// reaching into a corner square repaints its slice with the shadow under
/// it, so a clock tick at a capsule's end leaves exactly the pixels a whole
/// paint draws.
#[test]
fn a_shadowed_capsules_corners_survive_a_repaint() {
    for shape in [BarShape::Islands, BarShape::Island] {
        for index in 0..3 {
            let mut bar = shaped(shape, Chrome::Chips, &SECTIONS);
            bar.style.radius = 20;
            bar.style.shadow = ShadowStyle::Soft;
            partial_matches_whole(&mut bar, index, "4:44");
        }
    }
}

/// A reused scene follows a style change that keeps every width and the
/// shadow's room: soft to glow (same pad, other tables) and a new radius
/// (other corner tables, other corner clearance) rebuild the capsules'
/// shadow tables and their arrangement, as a fresh scene would.
#[test]
fn a_reused_scene_follows_a_style_change_that_keeps_the_layout() {
    for (from, to) in [
        ((ShadowStyle::Soft, 20), (ShadowStyle::Glow, 20)),
        ((ShadowStyle::Soft, 20), (ShadowStyle::Soft, 12)),
    ] {
        let mut bar = shaped(BarShape::Islands, Chrome::None, &SECTIONS);
        (bar.style.shadow, bar.style.radius) = from;
        bar.paint(&mut buffer(), &mut Record::new(3));
        let before = bar.scene.shadow_for;
        (bar.style.shadow, bar.style.radius) = to;
        let mut reused = buffer();
        bar.paint(&mut reused, &mut Record::new(3));
        assert_ne!(bar.scene.shadow_for, before, "{from:?} -> {to:?}");
        let mut fresh_bar = shaped(BarShape::Islands, Chrome::None, &SECTIONS);
        (fresh_bar.style.shadow, fresh_bar.style.radius) = to;
        let mut fresh = buffer();
        fresh_bar.paint(&mut fresh, &mut Record::new(3));
        assert_eq!(bar.scene.shadow_for, fresh_bar.scene.shadow_for);
        assert_eq!(bar.scene.islands(), fresh_bar.scene.islands());
        assert!(
            reused == fresh,
            "{from:?} -> {to:?}: the reused scene paints as a fresh one"
        );
    }
}

/// The clock at the right capsule's end, under a shadow, is still a slice:
/// the other capsules' pixels are not painted again.
#[test]
fn a_shadowed_end_module_repaints_as_a_slice() {
    let mut bar = shaped(BarShape::Islands, Chrome::Chips, &SECTIONS);
    bar.style.radius = 20;
    bar.style.shadow = ShadowStyle::Soft;
    let mut pixels = buffer();
    let mut record = Record::new(3);
    bar.paint(&mut pixels, &mut record);
    let left = bar.scene.spans()[0];
    let i = ((HEIGHT / 2 * WIDTH + left.x + 1) * 4) as usize;
    pixels[i..i + 4].copy_from_slice(&[1, 2, 3, 0xff]);
    bar.set(2, "3:01", Class::Normal);
    bar.paint(&mut pixels, &mut record);
    assert_eq!(pixel(&pixels, left.x + 1, HEIGHT / 2), [3, 2, 1]);
}

/// `bar.separator` without the separators chrome keeps its rule in one
/// island: a line within a section, never between two.
#[test]
fn one_island_draws_plain_separators_only_within_a_section() {
    let mut bar = shaped(
        BarShape::Island,
        Chrome::None,
        &[
            (Section::Left, "1:00"),
            (Section::Left, "2:00"),
            (Section::Right, "3:00"),
        ],
    );
    (bar.style.spacing, bar.style.separator) = (4, 2);
    let mut pixels = buffer();
    bar.paint(&mut pixels, &mut Record::new(3));
    let spans = bar.scene.spans().to_vec();
    let background = rgb(bar.style.theme.background);
    let lit = |from: u32, to: u32| {
        (from..to)
            .filter(|&x| pixel(&pixels, x, HEIGHT / 2) != background)
            .count()
    };
    assert_eq!(
        lit(spans[0].end(), spans[1].x),
        2,
        "within the left section"
    );
    assert_eq!(lit(spans[1].end(), spans[2].x), 0, "none between sections");
}

/// A one-span bar under a shadow, floating in its margins (so the shadow's
/// room sits beside the bar and its corners are not the surface's): the
/// module at either end repaints as a slice, corners and shadow included,
/// exactly as a whole paint draws them. A square end there was the bug.
#[test]
fn a_shadowed_span_bars_end_module_repaints_with_its_rounded_corner() {
    for margin in [0, 12] {
        for (shadow, opacity) in [(ShadowStyle::Soft, 219), (ShadowStyle::Deep, u8::MAX)] {
            for index in 0..3 {
                let mut bar = shaped(BarShape::Span, Chrome::None, &SECTIONS);
                (bar.style.radius, bar.style.opacity) = (20, opacity);
                // A padding reaches a quarter of itself into the corner square
                // (the layout clears `radius - padding / 4`), as the looks'
                // 14 does.
                (bar.style.shadow, bar.style.padding) = (shadow, 14);
                bar.scene.margin = scootui::bar::Margin {
                    top: margin,
                    right: margin,
                    bottom: margin,
                    left: margin,
                };
                // Same width, so the layout holds and the repaint is a
                // slice, not a whole paint.
                let text = format!("{}:01", index + 1);
                partial_matches_whole(&mut bar, index, &text);
            }
        }
    }
}

/// Only a shadow makes the bar narrower or shorter than its surface, on
/// either edge, at any scale and margin, and on a scene reused across a
/// style change: so a partial repaint asks only whether there is a shadow
/// to know which corners are the bar's.
#[test]
fn a_bar_smaller_than_its_surface_always_has_a_shadow() {
    for shape in [BarShape::Span, BarShape::Islands, BarShape::Island] {
        let mut bar = shaped(shape, Chrome::None, &SECTIONS);
        for edge in [Edge::Top, Edge::Bottom] {
            for scale in [Scale::Integer(1), Scale::Fractional(150), Scale::Integer(2)] {
                for side in [0, 3, 12, 100] {
                    for shadow in [
                        ShadowStyle::Soft,
                        ShadowStyle::None,
                        ShadowStyle::Deep,
                        ShadowStyle::Glow,
                        ShadowStyle::None,
                    ] {
                        bar.style.shadow = shadow;
                        bar.scene.edge = edge;
                        bar.scene.margin = scootui::bar::Margin {
                            top: side,
                            right: side,
                            bottom: side,
                            left: side,
                        };
                        bar.scene.update(
                            &bar.placed,
                            &OutputView { name: None },
                            Some(&bar.text),
                            &bar.style,
                            scale,
                            frame().size,
                        );
                        let room = dev_room(&bar.style, scale, edge, bar.scene.margin);
                        assert_eq!(
                            room.is_zero(),
                            bar.scene.shadow.is_none(),
                            "{shape:?} {edge:?} {scale:?} margin {side} {shadow:?}"
                        );
                    }
                }
            }
        }
    }
}
