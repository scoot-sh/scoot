//! The thesis card's pixels: the deck's sheets, the image at the right,
//! and the zero-allocation pin with all of it on (a deck, an image, the
//! lit edge, the wash and a layered shadow).

use std::collections::HashMap;

use scootui::paint::{Canvas, Pad, Shadow};

use super::tests::{make_text, note};
use super::*;
use crate::look::ShadowStyle;
use crate::model::store::{Icon, Notification};
use crate::view::layout;

fn deck_scene(
    notes: &[Notification],
    look: &Look,
) -> (layout::Stack, Option<Shadow>, HashMap<u32, Urgency>) {
    let config = Config::default();
    let live: Vec<&Notification> = notes.iter().collect();
    let text = make_text();
    let mut shadow = card_shadow(look, Dev::UNIT);
    let pad = shadow.as_ref().map_or(Pad::ZERO, Shadow::pad);
    let list = layout::layout_styled(
        &live,
        &config,
        &text,
        look.font_size_px,
        2_000,
        look,
        &crate::view::clock::Wall::utc(),
    );
    let deck =
        crate::view::deck::collapse(list, |_| false, &config, look, &text, look.font_size_px);
    let stack = layout::inset(deck, pad);
    if let Some(shadow) = shadow.as_mut() {
        shadow.prepare(
            look.card_radius(config.radius),
            stack
                .cards
                .iter()
                .map(|card| (card.rect.width, card.rect.height)),
        );
    }
    let urgencies = notes.iter().map(|n| (n.id, n.urgency)).collect();
    (stack, shadow, urgencies)
}

fn pictured(id: u32) -> Notification {
    let mut n = note(
        id,
        "Screenshot of column 3 saved",
        "~/Pictures/scoot/column-3.png",
    );
    n.image = Icon::Path("/unused.png".to_owned());
    n
}

/// A solid image of `side` pixels, premultiplied BGRA.
fn solid(side: u32, bgra: [u8; 4]) -> IconBits {
    IconBits {
        side,
        pixels: bgra.repeat(side as usize * side as usize),
    }
}

fn paint_into(
    stack: &layout::Stack,
    look: &Look,
    shadow: Option<&Shadow>,
    urgencies: &HashMap<u32, Urgency>,
    art: &HashMap<u32, Art>,
    text: &mut Text,
    pixels: &mut [u8],
) {
    let mut canvas = Canvas::new(pixels, stack.width, stack.height).unwrap();
    paint(
        &mut canvas,
        text,
        stack,
        &Config::default(),
        look,
        urgencies,
        None,
        art,
        shadow,
        Dev::UNIT,
        &mut crate::view::under::Flat::default().under(),
        None,
        false,
    );
}

#[test]
fn the_sheets_show_below_the_front_card_and_the_image_draws_at_the_right() {
    let look = Look::default();
    let notes = [note(1, "a", "b"), note(2, "c", "d"), pictured(3)];
    let (stack, shadow, urgencies) = deck_scene(&notes, &look);
    let art = HashMap::from([(
        3,
        Art {
            image: Some(solid(layout::IMAGE_PX, [0, 0, 255, 255])),
            ..Art::default()
        },
    )]);
    let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
    paint_into(
        &stack,
        &look,
        shadow.as_ref(),
        &urgencies,
        &art,
        &mut make_text(),
        &mut pixels,
    );
    let at = |x: u32, y: u32| {
        let i = (y as usize * stack.width as usize + x as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    let front = stack.cards[0].rect;
    // The middle of the nearest sheet's peek is that sheet's fill.
    let near = stack.sheets.last().unwrap();
    let y = front.y + front.height + crate::view::deck::SHEET_PEEK / 2;
    let x = near.rect.x + near.rect.width / 2;
    let fill = near.fill;
    assert_eq!(at(x, y)[..3], [fill.b, fill.g, fill.r], "the sheet's peek");
    // The image's middle is the image (red, BGRA).
    let image = stack.cards[0].image.unwrap();
    assert_eq!(
        at(image.x + image.width / 2, image.y + image.height / 2),
        [0, 0, 255, 255]
    );
    // Its very corner is rounded off: not the image's red.
    assert_ne!(at(image.x, image.y), [0, 0, 255, 255]);
    // Without decoded pixels the slot is a placeholder, never the text.
    let mut bare = vec![0u8; pixels.len()];
    paint_into(
        &stack,
        &look,
        shadow.as_ref(),
        &urgencies,
        &HashMap::new(),
        &mut make_text(),
        &mut bare,
    );
    let i = ((image.y + image.height / 2) as usize * stack.width as usize
        + (image.x + image.width / 2) as usize)
        * 4;
    let hover = stack.cards[0].inks.hover;
    assert_eq!(bare[i..i + 3], [hover.b, hover.g, hover.r]);
}

/// The repaint allocates nothing with the whole thesis card on: a deck
/// with sheets, an image, the wash, the lit edge and a two-layer shadow.
/// Linux-only, like the counting allocator.
#[cfg(target_os = "linux")]
#[test]
fn a_deck_with_an_image_and_layered_depth_repaints_without_allocating() {
    let look = Look {
        shadow: ShadowStyle::Deep,
        ..Look::default()
    };
    let notes = [
        note(1, "a", "b"),
        note(2, "c", "d"),
        note(3, "e", "f"),
        pictured(4),
    ];
    let (stack, shadow, urgencies) = deck_scene(&notes, &look);
    assert_eq!(stack.sheets.len(), 2);
    let art = HashMap::from([(
        4,
        Art {
            tile: Some(solid(render_icon_side(), [10, 20, 30, 255])),
            image: Some(solid(layout::IMAGE_PX, [0, 0, 255, 255])),
            glow: Some(tile_glow(stack.cards[0].accent.fill, false, 12, Dev::UNIT)),
            glow_color: Some(stack.cards[0].accent.fill),
            ..Art::default()
        },
    )]);
    let mut text = make_text();
    let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
    for _ in 0..3 {
        paint_into(
            &stack,
            &look,
            shadow.as_ref(),
            &urgencies,
            &art,
            &mut text,
            &mut pixels,
        );
    }
    let (_, allocs) = scootbg_mem::count_allocations(|| {
        paint_into(
            &stack,
            &look,
            shadow.as_ref(),
            &urgencies,
            &art,
            &mut text,
            &mut pixels,
        );
    });
    assert_eq!(allocs, 0, "a thesis repaint allocates");
}

fn render_icon_side() -> u32 {
    ICON_SIDE
}

#[test]
fn the_tile_glow_is_a_soft_halo_around_the_tile_and_quieter_on_light_looks() {
    let color = scootui::color::Color {
        r: 230,
        g: 120,
        b: 170,
    };
    let dark = tile_glow(color, false, 18, Dev::UNIT);
    let light = tile_glow(color, true, 18, Dev::UNIT);
    let side = layout::TILE_PX + 2 * TILE_GLOW_BLUR;
    assert_eq!(dark.side, side);
    let alpha =
        |bits: &IconBits, x: u32, y: u32| bits.pixels[((y * bits.side + x) * 4 + 3) as usize];
    // Just outside the tile's edge the halo shows; at the bitmap's corner it
    // has faded out.
    let edge = TILE_GLOW_BLUR - 2;
    let mid = side / 2;
    assert!(alpha(&dark, edge, mid) > 20, "{}", alpha(&dark, edge, mid));
    assert_eq!(alpha(&dark, 0, 0), 0);
    // Quieter on a light card.
    assert!(alpha(&light, edge, mid) < alpha(&dark, edge, mid));
}

/// Under the pointer a card lifts (a lighter fill), shows its close button
/// and swaps its meta line for "Go to …"; off it, none of that.
#[test]
fn a_hovered_card_lifts_shows_its_close_and_says_where_it_goes() {
    let look = Look::default();
    let config = Config::default();
    let one = note(1, "Build finished", "ok");
    let stack = layout::layout(&[&one], &config, &make_text(), look.font_size_px, 2_000);
    let card = &stack.cards[0];
    let urgencies = HashMap::from([(1, Urgency::Normal)]);
    let shot = |hover: Hover| {
        let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
        let mut canvas = Canvas::new(&mut pixels, stack.width, stack.height).unwrap();
        paint(
            &mut canvas,
            &mut make_text(),
            &stack,
            &config,
            &look,
            &urgencies,
            hover,
            &HashMap::new(),
            None,
            Dev::UNIT,
            &mut crate::view::under::Flat::default().under(),
            None,
            false,
        );
        pixels
    };
    let rest = shot(None);
    let on = shot(Some(Hit::Card(1, None)));
    let at = |pixels: &[u8], x: u32, y: u32| {
        let i = (y as usize * stack.width as usize + x as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    // The close glyph's center: ink only under the pointer.
    let (cx, cy) = (
        card.close.x + card.close.width / 2,
        card.close.y + card.close.height / 2,
    );
    assert_ne!(at(&rest, cx, cy), at(&on, cx, cy), "the close shows");
    // A plain stretch of fill (left pad, mid-card) is lighter when lifted.
    let (fx, fy) = (card.rect.x + 6, card.rect.y + card.rect.height / 2);
    let lum = |p: [u8; 3]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(lum(at(&on, fx, fy)) > lum(at(&rest, fx, fy)));
    // Off the card, the close is never drawn.
    let elsewhere = shot(Some(Hit::Card(99, None)));
    assert_eq!(at(&elsewhere, cx, cy), at(&rest, cx, cy));
}

/// A critical card whose tile shows an app icon still says "!" without
/// color: the badge on the tile's corner is painted over the icon, in the
/// urgent disc with the card's fill parting it. A normal card has none.
#[test]
fn a_critical_card_with_an_icon_carries_the_badge() {
    let look = Look::default();
    let mut critical = note(1, "Battery at 6%", "Plug in now.");
    critical.urgency = Urgency::Critical;
    let notes = [critical, note(2, "Build finished", "ok")];
    let config = Config {
        stack: crate::config::StackStyle::List,
        ..Config::default()
    };
    let live: Vec<&Notification> = notes.iter().collect();
    let text = make_text();
    let stack = layout::layout_styled(
        &live,
        &config,
        &text,
        look.font_size_px,
        2_000,
        &look,
        &crate::view::clock::Wall::utc(),
    );
    let urgencies = notes.iter().map(|n| (n.id, n.urgency)).collect();
    let icon = [200, 160, 40, 255];
    let art: HashMap<u32, Art> = notes
        .iter()
        .map(|n| {
            (
                n.id,
                Art {
                    tile: Some(solid(render_icon_side(), icon)),
                    ..Art::default()
                },
            )
        })
        .collect();
    let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
    paint_into(
        &stack,
        &look,
        None,
        &urgencies,
        &art,
        &mut make_text(),
        &mut pixels,
    );
    let at = |x: u32, y: u32| {
        let i = (y as usize * stack.width as usize + x as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    let card = stack.cards.iter().find(|card| card.id == 1).unwrap();
    let badge = card.badge.expect("a critical card has a badge");
    // Inside the disc, left of the centered "!": the urgent color.
    let urgent = card.accent.fill;
    assert_eq!(urgent, look.theme.urgent);
    let got = at(badge.x + 4, badge.y + badge.height / 2);
    assert!(
        got.iter()
            .zip([urgent.b, urgent.g, urgent.r])
            .all(|(a, b)| a.abs_diff(b) <= 2),
        "{got:?} is not the urgent disc {urgent:?}"
    );
    // The "!" itself: ink pixels down the disc's middle column.
    let ink = card.accent.ink;
    let column = badge.x + badge.width / 2;
    let disc = at(badge.x + 4, badge.y + badge.height / 2);
    let inked = (badge.y..badge.y + badge.height)
        .any(|y| (column - 1..=column + 1).any(|x| at(x, y) != disc));
    assert!(inked, "the \"!\" is drawn ({ink:?})");
    // The icon still shows away from the corner.
    assert_eq!(
        at(card.icon.x + 4, card.icon.y + card.icon.height - 4),
        [icon[0], icon[1], icon[2]]
    );
    // A normal card carries no badge, and its tile's corner is the icon.
    let normal = stack.cards.iter().find(|card| card.id == 2).unwrap();
    assert_eq!(normal.badge, None);
    assert_eq!(
        at(normal.icon.x + normal.icon.width - 3, normal.icon.y + 3),
        [icon[0], icon[1], icon[2]]
    );
}

/// The badge's parting ring is the card's surface as painted there: the
/// fill's gradient under the wash, and the lifted fill under the pointer.
#[test]
fn the_badge_ring_is_the_fill_the_card_is_painted_with() {
    let look = Look::default();
    let mut critical = note(1, "Battery at 6%", "Plug in now.");
    critical.urgency = Urgency::Critical;
    critical.app_name = "UPower".to_owned();
    let card_of = |n: &Notification| {
        let config = Config::default();
        let text = make_text();
        layout::layout_styled(
            &[n],
            &config,
            &text,
            look.font_size_px,
            2_000,
            &look,
            &crate::view::clock::Wall::utc(),
        )
        .cards
        .remove(0)
    };
    let card = card_of(&critical);
    let badge = card.badge.unwrap();
    let rest = painted_fill(&card, false, badge);
    let hovered = painted_fill(&card, true, badge);
    assert_ne!(rest, hovered, "the lift reaches the ring");
    assert_ne!(rest, card.fill.0, "the wash and gradient reach the ring");
    // With no wash (app accents off), the ring is the fill's gradient alone.
    let mut plain = card.clone();
    plain.wash = None;
    let top = painted_fill(&plain, false, badge);
    assert!(
        [top.r, top.g, top.b]
            .iter()
            .zip([plain.fill.0.r, plain.fill.0.g, plain.fill.0.b])
            .all(|(a, b)| a.abs_diff(b) <= 8),
        "{top:?} is near the top stop {:?}",
        plain.fill.0
    );
}
