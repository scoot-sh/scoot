//! The notification center to pixels: the panel's repaint.
//!
//! Replays a [`Panel`]: the shadow, the ring and the fill, the title row
//! (title, count, Clear all, the do-not-disturb switch), the status line,
//! and the body scrolled inside its window: each group's block (the
//! foreground's lift over the panel, the app's wash, a lit top edge on a
//! dark look), its glowing tile and head line, and its rows, with the
//! focused target and the hovered one filled from the state ladder. Under
//! the pointer or the focus an entry shows where a click goes ("Go to app
//! →" on its meta line) and its own dismiss button. While rows move
//! ([`super::motion`]) each is drawn at its offset, and the rows that left
//! slide toward the panel's near edge, fading. No layout and no
//! allocation: every string, rectangle and color was made at layout, the
//! moon's coverage and the tiles' halos at the scale they are drawn at.

use std::time::Instant;

use scootui::color::Color;
use scootui::motion::Timing;
use scootui::paint::{Canvas, Shadow, Span};
use scootui::text::Text;

use super::layout::{
    self as lay, BLOCK_PAD, EntryRow, FOCUS_RADIUS, GLYPH_PX, GroupRow, KNOB, Panel, Row, RowKind,
    TILE_RADIUS, URGENT_TINT,
};
use super::motion::Motion;
use super::nav::Target;
use crate::config::Config;
use crate::look::{Look, ShadowStyle};
use crate::view::dev::Dev;
use crate::view::layout::{self as card, EDGE_LIGHT_ALPHA, EDGE_LIGHT_MAX_LUMINANCE, Rect};
use crate::view::render::{
    Asked, BODY_INK, IconBits, Ink, TILE_GLOW_BLUR, blit, fill_card, paint_cross, paint_line,
    region,
};
use crate::view::under::{Flat, Under};

/// What the paint highlights: the keyboard's target and the pointer's.
#[derive(Debug, Clone, Copy, Default)]
pub struct Marks<'a> {
    pub focus: Option<&'a Target>,
    pub hover: Option<&'a Target>,
}

/// The moon's coverage at the scale drawn: `side × side` bytes, built
/// when the scale changes (never per frame).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moon {
    pub side: u32,
    pub coverage: Vec<u8>,
}

/// The do-not-disturb glyph: a crescent, fill only (the lab's twin, and
/// the bar's bell module's).
pub const MOON_PATH: &str = "M13.5 2.6C8.4 2.9 4.5 7 4.5 12C4.5 17.2 8.8 21.5 14 21.5C16.9 21.5 19.5 20.1 21.2 18C15.9 18.4 11.5 14.4 11.5 9C11.5 6.5 12.2 4.3 13.5 2.6Z";

impl Moon {
    /// The crescent at `side` device pixels. An empty moon (a path that
    /// fails to parse, which a test pins against) draws nothing.
    pub fn at(side: u32) -> Self {
        let side = side.clamp(1, 256);
        let mut coverage = vec![0u8; (side * side) as usize];
        let parsed = scootui::icon::path::ViewBox::parse("0 0 24 24")
            .and_then(|view| scootui::icon::path::Vector::parse(MOON_PATH, view));
        match parsed {
            Ok(vector) => {
                let mut raster = scootui::icon::raster::Rasterizer::default();
                if !raster.fill(&vector, side, &mut coverage) {
                    coverage.fill(0);
                }
            }
            Err(_) => coverage.fill(0),
        }
        Self { side, coverage }
    }
}

/// Paints the panel's chrome into `canvas` (cleared first): the shadow,
/// the ring and the fill, which depend only on the panel's size, the scale
/// and the look. The center paints this once per size into a kept buffer
/// and copies it under every repaint ([`paint`] with `chrome_done`), so a
/// hover or a scroll repaints the rows, not a full-panel blend. Allocates
/// nothing.
pub fn paint_chrome(
    canvas: &mut Canvas<'_>,
    panel: &Panel,
    config: &Config,
    look: &Look,
    shadow: Option<&Shadow>,
    dev: Dev,
    under: &mut Under<'_>,
) {
    canvas.clear();
    let radius = dev.len(panel.radius);
    let frame = dev.rect(panel.frame);
    if let Some(shadow) = shadow {
        let tint = match look.shadow {
            ShadowStyle::Glow => look.focus,
            _ => Color { r: 0, g: 0, b: 0 },
        };
        shadow.paint(canvas, region(frame), radius, tint);
    }
    let hairline = look.over_surface(look.ladder().hairline);
    let inset = dev.thick(config.border_px);
    let (inner, inner_radius) = if config.border_px > 0 {
        fill_card(canvas, frame, radius, hairline, 255);
        let inner = Rect {
            x: frame.x + inset,
            y: frame.y + inset,
            width: frame.width.saturating_sub(2 * inset),
            height: frame.height.saturating_sub(2 * inset),
        };
        (inner, radius.saturating_sub(inset))
    } else {
        (frame, radius)
    };
    // The frosted backdrop under the fill, or nothing (the flat fill at
    // the cards' opacity).
    under.fill(
        canvas,
        inner,
        inner_radius,
        dev,
        look.opacity,
        look.fill_stops(),
    );
}

/// Rows in motion: the motion, its two timings (the gap closing on the
/// look's curve, a leaving row on the same length without overshoot), the
/// frame's time, and the side a leaving row slides toward (+1 right, -1
/// left).
#[derive(Debug, Clone, Copy)]
pub struct Moving<'a> {
    pub motion: &'a Motion,
    pub timing: Timing,
    pub exit: Timing,
    pub now: Instant,
    pub side: f32,
}

/// One tile halo, built for its color at the scale drawn
/// ([`crate::view::render::tile_glow`]).
#[derive(Debug, Clone)]
pub struct Glow {
    pub color: Color,
    pub bits: IconBits,
}

/// One group's tile icon, decoded once at the scale drawn (see
/// `Center::refresh`): a repaint blits it and looks nothing up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tile {
    /// The app the group shares.
    pub app: String,
    /// The decoded icon; none draws the letter tile.
    pub bits: Option<IconBits>,
    /// What `bits` was loaded for: a change loads it again.
    pub asked: Option<Asked>,
}

/// What one repaint shows past the panel itself: the marks, the scroll,
/// the rows in motion (none at rest), the tiles' halos and their icons.
#[derive(Debug, Clone, Copy, Default)]
pub struct Scene<'a> {
    pub marks: Marks<'a>,
    pub scroll: u32,
    pub moving: Option<Moving<'a>>,
    pub glows: &'a [Glow],
    pub tiles: &'a [Tile],
}

/// How a row is faded: its opacity, and the color under it its inks fade
/// toward (the block's), so a leaving row's text goes as its fills do
/// without a layer to composite.
#[derive(Debug, Clone, Copy)]
struct Fade {
    alpha: u8,
    under: Color,
}

impl Fade {
    /// An ink at this opacity over [`Fade::under`].
    fn ink(self, ink: Color) -> Color {
        if self.alpha == 255 {
            ink
        } else {
            self.under.mix(ink, self.alpha)
        }
    }

    /// A fill's own alpha at this opacity.
    fn of(self, alpha: u8) -> u8 {
        ((u16::from(alpha) * u16::from(self.alpha) + 127) / 255) as u8
    }
}

/// What every row's paint reads, resolved once per repaint.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    look: &'a Look,
    marks: Marks<'a>,
    glows: &'a [Glow],
    tiles: &'a [Tile],
    em: f32,
    meta: f32,
    label_em: f32,
    fg: Color,
    clip: Span,
    title_ink: Ink,
    /// The small radius (tiles' cap, buttons', icon boxes').
    small: u32,
    block_radius: u32,
    block_alpha: u8,
    /// The block's color over a flat surface: what a fade fades toward.
    block: Color,
    /// The lit top edge's strength (0 on a light look).
    edge: u8,
    /// An opaque panel's fill gradient (top and bottom stops, its first
    /// device row in the body window's rows, and how many rows it spans):
    /// a block then stores its exact color row by row instead of blending
    /// the foreground over the panel, which is most of a repaint's pixels.
    /// None on a translucent or a frosted panel, which blends.
    opaque: Option<(Color, Color, i64, u32)>,
}

/// What every row's paint reads for `panel` in a canvas `width` wide.
fn context<'a>(
    width: u32,
    panel: &Panel,
    config: &Config,
    look: &'a Look,
    scene: &Scene<'a>,
    dev: Dev,
) -> Ctx<'a> {
    let fg = look.theme.foreground;
    let top = dev.y_at(panel.body.y);
    Ctx {
        look,
        marks: scene.marks,
        glows: scene.glows,
        tiles: scene.tiles,
        em: dev.em(look.font_size_px),
        meta: dev.em(card::meta_em(look.font_size_px)),
        label_em: dev.em(card::button_em(look.font_size_px)),
        fg,
        clip: Span { x: 0, width },
        title_ink: Ink {
            strikes: look.title_strikes(),
            tracking: look.title_tracking(),
            heavy: look.title_face(),
        },
        small: dev.len(TILE_RADIUS.min(panel.radius)),
        block_radius: dev.len(lay::block_radius(panel.radius)),
        block_alpha: lay::block_alpha(look),
        block: look.surface.mix(fg, lay::block_alpha(look)),
        edge: if look.surface.luminance() < EDGE_LIGHT_MAX_LUMINANCE {
            EDGE_LIGHT_ALPHA
        } else {
            0
        },
        // Frosted, the chrome under the blocks is the backdrop, not the
        // gradient: the blocks blend over it.
        opaque: (look.opacity >= 1.0 && !look.frost.frosted).then(|| {
            // The rows paint_chrome fills its gradient over: the frame
            // inside its ring.
            let frame = dev.rect(panel.frame);
            let inset = dev.thick(config.border_px);
            let stops = look.fill_stops();
            (
                stops.0,
                stops.1,
                i64::from(frame.y + inset) - i64::from(top),
                frame.height.saturating_sub(2 * inset),
            )
        }),
    }
}

/// Paints the groups' blocks at rest (fill, wash, lit edge, tile halo) at
/// `scene`'s scroll into `canvas`, which holds the chrome: the center keeps
/// this as the base a hover or a focus repaints over ([`Base::Blocks`]),
/// so such a repaint is a copy plus the rows. The marks and any motion in
/// `scene` are not read. Allocates nothing.
pub fn paint_blocks(
    canvas: &mut Canvas<'_>,
    panel: &Panel,
    config: &Config,
    look: &Look,
    scene: &Scene<'_>,
    dev: Dev,
) {
    let ctx = context(canvas.width(), panel, config, look, scene, dev);
    let top = dev.y_at(panel.body.y);
    let bottom = dev.y_at(panel.body.y.saturating_add(panel.body.height));
    let mut window = canvas.window(top, bottom.saturating_sub(top));
    let at = dev.scrolled(
        i64::from(panel.body.y) - i64::from(scene.scroll),
        i64::from(top),
    );
    let still = Fade {
        alpha: 255,
        under: ctx.block,
    };
    for row in &panel.rows {
        if let RowKind::Group(group) = &row.kind {
            let y0 = i64::from(group.block.y) - i64::from(scene.scroll);
            let y1 = y0 + i64::from(group.block.height);
            if y1 > 0 && y0 < i64::from(panel.body.height) {
                paint_block(&mut window, &ctx, group, group.block, at, still);
            }
        }
    }
}

/// The body window's device rows (first, end) of the blocks the window
/// cuts at `scene`'s scroll: at most the one across its top and the one
/// across its bottom. A cut block is drawn without its wash and lit edge
/// (they draw relative to the whole block), which the body layer's whole
/// blocks are not, so a frame spliced from the layer takes these rows from
/// the chrome and paints these blocks itself ([`Base::Body`]).
pub fn cut_rows(panel: &Panel, scroll: u32, dev: Dev) -> [Option<(u32, u32)>; 2] {
    let top = dev.y_at(panel.body.y);
    let height = dev
        .y_at(panel.body.y.saturating_add(panel.body.height))
        .saturating_sub(top);
    let at = dev.scrolled(i64::from(panel.body.y) - i64::from(scroll), i64::from(top));
    let mut cut = [None; 2];
    let mut found = 0;
    for row in &panel.rows {
        if let RowKind::Group(group) = &row.kind
            && let Some(rect) = clipped(at, group.block, height)
            && whole(at, group.block, height).is_none()
            && let Some(slot) = cut.get_mut(found)
        {
            *slot = Some((rect.y, rect.y + rect.height));
            found += 1;
        }
    }
    cut
}

/// Paints the tile halos of the groups on screen at `scene`'s scroll, and
/// the blocks the window cuts ([`cut_rows`]), into `canvas`, which holds
/// the body layer spliced over the chrome ([`super::body::Body::splice`]):
/// with it, what [`paint_blocks`] makes. Allocates nothing.
pub fn paint_halos(
    canvas: &mut Canvas<'_>,
    panel: &Panel,
    config: &Config,
    look: &Look,
    scene: &Scene<'_>,
    dev: Dev,
) {
    let ctx = context(canvas.width(), panel, config, look, scene, dev);
    let top = dev.y_at(panel.body.y);
    let bottom = dev.y_at(panel.body.y.saturating_add(panel.body.height));
    let mut window = canvas.window(top, bottom.saturating_sub(top));
    let at = dev.scrolled(
        i64::from(panel.body.y) - i64::from(scene.scroll),
        i64::from(top),
    );
    let height = window.height();
    let still = Fade {
        alpha: 255,
        under: ctx.block,
    };
    for row in &panel.rows {
        if let RowKind::Group(group) = &row.kind {
            let y0 = i64::from(group.block.y) - i64::from(scene.scroll);
            let y1 = y0 + i64::from(group.block.height);
            if y1 > 0 && y0 < i64::from(panel.body.height) {
                if whole(at, group.block, height).is_none() {
                    paint_block_fill(&mut window, &ctx, group, group.block, at, still);
                }
                paint_halo(&mut window, &ctx, group, at);
            }
        }
    }
}

/// Paints the groups' blocks without their halos (fill, wash, lit edge)
/// into `canvas`, the body layer ([`super::body`]): its rows are the
/// body's content from logical row `band_top`, each device row of it
/// already holding the chrome under the body. Scale `dev` is an integer
/// scale (the layer is copied a whole number of device rows per logical
/// row). Allocates nothing.
pub fn paint_body_band(
    canvas: &mut Canvas<'_>,
    panel: &Panel,
    config: &Config,
    look: &Look,
    dev: Dev,
    band_top: u32,
) {
    let scene = Scene::default();
    let ctx = context(canvas.width(), panel, config, look, &scene, dev);
    let rows = canvas.height();
    let at = dev.scrolled(
        i64::from(panel.body.y) - i64::from(band_top),
        i64::from(dev.y_at(panel.body.y)),
    );
    let still = Fade {
        alpha: 255,
        under: ctx.block,
    };
    for row in &panel.rows {
        if let RowKind::Group(group) = &row.kind {
            let y0 = at.y(i64::from(group.block.y));
            let y1 = at.y(i64::from(group.block.y) + i64::from(group.block.height));
            if y1 > 0 && y0 < i64::from(rows) {
                paint_block_fill(canvas, &ctx, group, group.block, at, still);
            }
        }
    }
}

/// What the canvas already holds when [`paint`] starts, copied from the
/// center's kept layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// Nothing: the chrome and the blocks are painted.
    Nothing,
    /// The chrome ([`paint_chrome`]): the blocks are painted.
    Chrome,
    /// The chrome with the body layer's blocks at the scene's scroll
    /// spliced in ([`paint_body_band`]), but for the rows of the blocks the
    /// window cuts ([`cut_rows`]): those blocks, the halos, the rows and
    /// the marks are painted. Only for a scene with no rows in motion.
    Body,
    /// The chrome and the blocks at rest at the scene's scroll
    /// ([`paint_blocks`]): only the rows and the marks are painted. Only
    /// for a scene with no rows in motion (moving blocks are not the kept
    /// ones); with rows in motion it is taken as [`Base::Chrome`] and the
    /// blocks are painted again over the kept ones.
    Blocks,
}

/// Paints `panel` into `canvas`, through `dev`, over what `base` says the
/// canvas holds: the chrome ([`paint_chrome`]) and the blocks
/// ([`paint_blocks`]) where it does not hold them, then the title row,
/// the status line, the rows as `scene` shows them and the scroll thumb.
/// Allocates nothing.
#[allow(clippy::too_many_arguments)] // A paint helper, as the cards' are.
pub fn paint(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    panel: &Panel,
    config: &Config,
    look: &Look,
    shadow: Option<&Shadow>,
    moon: &Moon,
    scene: &Scene<'_>,
    dev: Dev,
    base: Base,
) {
    if base == Base::Nothing {
        // No kept chrome (its buffer could not be made): the flat fill,
        // never a frosted one painted on every repaint.
        paint_chrome(
            canvas,
            panel,
            config,
            look,
            shadow,
            dev,
            &mut Flat::default().under(),
        );
    }
    let blocks_done = matches!(base, Base::Blocks | Base::Body) && scene.moving.is_none();
    let halos_due = base == Base::Body && scene.moving.is_none();
    let marks = scene.marks;
    let scroll = scene.scroll;
    let clip = Span {
        x: 0,
        width: canvas.width(),
    };
    let ladder = look.ladder();
    let hover_fill = look.over_surface(ladder.hover);
    let focus_fill = look.over_surface(ladder.selected);
    let fg = look.theme.foreground;
    let body_ink = look.body_ink();
    let ctx = context(canvas.width(), panel, config, look, scene, dev);
    let top = dev.y_at(panel.body.y);
    let marked = |target: &Target| -> Option<Color> {
        if marks.focus == Some(target) {
            Some(focus_fill)
        } else if marks.hover == Some(target) {
            Some(hover_fill)
        } else {
            None
        }
    };

    let header = &panel.header;
    paint_line(
        text,
        canvas,
        &header.title,
        fg,
        look,
        ctx.em,
        clip,
        // Bold as the cards' headers: `title.weight` and `title.spacing`
        // are the summary's, and the layout measured the title so.
        BODY_INK,
        dev,
    );
    if let Some(count) = &header.count {
        paint_line(
            text,
            canvas,
            count,
            look.theme.dim,
            look,
            ctx.meta,
            clip,
            BODY_INK,
            dev,
        );
    }
    if let Some((rect, label)) = &header.clear {
        if let Some(fill) = marked(&Target::ClearAll) {
            fill_card(
                canvas,
                dev.rect(*rect),
                dev.len(lay::CLEAR_H / 3).min(ctx.small.max(1)),
                fill,
                255,
            );
        }
        paint_line(
            text,
            canvas,
            label,
            body_ink,
            look,
            ctx.label_em,
            clip,
            BODY_INK,
            dev,
        );
    }
    paint_switch(
        canvas,
        header.switch,
        header.on,
        look,
        marked(&Target::Dnd),
        dev,
        (moon, clip),
    );
    if let Some((glyph, line)) = &header.status {
        paint_moon(canvas, dev.rect(*glyph), moon, body_ink, clip);
        paint_line(
            text, canvas, line, body_ink, look, ctx.meta, clip, BODY_INK, dev,
        );
    }

    let bottom = dev.y_at(panel.body.y.saturating_add(panel.body.height));
    let mut window = canvas.window(top, bottom.saturating_sub(top));
    let scrolled = |dy: i32| {
        dev.scrolled(
            i64::from(panel.body.y) - i64::from(scroll) + i64::from(dy),
            i64::from(top),
        )
    };
    let shows = |rect: Rect, dy: i32| {
        let y0 = i64::from(rect.y) + i64::from(dy) - i64::from(scroll);
        let y1 = y0 + i64::from(rect.height);
        y1 > 0 && y0 < i64::from(panel.body.height)
    };
    let row_dy = |index: usize| {
        scene
            .moving
            .map_or(0, |m| m.motion.row_dy(index, &m.timing, m.now))
    };
    let still = Fade {
        alpha: 255,
        under: ctx.block,
    };
    // The blocks first (unless the base holds them at rest), every
    // head's then every entry's over them. The body layer holds the
    // blocks without their halos: those go on here.
    if halos_due {
        let height = window.height();
        for row in &panel.rows {
            if let RowKind::Group(group) = &row.kind
                && shows(group.block, 0)
            {
                // The blocks the window cuts are not the layer's whole
                // ones (see `cut_rows`): painted here, as at rest.
                if whole(scrolled(0), group.block, height).is_none() {
                    paint_block_fill(&mut window, &ctx, group, group.block, scrolled(0), still);
                }
                paint_halo(&mut window, &ctx, group, scrolled(0));
            }
        }
    }
    for (index, row) in panel.rows.iter().enumerate() {
        if blocks_done {
            break;
        }
        if let RowKind::Group(group) = &row.kind {
            let dy = row_dy(index);
            let extra = scene
                .moving
                .map_or(0, |m| m.motion.block_dy(index, &m.timing, m.now));
            let block = grown(group.block, extra);
            if shows(block, dy) {
                paint_block(&mut window, &ctx, group, block, scrolled(dy), still);
            }
        }
    }
    for (index, row) in panel.rows.iter().enumerate() {
        let dy = row_dy(index);
        let reach = match &row.kind {
            // A head's tile hangs below its row.
            RowKind::Group(group) => Rect {
                height: group.block.height,
                ..row.rect
            },
            _ => row.rect,
        };
        if shows(reach, dy) {
            paint_row(&mut window, text, &ctx, row, scrolled(dy), still);
        }
    }
    let border = config.border_px;
    if let Some(moving) = scene.moving {
        for ghost in moving.motion.ghosts() {
            let (dx, alpha) = Motion::ghost_pose(ghost, &moving.exit, moving.now, moving.side);
            if alpha == 0 {
                continue;
            }
            let fade = Fade {
                alpha,
                under: ctx.block,
            };
            let at = scrolled(ghost.dy).nudged(i64::from(dx));
            // A leaving row is cut at the panel's ring, never drawn past it.
            let inner_x = dev.x_at(panel.frame.x + border);
            let inner_end = dev.x_at((panel.frame.x + panel.frame.width).saturating_sub(border));
            let ctx = Ctx {
                clip: Span {
                    x: inner_x,
                    width: inner_end.saturating_sub(inner_x),
                },
                ..ctx
            };
            for row in &ghost.rows {
                if let RowKind::Group(group) = &row.kind
                    && shows(group.block, ghost.dy)
                {
                    paint_block(&mut window, &ctx, group, group.block, at, fade);
                }
            }
            for row in &ghost.rows {
                if shows(row.rect, ghost.dy) {
                    paint_row(&mut window, text, &ctx, row, at, fade);
                }
            }
        }
    }
    // The scroll thumb, while the body scrolls: 2 px in `dim` in the gap
    // between the blocks and the ring.
    if panel.content_h > panel.body.height && panel.body.height > 0 {
        let track = panel.body.height;
        let thumb_h =
            (u64::from(track) * u64::from(track) / u64::from(panel.content_h)).max(16) as u32;
        let travel = track.saturating_sub(thumb_h);
        let at =
            (u64::from(scroll) * u64::from(travel) / u64::from(panel.max_scroll().max(1))) as u32;
        let thumb = Rect {
            x: panel.content_x + panel.content_w + BLOCK_PAD + (lay::GAP - 2) / 2,
            y: panel.body.y + at.min(travel),
            width: 2,
            height: thumb_h.min(track),
        };
        let rect = dev.rect(thumb);
        fill_card(canvas, rect, rect.width / 2, look.theme.dim, 160);
    }
}

/// `rect` with its bottom moved `by` logical pixels (a block closing a gap),
/// never shorter than nothing.
fn grown(rect: Rect, by: i32) -> Rect {
    Rect {
        height: u32::try_from((i64::from(rect.height) + i64::from(by)).max(0)).unwrap_or(0),
        ..rect
    }
}

/// One group's block: the foreground's lift over the panel, the app's
/// wash from its left, the lit top edge on a dark look; then the tile's
/// halo (a still block only: a leaving one fades without it).
fn paint_block(
    window: &mut Canvas<'_>,
    ctx: &Ctx<'_>,
    group: &GroupRow,
    block: Rect,
    dev: Dev,
    fade: Fade,
) {
    paint_block_fill(window, ctx, group, block, dev, fade);
    if fade.alpha == 255 {
        paint_halo(window, ctx, group, dev);
    }
}

/// [`paint_block`] without the halo: what the body layer keeps.
fn paint_block_fill(
    window: &mut Canvas<'_>,
    ctx: &Ctx<'_>,
    group: &GroupRow,
    block: Rect,
    dev: Dev,
    fade: Fade,
) {
    let height = window.height();
    let radius = ctx.block_radius;
    let wash = group.wash.and_then(|wash| {
        let rect = whole(dev, block, height).and_then(|rect| cut(rect, ctx.clip))?;
        Some((wash, rect))
    });
    match ctx.opaque {
        Some((top, bottom, first, rows)) if fade.alpha == 255 => {
            let shade = Shade::Rows {
                top,
                bottom,
                first,
                rows,
                ink: ctx.fg,
                alpha: ctx.block_alpha,
            };
            block_rows(
                window,
                dev,
                block,
                (ctx.block_radius, ctx.block_alpha, ctx.clip),
                shade,
                wash,
            );
        }
        _ => {
            fill_shaded(
                window,
                dev,
                block,
                radius,
                (Shade::Flat(ctx.fg), fade.of(ctx.block_alpha)),
                height,
                ctx.clip,
            );
            if let Some((wash, rect)) = wash {
                window.fill_rounded_hfade(
                    region(rect),
                    radius,
                    wash,
                    fade.of(scootui::surface::WASH_ALPHA),
                    scootui::surface::wash_reach(rect.width),
                );
            }
        }
    }
    if ctx.edge > 0
        && let Some(rect) = whole(dev, block, height).and_then(|rect| cut(rect, ctx.clip))
    {
        window.edge_light(region(rect), radius, WHITE, fade.of(ctx.edge));
    }
}

/// One group's tile halo, whole or not at all: a halo cut by the window's
/// edge would show a hard line.
fn paint_halo(window: &mut Canvas<'_>, ctx: &Ctx<'_>, group: &GroupRow, dev: Dev) {
    let height = window.height();
    if let Some(glow) = ctx
        .glows
        .iter()
        .find(|glow| glow.color == group.accent.fill)
    {
        let tile = dev.rect(group.tile);
        let reach = dev.len(TILE_GLOW_BLUR);
        let x = tile.x.saturating_sub(reach);
        let y = dev.y(i64::from(group.tile.y)) - i64::from(reach);
        // Whole or not at all: a halo cut by the window's edge would show
        // a hard line.
        if let Ok(y) = u32::try_from(y)
            && y.saturating_add(glow.bits.side) <= height
        {
            window.blit_rounded(x, y, glow.bits.side, &glow.bits.pixels, 0, ctx.clip);
        }
    }
}

/// An opaque panel's block at rest: its fill and its wash, row by row. On
/// an opaque panel a straight row (no corner of the fill or the wash on
/// it) depends only on the block's color there, which the panel's
/// gradient moves by a level every few dozen rows: a straight row the
/// same color as the straight row above it is a copy of that row, so only
/// the rows where the color changes (and the corner rows) are filled and
/// washed. Byte for byte what the fill and then the wash over the whole
/// block draw. Allocates nothing.
fn block_rows(
    window: &mut Canvas<'_>,
    dev: Dev,
    block: Rect,
    (radius, block_alpha, clip): (u32, u8, Span),
    shade: Shade,
    wash: Option<(Color, Rect)>,
) {
    let height = window.height();
    let shape = Shape::of(dev, block, radius);
    if block.width == 0 || block.height == 0 {
        return;
    }
    // The wash's own straight band, in window rows.
    let wash_band = wash.map(|(_, rect)| {
        let r = scootui::region::effective_radius(radius, rect.width, rect.height);
        let y = i64::from(rect.y);
        (y + i64::from(r))..(y + i64::from(rect.height) - i64::from(r))
    });
    // What a copy carries: the fill's columns, which hold the wash too.
    let span = match cut(
        Rect {
            x: shape.x0,
            y: 0,
            width: shape.w,
            height: 1,
        },
        clip,
    ) {
        Some(rect) => Span {
            x: rect.x,
            width: rect.width,
        },
        None => return,
    };
    let (mut top, mut bottom) = (shape.y0, shape.y0 + shape.h);
    if let Some((_, rect)) = wash {
        top = top.min(i64::from(rect.y));
        bottom = bottom.max(i64::from(rect.y) + i64::from(rect.height));
    }
    let (top, bottom) = (top.max(0), bottom.min(i64::from(height)));
    let straight =
        |y: i64| shape.straight(y) && wash_band.as_ref().is_none_or(|band| band.contains(&y));
    // The wash over a solid fill is the same on every straight row: copy
    // one, and give the corner rows their corners. Only where the wash is
    // the whole block's (never a cut one) and the fill one color.
    let solid = matches!(shade, Shade::Rows { top, bottom, .. } if top == bottom);
    let whole_block = wash.is_none_or(|(_, rect)| {
        rect.x == shape.x0
            && rect.width == shape.w
            && i64::from(rect.y) == shape.y0
            && i64::from(rect.height) == shape.h
    });
    let reference = (top..bottom).find(|y| straight(*y));
    let fast = solid && whole_block && reference.is_some();
    // Rows without a corner (the fill is the same on each): fill one and
    // copy it, the wash included.
    let mut above: Option<Color> = None;
    for y in top..bottom {
        if !straight(y) {
            continue;
        }
        let (color, _) = shade.at(y, 255);
        if above == Some(color) {
            // `y` is a window row, at most the window's height.
            let row = y as u32;
            window.copy_row(row - 1, row, span);
        } else {
            fill_shaded_rows(
                window,
                dev,
                block,
                radius,
                (shade, block_alpha),
                (height, clip),
                y..y + 1,
            );
            if let Some((wash, rect)) = wash {
                window.fill_rounded_hfade_rows(
                    region(rect),
                    radius,
                    wash,
                    scootui::surface::WASH_ALPHA,
                    scootui::surface::wash_reach(rect.width),
                    y as u32..y as u32 + 1,
                );
            }
        }
        above = Some(color);
    }
    if !fast {
        for y in top..bottom {
            if straight(y) {
                continue;
            }
            fill_shaded_rows(
                window,
                dev,
                block,
                radius,
                (shade, block_alpha),
                (height, clip),
                y..y + 1,
            );
            if let Some((wash, rect)) = wash {
                window.fill_rounded_hfade_rows(
                    region(rect),
                    radius,
                    wash,
                    scootui::surface::WASH_ALPHA,
                    scootui::surface::wash_reach(rect.width),
                    y as u32..y as u32 + 1,
                );
            }
        }
        return;
    }
    // The corner rows: fill (the corners take the shape's coverage), take
    // the straight middle from the reference row, then wash the corners
    // only. The wash on the middle is the reference's, byte for byte.
    let Some(reference) = reference else {
        return;
    };
    let inner = {
        let r = u32::try_from(shape.r).unwrap_or(u32::MAX);
        let from = span.x.max(shape.x0.saturating_add(r));
        let to = span
            .end()
            .min(shape.x0.saturating_add(shape.w).saturating_sub(r));
        (from < to).then_some(Span {
            x: from,
            width: to - from,
        })
    };
    for y in top..bottom {
        if straight(y) {
            continue;
        }
        fill_shaded_rows(
            window,
            dev,
            block,
            radius,
            (shade, block_alpha),
            (height, clip),
            y..y + 1,
        );
        if let Some(inner) = inner {
            window.copy_row(reference as u32, y as u32, inner);
        }
        if let Some((wash, rect)) = wash {
            window.fill_rounded_hfade_corners(
                region(rect),
                radius,
                wash,
                scootui::surface::WASH_ALPHA,
                scootui::surface::wash_reach(rect.width),
                y as u32,
            );
        }
    }
}

/// The light of a dark block's top edge.
const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};

/// One row (a head or an entry) through `dev` (its offset already in),
/// at `fade`.
fn paint_row(
    window: &mut Canvas<'_>,
    text: &mut Text,
    ctx: &Ctx<'_>,
    row: &Row,
    dev: Dev,
    fade: Fade,
) {
    match &row.kind {
        RowKind::Empty(line) => {
            paint_line(
                text,
                window,
                line,
                fade.ink(ctx.look.theme.dim),
                ctx.look,
                ctx.em,
                ctx.clip,
                BODY_INK,
                dev,
            );
        }
        RowKind::Group(group) => paint_head(window, text, ctx, row, group, dev, fade),
        RowKind::Entry(entry) => paint_entry(window, text, ctx, row, entry, dev, fade),
    }
}

/// A row's fill under the keyboard's focus (the ladder's selected step)
/// or the pointer (its hover step), over the block.
fn row_mark(ctx: &Ctx<'_>, is: impl Fn(&Target) -> bool) -> Option<u8> {
    let ladder = ctx.look.ladder();
    if ctx.marks.focus.is_some_and(&is) {
        Some(ladder.selected.alpha)
    } else if ctx.marks.hover.is_some_and(&is) {
        Some(ladder.hover.alpha)
    } else {
        None
    }
}

/// A group's letter tile: the app's initial in its ink on the accent,
/// rounded as the card's. What a group draws when it has no icon.
fn paint_letter(
    window: &mut Canvas<'_>,
    text: &mut Text,
    ctx: &Ctx<'_>,
    group: &GroupRow,
    rect: Rect,
    dev: Dev,
    fade: Fade,
) {
    fill_in(
        window,
        ctx.clip,
        rect,
        ctx.small,
        group.accent.fill,
        fade.of(255),
    );
    let mut buf = [0u8; 4];
    let letter = group.letter.encode_utf8(&mut buf);
    let face = scootui::text::Face::BOLD;
    let w = text.measure_face(None, letter, ctx.em, face) as i64;
    let baseline = dev.y(i64::from(group.tile.y)) + text.metrics(ctx.em).baseline(rect.height);
    text.draw_tracked(
        window,
        None,
        letter,
        (ctx.em, face, 0.0),
        i64::from(rect.x) + (i64::from(rect.width) - w) / 2,
        baseline,
        fade.ink(group.accent.ink),
        ctx.clip,
    );
}

/// A group's head: its focus or hover fill, the tile (its icon, else its letter), the
/// app name and count (two entries or more), the chevron (likewise, or
/// collapsed), the clear button while the head is under the pointer or
/// the focus, and a collapsed group's peek.
fn paint_head(
    window: &mut Canvas<'_>,
    text: &mut Text,
    ctx: &Ctx<'_>,
    row: &Row,
    group: &GroupRow,
    dev: Dev,
    fade: Fade,
) {
    let height = window.height();
    let look = ctx.look;
    let own = |t: &Target| matches!(t, Target::Group(app) if *app == group.app);
    if let Some(alpha) = row_mark(ctx, own) {
        fill_clipped(
            window,
            dev,
            row.rect,
            dev.len(FOCUS_RADIUS),
            ctx.fg,
            fade.of(alpha),
            height,
            ctx.clip,
        );
    }
    if let Some(rect) = whole(dev, group.tile, height) {
        // The icon alone, as a card's tile draws it (its own corners, no
        // plate); a group with none is the app's letter on its accent.
        let icon = ctx
            .tiles
            .iter()
            .find(|tile| tile.app == group.app)
            .and_then(|tile| tile.bits.as_ref());
        if let Some(bits) = icon {
            blit(
                window,
                bits,
                (rect.x, rect.y, rect.width),
                fade.of(255),
                ctx.clip,
            );
        } else {
            paint_letter(window, text, ctx, group, rect, dev, fade);
        }
    }
    paint_line(
        text,
        window,
        &group.name,
        fade.ink(ctx.fg),
        look,
        ctx.meta,
        ctx.clip,
        BODY_INK,
        dev,
    );
    // One entry needs no count, nor a chevron while it shows.
    let several = group.entries > 1;
    if several {
        paint_line(
            text,
            window,
            &group.count,
            fade.ink(group.quiet),
            look,
            ctx.meta,
            ctx.clip,
            BODY_INK,
            dev,
        );
    }
    // The clear button shows while the head is under the pointer or the
    // focus, as a card's close button does: at rest the head is the tile,
    // the name, the count and the chevron.
    let in_head =
        |t: &Target| matches!(t, Target::Group(app) | Target::GroupClear(app) if *app == group.app);
    if ctx.marks.focus.is_some_and(in_head) || ctx.marks.hover.is_some_and(in_head) {
        let clear = row_mark(
            ctx,
            |t: &Target| matches!(t, Target::GroupClear(app) if *app == group.app),
        );
        paint_icon_box(
            window,
            group.clear,
            clear.map(|alpha| (ctx.fg, fade.of(alpha))),
            (ctx.small, ctx.clip),
            dev,
            |canvas, glyph, hovered| {
                let ink = if hovered { ctx.fg } else { group.quiet };
                paint_cross(canvas, glyph, dev.em(1.5), fade.ink(ink), ctx.clip);
            },
        );
    }
    if several || group.collapsed {
        paint_icon_box(
            window,
            group.chevron,
            None,
            (ctx.small, ctx.clip),
            dev,
            |canvas, glyph, _| {
                paint_chevron(
                    canvas,
                    glyph,
                    group.collapsed,
                    fade.ink(group.quiet),
                    ctx.clip,
                );
            },
        );
    }
    if let Some(peek) = &group.peek {
        paint_line(
            text,
            window,
            peek,
            fade.ink(group.body),
            look,
            ctx.em,
            ctx.clip,
            BODY_INK,
            dev,
        );
    }
}

/// One entry: the urgent tint of a critical one, its focus or hover fill,
/// the summary, body, progress and buttons, the meta line (its mark, then
/// the time, or "Go to app →" when a click on the row goes there), and the
/// dismiss button while the row is under the pointer or the focus.
fn paint_entry(
    window: &mut Canvas<'_>,
    text: &mut Text,
    ctx: &Ctx<'_>,
    row: &Row,
    entry: &EntryRow,
    dev: Dev,
    fade: Fade,
) {
    let height = window.height();
    let look = ctx.look;
    let key = entry.key;
    let in_row = |t: &Target| matches!(t, Target::Entry(k) | Target::Action(k, _) | Target::Dismiss(k) if *k == key);
    let radius = dev.len(FOCUS_RADIUS);
    if entry.critical {
        fill_clipped(
            window,
            dev,
            row.rect,
            radius,
            look.theme.urgent,
            fade.of(URGENT_TINT),
            height,
            ctx.clip,
        );
    }
    if let Some(alpha) = row_mark(ctx, in_row) {
        fill_clipped(
            window,
            dev,
            row.rect,
            radius,
            ctx.fg,
            fade.of(alpha),
            height,
            ctx.clip,
        );
    }
    paint_line(
        text,
        window,
        &entry.summary,
        fade.ink(ctx.fg),
        look,
        ctx.em,
        ctx.clip,
        ctx.title_ink,
        dev,
    );
    for line in &entry.body {
        paint_line(
            text,
            window,
            line,
            fade.ink(entry.body_ink),
            look,
            ctx.em,
            ctx.clip,
            BODY_INK,
            dev,
        );
    }
    if let Some((bar, value)) = entry.progress
        && let Some(rect) = whole(dev, bar, height)
    {
        paint_progress(window, rect, look, value, (fade, ctx.clip));
    }
    let button_radius = dev.len(lay::BUTTON_H / 3).min(ctx.small.max(1));
    for (index, button) in entry.buttons.iter().enumerate() {
        let mark = row_mark(
            ctx,
            |t: &Target| matches!(t, Target::Action(k, action) if *k == key && *action == button.key),
        );
        let fill = match (index, mark) {
            (0, Some(_)) => Some((entry.primary.1, 255)),
            (0, None) => Some((entry.primary.0, 255)),
            (_, Some(alpha)) => Some((ctx.fg, alpha)),
            _ => None,
        };
        let Some(rect) = whole(dev, button.rect, height) else {
            continue;
        };
        if let Some((color, alpha)) = fill {
            fill_in(window, ctx.clip, rect, button_radius, color, fade.of(alpha));
        }
        let baseline = dev.y(i64::from(button.rect.y))
            + text
                .metrics(ctx.label_em)
                .baseline(dev.len(button.rect.height));
        let label_w = text.measure(None, &button.label, ctx.label_em) as i64;
        let x = dev.x(i64::from(button.rect.x))
            + (i64::from(dev.len(button.rect.width)) - label_w).max(0) / 2;
        text.draw(
            window,
            None,
            &button.label,
            ctx.label_em,
            x,
            baseline,
            fade.ink(ctx.fg),
            ctx.clip,
        );
    }
    if let Some(badge) = entry.badge
        && let Some(rect) = whole(dev, badge, height)
    {
        // The block's own color parts the disc from the urgent tint under
        // it, as the card's fill parts its badge from an icon.
        let ring = dev.len(2);
        let outer = Rect {
            x: rect.x.saturating_sub(ring),
            y: rect.y.saturating_sub(ring),
            width: rect.width + 2 * ring,
            height: rect.height + 2 * ring,
        };
        fill_in(
            window,
            ctx.clip,
            outer,
            outer.width / 2,
            ctx.block,
            fade.of(255),
        );
        fill_in(
            window,
            ctx.clip,
            rect,
            rect.width / 2,
            entry.urgent.fill,
            fade.of(255),
        );
        let size = ctx.em * 0.8;
        let face = scootui::text::Face::BOLD;
        let w = text.measure_face(None, "!", size, face) as i64;
        let baseline = dev.y(i64::from(badge.y)) + text.metrics(size).baseline(rect.height);
        text.draw_tracked(
            window,
            None,
            "!",
            (size, face, 0.0),
            i64::from(rect.x) + (i64::from(rect.width) - w) / 2,
            baseline,
            fade.ink(entry.urgent.ink),
            ctx.clip,
        );
    }
    if let Some(dot) = entry.dot
        && let Some(rect) = whole(dev, dot, height)
    {
        fill_in(
            window,
            ctx.clip,
            rect,
            rect.width / 2,
            entry.accent.fill,
            fade.of(255),
        );
    }
    // Where a click goes: the row itself (not its dismiss button, not a
    // button of its own) under the pointer or the focus.
    let goes = ctx.marks.focus == Some(&Target::Entry(key))
        || ctx.marks.hover == Some(&Target::Entry(key));
    if goes {
        paint_line(
            text,
            window,
            &entry.go,
            fade.ink(ctx.fg),
            look,
            ctx.meta,
            ctx.clip,
            BODY_INK,
            dev,
        );
    } else {
        paint_line(
            text,
            window,
            &entry.time,
            fade.ink(entry.quiet),
            look,
            ctx.meta,
            ctx.clip,
            BODY_INK,
            dev,
        );
    }
    let shown = ctx.marks.focus.is_some_and(in_row) || ctx.marks.hover.is_some_and(in_row);
    if shown {
        let own = row_mark(ctx, |t: &Target| *t == Target::Dismiss(key));
        paint_icon_box(
            window,
            entry.dismiss,
            own.map(|alpha| (ctx.fg, fade.of(alpha))),
            (ctx.small, ctx.clip),
            dev,
            |canvas, glyph, hovered| {
                let ink = if hovered { ctx.fg } else { entry.quiet };
                paint_cross(canvas, glyph, dev.em(1.5), fade.ink(ink), ctx.clip);
            },
        );
    }
}

/// The progress bar in its track (`bar`, device pixels), both with fully
/// round ends, as the card draws it: the look's progress track, and its
/// `accent` for the first `value` percent (none at 0); faded with the row.
fn paint_progress(
    window: &mut Canvas<'_>,
    bar: Rect,
    look: &Look,
    value: u8,
    (fade, clip): (Fade, Span),
) {
    let radius = bar.height / 2;
    let Some(track) = cut(bar, clip) else {
        return;
    };
    window.fill_pill(
        Span {
            x: track.x,
            width: track.width,
        },
        bar.y,
        bar.y + bar.height,
        radius,
        fade.ink(look.progress_track()),
    );
    let fill = bar.width * u32::from(value.min(100)) / 100;
    let done = Rect {
        width: fill.max(bar.height.min(bar.width)),
        ..bar
    };
    if fill > 0
        && let Some(done) = cut(done, clip)
    {
        window.fill_pill(
            Span {
                x: done.x,
                width: done.width,
            },
            bar.y,
            bar.y + bar.height,
            radius,
            fade.ink(look.theme.accent),
        );
    }
}

/// Scales a frame's alpha down to `alpha` (the entrance's fade): every
/// premultiplied byte times `alpha / 255`. Allocates nothing.
pub fn fade(pixels: &mut [u8], alpha: u8) {
    if alpha == 255 {
        return;
    }
    let a = u16::from(alpha);
    for byte in pixels.iter_mut() {
        *byte = ((u16::from(*byte) * a + 127) / 255) as u8;
    }
}

/// `rect` (device pixels) cut to the columns of `clip`; `None` when
/// nothing is left.
fn cut(rect: Rect, clip: Span) -> Option<Rect> {
    let x0 = rect.x.max(clip.x);
    let x1 = rect.x.saturating_add(rect.width).min(clip.end());
    (x1 > x0).then_some(Rect {
        x: x0,
        width: x1 - x0,
        ..rect
    })
}

/// [`fill_card`] cut to the columns of `clip` (a leaving row stops at the
/// panel's ring).
fn fill_in(window: &mut Canvas<'_>, clip: Span, rect: Rect, radius: u32, color: Color, alpha: u8) {
    if let Some(rect) = cut(rect, clip) {
        fill_card(window, rect, radius, color, alpha);
    }
}

/// A logical rect in the body's window as a device rect cut to the
/// window's rows; `None` when none of it shows.
fn clipped(dev: Dev, rect: Rect, height: u32) -> Option<Rect> {
    let y0 = dev.y(i64::from(rect.y));
    let y1 = dev.y(i64::from(rect.y) + i64::from(rect.height));
    let (top, bottom) = (y0.max(0), y1.min(i64::from(height)));
    if bottom <= top || rect.width == 0 {
        return None;
    }
    Some(Rect {
        x: dev.x_at(rect.x),
        y: top as u32,
        width: dev.thick(rect.width),
        height: (bottom - top) as u32,
    })
}

/// A logical rect as a device rect when all of it is inside the window's
/// rows: a shape that must not be cut (a tile, a badge, a button, the
/// wash and the lit edge, which draw relative to their shape's top).
fn whole(dev: Dev, rect: Rect, height: u32) -> Option<Rect> {
    let cut = clipped(dev, rect, height)?;
    (cut.height >= dev.len(rect.height)).then_some(cut)
}

/// Fills the logical `rect` in `color` at `alpha`, its corners
/// rounded by `radius` (device pixels), cut to the columns of `clip` and to the window's rows without
/// rounding the cut: a block scrolled half under the title row keeps a
/// straight edge there and its own corners below. Corner pixels are
/// anti-aliased; the straight runs go through [`fill_card`]. Allocates
/// nothing.
#[allow(clippy::too_many_arguments)] // A paint helper, as the cards' are.
fn fill_clipped(
    window: &mut Canvas<'_>,
    dev: Dev,
    rect: Rect,
    radius: u32,
    color: Color,
    alpha: u8,
    height: u32,
    clip: Span,
) {
    fill_shaded(
        window,
        dev,
        rect,
        radius,
        (Shade::Flat(color), alpha),
        height,
        clip,
    );
}

/// What a shape is filled with.
#[derive(Debug, Clone, Copy)]
enum Shade {
    /// One color, blended at the fill's alpha.
    Flat(Color),
    /// An opaque panel's gradient (`top` to `bottom` over `rows` device
    /// rows from row `first` of the window) with `ink` mixed in at
    /// `alpha`: the exact color a blend would make there, stored row by
    /// row (a plain store, no read of what is under it).
    Rows {
        top: Color,
        bottom: Color,
        first: i64,
        rows: u32,
        ink: Color,
        alpha: u8,
    },
}

impl Shade {
    /// The color at window row `y`, and the alpha to fill it at.
    fn at(self, y: i64, alpha: u8) -> (Color, u8) {
        match self {
            Shade::Flat(color) => (color, alpha),
            Shade::Rows {
                top,
                bottom,
                first,
                rows,
                ink,
                alpha: mix,
            } => {
                let row = u32::try_from((y - first).max(0)).unwrap_or(0);
                let row = row.min(rows.saturating_sub(1));
                (
                    scootui::paint::row_color(top, bottom, row, rows.max(1)).mix(ink, mix),
                    255,
                )
            }
        }
    }
}

/// [`fill_clipped`] with a [`Shade`]: a flat color is one run for the
/// straight band; an opaque panel's gradient is one run per row.
fn fill_shaded(
    window: &mut Canvas<'_>,
    dev: Dev,
    rect: Rect,
    radius: u32,
    (shade, alpha): (Shade, u8),
    height: u32,
    clip: Span,
) {
    fill_shaded_rows(
        window,
        dev,
        rect,
        radius,
        (shade, alpha),
        (height, clip),
        i64::MIN..i64::MAX,
    );
}

/// A shape in the body's window, in device pixels: its top row (possibly
/// above the window), height, left column, width and corner radius, as
/// [`fill_shaded`] fills it.
#[derive(Debug, Clone, Copy)]
struct Shape {
    y0: i64,
    h: i64,
    x0: u32,
    w: u32,
    r: i64,
}

impl Shape {
    fn of(dev: Dev, rect: Rect, radius: u32) -> Self {
        let y0 = dev.y(i64::from(rect.y));
        let h = i64::from(dev.thick(rect.height));
        let w = dev.thick(rect.width);
        Self {
            y0,
            h,
            x0: dev.x_at(rect.x),
            w,
            r: i64::from(radius.min(w / 2).min(u32::try_from(h / 2).unwrap_or(0))),
        }
    }

    /// Whether window row `y` is in the straight band (no corner on it).
    fn straight(self, y: i64) -> bool {
        y - self.y0 >= self.r && self.y0 + self.h - 1 - y >= self.r
    }
}

/// [`fill_shaded`] on the window rows in `only` alone, each drawn exactly
/// as the whole fill draws it.
fn fill_shaded_rows(
    window: &mut Canvas<'_>,
    dev: Dev,
    rect: Rect,
    radius: u32,
    (shade, alpha): (Shade, u8),
    (height, clip): (u32, Span),
    only: std::ops::Range<i64>,
) {
    if alpha == 0 || rect.width == 0 || rect.height == 0 {
        return;
    }
    // The full shape in device rows, the top possibly above the window.
    let Shape { y0, h, x0, w, r } = Shape::of(dev, rect, radius);
    let (top, bottom) = (
        y0.max(0).max(only.start),
        (y0 + h).min(i64::from(height)).min(only.end),
    );
    if bottom <= top {
        return;
    }
    let (band0, band1) = ((y0 + r).max(top), (y0 + h - r).min(bottom));
    match shade {
        Shade::Flat(color) if band1 > band0 => fill_in(
            window,
            clip,
            Rect {
                x: x0,
                y: band0 as u32,
                width: w,
                height: (band1 - band0) as u32,
            },
            0,
            color,
            alpha,
        ),
        Shade::Rows { .. } => {
            for y in band0..band1 {
                let (color, a) = shade.at(y, alpha);
                let row = Rect {
                    x: x0,
                    y: y as u32,
                    width: w,
                    height: 1,
                };
                fill_in(window, clip, row, 0, color, a);
            }
        }
        Shade::Flat(_) => {}
    }
    if r == 0 {
        return;
    }
    let rf = r as f32;
    for y in top..bottom {
        let from_top = y - y0;
        let from_bottom = y0 + h - 1 - y;
        if from_top >= r && from_bottom >= r {
            continue;
        }
        // The row's distance into its corner square, from the circle's
        // center line.
        let dy = if from_top < r {
            rf - from_top as f32 - 0.5
        } else {
            rf - from_bottom as f32 - 0.5
        };
        let inner = Rect {
            x: x0 + r as u32,
            y: y as u32,
            width: w.saturating_sub(2 * r as u32),
            height: 1,
        };
        let (color, alpha) = shade.at(y, alpha);
        if inner.width > 0 {
            fill_in(window, clip, inner, 0, color, alpha);
        }
        for i in 0..r {
            let dx = rf - i as f32 - 0.5;
            let d = (dx * dx + dy * dy).sqrt();
            let coverage = (rf - d + 0.5).clamp(0.0, 1.0);
            let a = (coverage * f32::from(alpha)).round() as u8;
            if a == 0 {
                continue;
            }
            let left = i64::from(x0) + i;
            let right = i64::from(x0) + i64::from(w) - 1 - i;
            window.blend(left, y, a, color, clip);
            window.blend(right, y, a, color, clip);
        }
    }
}

/// The do-not-disturb switch: the track (the accent while on, the
/// ladder's selected step while off), the knob at its end with the moon
/// cut into it in the track's color (so the switch says what it is even
/// off, with no status line beside it), and the focus or hover fill as a
/// ring around the track.
fn paint_switch(
    canvas: &mut Canvas<'_>,
    track: Rect,
    on: bool,
    look: &Look,
    mark: Option<Color>,
    dev: Dev,
    (moon, clip): (&Moon, Span),
) {
    let rect = dev.rect(track);
    let radius = rect.height / 2;
    let ladder = look.ladder();
    if let Some(mark) = mark {
        let ring = dev.len(3);
        let around = Rect {
            x: rect.x.saturating_sub(ring),
            y: rect.y.saturating_sub(ring),
            width: rect.width + 2 * ring,
            height: rect.height + 2 * ring,
        };
        fill_card(canvas, around, radius + ring, mark, 255);
    }
    let accent = look.theme.accent;
    let fill = if on {
        accent
    } else {
        look.over_surface(ladder.selected)
    };
    fill_card(canvas, rect, radius, fill, 255);
    let knob = dev.len(KNOB);
    let gap = rect.height.saturating_sub(knob) / 2;
    let x = if on {
        rect.x + rect.width.saturating_sub(knob + gap)
    } else {
        rect.x + gap
    };
    let ink = switch_knob(look, on);
    let knob_rect = Rect {
        x,
        y: rect.y + gap,
        width: knob,
        height: knob,
    };
    fill_card(canvas, knob_rect, knob / 2, ink, 255);
    paint_moon(canvas, knob_rect, moon, fill, clip);
}

/// The do-not-disturb switch's knob: on, the ink that reads on the accent;
/// off, the quiet body ink when it reads at 4.5:1 on the track (the
/// ladder's selected step), else the foreground (afterglow's `dim` sits at
/// 4.3:1 there). No allocation.
pub fn switch_knob(look: &Look, on: bool) -> Color {
    if on {
        return scootui::app_color::Accent::on(
            look.theme.accent,
            look.theme.foreground,
            look.surface,
        )
        .ink;
    }
    let track = look.over_surface(look.ladder().selected);
    [look.body_ink(), look.theme.foreground]
        .into_iter()
        .find(|ink| ink.contrast_ratio(track) >= 4.5)
        .unwrap_or(look.theme.foreground)
}

/// The moon's coverage blended in `ink` at `glyph` (device), centered.
fn paint_moon(canvas: &mut Canvas<'_>, glyph: Rect, moon: &Moon, ink: Color, clip: Span) {
    if moon.side == 0 || moon.coverage.len() < (moon.side * moon.side) as usize {
        return;
    }
    let ox = i64::from(glyph.x) + (i64::from(glyph.width) - i64::from(moon.side)) / 2;
    let oy = i64::from(glyph.y) + (i64::from(glyph.height) - i64::from(moon.side)) / 2;
    for row in 0..moon.side {
        for col in 0..moon.side {
            let coverage = moon.coverage[(row * moon.side + col) as usize];
            if coverage > 0 {
                canvas.blend(
                    ox + i64::from(col),
                    oy + i64::from(row),
                    coverage,
                    ink,
                    clip,
                );
            }
        }
    }
}

/// A 22 px icon box (device-mapped): its hover or focus fill (a color at
/// an alpha, blended over what is under it), then
/// `glyph` drawn into the centered glyph square.
fn paint_icon_box(
    canvas: &mut Canvas<'_>,
    rect: Rect,
    mark: Option<(Color, u8)>,
    (radius, clip): (u32, Span),
    dev: Dev,
    glyph: impl FnOnce(&mut Canvas<'_>, Rect, bool),
) {
    let Some(boxed) = clipped(dev, rect, canvas.height()) else {
        return;
    };
    // A box cut by the window's edge draws nothing: half a glyph reads
    // as a glitch, and the row scrolls into view on focus anyway.
    if boxed.height < dev.len(rect.height) {
        return;
    }
    if let Some((color, alpha)) = mark {
        fill_in(canvas, clip, boxed, radius, color, alpha);
    }
    let side = dev.len(GLYPH_PX);
    let square = Rect {
        x: boxed.x + boxed.width.saturating_sub(side) / 2,
        y: boxed.y + boxed.height.saturating_sub(side) / 2,
        width: side,
        height: side,
    };
    glyph(canvas, square, mark.is_some());
}

/// A chevron in the `glyph` square: pointing down (expanded) or right
/// (collapsed), two anti-aliased strokes.
fn paint_chevron(canvas: &mut Canvas<'_>, glyph: Rect, collapsed: bool, color: Color, clip: Span) {
    let side = glyph.width.min(glyph.height) as f32;
    if side < 3.0 {
        return;
    }
    let half = (side / 7.0).max(0.75);
    // Down: (0.2, 0.35) -> (0.5, 0.65) -> (0.8, 0.35); right: the same turned.
    let points: [(f32, f32); 3] = if collapsed {
        [(0.35, 0.2), (0.65, 0.5), (0.35, 0.8)]
    } else {
        [(0.2, 0.35), (0.5, 0.65), (0.8, 0.35)]
    };
    let p = |(x, y): (f32, f32)| (x * side, y * side);
    let (a, b, c) = (p(points[0]), p(points[1]), p(points[2]));
    let segment = |px: f32, py: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let (cx, cy) = (ax + t * dx - px, ay + t * dy - py);
        (cx * cx + cy * cy).sqrt()
    };
    for row in 0..glyph.height {
        for col in 0..glyph.width {
            let (px, py) = (col as f32 + 0.5, row as f32 + 0.5);
            let d = segment(px, py, a, b).min(segment(px, py, b, c));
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

#[cfg(test)]
mod tests;
