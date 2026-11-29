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
            tile: None,
            image: Some(solid(layout::IMAGE_PX, [0, 0, 255, 255])),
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
