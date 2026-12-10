//! Cards to pixels: the stack's repaint.
//!
//! Replays a [`Stack`](super::layout::Stack): the ring, fill and wash, the
//! tile (and a critical card's badge), the text, image, progress, buttons,
//! the meta line, the close button under the pointer, a capsule's progress
//! ring, the deck's sheets and the "N more · Clear all" pill. No layout, no
//! allocation: every string and rectangle it reads was built at layout
//! time, and the glyph cache is warm after the first paint, which is
//! what the zero-allocation pin measures.

use std::collections::HashMap;
use std::time::Instant;

use scootui::color::Color;
use scootui::density::Scale;
use scootui::paint::{Canvas, Shadow, Span};
use scootui::text::{Face, Text};

use super::dev::Dev;
use super::layout::{self as lay, Card, Part, Rect, Stack};
use super::motion::Motion;
use super::under::Under;
use crate::bus::hints::Urgency;
use crate::config::Config;
use crate::look::style::{DOT_PX, STRIPE_PX};
use crate::look::{CardMark, Look, RING_TRACK_ALPHA, ShadowStyle};

/// The decoded icon size, in device pixels, at scales up to 2: the 36 px
/// tile at scale 2. Scale 1 averages it down at draw time (a 2×2 box, no
/// allocation).
pub const ICON_SIDE: u32 = 72;
/// The largest decoded icon side: the tile at scale 5.
pub const MAX_ICON_SIDE: u32 = 180;

/// The side an icon is decoded at for cards drawn at `scale`: the slot's
/// device size, never under [`ICON_SIDE`] (scales up to 2 share one decode
/// and a change among them costs none) and never over [`MAX_ICON_SIDE`], so
/// a larger scale is sharp where it can be and bounded where it cannot.
pub fn icon_side(scale: Scale) -> u32 {
    Dev::new(scale)
        .len(lay::TILE_PX)
        .clamp(ICON_SIDE, MAX_ICON_SIDE)
}

/// A decoded icon: `side × side` premultiplied BGRA, built once at
/// arrival and blitted on every repaint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconBits {
    /// The side, in device pixels ([`ICON_SIDE`]).
    pub side: u32,
    /// The pixels, premultiplied BGRA, `side × side × 4` bytes.
    pub pixels: Vec<u8>,
}

/// A card's decoded pictures: the tile's icon and the image at the
/// right, each decoded once at the device size it draws at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Art {
    /// The app icon on the tile; none draws the letter tile.
    pub tile: Option<IconBits>,
    /// The notification's image; none (a refused decode) draws an empty
    /// rounded square in its place, so the text never reflows.
    pub image: Option<IconBits>,
    /// The tile's halo in the card's accent ([`tile_glow`]), and the color
    /// it was built in (a replace can change the app).
    pub glow: Option<IconBits>,
    pub glow_color: Option<Color>,
    /// What `tile` and `image` were loaded for.
    pub tile_asked: Option<Asked>,
    pub image_asked: Option<Asked>,
}

/// What a card's picture was last loaded for: a change loads it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub icon: crate::model::store::Icon,
    /// The `desktop-entry` hint, where it names the picture (the tile of a
    /// card with no `app_icon`), else empty.
    pub entry: String,
    /// The icon theme, where the picture is looked up in one, else empty.
    pub theme: String,
    /// The side it was loaded at, in device pixels.
    pub side: u32,
    /// Set when the lookup could not answer until the icon themes were
    /// read: how many reads had landed then. Another landing is the answer.
    pub awaiting: Option<u64>,
}

/// The side the image at the right is decoded at for cards drawn at
/// `scale`: its device size, never over [`MAX_IMAGE_SIDE`].
pub fn image_side(scale: Scale) -> u32 {
    Dev::new(scale)
        .len(lay::IMAGE_PX)
        .clamp(lay::IMAGE_PX, MAX_IMAGE_SIDE)
}

/// The largest decoded image side: the 44 px image at scale 4.
pub const MAX_IMAGE_SIDE: u32 = 176;

/// What the pointer rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Card `id`, and the button or close within it, if any. The hovered
    /// card's expiry pauses; a hovered button or close draws its hover
    /// fill.
    Card(u32, Option<Part>),
    /// The "N more · Clear all" pill.
    Pill,
}

/// What the pointer rests on, if anything.
pub type Hover = Option<Hit>;

/// The part of card `id` that `hover` rests on, if any.
pub fn part_of(hover: Hover, id: u32) -> Option<Part> {
    match hover {
        Some(Hit::Card(hovered, part)) if hovered == id => part,
        _ => None,
    }
}

/// Paints `stack` into `canvas` (cleared first: the gaps stay
/// transparent and click through), through `dev`: the layout is in logical
/// pixels at every scale, the canvas in device pixels. Allocates nothing
/// after warm-up: the lines, labels and rectangles are the layout's, the
/// glyph cache holds every drawn glyph after the first paint, and `shadow`'s
/// tables (built for `dev`'s scale) were built when the stack changed.
/// `shadow` is the look's shadow (`None` for `shadow = "none"`, which paints
/// and costs nothing); every shadow is painted before any card so a card's
/// shadow never lands on its neighbor.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    stack: &Stack,
    config: &Config,
    look: &Look,
    urgencies: &HashMap<u32, Urgency>,
    hover: Hover,
    icons: &HashMap<u32, Art>,
    shadow: Option<&Shadow>,
    dev: Dev,
    under: &mut Under<'_>,
    drag: Option<(u32, i64)>,
    close_always: bool,
) {
    canvas.clear();
    paint_stack(
        canvas,
        text,
        stack,
        config,
        look,
        urgencies,
        hover,
        icons,
        shadow,
        dev,
        |_| false,
        0,
        under,
        drag,
        close_always,
    );
}

/// `dev` for `card`: a card being dragged is painted where the finger is,
/// every other card where the layout puts it.
fn card_dev(dev: Dev, drag: Option<(u32, i64)>, id: u32) -> Dev {
    match drag {
        Some((dragged, dx)) if dragged == id => dev.nudged(dx),
        _ => dev,
    }
}

/// Whether `card` is the one a finger is dragging.
fn is_dragged(drag: Option<(u32, i64)>, id: u32) -> bool {
    matches!(drag, Some((dragged, _)) if dragged == id)
}

/// Paints `stack` while some cards are in motion: the cards at rest
/// through the same path as [`paint`] (so a stack between animations is
/// byte for byte the static one), the leaving and moving cards composited
/// from their layers at `now`. A bottom-anchored surface held taller than
/// its layout paints the static cards lower, as the stack it is: whole
/// device rows down, so what is inside it does not move when the held
/// height does. The scale is the motion's.
#[allow(clippy::too_many_arguments)]
pub fn paint_moving(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    stack: &Stack,
    config: &Config,
    look: &Look,
    urgencies: &HashMap<u32, Urgency>,
    hover: Hover,
    icons: &HashMap<u32, Art>,
    shadow: Option<&Shadow>,
    motion: &Motion,
    now: Instant,
    under: &mut Under<'_>,
    drag: Option<(u32, i64)>,
    close_always: bool,
) {
    canvas.clear();
    let dev = motion.dev();
    let shift = if motion.bottom() {
        canvas.height().saturating_sub(dev.y_at(stack.height))
    } else {
        0
    };
    {
        let mut base = canvas.below(shift);
        paint_stack(
            &mut base,
            text,
            stack,
            config,
            look,
            urgencies,
            hover,
            icons,
            shadow,
            dev,
            |id| motion.moving(id),
            // The pill rides with the last card: where that card is drawn
            // this frame, the pill sits the same distance below its layout
            // place, so a restack never leaves it waiting at the target.
            stack
                .cards
                .last()
                .and_then(|card| motion.pose(card.id, now))
                .map_or(0, |pose| pose.dy),
            &mut under.below(shift),
            drag,
            close_always,
        );
    }
    motion.compose(canvas, stack.height, now);
}

/// Paints one card into its own layer: `card` is at the layer's origin
/// ([`Card::translated`](super::layout::Card::translated)), its shadow
/// inside the layer's margin, and `dev` measures from that origin. `part`
/// is the hovered button or close, if any. The layer was cleared by the
/// caller.
#[allow(clippy::too_many_arguments)]
pub fn paint_layer(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    card: &Card,
    config: &Config,
    look: &Look,
    urgency: Urgency,
    part: Option<Part>,
    icons: &HashMap<u32, Art>,
    shadow: Option<&Shadow>,
    dev: Dev,
    under: &mut Under<'_>,
    close_always: bool,
) {
    let clip = Span {
        x: 0,
        width: canvas.width(),
    };
    if let Some(shadow) = shadow {
        shadow_of(canvas, shadow, card, config, look, urgency, dev);
    }
    let hover = part.map(|part| Hit::Card(card.id, Some(part)));
    paint_card(
        canvas,
        text,
        card,
        config,
        look,
        clip,
        hover,
        icons,
        dev,
        under,
        close_always,
    );
}

/// The look's card shadow at `dev`'s scale: its style's wide layer with
/// the style's contact layer over it (`soft` and `deep`), `None` for
/// `shadow = "none"`. No corner tables yet: the caller prepares them for
/// the stack's cards.
pub fn card_shadow(look: &Look, dev: Dev) -> Option<Shadow> {
    look.shadow.spec().map(|spec| {
        let shadow = Shadow::new(dev.shadow(spec));
        match look.shadow.contact() {
            Some(contact) => shadow.with_contact(dev.shadow(contact)),
            None => shadow,
        }
    })
}

/// The shadow under one card: black, or the card's ring color for a glow.
fn shadow_of(
    canvas: &mut Canvas<'_>,
    shadow: &Shadow,
    card: &Card,
    config: &Config,
    look: &Look,
    urgency: Urgency,
    dev: Dev,
) {
    let tint = match look.shadow {
        ShadowStyle::Glow => ring_color(look, urgency),
        _ => Color { r: 0, g: 0, b: 0 },
    };
    shadow.paint(
        canvas,
        region(dev.rect(card.rect)),
        dev.len(look.card_radius(config.radius)),
        tint,
    );
}

/// [`paint`] without the clear, skipping the cards `skip` names (the ones
/// drawn through layers). Every shadow first, then every card, then the
/// pill `pill_dy` logical pixels below its layout place.
#[allow(clippy::too_many_arguments)]
fn paint_stack(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    stack: &Stack,
    config: &Config,
    look: &Look,
    urgencies: &HashMap<u32, Urgency>,
    hover: Hover,
    icons: &HashMap<u32, Art>,
    shadow: Option<&Shadow>,
    dev: Dev,
    skip: impl Fn(u32) -> bool,
    pill_dy: i32,
    under: &mut Under<'_>,
    drag: Option<(u32, i64)>,
    close_always: bool,
) {
    let clip = Span {
        x: 0,
        width: canvas.width(),
    };
    if let Some(shadow) = shadow {
        for card in stack.cards.iter().filter(|card| !skip(card.id)) {
            let urgency = urgencies.get(&card.id).copied().unwrap_or(Urgency::Normal);
            shadow_of(
                canvas,
                shadow,
                card,
                config,
                look,
                urgency,
                card_dev(dev, drag, card.id),
            );
        }
    }
    // The deck's sheets, back to front, under every card.
    for sheet in &stack.sheets {
        paint_sheet(canvas, sheet, config, look, dev, under);
    }
    for card in stack
        .cards
        .iter()
        .filter(|card| !skip(card.id) && !is_dragged(drag, card.id))
    {
        paint_card(
            canvas,
            text,
            card,
            config,
            look,
            clip,
            hover,
            icons,
            dev,
            under,
            close_always,
        );
    }
    // The card a finger is dragging rides over the others, where the
    // finger put it: the same card, mapped through a horizontal offset.
    if let Some((id, dx)) = drag
        && !skip(id)
        && let Some(card) = stack.cards.iter().find(|card| card.id == id)
    {
        paint_card(
            canvas,
            text,
            card,
            config,
            look,
            clip,
            hover,
            icons,
            dev.nudged(dx),
            under,
            close_always,
        );
    }
    if let Some(pill) = &stack.pill {
        paint_pill(
            canvas,
            text,
            (pill, pill_dy),
            config,
            look,
            hover == Some(Hit::Pill),
            clip,
            dev,
            under,
        );
    }
}

/// Paints one card: the ring, the surface and wash, the mark, the tile (and
/// badge), the lines, the image, the progress bar, the buttons, the meta
/// line, and the close glyph (under the pointer, or always on a touch seat).
#[allow(clippy::too_many_arguments)]
fn paint_card(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    card: &Card,
    config: &Config,
    look: &Look,
    clip: Span,
    hover: Hover,
    icons: &HashMap<u32, Art>,
    dev: Dev,
    under: &mut Under<'_>,
    close_always: bool,
) {
    let em = dev.em(look.font_size_px);
    let meta = dev.em(lay::meta_em(look.font_size_px));
    let inks = card.inks;
    // A capsule is 50 px high: the look's card radius is cut back to what
    // the shape holds, as the shadow already does.
    let card_radius = scootui::region::effective_radius(
        look.card_radius(config.radius),
        card.rect.width,
        card.rect.height,
    );
    let radius = dev.len(card_radius);
    let rect = dev.rect(card.rect);
    // The ring is one width all round: the border's own mapped length, not
    // the difference of two mapped edges.
    let inset = dev.thick(config.border_px);
    let inner = Rect {
        x: rect.x + inset,
        y: rect.y + inset,
        width: rect.width.saturating_sub(2 * inset),
        height: rect.height.saturating_sub(2 * inset),
    };
    let on = matches!(hover, Some(Hit::Card(id, _)) if id == card.id);
    let fill = if on { card.lifted } else { card.fill };
    let surface = if config.border_px > 0 {
        fill_card(canvas, rect, radius, inks.ring, 255);
        (inner, radius.saturating_sub(inset))
    } else {
        (rect, radius)
    };
    under.fill(canvas, surface.0, surface.1, dev, look.opacity, fill);
    if let Some(wash) = card.wash {
        let reach = scootui::surface::wash_reach(surface.0.width);
        canvas.fill_rounded_hfade(region(surface.0), surface.1, wash, lay::WASH_ALPHA, reach);
    }
    if inks.edge > 0 {
        canvas.edge_light(region(surface.0), surface.1, WHITE, inks.edge);
    }
    paint_mark(
        canvas,
        card,
        look,
        (inner, radius.saturating_sub(inset)),
        dev,
    );
    let part = part_of(hover, card.id);
    let badge_ring = card.badge.map(|badge| painted_fill(card, on, badge));
    paint_tile(
        canvas,
        text,
        card,
        card_radius,
        em,
        clip,
        icons,
        dev,
        badge_ring,
    );
    if let Some(slot) = card.image {
        paint_image(canvas, card, slot, card_radius, clip, icons, dev);
    }
    let body_ink = inks.body;
    // A capsule has one line (the summary) and no meta line.
    if card.capsule.is_none() {
        if on && card.goes {
            paint_line(
                text,
                canvas,
                &card.go,
                look.theme.foreground,
                look,
                meta,
                clip,
                BODY_INK,
                dev,
            );
        } else {
            paint_line(
                text, canvas, &card.app, body_ink, look, meta, clip, BODY_INK, dev,
            );
        }
    }
    if let Some(tether) = &card.tether {
        paint_tether(canvas, card, tether, dev);
    }
    // The close glyph: under the pointer always, and on every card at
    // rest when the seat has touch (a finger cannot hover). The hovered
    // close gets its fill; the always-on one is the dim glyph.
    if on || close_always {
        paint_close(
            canvas,
            card,
            look,
            card_radius,
            part == Some(Part::Close),
            clip,
            dev,
        );
    }
    let title = Ink {
        strikes: look.title_strikes(),
        tracking: look.title_tracking(),
        heavy: look.title_face(),
    };
    for line in &card.summary {
        paint_line(
            text,
            canvas,
            line,
            look.theme.foreground,
            look,
            em,
            clip,
            title,
            dev,
        );
    }
    for line in &card.body {
        paint_line(text, canvas, line, body_ink, look, em, clip, BODY_INK, dev);
    }
    if let (Some(value), Some(bar)) = (card.progress, card.progress_bar) {
        paint_progress(canvas, dev.rect(bar), look, value);
    }
    if let Some(capsule) = &card.capsule {
        paint_ring(
            canvas,
            dev.rect(capsule.ring),
            dev.len(lay::CAPSULE_RING_STROKE),
            look,
            capsule.value,
            clip,
        );
    }
    let label_em = dev.em(lay::button_em(look.font_size_px));
    let button_radius = dev.len(lay::BUTTON_RADIUS.min(card_radius));
    for (index, button) in card.buttons.iter().enumerate() {
        let hovered = part == Some(Part::Button(index));
        let fill = match (index, hovered) {
            (0, false) => Some(card.primary.0),
            (0, true) => Some(card.primary.1),
            (_, true) => Some(inks.hover),
            (_, false) => None,
        };
        paint_button(
            text,
            canvas,
            button,
            look,
            (label_em, button_radius),
            fill,
            clip,
            dev,
        );
    }
}

/// Paints the tether's column map: every cell the bar minimap's unfocused
/// block color, the source cell in the card's app color, and a small dot
/// where the map clipped a side. Cell rectangles are logical; the scale is
/// the card's.
fn paint_tether(canvas: &mut Canvas<'_>, card: &Card, tether: &lay::TetherRow, dev: Dev) {
    let radius = dev.len(lay::TETHER_RADIUS);
    for (index, cell) in tether.cells.iter().enumerate() {
        let color = if index == tether.lit {
            card.accent.fill
        } else {
            card.inks.tether
        };
        fill_card(canvas, dev.rect(*cell), radius, color, 255);
    }
    let dot = dev.len(lay::TETHER_HINT / 2);
    for hint in [tether.left, tether.right].into_iter().flatten() {
        fill_card(canvas, dev.rect(hint), dot, card.inks.tether, 255);
    }
}

/// Paints one deck sheet: the card ring (when cards have one) around its
/// dimmed fill, at the cards' opacity, rounded like a card. Two fills.
fn paint_sheet(
    canvas: &mut Canvas<'_>,
    sheet: &super::deck::Sheet,
    config: &Config,
    look: &Look,
    dev: Dev,
    under: &mut Under<'_>,
) {
    let rect = dev.rect(sheet.rect);
    let radius = dev.len(look.card_radius(config.radius));
    let inner = if config.border_px > 0 {
        let inset = dev.thick(config.border_px);
        fill_card(canvas, rect, radius, sheet.ring, 255);
        let inner = Rect {
            x: rect.x + inset,
            y: rect.y + inset,
            width: rect.width.saturating_sub(2 * inset),
            height: rect.height.saturating_sub(2 * inset),
        };
        (inner, radius.saturating_sub(inset))
    } else {
        (rect, radius)
    };
    under.fill(
        canvas,
        inner.0,
        inner.1,
        dev,
        look.opacity,
        (sheet.fill, sheet.fill),
    );
}

/// The tile glow's blur, in logical pixels: how far the halo reaches past
/// its (pulled-in) shape.
pub const TILE_GLOW_BLUR: u32 = 16;
/// How far the halo's shape is pulled in from the tile on each side, in
/// logical pixels (a negative spread): a soft halo, not a light source.
pub const TILE_GLOW_INSET: u32 = 4;
/// The halo's strength over a dark card, out of 255 (75%).
pub const TILE_GLOW_ALPHA: u8 = 191;
/// The halo's strength over a light card, out of 255: quieter, since a
/// colored halo reads louder on a pale surface.
pub const TILE_GLOW_ALPHA_LIGHT: u8 = 120;

/// The side [`tile_glow`] builds at `scale`, in device pixels.
pub fn tile_glow_side(scale: Scale) -> u32 {
    let dev = Dev::new(scale);
    dev.len(lay::TILE_PX) + 2 * dev.len(TILE_GLOW_BLUR)
}

/// The tile's halo in `color` at `dev`'s scale: a square bitmap
/// (premultiplied BGRA) `TILE_PX + 2 × TILE_GLOW_BLUR` logical pixels on a
/// side, the tile centered in it, to blit under the tile. Built once per
/// card (its color) and scale, at refresh, with the shared shadow tables;
/// it allocates, so never per repaint.
pub fn tile_glow(color: Color, light: bool, card_radius: u32, dev: Dev) -> IconBits {
    let reach = dev.len(TILE_GLOW_BLUR);
    let tile = dev.len(lay::TILE_PX);
    let inset = dev.len(TILE_GLOW_INSET).min(tile / 2);
    let side = tile + 2 * reach;
    let mut pixels = vec![0u8; side as usize * side as usize * 4];
    if let Some(mut canvas) = Canvas::new(&mut pixels, side, side) {
        let alpha = if light {
            TILE_GLOW_ALPHA_LIGHT
        } else {
            TILE_GLOW_ALPHA
        };
        let mut shadow = Shadow::new(scootui::paint::ShadowSpec {
            offset_x: 0,
            offset_y: 0,
            blur: reach,
            alpha,
        });
        let shape = scootui::region::Rect {
            x: reach + inset,
            y: reach + inset,
            width: tile - 2 * inset,
            height: tile - 2 * inset,
        };
        let radius = dev
            .len(lay::TILE_RADIUS.min(card_radius))
            .saturating_sub(inset);
        shadow.prepare(radius, [(shape.width, shape.height)]);
        shadow.paint(&mut canvas, shape, radius, color);
    }
    IconBits { side, pixels }
}

/// The lit edge's light.
const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};

/// How a line is struck and spaced: a bold run is drawn `strikes` times
/// 1 px apart, and every character steps `tracking` extra pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ink {
    pub(crate) strikes: u8,
    pub(crate) tracking: f32,
    /// The face a bold run draws in: [`Face::BOLD`] in the body, the
    /// look's title face ([`Look::title_face`]) in the summary.
    pub(crate) heavy: Face,
}

/// Body, header and the bold runs inside them: two strikes, no spacing, as
/// bold has always drawn.
pub(crate) const BODY_INK: Ink = Ink {
    strikes: 2,
    tracking: 0.0,
    heavy: Face::BOLD,
};

/// Paints the stripe or the dot (the badge is the tile every card has):
/// after the surface and inside it, so the stripe is cut by the card's own
/// rounded (or pill) shape, and before the text. In the card's own
/// coordinates, so a card painted into a motion layer carries its mark.
/// `inner` is the card's surface inside its ring and `radius` the radius
/// that surface is rounded by, both in device pixels.
fn paint_mark(
    canvas: &mut Canvas<'_>,
    card: &Card,
    look: &Look,
    (inner, radius): (Rect, u32),
    dev: Dev,
) {
    match look.mark {
        CardMark::Stripe => {
            canvas.fill_rounded_edge(
                region(inner),
                radius,
                dev.thick(STRIPE_PX),
                card.accent.fill,
                255,
            );
        }
        CardMark::Dot => {
            if let Some(dot) = card.dot {
                fill_card(
                    canvas,
                    dev.rect(dot),
                    dev.len(DOT_PX / 2),
                    card.accent.fill,
                    255,
                );
            }
        }
        CardMark::None | CardMark::Badge => {}
    }
}

/// The tint of a card's glow (`shadow = "glow"`): its urgency's color, as
/// the ring was before the hairline (`border`, `focus`, `urgent`), so a
/// critical card glows in the urgent color.
fn ring_color(look: &Look, urgency: Urgency) -> Color {
    match urgency {
        Urgency::Low => look.border,
        Urgency::Normal => look.focus,
        Urgency::Critical => look.theme.urgent,
    }
}

/// Fills `rect` with `color` at `alpha` (255 opaque) and rounded corners
/// of `radius`: the ring, the tile, a button's fill.
pub(crate) fn fill_card(canvas: &mut Canvas<'_>, rect: Rect, radius: u32, color: Color, alpha: u8) {
    fill_gradient(canvas, rect, radius, (color, color), alpha);
}

/// Fills `rect` like [`fill_card`] with a vertical gradient from the
/// first stop (top) to the second (bottom): the card surface. Equal stops
/// are the solid fill, byte for byte. The shared blender reads correct
/// over any destination (the inset fill over its ring, a translucent
/// fill over its shadow, cartoon text over the fill).
pub(crate) fn fill_gradient(
    canvas: &mut Canvas<'_>,
    rect: Rect,
    radius: u32,
    stops: (Color, Color),
    alpha: u8,
) {
    canvas.fill_rounded_gradient(region(rect), radius, stops.0, stops.1, alpha);
}

/// A layout rectangle as the shared canvas's.
pub(crate) fn region(rect: Rect) -> scootui::region::Rect {
    scootui::region::Rect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

/// Paints the app tile: the decoded icon alone (its own corners and
/// transparency, never a plate behind it), or, when nothing decoded (a
/// theme name with no file, a refused image), the app's letter in its ink
/// on the accent, rounded like the card. `meta` is the device header text
/// size.
#[allow(clippy::too_many_arguments)]
fn paint_tile(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    card: &Card,
    card_radius: u32,
    em: f32,
    clip: Span,
    icons: &HashMap<u32, Art>,
    dev: Dev,
    badge_ring: Option<Color>,
) {
    let slot = dev.rect(card.icon);
    // The app color's soft halo, pre-rendered once per card
    // ([`tile_glow`]): a blit, never a blur, per repaint. The halo is built
    // for the card's 36 px tile; a capsule's 24 px tile has none.
    if card.icon.width == lay::TILE_PX
        && let Some(glow) = icons.get(&card.id).and_then(|art| art.glow.as_ref())
    {
        let reach = dev.len(TILE_GLOW_BLUR);
        canvas.blit_rounded(
            slot.x.saturating_sub(reach),
            slot.y.saturating_sub(reach),
            glow.side,
            &glow.pixels,
            0,
            clip,
        );
    }
    if let Some(bits) = icons.get(&card.id).and_then(|art| art.tile.as_ref()) {
        blit(canvas, bits, (slot.x, slot.y, slot.width), 255, clip);
        // An icon hides the "!" letter: a critical card says it again on
        // the tile's corner, so urgency is never color alone.
        if let (Some(badge), Some(ring)) = (card.badge, badge_ring) {
            paint_badge(canvas, text, card, (dev.rect(badge), ring), em, clip, dev);
        }
        return;
    }
    fill_card(
        canvas,
        slot,
        dev.len(lay::TILE_RADIUS.min(card_radius)),
        card.accent.fill,
        255,
    );
    let face = Face::BOLD;
    // No format!: the repaint must not allocate.
    let mut buf = [0u8; 4];
    let tile = card.tile.encode_utf8(&mut buf);
    let tile_w = text.measure_face(None, tile, em, face) as i64;
    let baseline = i64::from(slot.y) + text.metrics(em).baseline(slot.height);
    text.draw_tracked(
        canvas,
        None,
        tile,
        (em, face, 0.0),
        i64::from(slot.x) + (i64::from(slot.width) - tile_w) / 2,
        baseline,
        card.accent.ink,
        clip,
    );
}

/// The color the card's surface is painted at the middle of `at`
/// (logical pixels): the fill's gradient there, lifted when the pointer is
/// on the card, under the wash at its strength that far across. What a
/// mark drawn over the card parts itself from the icon with.
fn painted_fill(card: &Card, on: bool, at: Rect) -> Color {
    let (top, bottom) = if on { card.lifted } else { card.fill };
    let height = card.rect.height.max(1);
    let down = (at.y + at.height / 2)
        .saturating_sub(card.rect.y)
        .min(height);
    let fill = top.mix(bottom, (u64::from(down) * 255 / u64::from(height)) as u8);
    match card.wash {
        Some(wash) => {
            let across = (at.x + at.width / 2).saturating_sub(card.rect.x);
            fill.mix(wash, lay::wash_at(across, card.rect.width))
        }
        None => fill,
    }
}

/// Paints a critical card's "!" badge in `badge.0` (device pixels): a
/// ring of `badge.1`, the card's painted fill there ([`painted_fill`]),
/// to part it from the icon, then the urgent disc with the "!" in its ink.
/// No allocation.
fn paint_badge(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    card: &Card,
    (badge, ring): (Rect, Color),
    em: f32,
    clip: Span,
    dev: Dev,
) {
    let gap = dev.len(2);
    let outer = Rect {
        x: badge.x.saturating_sub(gap),
        y: badge.y.saturating_sub(gap),
        width: badge.width + 2 * gap,
        height: badge.height + 2 * gap,
    };
    fill_card(canvas, outer, outer.width / 2, ring, 255);
    fill_card(canvas, badge, badge.width / 2, card.accent.fill, 255);
    let size = em * 0.8;
    let face = Face::BOLD;
    let width = text.measure_face(None, "!", size, face) as i64;
    let baseline = i64::from(badge.y) + text.metrics(size).baseline(badge.height);
    text.draw_tracked(
        canvas,
        None,
        "!",
        (size, face, 0.0),
        i64::from(badge.x) + (i64::from(badge.width) - width) / 2,
        baseline,
        card.accent.ink,
        clip,
    );
}

/// Paints the image at the right of the text: the decoded square with its
/// corners rounded, one to one when it was decoded at this size, else an
/// empty rounded square in the hover fill (a refused image keeps its place,
/// so the text never reflows). No allocation.
fn paint_image(
    canvas: &mut Canvas<'_>,
    card: &Card,
    slot: Rect,
    card_radius: u32,
    clip: Span,
    icons: &HashMap<u32, Art>,
    dev: Dev,
) {
    let slot = dev.rect(slot);
    let radius = dev.len(lay::IMAGE_RADIUS.min(card_radius));
    match icons.get(&card.id).and_then(|art| art.image.as_ref()) {
        Some(bits) if bits.side == slot.width => {
            canvas.blit_rounded(slot.x, slot.y, bits.side, &bits.pixels, radius, clip);
        }
        _ => fill_card(canvas, slot, radius, card.inks.hover, 255),
    }
}

/// Paints the close glyph centered in its box: `dim`, or the foreground
/// over the ladder's hover fill while the pointer is on it.
fn paint_close(
    canvas: &mut Canvas<'_>,
    card: &Card,
    look: &Look,
    card_radius: u32,
    hovered: bool,
    clip: Span,
    dev: Dev,
) {
    let close = dev.rect(card.close);
    if hovered {
        fill_card(
            canvas,
            close,
            dev.len(lay::TILE_RADIUS.min(card_radius)),
            card.inks.hover,
            255,
        );
    }
    let side = dev.len(lay::CLOSE_GLYPH);
    let glyph = Rect {
        x: close.x + close.width.saturating_sub(side) / 2,
        y: close.y + close.height.saturating_sub(side) / 2,
        width: side,
        height: side,
    };
    let ink = if hovered {
        look.theme.foreground
    } else {
        look.theme.dim
    };
    paint_cross(canvas, glyph, dev.em(1.5), ink, clip);
}

/// An anti-aliased "×" filling the `glyph` square (device pixels): two
/// strokes `thickness` wide with round ends, inset by half a stroke so
/// the ends stay inside. Coverage is the distance from each pixel's center
/// to the nearer stroke, analytically, with no buffer: a glyph is at most a
/// few hundred pixels, every one written through the clipped blender.
pub(crate) fn paint_cross(
    canvas: &mut Canvas<'_>,
    glyph: Rect,
    thickness: f32,
    color: Color,
    clip: Span,
) {
    let side = glyph.width.min(glyph.height) as f32;
    let half = thickness.max(1.0) / 2.0;
    if side <= thickness {
        return;
    }
    let (lo, hi) = (half, side - half);
    // Distance from (px, py) to the segment (ax, ay)-(bx, by).
    let segment = |px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let (cx, cy) = (ax + t * dx - px, ay + t * dy - py);
        (cx * cx + cy * cy).sqrt()
    };
    for row in 0..glyph.height {
        for col in 0..glyph.width {
            let (px, py) = (col as f32 + 0.5, row as f32 + 0.5);
            let d = segment(px, py, lo, lo, hi, hi).min(segment(px, py, hi, lo, lo, hi));
            let coverage = (half + 0.5 - d).clamp(0.0, 1.0);
            if coverage > 0.0 {
                canvas.blend(
                    i64::from(glyph.x + col),
                    i64::from(glyph.y + row),
                    (coverage * 255.0).round() as u8,
                    color,
                    clip,
                );
            }
        }
    }
}

/// Blits decoded `bits` into the `side`-pixels box at `(ix, iy)` (device
/// pixels), clipped, premultiplied BGRA over whatever the card fill drew.
/// Each box pixel averages the source pixels it covers (a 2×2 box when a
/// 40-pixel decode draws at scale 1), so a downsampled icon keeps its thin
/// lines; one it does not shrink is sampled nearest. `alpha` fades the whole
/// icon (a row on its way out); 255 draws it as it is. No allocation.
pub(crate) fn blit(
    canvas: &mut Canvas<'_>,
    bits: &IconBits,
    (ix, iy, side): (u32, u32, u32),
    alpha: u8,
    clip: Span,
) {
    if bits.side == 0
        || side == 0
        || bits.pixels.len() < bits.side as usize * bits.side as usize * 4
    {
        return;
    }
    let src = bits.side as usize;
    let dst = side as usize;
    for dy in 0..dst {
        let sy0 = dy * src / dst;
        let sy1 = ((dy + 1) * src / dst).max(sy0 + 1).min(src);
        for dx in 0..dst {
            let sx0 = dx * src / dst;
            let sx1 = ((dx + 1) * src / dst).max(sx0 + 1).min(src);
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let at = (sy * src + sx) * 4;
                    let Some(pixel) = bits.pixels.get(at..at + 4) else {
                        continue;
                    };
                    for (total, byte) in sum.iter_mut().zip(pixel) {
                        *total += u32::from(*byte);
                    }
                    n += 1;
                }
            }
            if n == 0 {
                continue;
            }
            let avg = |c: u32| {
                let mean = (c + n / 2) / n;
                // Premultiplied: every channel scales with the alpha.
                if alpha == 255 {
                    mean as u8
                } else {
                    ((mean * u32::from(alpha) + 127) / 255) as u8
                }
            };
            canvas.blend_premultiplied(
                ix as i64 + dx as i64,
                iy as i64 + dy as i64,
                [avg(sum[0]), avg(sum[1]), avg(sum[2]), avg(sum[3])],
                clip,
            );
        }
    }
}

/// Paints one wrapped line in `base` (`accent` for `a` runs): bold runs in
/// the bold face if the text has one (struck once more for each strike past
/// two), else struck `ink.strikes` times 1 px apart; underlines ruled under
/// the baseline, every character stepped `ink.tracking` extra. The line is
/// placed in logical pixels and drawn at `em`, the device text size; the
/// strike offset and the rule are one logical pixel, at least one device
/// pixel.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_line(
    text: &mut Text,
    canvas: &mut Canvas<'_>,
    line: &super::layout::Line,
    base: Color,
    look: &Look,
    em: f32,
    clip: Span,
    ink: Ink,
    dev: Dev,
) {
    let baseline = dev.y(line.baseline);
    let tracking = dev.em(ink.tracking);
    let step = i64::from(dev.thick(1));
    let mut pen = dev.x(line.x);
    for run in &line.runs {
        let color = if run.link { look.theme.accent } else { base };
        let face = lay::run_face(run.bold, run.italic, ink.heavy);
        let strikes = if run.bold {
            strikes(text, face, ink.strikes)
        } else {
            1
        };
        for strike in 0..strikes {
            text.draw_tracked(
                canvas,
                None,
                &run.text,
                (em, face, tracking),
                pen + i64::from(strike) * step,
                baseline,
                color,
                clip,
            );
        }
        let extra = Text::tracking_extra(&run.text, tracking).round() as i64;
        let width = text.measure_face(None, &run.text, em, face) as i64
            + extra
            + i64::from(strikes.saturating_sub(1)) * step;
        if run.underline {
            let rule = baseline + i64::from(dev.len(2));
            canvas.fill_rect(
                Span {
                    x: pen.max(0) as u32,
                    width: width.max(0) as u32,
                },
                rule.max(0) as u32,
                (rule + step).max(0) as u32,
                color,
            );
        }
        pen += width;
    }
}

/// How many times a bold run in `face` is struck, 1 px apart, for a look
/// that asks for `wanted` strikes with no face heavier than regular: once
/// when the family has a face as heavy as `face` asks (the face is the
/// weight, never struck again); once less than `wanted` when its nearest
/// face is heavier than regular but lighter than asked (a 900 title in the
/// bold face); `wanted` when there is no heavier face at all.
pub(crate) fn strikes(text: &Text, face: Face, wanted: u8) -> u8 {
    if text.drawn_weight(face) >= text.weight_of(face) {
        1
    } else if text.has_weight(face) {
        wanted.saturating_sub(1).max(1)
    } else {
        wanted.max(1)
    }
}

/// Paints the progress bar into its track (`bar`, in device pixels), both
/// with fully round ends: the [`Look::progress_track`], and the `accent`
/// fill for the first `value` percent (none at 0).
fn paint_progress(canvas: &mut Canvas<'_>, bar: Rect, look: &Look, value: u8) {
    let radius = bar.height / 2;
    canvas.fill_pill(
        Span {
            x: bar.x,
            width: bar.width,
        },
        bar.y,
        bar.y + bar.height,
        radius,
        look.progress_track(),
    );
    let fill = bar.width * u32::from(value.min(100)) / 100;
    if fill > 0 {
        canvas.fill_pill(
            Span {
                x: bar.x,
                width: fill.max(bar.height.min(bar.width)),
            },
            bar.y,
            bar.y + bar.height,
            radius,
            look.theme.accent,
        );
    }
}

/// Paints a capsule's progress ring: the full annulus in the foreground at
/// [`RING_TRACK_ALPHA`] over the card and the `accent` arc for the first `value`
/// percent, clockwise from the top. Both edges and the arc's ends are
/// antialiased by sampling each pixel four times; the hole stays the card's
/// own fill. Runs only when the card is rasterized (a content, hover or
/// scale change), never per frame, and allocates nothing.
fn paint_ring(
    canvas: &mut Canvas<'_>,
    ring: Rect,
    stroke: u32,
    look: &Look,
    value: u8,
    clip: Span,
) {
    if ring.width == 0 || ring.height == 0 || stroke == 0 {
        return;
    }
    let cx = f64::from(ring.x) + f64::from(ring.width) / 2.0;
    let cy = f64::from(ring.y) + f64::from(ring.height) / 2.0;
    let outer = f64::from(ring.width.min(ring.height)) / 2.0;
    let inner = (outer - f64::from(stroke)).max(0.0);
    let fraction = f64::from(value.min(100)) / 100.0;
    let track = look.theme.foreground;
    let accent = look.theme.accent;
    // Two samples an axis: a quarter-pixel grid, enough for a 20 px ring
    // at every scale, and cheap enough that a repaint never notices it.
    const SAMPLES: [(f64, f64); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
    for y in ring.y..ring.y.saturating_add(ring.height) {
        for x in ring.x..ring.x.saturating_add(ring.width) {
            if x < clip.x || x >= clip.end() {
                continue;
            }
            let mut track_cov = 0u32;
            let mut fill_cov = 0u32;
            for (sx, sy) in SAMPLES {
                let dx = f64::from(x) + sx - cx;
                let dy = f64::from(y) + sy - cy;
                let distance = (dx * dx + dy * dy).sqrt();
                if distance < inner || distance > outer {
                    continue;
                }
                if fraction > 0.0 {
                    if fraction >= 1.0 {
                        fill_cov += 1;
                    } else {
                        // 0 at the top, a quarter turn at the right, a
                        // half at the bottom: clockwise in screen space.
                        let mut turn =
                            (dy.atan2(dx) + std::f64::consts::FRAC_PI_2) / std::f64::consts::TAU;
                        if turn < 0.0 {
                            turn += 1.0;
                        }
                        if turn <= fraction {
                            fill_cov += 1;
                        } else {
                            track_cov += 1;
                        }
                    }
                } else {
                    track_cov += 1;
                }
            }
            if track_cov > 0 {
                canvas.blend(
                    i64::from(x),
                    i64::from(y),
                    (track_cov * u32::from(RING_TRACK_ALPHA) / 4) as u8,
                    track,
                    clip,
                );
            }
            if fill_cov > 0 {
                canvas.blend(
                    i64::from(x),
                    i64::from(y),
                    (fill_cov * 255 / 4) as u8,
                    accent,
                    clip,
                );
            }
        }
    }
}

/// Paints one action button: `fill` (the first button's accent tint, or a
/// hovered button's ladder step) rounded by `radius`, and the label
/// centered in the foreground at `label_em` (both device units). An
/// unfilled button is its label alone: the quiet row.
#[allow(clippy::too_many_arguments)]
fn paint_button(
    text: &mut Text,
    canvas: &mut Canvas<'_>,
    button: &super::layout::Button,
    look: &Look,
    (label_em, radius): (f32, u32),
    fill: Option<Color>,
    clip: Span,
    dev: Dev,
) {
    let rect = dev.rect(button.rect);
    if let Some(fill) = fill {
        fill_card(canvas, rect, radius, fill, 255);
    }
    let baseline = i64::from(rect.y) + text.metrics(label_em).baseline(rect.height);
    let label_w = text.measure(None, &button.label, label_em) as i64;
    let lx = rect.x as i64 + (rect.width as i64 - label_w).max(0) / 2;
    text.draw(
        canvas,
        None,
        &button.label,
        label_em,
        lx,
        baseline,
        look.theme.foreground,
        clip,
    );
}

/// Paints the "N more · Clear all" pill `dy` logical pixels below its
/// layout place: a fully round ring in the hairline around the card
/// surface at the cards' opacity (the ladder's hover over it while the
/// pointer is on the pill), "N more · " in `dim` and "Clear all" in the
/// foreground. The label and the colors were made at layout (the repaint
/// never formats or mixes).
#[allow(clippy::too_many_arguments)]
fn paint_pill(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    (pill, dy): (&lay::Pill, i32),
    config: &Config,
    look: &Look,
    hovered: bool,
    clip: Span,
    dev: Dev,
    under: &mut Under<'_>,
) {
    let moved = Rect {
        y: (i64::from(pill.rect.y) + i64::from(dy)).clamp(0, i64::from(u32::MAX)) as u32,
        ..pill.rect
    };
    let rect = dev.rect(moved);
    let radius = rect.height / 2;
    let inset = dev.thick(config.border_px.min(1));
    if config.border_px > 0 {
        fill_card(canvas, rect, radius, pill.ring, 255);
    }
    let fill = if hovered { pill.hover } else { look.surface };
    let inner = Rect {
        x: rect.x + inset,
        y: rect.y + inset,
        width: rect.width.saturating_sub(2 * inset),
        height: rect.height.saturating_sub(2 * inset),
    };
    under.fill(
        canvas,
        inner,
        radius.saturating_sub(inset),
        dev,
        look.opacity,
        (fill, fill),
    );
    let em = dev.em(lay::meta_em(look.font_size_px));
    let baseline = dev.y(pill.baseline + i64::from(dy));
    let mut pen = dev.x(pill.x);
    if !pill.more.is_empty() {
        text.draw(
            canvas,
            None,
            &pill.more,
            em,
            pen,
            baseline,
            look.theme.dim,
            clip,
        );
        pen += i64::from(text.measure(None, &pill.more, em));
    }
    text.draw(
        canvas,
        None,
        lay::CLEAR_ALL,
        em,
        pen,
        baseline,
        look.theme.foreground,
        clip,
    );
}

#[cfg(test)]
mod bold_tests;
#[cfg(test)]
mod depth_tests;
#[cfg(test)]
mod motion_tests;
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod style_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod thesis_tests;
