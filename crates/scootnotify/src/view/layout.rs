//! The card stack's geometry: cards to rectangles, text to lines.
//!
//! Pure over its inputs (the live notifications, the config, the
//! resolved look, the wall clock's zone): no Wayland, no filesystem, no
//! clock read. Layout runs when the content changes — an arrival, a close,
//! an expiry, a re-theme — and never per frame: the repaint replays the
//! stored lines, which is what the zero-allocation pin covers. The time in
//! each header is absolute and written at layout, so no tick wakes the loop.
//!
//! A card, top to bottom (logical pixels at the look's text size):
//!
//! ```text
//! ring ┬ pad 16
//!      ├ tile 36 at the left; summary (bold, 2 lines) · body (5 lines)
//!      │   (an image, when present, is a 44 px square at the right;
//!      │    the close box shows in the top-right corner under the pointer)
//!      ├ 6, progress 6            (with `value`)
//!      ├ 10, buttons 26           (with actions)
//!      ├ 8, meta (11 px text): "app · now" (or "Go to app →" under the pointer)
//!      └ pad 16
//! ```
//!
//! A card whose latest update carries `value` (and is not critical) is a
//! **capsule** instead: one row, a 24 px tile, one summary line and a 20 px
//! progress ring, with the action row, the close box and the tether in the
//! same places they take on a card. The body and the meta line wait for the
//! update that drops `value`, which lays out the full card above and
//! animates the growth in `view::motion`.
//!
//! Cards are [`GAP`] apart, newest first, and a stack of two or more ends
//! in a "N more · Clear all" pill on the anchored side.

use std::borrow::Cow;

use scootui::paint::Pad;
use scootui::text::{Face, Text};

use scootui::color::Color;

use super::clock::Wall;
use crate::bus::hints::Urgency;
use crate::config::{Anchor, Config, TimeStyle};
use crate::look::style::{DOT_GAP, DOT_PX, PILL_INSET};
use crate::look::{CardMark, CardShape, Look};
use crate::model::store::Notification;
use scootui::app_color::Accent;

/// The content pad inside the ring, in logical pixels: the shared
/// floating-surface pad.
pub const PAD: u32 = scootui::surface::PAD;
/// The gap between cards, and above the pill, in logical pixels: the gaps
/// click through (the input region is the cards' union).
pub const GAP: u32 = 12;
/// The app tile (the decoded icon, or the app's letter on its accent) at
/// the card's left, in logical pixels on a side.
pub const TILE_PX: u32 = 36;
/// The "!" badge a critical card's tile carries when it shows an app icon
/// (the letter tile already is a "!"): a disc this many logical pixels
/// across, overlapping the tile's top-right corner by [`BADGE_OVERLAP`],
/// so urgency never rests on color alone.
pub const BADGE_PX: u32 = 16;
/// How far the badge reaches past the tile's top and right edges.
pub const BADGE_OVERLAP: u32 = 5;
/// The app tile's corner radius, in logical pixels (never past the card's).
pub const TILE_RADIUS: u32 = 11;
/// The gap between the tile and the text column, in logical pixels.
pub const TILE_GAP: u32 = 14;
/// The close button's hit box, in logical pixels on a side: in the card's
/// top-right corner, shown while the pointer is on the card.
pub const CLOSE_PX: u32 = 26;
/// How far the close box sits in from the card's top and right edges.
pub const CLOSE_INSET: u32 = 8;
/// The close glyph, in logical pixels on a side, centered in its box.
pub const CLOSE_GLYPH: u32 = 10;
/// A capsule's vertical pad, in logical pixels: 12 above and below the
/// one row, so the pill's content is 48 high. The horizontal pad is the
/// card's [`PAD`], so a capsule and a card start their content on the
/// same left edge.
pub const CAPSULE_PAD: u32 = 12;
/// The app tile on a capsule, in logical pixels on a side.
pub const CAPSULE_TILE: u32 = 24;
/// The gap between a capsule's tile and its summary, in logical pixels.
pub const CAPSULE_GAP: u32 = 12;
/// The progress ring's outer diameter, in logical pixels.
pub const CAPSULE_RING: u32 = 20;
/// The progress ring's stroke width, in logical pixels.
pub const CAPSULE_RING_STROKE: u32 = 2;
/// The gap between a capsule's ring and the reserved close box.
pub const CAPSULE_RING_GAP: u32 = 8;
/// The space above the meta line ("app · now"), in logical pixels.
pub const META_ABOVE: u32 = 8;
/// The space above the progress bar, in logical pixels.
pub const PROGRESS_ABOVE: u32 = 6;
/// The progress bar's height, in logical pixels.
pub const PROGRESS_H: u32 = 6;
/// The space above the action row, in logical pixels.
pub const BUTTON_ABOVE: u32 = 10;
/// An action button's height, in logical pixels.
pub const BUTTON_H: u32 = 26;
/// The action label's horizontal pad, in logical pixels.
pub const BUTTON_PAD_X: u32 = 12;
/// The gap between action buttons, in logical pixels.
pub const BUTTON_GAP: u32 = 6;
/// An action button's corner radius, in logical pixels (never past the
/// card's): the shared control radius.
pub const BUTTON_RADIUS: u32 = scootui::surface::CONTROL_RADIUS;
/// The pill's height, in logical pixels.
pub const PILL_H: u32 = 26;
/// The pill's horizontal pad, in logical pixels.
pub const PILL_PAD_X: u32 = 12;
/// The pill's action.
pub const CLEAR_ALL: &str = "Clear all";

/// The notification's image (avatar, album art, a screenshot), in logical
/// pixels on a side: at the right of the text, top-aligned with the
/// summary.
pub const IMAGE_PX: u32 = 44;
/// The gap between the text and the image, in logical pixels.
pub const IMAGE_GAP: u32 = 10;
/// The image's corner radius, in logical pixels (never past the card's).
pub const IMAGE_RADIUS: u32 = 8;

/// The space above the tether's column map, in logical pixels.
pub const TETHER_ABOVE: u32 = 12;
/// A tether cell's widest size, in logical pixels: the same 22 x 14 block
/// the lab's sketch drew, shrunk to fit more columns.
pub const TETHER_CELL: u32 = 22;
/// A tether cell's height, in logical pixels.
pub const TETHER_H: u32 = 14;
/// The gap between tether cells, in logical pixels.
pub const TETHER_GAP: u32 = 4;
/// The narrowest a tether cell shrinks to before the map clips.
pub const TETHER_MIN_CELL: u32 = 4;
/// The most tether cells drawn at once: a map of 100 columns keeps this
/// window around the source, with a hint dot at each clipped side.
pub const TETHER_MAX_CELLS: u32 = 24;
/// The clipped-side hint dot's side, in logical pixels.
pub const TETHER_HINT: u32 = 3;
/// A tether cell's corner radius, in logical pixels.
pub const TETHER_RADIUS: u32 = 4;

/// The header's text size over the body's (11 px at 13).
pub fn meta_em(em: f32) -> f32 {
    em * 11.0 / 13.0
}

/// The action labels' text size over the body's (12 px at 13).
pub fn button_em(em: f32) -> f32 {
    em * 12.0 / 13.0
}

/// A rectangle in surface-local logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: u32,
    /// Top edge.
    pub y: u32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// One styled run inside a line: text that draws in one color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The text.
    pub text: String,
    /// `b`: drawn in the bold face when the look's family has one (measured
    /// with it too), else struck again 1 px to the right (synthetic
    /// emboldening). See [`run_face`].
    pub bold: bool,
    /// `i`: drawn in the family's italic face, else the upright face
    /// slanted.
    pub italic: bool,
    /// `u` (and `a`): a 1 px rule under the baseline.
    pub underline: bool,
    /// `a`: accent text, never a link in v1.
    pub link: bool,
}

/// One wrapped line: runs that draw left to right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The runs.
    pub runs: Vec<Run>,
    /// The pen's left edge, in surface-local logical pixels.
    pub x: i64,
    /// The baseline, in surface-local logical pixels.
    pub baseline: i64,
}

/// One action button: what the pointer hit-tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    /// The action key (`ActionInvoked` carries this).
    pub key: String,
    /// The button's rectangle, in surface-local logical pixels.
    pub rect: Rect,
    /// The drawn label (ellipsized to fit).
    pub label: String,
}

/// The part of a card the pointer is on, past its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Action button `n`.
    Button(usize),
    /// The close button.
    Close,
}

/// The source column map a hovered card draws: the card it belongs to, the
/// source's 1-based column and how many tiled columns its workspace has.
/// Resolved by the daemon from the same `windows` reply as the bar's mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tether {
    pub card: u32,
    pub column: u32,
    pub columns: u32,
}

/// A laid-out tether: the cell rectangles left to right and which one is
/// the source, with a hint dot when the map clips a side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TetherRow {
    pub cells: Vec<Rect>,
    /// The source cell's index in [`TetherRow::cells`].
    pub lit: usize,
    /// A dot beyond the first cell when columns were clipped on the left.
    pub left: Option<Rect>,
    /// A dot beyond the last cell when columns were clipped on the right.
    pub right: Option<Rect>,
}

/// A tether map's plan over its available width: which range of columns is
/// drawn, how wide each cell is, and whether a side was clipped. Pure, so
/// the lab pins the same cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TetherPlan {
    /// The 0-based first column drawn.
    pub first: u32,
    /// How many columns are drawn.
    pub count: u32,
    /// Each cell's width, in logical pixels.
    pub cell: u32,
    /// Columns before the drawn window: a dot goes at the row's left.
    pub more_left: bool,
    /// Columns past the drawn window: a dot goes at the row's right.
    pub more_right: bool,
}

/// The capsule a card with a progress hint draws as: one row, a ring.
///
/// A non-critical card whose latest update carries `value` is a pill
/// rather than a full card: its app tile, one summary line and the ring,
/// plus any action row, the close box (under the pointer) and the source
/// tether. The body and the meta line wait for the update that drops
/// `value` (the result), when the card grows to its full shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capsule {
    /// The progress ring's outer square, in surface-local logical pixels.
    pub ring: Rect,
    /// The ring's fill, 0 to 100.
    pub value: u8,
}

/// One visible card: every rectangle the paint and the pointer need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The notification id.
    pub id: u32,
    /// The card's rectangle, in surface-local logical pixels.
    pub rect: Rect,
    /// The app tile: the decoded icon, or [`Card::tile`] on the accent.
    pub icon: Rect,
    /// The tile's letter: the app name's first alphanumeric, uppercased,
    /// '•' without one, or '!' on a critical card. Drawn when no icon
    /// decoded.
    pub tile: char,
    /// The meta line at the bottom (header text size): the app name, then
    /// " · " and the time ([`Card::time_label`]; just the name when the
    /// card above says the same time, [`dedupe_times`]).
    pub app: Line,
    /// What the meta line says under the pointer: "Go to app →".
    pub go: Line,
    /// Whether the pointer swaps the meta line for [`Card::go`]: not on
    /// the daemon's own card, which has no window to go to.
    pub goes: bool,
    /// The card's time label in full, written at this layout: "now", "4m"
    /// or the arrival time.
    pub time_label: String,
    /// The close button's hit box (the glyph is centered in it).
    pub close: Rect,
    /// The image's square at the right of the text, when the notification
    /// carries one (`image-data` or `image-path`).
    pub image: Option<Rect>,
    /// The dot of `card.mark = "dot"`, before the app name.
    pub dot: Option<Rect>,
    /// A critical card's "!" badge on the tile's corner ([`BADGE_PX`]),
    /// painted when the tile shows an icon instead of the "!" letter.
    pub badge: Option<Rect>,
    /// The summary, wrapped to at most 2 lines with an ellipsis.
    pub summary: Vec<Line>,
    /// The body, wrapped to at most `body_lines` with an ellipsis.
    pub body: Vec<Line>,
    /// At most 4 buttons (`default` is never a button).
    pub buttons: Vec<Button>,
    /// The progress bar fill, 0 to 100 (`value`): a critical card's bar;
    /// every other card with a hint is a [`Capsule`].
    pub progress: Option<u8>,
    /// The progress bar's rectangle (the track; the fill is the first
    /// `progress` percent of it).
    pub progress_bar: Option<Rect>,
    /// Some when a non-critical card's latest update carries `value`: it
    /// draws as the one-row capsule and the ring replaces the progress bar.
    /// The body and the meta line are not drawn and wait for the result.
    pub capsule: Option<Capsule>,
    /// The card's accent: the app's own color (`card.app-accent`, on by
    /// default), else the look's `accent`, or `urgent` on a critical card;
    /// and the tile letter's ink. Resolved once at layout: the repaint
    /// only reads it.
    pub accent: Accent,
    /// The first button's fill: the accent at the state ladder's selected
    /// step over the card surface, and one hover step more when hovered.
    pub primary: (Color, Color),
    /// The rest of the card's colors, resolved against the surface here
    /// so the repaint only reads them.
    pub inks: Inks,
    /// The card fill's top and bottom colors: the look's fill stops.
    /// Resolved at layout.
    pub fill: (Color, Color),
    /// The app color washed across the card's left ([`WASH_ALPHA`] at the
    /// edge, gone [`WASH_REACH_PCT`] across); none with app accents off.
    pub wash: Option<Color>,
    /// The fill under the pointer: a hover step lighter (the card lifts).
    pub lifted: (Color, Color),
    /// The source column map under the card, drawn only while the card is
    /// hovered: `None` at rest, with no source, or for a floating source.
    pub tether: Option<TetherRow>,
}

/// The app color washed across a card's left: the shared surface wash
/// ([`scootui::surface`]), [`WASH_ALPHA`] at the edge, gone
/// [`WASH_REACH_PCT`] across, [`wash_at`] its strength at a point.
pub use scootui::surface::{WASH_ALPHA, WASH_REACH_PCT, wash_at};
/// The lit top edge's strength on a dark card, out of 255: one row of white
/// inside the ring.
pub const EDGE_LIGHT_ALPHA: u8 = 22;
/// A surface darker than this relative luminance gets the lit edge.
pub const EDGE_LIGHT_MAX_LUMINANCE: f64 = 0.2;

/// A card's wash color: its accent when the look draws app accents.
pub fn card_wash(look: &Look, accent: Color) -> Option<Color> {
    look.app_accent.then_some(accent)
}

/// The fill colors a card's text must read on: its stops, and the top stop
/// under the wash where the text column starts (the wash is `alpha` there,
/// [`wash_at`]; text never sits further left, where it is stronger).
pub fn fill_extremes(fill: (Color, Color), wash: Option<Color>, alpha: u8) -> [Color; 3] {
    let washed = wash.map_or(fill.0, |wash| fill.0.mix(wash, alpha));
    [fill.0, fill.1, washed]
}

/// A card's colors past its accent, each resolved once at layout from the
/// look and the card's urgency: the repaint reads them and blends nothing
/// it could have mixed ahead of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inks {
    /// The ring: the state ladder's hairline over the surface, or `urgent`
    /// on a critical card.
    pub ring: Color,
    /// A hovered button or close: the ladder's hover over the surface.
    pub hover: Color,
    /// The app name and the body: `dim` where it reads at 4.5:1 on both
    /// fill stops, else the foreground ([`Look::body_ink`], over the card's
    /// own fill).
    pub body: Color,
    /// The lit top edge's alpha: [`EDGE_LIGHT_ALPHA`] on a dark surface, 0
    /// (none drawn) on a light one.
    pub edge: u8,
    /// A tether cell that is not the source: the bar minimap's unfocused
    /// block, the ladder's pressed step over the card surface.
    pub tether: Color,
}

impl Inks {
    /// The colors `look` gives a card of `urgency` filled with `fill`
    /// (`lifted` under the pointer) and washed with `wash` at `wash_alpha`
    /// where its text begins. Frosted, `dim` must also read on each of
    /// those fills over the worst wallpaper ([`Look::frost_worst`]), washed
    /// and lifted alike; where it does not, the body takes the foreground.
    pub fn of(
        look: &Look,
        urgency: Urgency,
        fill: (Color, Color),
        lifted: (Color, Color),
        (wash, wash_alpha): (Option<Color>, u8),
    ) -> Self {
        let ladder = look.ladder();
        let dim = look.theme.dim;
        let reads = |on: Color| dim.contrast_ratio(on) >= crate::look::style::ACCENT_CONTRAST;
        let frost_reads = || {
            !look.frost.frosted
                || [fill, lifted].into_iter().all(|(top, bottom)| {
                    let frosted = (look.frost_worst(top), look.frost_worst(bottom));
                    fill_extremes(frosted, wash, wash_alpha)
                        .into_iter()
                        .all(reads)
                })
        };
        let body = if look.body_ink() == dim
            && fill_extremes(fill, wash, wash_alpha).into_iter().all(reads)
            && frost_reads()
        {
            dim
        } else {
            look.theme.foreground
        };
        Self {
            ring: if urgency == Urgency::Critical {
                look.theme.urgent
            } else {
                look.over_surface(ladder.hairline)
            },
            hover: look.over_surface(ladder.hover),
            body,
            edge: if look.surface.luminance() < EDGE_LIGHT_MAX_LUMINANCE {
                EDGE_LIGHT_ALPHA
            } else {
                0
            },
            tether: look.over_surface(ladder.pressed),
        }
    }
}

impl Card {
    /// Every rectangle and line of this card moved by `(dx, dy)` through
    /// `rect` and `line`: [`Card::translated`] and [`inset`] share it, so
    /// a field added here moves in both.
    pub(crate) fn each(
        &mut self,
        mut rect: impl FnMut(&mut Rect),
        mut line: impl FnMut(&mut Line),
    ) {
        rect(&mut self.rect);
        rect(&mut self.icon);
        rect(&mut self.close);
        self.dot.iter_mut().for_each(&mut rect);
        self.badge.iter_mut().for_each(&mut rect);
        self.image.iter_mut().for_each(&mut rect);
        self.progress_bar.iter_mut().for_each(&mut rect);
        if let Some(capsule) = &mut self.capsule {
            rect(&mut capsule.ring);
        }
        for button in &mut self.buttons {
            rect(&mut button.rect);
        }
        if let Some(tether) = &mut self.tether {
            for cell in &mut tether.cells {
                rect(cell);
            }
            tether.left.iter_mut().for_each(&mut rect);
            tether.right.iter_mut().for_each(&mut rect);
        }
        line(&mut self.app);
        line(&mut self.go);
        self.summary.iter_mut().for_each(&mut line);
        self.body.iter_mut().for_each(&mut line);
    }

    /// This card with its origin moved to `(-dx, -dy)`: every rectangle
    /// and line `dx` left and `dy` up, so a card painted into an
    /// off-screen layer starts at the layer's corner. Nothing in a card
    /// lies above or left of `(dx, dy)` when it is the card's own corner
    /// (less its shadow's room); a coordinate that would go negative stops
    /// at zero rather than wrapping. Allocates the clone: runs when a card
    /// starts moving, never per frame.
    pub fn translated(&self, dx: u32, dy: u32) -> Card {
        let mut card = self.clone();
        card.each(
            |rect| {
                rect.x = rect.x.saturating_sub(dx);
                rect.y = rect.y.saturating_sub(dy);
            },
            |line| {
                line.x -= i64::from(dx);
                line.baseline -= i64::from(dy);
            },
        );
        card
    }
}

/// The "N more · Clear all" pill under a stack of two or more cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pill {
    /// The pill's rectangle: its hit box clears every card.
    pub rect: Rect,
    /// "N more · " in `dim` before [`CLEAR_ALL`], built at layout (the
    /// repaint never formats); empty when nothing is hidden.
    pub more: String,
    /// The pen's left edge and the baseline of [`Pill::more`]; "Clear all"
    /// follows it.
    pub x: i64,
    /// The baseline.
    pub baseline: i64,
    /// The ring and the hovered fill: the hairline and the ladder's hover
    /// over the surface, resolved at layout like a card's [`Inks`].
    pub ring: Color,
    /// See [`Pill::ring`].
    pub hover: Color,
}

/// The laid-out stack: the surface size, the visible cards newest on
/// top, the hidden count, the pill, and the input region (the cards' and
/// the pill's union, so the gaps click through).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stack {
    /// The surface width, in logical pixels, [`pad`](Stack::pad) included.
    pub width: u32,
    /// The surface height, in logical pixels, [`pad`](Stack::pad) included.
    pub height: u32,
    /// The room around the cards a shadow paints in, which every
    /// rectangle below already accounts for. Zero without a shadow:
    /// the surface is then exactly the cards.
    pub pad: Pad,
    /// The visible cards, newest first.
    pub cards: Vec<Card>,
    /// Cards past `max_visible`, counted in the pill.
    pub hidden: usize,
    /// The pill, under two or more live cards.
    pub pill: Option<Pill>,
    /// The input region: one rectangle per card and the pill (the union,
    /// not the bounding box).
    pub input: Vec<Rect>,
    /// The deck's sheets behind the front card, back to front (empty for a
    /// list, or a deck of one): drawn before the cards, never hit.
    pub sheets: Vec<super::deck::Sheet>,
    /// When the first visible relative time label changes (CLOCK_REALTIME
    /// ms): the daemon wakes then to lay out again. `None` when no label
    /// will change on its own (absolute labels, or no cards).
    pub relabel_ms: Option<u64>,
}

impl Stack {
    /// A stack with no cards: what an empty store lays out as (before
    /// any padding).
    pub fn empty() -> Stack {
        Stack {
            width: 0,
            height: 0,
            pad: Pad::ZERO,
            cards: Vec::new(),
            hidden: 0,
            pill: None,
            input: Vec::new(),
            sheets: Vec::new(),
            relabel_ms: None,
        }
    }
}

/// The columns a tether draws in `available` logical pixels: all of them
/// when they fit (cells shrink from [`TETHER_CELL`] to
/// [`TETHER_MIN_CELL`]), else at most [`TETHER_MAX_CELLS`] around `column`
/// with a hint dot at each clipped side. `columns` and `column` are the
/// source's workspace count and 1-based column; an out-of-range map or no
/// room is an empty plan.
pub fn tether_plan(columns: u32, column: u32, available: u32) -> TetherPlan {
    let empty = TetherPlan {
        first: 0,
        count: 0,
        cell: 0,
        more_left: false,
        more_right: false,
    };
    if columns == 0 || column == 0 || column > columns || available == 0 {
        return empty;
    }
    // How many cells of `width` fit in `room`, capped at the drawn maximum.
    let fit = |width: u32, room: u32| {
        ((room.saturating_add(TETHER_GAP)) / (width.saturating_add(TETHER_GAP)))
            .clamp(1, TETHER_MAX_CELLS)
    };
    let natural = columns.min(fit(TETHER_CELL, available));
    let (count, cell) = if natural >= columns {
        // One column on a card narrower than a cell shrinks the cell instead
        // of overflowing the text column.
        (columns, TETHER_CELL.min(available).max(1))
    } else {
        // Reserve a dot and its gap at each clipped side, then shrink the
        // cells to fit as many columns as that room allows. No room for a
        // cell between the dots is no map at all.
        let room = available.saturating_sub(2 * (TETHER_HINT + TETHER_GAP));
        if room < TETHER_MIN_CELL {
            return empty;
        }
        let mut count = columns.min(fit(TETHER_MIN_CELL, room)).max(1);
        let mut cell = ((room.saturating_sub(TETHER_GAP * (count - 1))) / count)
            .clamp(TETHER_MIN_CELL, TETHER_CELL);
        while count > 1 && count * cell + TETHER_GAP * (count - 1) > room {
            count -= 1;
            cell = ((room.saturating_sub(TETHER_GAP * (count - 1))) / count)
                .clamp(TETHER_MIN_CELL, TETHER_CELL);
        }
        (count, cell)
    };
    let index = column - 1;
    let first = if count >= columns {
        0
    } else {
        index
            .saturating_sub(count / 2)
            .min(columns.saturating_sub(count))
    };
    TetherPlan {
        first,
        count,
        cell,
        more_left: first > 0,
        more_right: first.saturating_add(count) < columns,
    }
}

/// Lays out `live` (oldest first) newest-on-top with the default look and
/// times in UTC: at most `config.max_visible` cards, the rest counted
/// hidden. `now_ms` decides whether a time or a date shows (CLOCK_REALTIME
/// ms, the store's `created_ms` clock). `em` is the look's text size.
/// Allocates (Strings, Vecs): this runs on content change, never per
/// repaint.
pub fn layout(live: &[&Notification], config: &Config, text: &Text, em: f32, now_ms: u64) -> Stack {
    layout_styled(
        live,
        config,
        text,
        em,
        now_ms,
        &Look::default(),
        &Wall::utc(),
    )
}

/// The vertical metrics of one text size, in logical pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Metrics {
    pub(crate) ascent: u32,
    /// Below the baseline, as a positive distance.
    pub(crate) descent: u32,
    /// A wrapped line's pitch: `em × 1.18 + 4` (20 at 13 px, the design
    /// lab's figure), never less than the glyph box.
    pub(crate) line_h: u32,
}

impl Metrics {
    pub(crate) fn of(text: &Text, em: f32) -> Self {
        let m = text.metrics(em);
        let ascent = m.ascent.ceil().max(1.0) as u32;
        let descent = (-m.descent).ceil().max(0.0) as u32;
        let pitch = (em * 1.18 + 4.0).ceil().max(1.0) as u32;
        Self {
            ascent,
            descent,
            line_h: pitch.max(ascent + descent),
        }
    }

    /// Where the baseline sits below a wrapped line's top: the glyph box
    /// centered in the pitch.
    pub(crate) fn line_baseline(self) -> u32 {
        (self.line_h + self.ascent).saturating_sub(self.descent) / 2
    }

    /// The baseline that centers this size's text in a `height` box at `y`.
    pub(crate) fn centered(self, y: u32, height: u32) -> i64 {
        i64::from(y) + (i64::from(height) + i64::from(self.ascent) - i64::from(self.descent)) / 2
    }
}

/// A one-run line.
pub(crate) fn plain(text: String, x: u32, baseline: i64) -> Line {
    Line {
        runs: vec![Run {
            text,
            bold: false,
            italic: false,
            underline: false,
            link: false,
        }],
        x: i64::from(x),
        baseline,
    }
}

/// [`layout`] with the look's card styles (the mark, the shape, the
/// accents, the title's weight and spacing) and the wall clock's zone and
/// format for the header times.
pub fn layout_styled(
    live: &[&Notification],
    config: &Config,
    text: &Text,
    em: f32,
    now_ms: u64,
    look: &Look,
    wall: &Wall,
) -> Stack {
    layout_with_tether(live, config, text, em, now_ms, look, wall, None)
}

/// [`layout_styled`], with the source column map drawn under `tether`'s
/// card (the hovered one): a row is added to that card alone, at layout
/// time, so no card pays for it at rest.
#[allow(clippy::too_many_arguments)] // The styled layout's inputs plus the one row.
pub fn layout_with_tether(
    live: &[&Notification],
    config: &Config,
    text: &Text,
    em: f32,
    now_ms: u64,
    look: &Look,
    wall: &Wall,
    tether: Option<Tether>,
) -> Stack {
    let tracking = look.title_tracking();
    let body_m = Metrics::of(text, em);
    let meta = meta_em(em);
    let meta_m = Metrics::of(text, meta);
    let label_em = button_em(em);
    let width = config.width_px.max(10);
    let border = config.border_px;
    let pill_inset = if look.shape == CardShape::Pill {
        PILL_INSET
    } else {
        0
    };
    let content_x = border + PAD + pill_inset;
    let content_w = width.saturating_sub(2 * content_x);
    let content_right = content_x + content_w;
    let max_visible = config.max_visible.max(1) as usize;
    let body_lines = config.body_lines.max(1) as usize;
    let ladder = look.ladder();

    let mut cards = Vec::new();
    let mut y = 0u32;
    // Each relative label's next change; one wake serves every change
    // within RELABEL_SNAP_MS of the first ([`snap_relabel`]).
    let mut boundaries: Vec<u64> = Vec::new();
    for note in live.iter().rev().take(max_visible) {
        // A progress hint makes the card a one-row capsule; critical stays
        // a full card, because its message, "!" and ring must not be hidden
        // behind a pill (the thesis's urgency treatment).
        let capsule_value = note.value.filter(|_| note.urgency != Urgency::Critical);
        let capsule = capsule_value.is_some();
        let top = y + border + if capsule { CAPSULE_PAD } else { PAD };
        let (tile_px, tile_gap) = if capsule {
            (CAPSULE_TILE, CAPSULE_GAP)
        } else {
            (TILE_PX, TILE_GAP)
        };
        let icon = Rect {
            x: content_x,
            y: top,
            width: tile_px,
            height: tile_px,
        };
        let text_x = content_x + tile_px + tile_gap;
        let column_w = content_right.saturating_sub(text_x);
        // The close button in the card's top-right corner, shown on hover.
        // (A card narrower than the box keeps it inside the card.)
        let close_side = CLOSE_PX.min(width);
        let close = Rect {
            x: (width.saturating_sub(border + CLOSE_INSET)).saturating_sub(close_side),
            y: y + border + CLOSE_INSET,
            width: close_side,
            height: close_side,
        };
        let (time_text, next) = match config.time_style {
            TimeStyle::Relative => wall.relative(note.created_ms, now_ms),
            TimeStyle::Absolute => (wall.label(note.created_ms, now_ms), None),
        };
        // A capsule shows no time: its label turning over must not wake
        // the loop for a row that is not drawn.
        if !capsule && let Some(next) = next {
            boundaries.push(next);
        }
        let mut card_y = top;
        // The image, when there is one, takes its own column at the right,
        // beside the summary, body, progress and buttons alike. A capsule
        // has no image column: it is one line.
        let has_image = !capsule
            && note.image != crate::model::store::Icon::None
            && column_w > IMAGE_PX + IMAGE_GAP + IMAGE_PX;
        let text_w = if has_image {
            column_w - IMAGE_PX - IMAGE_GAP
        } else {
            column_w
        };
        // The capsule's ring sits before the reserved close box, so the
        // pointer landing on the close never moves it; its summary stops
        // short of both.
        let capsule_shape = capsule_value.map(|value| {
            let x = close.x.saturating_sub(CAPSULE_RING_GAP + CAPSULE_RING);
            let y = top + CAPSULE_TILE.saturating_sub(CAPSULE_RING) / 2;
            Capsule {
                ring: Rect {
                    x,
                    y,
                    width: CAPSULE_RING,
                    height: CAPSULE_RING,
                },
                value,
            }
        });
        // The summary also keeps clear of the close button (a card) or of
        // the ring and the close box (a capsule).
        let title_w = match capsule_shape {
            Some(capsule) => capsule.ring.x.saturating_sub(text_x + CAPSULE_RING_GAP),
            None => column_w.saturating_sub(CLOSE_PX.saturating_sub(CLOSE_INSET)),
        };
        // A capsule's one line is all it says, so an empty summary borrows
        // the body's first line (else the app's name).
        let line = if capsule && note.summary.trim().is_empty() {
            Cow::Owned(stand_in_line(&note.body, &note.app_name))
        } else {
            Cow::Borrowed(note.summary.as_str())
        };
        let summary = wrap_spans(
            &summary_runs(&line),
            text,
            em,
            title_w.min(text_w),
            if capsule { 1 } else { 2 },
            text_x,
            card_y,
            body_m.line_baseline(),
            body_m.line_h,
            tracking,
            look.title_face(),
        );
        if capsule {
            // One row as tall as the tile, whatever the summary's lines.
            card_y = top + CAPSULE_TILE;
        } else {
            card_y += summary.len() as u32 * body_m.line_h;
        }
        let body = if capsule {
            Vec::new()
        } else {
            let spans = crate::markup::parse(&note.body);
            let body = wrap_spans(
                &spans,
                text,
                em,
                text_w,
                body_lines,
                text_x,
                card_y,
                body_m.line_baseline(),
                body_m.line_h,
                0.0,
                Face::BOLD,
            );
            card_y += body.len() as u32 * body_m.line_h;
            body
        };
        let progress_bar = if capsule {
            None
        } else {
            note.value.map(|_| {
                card_y += PROGRESS_ABOVE;
                let bar = Rect {
                    x: text_x,
                    y: card_y,
                    width: text_w,
                    height: PROGRESS_H,
                };
                card_y += PROGRESS_H;
                bar
            })
        };
        let shown: Vec<_> = note
            .actions
            .iter()
            .filter(|pair| pair.key != "default")
            .take(4)
            .collect();
        let mut buttons = Vec::with_capacity(shown.len());
        if !shown.is_empty() {
            card_y += BUTTON_ABOVE;
            let gaps = BUTTON_GAP * (shown.len() as u32 - 1);
            let row_w = if capsule {
                content_right.saturating_sub(text_x)
            } else {
                text_w
            };
            let natural: Vec<u32> = shown
                .iter()
                .map(|pair| text.measure(None, &pair.label, label_em) + 2 * BUTTON_PAD_X)
                .collect();
            let total = natural.iter().fold(gaps, |sum, w| sum.saturating_add(*w));
            // Each button as wide as its label when they all fit on one
            // row, else an equal share each with the label ellipsized.
            let share = (total > row_w).then(|| row_w.saturating_sub(gaps) / shown.len() as u32);
            let mut bx = text_x;
            for (pair, natural) in shown.iter().zip(natural) {
                let bw = share.unwrap_or(natural).max(1);
                let room = bw.saturating_sub(2 * BUTTON_PAD_X).max(1);
                buttons.push(Button {
                    key: pair.key.clone(),
                    rect: Rect {
                        x: bx,
                        y: card_y,
                        width: bw,
                        height: BUTTON_H,
                    },
                    label: ellipsize(&pair.label, text, label_em, room),
                });
                bx = bx.saturating_add(bw + BUTTON_GAP);
            }
            card_y += BUTTON_H;
        }
        // The image's column: centered on the text beside it (summary to
        // buttons), never under the close button; the card is as tall as
        // the taller of the two, never both stacked.
        let image = has_image.then(|| {
            let text_h = card_y - top;
            let centered = top + text_h.saturating_sub(IMAGE_PX) / 2;
            Rect {
                x: content_right - IMAGE_PX,
                y: centered.max(close.y + close.height + 2),
                width: IMAGE_PX,
                height: IMAGE_PX,
            }
        });
        if let Some(image) = image {
            card_y = card_y.max(image.y + image.height);
        }
        // The quiet meta line last: "app · now", or under the pointer
        // "Go to app →". A capsule has none: the one line is its summary,
        // and the card tells the rest when the result arrives.
        let (app, go, dot) = if capsule {
            let baseline = body_m.centered(top, CAPSULE_TILE);
            (
                plain(String::new(), text_x, baseline),
                plain(String::new(), text_x, baseline),
                None,
            )
        } else {
            card_y += META_ABOVE;
            let baseline = i64::from(card_y) + i64::from(meta_m.line_baseline());
            let mut meta_x = text_x;
            let dot = (look.mark == CardMark::Dot).then(|| {
                let dot = Rect {
                    x: meta_x,
                    y: (card_y + meta_m.line_h / 2).saturating_sub(DOT_PX / 2),
                    width: DOT_PX,
                    height: DOT_PX,
                };
                meta_x += DOT_PX + DOT_GAP;
                dot
            });
            let meta_room = content_right.saturating_sub(meta_x);
            let time_part = format!(" · {time_text}");
            let name_room = meta_room.saturating_sub(text.measure(None, &time_part, meta));
            let name = ellipsize(&note.app_name, text, meta, name_room);
            let app = Line {
                runs: vec![
                    Run {
                        text: name,
                        bold: false,
                        italic: false,
                        underline: false,
                        link: false,
                    },
                    Run {
                        text: time_part,
                        bold: false,
                        italic: false,
                        underline: false,
                        link: false,
                    },
                ],
                x: i64::from(meta_x),
                baseline,
            };
            // The arrow when the font has one, else a guillemet every Latin
            // font carries (never a .notdef box).
            let arrow = if text.has_glyph('\u{2192}') {
                '\u{2192}'
            } else {
                '\u{203a}'
            };
            let arrow = if text.has_glyph(arrow) { arrow } else { '>' };
            // The daemon's own card has no window to go to: the pointer
            // leaves its meta line as it is.
            let go = if crate::refused::is_own(&note.app_name) {
                plain(String::new(), meta_x, baseline)
            } else {
                plain(
                    ellipsize(
                        &format!("Go to {} {arrow}", note.app_name),
                        text,
                        meta,
                        meta_room,
                    ),
                    meta_x,
                    baseline,
                )
            };
            card_y += meta_m.line_h;
            (app, go, dot)
        };
        // The tile is never taller than the card's content.
        card_y = card_y.max(top + tile_px);
        // The source column map, on its card alone: a row of the workspace's
        // columns under the meta line, shrunk or clipped to the text column,
        // the source lit. The row is inside the card body, so its click is
        // the card's own "go".
        let tether_row = tether
            .filter(|map| {
                map.card == note.id
                    && map.column >= 1
                    && map.columns >= 1
                    && map.column <= map.columns
            })
            .and_then(|map| {
                let top = card_y.saturating_add(TETHER_ABOVE);
                // The body's text column: an image keeps its own column at
                // the right, so the cells must stop before it. A capsule
                // has no image column, and the row under it may use the
                // whole width.
                let available = if capsule {
                    content_right.saturating_sub(text_x)
                } else {
                    text_w
                };
                let plan = tether_plan(map.columns, map.column, available);
                if plan.count == 0 {
                    return None;
                }
                let mut x = text_x;
                let dot_y = top + (TETHER_H - TETHER_HINT) / 2;
                let left = plan.more_left.then(|| {
                    let dot = Rect {
                        x,
                        y: dot_y,
                        width: TETHER_HINT,
                        height: TETHER_HINT,
                    };
                    x = x.saturating_add(TETHER_HINT + TETHER_GAP);
                    dot
                });
                let mut cells = Vec::with_capacity(plan.count as usize);
                for _ in 0..plan.count {
                    cells.push(Rect {
                        x,
                        y: top,
                        width: plan.cell,
                        height: TETHER_H,
                    });
                    x = x.saturating_add(plan.cell + TETHER_GAP);
                }
                let right = plan.more_right.then_some(Rect {
                    x,
                    y: dot_y,
                    width: TETHER_HINT,
                    height: TETHER_HINT,
                });
                card_y = top + TETHER_H;
                let lit = usize::try_from(map.column - 1 - plan.first)
                    .unwrap_or(0)
                    .min(cells.len().saturating_sub(1));
                Some(TetherRow {
                    cells,
                    lit,
                    left,
                    right,
                })
            });
        let h = card_y + if capsule { CAPSULE_PAD } else { PAD } + border - y;
        let rect = Rect {
            x: 0,
            y,
            width,
            height: h,
        };
        let accent = card_accent(note, look);
        let fill = look.fill_stops();
        let wash = card_wash(look, accent.fill);
        let lifted = (
            scootui::surface::lift(fill.0, look.theme.foreground, &ladder),
            scootui::surface::lift(fill.1, look.theme.foreground, &ladder),
        );
        let primary = (
            look.surface.mix(accent.fill, ladder.selected.alpha),
            look.surface.mix(
                accent.fill,
                ladder.selected.alpha.saturating_add(ladder.hover.alpha),
            ),
        );
        cards.push(Card {
            id: note.id,
            rect,
            icon,
            tile: if note.urgency == Urgency::Critical {
                '!'
            } else {
                tile_letter(&note.app_name)
            },
            app,
            go,
            goes: !crate::refused::is_own(&note.app_name),
            time_label: time_text,
            close,
            image,
            dot,
            badge: (note.urgency == Urgency::Critical).then(|| Rect {
                x: icon.x + tile_px + BADGE_OVERLAP - BADGE_PX,
                y: icon.y.saturating_sub(BADGE_OVERLAP),
                width: BADGE_PX,
                height: BADGE_PX,
            }),
            summary,
            body,
            buttons,
            progress: if capsule { None } else { note.value },
            progress_bar,
            capsule: capsule_shape,
            accent,
            primary,
            inks: Inks::of(
                look,
                note.urgency,
                fill,
                lifted,
                (
                    wash,
                    wash_at(
                        text_x.saturating_sub(border),
                        width.saturating_sub(2 * border),
                    ),
                ),
            ),
            fill,
            wash,
            lifted,
            tether: tether_row,
        });
        y += h + GAP;
    }
    dedupe_times(&mut cards);
    let hidden = live.len().saturating_sub(cards.len());
    let mut height = y.saturating_sub(GAP);
    let pill = (live.len() >= 2 && !cards.is_empty()).then(|| {
        let pill = make_pill(y, hidden, width, config, text, meta, look);
        height = y + PILL_H;
        pill
    });
    let input = cards
        .iter()
        .map(|card| card.rect)
        .chain(pill.as_ref().map(|pill| pill.rect))
        .collect();
    Stack {
        width,
        height,
        pad: Pad::ZERO,
        cards,
        hidden,
        pill,
        input,
        sheets: Vec::new(),
        relabel_ms: snap_relabel(&boundaries),
    }
}

/// How close two labels' changes must be to share one wake, in
/// milliseconds: the first waits this long at most for the others.
pub const RELABEL_SNAP_MS: u64 = 5_000;

/// The one wake for a set of label changes (CLOCK_REALTIME ms): the latest
/// change within [`RELABEL_SNAP_MS`] of the earliest, so cards whose
/// labels turn within a few seconds of each other relabel together, once,
/// rather than once each. `None` for no changes.
pub fn snap_relabel(boundaries: &[u64]) -> Option<u64> {
    let first = *boundaries.iter().min()?;
    let reach = first.saturating_add(RELABEL_SNAP_MS);
    boundaries.iter().copied().filter(|at| *at <= reach).max()
}

/// Drops each card's time from its meta line where the card above it in
/// the stack says the same, so a burst of cards that all arrived "now" says
/// it once (the meta line then reads just the app). Runs again after the
/// deck reorders the cards.
pub(crate) fn dedupe_times(cards: &mut [Card]) {
    let mut shown: Option<&str> = None;
    for card in cards.iter_mut() {
        // A capsule has no meta line: its time is not said, so it neither
        // shows nor suppresses the next card's.
        if card.capsule.is_some() {
            continue;
        }
        let same = shown == Some(card.time_label.as_str());
        if let Some(run) = card.app.runs.get_mut(1) {
            run.text.clear();
            if !same {
                run.text.push_str(" · ");
                run.text.push_str(&card.time_label);
            }
        }
        if !same {
            shown = Some(card.time_label.as_str());
        }
    }
}

/// The "N more · Clear all" pill at `y`, on the anchored side: `hidden`
/// cards counted in its label (none: "Clear all" alone).
pub(crate) fn make_pill(
    y: u32,
    hidden: usize,
    width: u32,
    config: &Config,
    text: &Text,
    meta: f32,
    look: &Look,
) -> Pill {
    let meta_m = Metrics::of(text, meta);
    let more = if hidden == 0 {
        String::new()
    } else {
        format!("{hidden} more · ")
    };
    let label_w = text.measure(None, &more, meta) + text.measure(None, CLEAR_ALL, meta);
    let pill_w = (label_w + 2 * PILL_PAD_X).min(width);
    let x = match config.anchor {
        Anchor::TopLeft | Anchor::BottomLeft => 0,
        Anchor::TopRight | Anchor::BottomRight => width - pill_w,
    };
    Pill {
        rect: Rect {
            x,
            y,
            width: pill_w,
            height: PILL_H,
        },
        more,
        x: i64::from(x + PILL_PAD_X),
        baseline: meta_m.centered(y, PILL_H),
        ring: look.over_surface(look.ladder().hairline),
        hover: look.over_surface(look.ladder().hover),
    }
}

/// The identity a notification's app color is keyed on: its
/// `desktop-entry` hint (the sender's desktop id, the key the launcher's
/// row and the app's windows carry), else its app name.
pub fn app_identity(note: &Notification) -> &str {
    identity(&note.desktop_entry, &note.app_name)
}

/// `desktop_entry` when it has anything in it, else `app_name`.
pub fn identity<'a>(desktop_entry: &'a str, app_name: &'a str) -> &'a str {
    if desktop_entry.trim().is_empty() {
        app_name
    } else {
        desktop_entry
    }
}

/// A card's accent: `urgent` on a critical card, the app's own color
/// when the look asks for app accents and the app has a name, else the
/// look's `accent`; each with the ink its letter reads in.
fn card_accent(note: &Notification, look: &Look) -> Accent {
    let (surface, fg) = (look.surface, look.theme.foreground);
    if note.urgency == Urgency::Critical {
        return Accent::on(look.theme.urgent, fg, surface);
    }
    look.app_accent
        .then(|| scootui::app_color::app_accent(app_identity(note), surface, fg))
        .flatten()
        .unwrap_or_else(|| Accent::on(look.theme.accent, fg, surface))
}

/// Grows `stack`'s surface by `pad` on each side and moves everything in
/// it (cards, text, buttons, progress bars, the pill, the input region) to
/// match, so a shadow has room to paint around the cards. The input region
/// stays the cards' rectangles: the shadow band clicks through. An empty
/// stack stays empty (it hides, rather than showing a surface of pure
/// padding). `stack` is `layout`'s own output, not yet padded.
pub fn inset(mut stack: Stack, pad: Pad) -> Stack {
    if pad.is_zero() || stack.cards.is_empty() {
        return stack;
    }
    debug_assert!(stack.pad.is_zero(), "a stack is inset once");
    let (dx, dy) = (pad.left, pad.top);
    let shift = |rect: &mut Rect| {
        rect.x = rect.x.saturating_add(dx);
        rect.y = rect.y.saturating_add(dy);
    };
    let shift_line = |line: &mut Line| {
        line.x += i64::from(dx);
        line.baseline += i64::from(dy);
    };
    for card in &mut stack.cards {
        card.each(shift, shift_line);
    }
    if let Some(pill) = stack.pill.as_mut() {
        shift(&mut pill.rect);
        pill.x += i64::from(dx);
        pill.baseline += i64::from(dy);
    }
    stack.input.iter_mut().for_each(shift);
    for sheet in &mut stack.sheets {
        shift(&mut sheet.rect);
    }
    stack.width = stack
        .width
        .saturating_add(pad.left)
        .saturating_add(pad.right);
    stack.height = stack
        .height
        .saturating_add(pad.top)
        .saturating_add(pad.bottom);
    stack.pad = pad;
    stack
}

/// The tile's letter: the app name's first alphanumeric, uppercased, or
/// '•' without one.
pub(crate) fn tile_letter(app: &str) -> char {
    app.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().next().unwrap_or('•'))
        .unwrap_or('•')
}

/// The face a run is drawn and measured in: `heavy` for a bold run (the
/// bold face in the body, the title's weight in the summary), else the
/// body's; italic or upright.
pub fn run_face(bold: bool, italic: bool, heavy: Face) -> Face {
    if bold { heavy } else { Face::BODY }.with_italic(italic)
}

/// What a capsule with no summary says: the body's first line of text,
/// without its mark-up, else the app's name.
fn stand_in_line(body: &str, app: &str) -> String {
    let text = crate::markup::plain(&crate::markup::parse(body));
    text.split(is_line_break)
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(app)
        .to_owned()
}

/// The characters that end a line: a newline, and the controls that mean
/// the same (CR, VT, FF and NEL). CRLF is two of them, and the blank line
/// between is dropped like any other.
pub(crate) fn is_line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\u{85}')
}

/// A summary as the one line the spec makes it: a line break reads as a
/// space.
pub(crate) fn one_line(summary: &str) -> Cow<'_, str> {
    if !summary.contains(is_line_break) {
        return Cow::Borrowed(summary);
    }
    let parts = summary.split(is_line_break).map(str::trim);
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    Cow::Owned(parts.join(" "))
}

/// The summary as one run in the title's face: "bold" here means drawn in
/// `heavy`, the face at `title.weight`, whatever that weight is (a weight
/// at or under 500 never adds a strike, [`crate::look::style::title_strikes`]).
fn summary_runs(summary: &str) -> Vec<crate::markup::Span> {
    vec![crate::markup::Span {
        text: one_line(summary).into_owned(),
        bold: true,
        italic: false,
        underline: false,
    }]
}

/// Wraps `spans` into at most `max_lines` lines of styled runs.
/// A single plain span (the common body: no mark-up) takes a fast path that
/// slices the source instead of rebuilding it character by character.
#[allow(clippy::too_many_arguments)] // Grouped arguments, as the card's helpers.
pub(crate) fn wrap_spans(
    spans: &[crate::markup::Span],
    text: &Text,
    em: f32,
    max_width: u32,
    max_lines: usize,
    x: u32,
    y: u32,
    ascent: u32,
    line_h: u32,
    tracking: f32,
    heavy: Face,
) -> Vec<Line> {
    if let [span] = spans
        && !span.bold
        && !span.italic
        && !span.underline
        && !span.text.chars().any(char::is_control)
    {
        return wrap_plain(
            &span.text, text, em, max_width, max_lines, x, y, ascent, line_h, tracking, heavy,
        );
    }
    wrap_spans_general(
        spans, text, em, max_width, max_lines, x, y, ascent, line_h, tracking, heavy,
    )
}

/// [`wrap_spans`] for any runs: flattens the spans to characters, then
/// breaks them line by line.
#[allow(clippy::too_many_arguments)] // Grouped arguments, as the card's helpers.
fn wrap_spans_general(
    spans: &[crate::markup::Span],
    text: &Text,
    em: f32,
    max_width: u32,
    max_lines: usize,
    x: u32,
    y: u32,
    ascent: u32,
    line_h: u32,
    tracking: f32,
    heavy: Face,
) -> Vec<Line> {
    // Flatten to characters with their style: the wrap owns this (layout
    // time, never the repaint).
    let mut chars: Vec<(char, Style)> = Vec::new();
    let mut broke = false;
    for span in spans {
        // `img` alt text already reads as text; control characters other
        // than tab and newline never reach the screen.
        let style = Style {
            bold: span.bold,
            italic: span.italic,
            underline: span.underline,
            link: span_is_link(span),
        };
        for c in span.text.chars() {
            match c {
                // A break. A body has few lines to spend, so a blank one
                // is dropped, with the spaces around the break. Whatever
                // the control, the line is stored as `\n`.
                c if is_line_break(c) => {
                    let c = '\n';
                    broke = true;
                    while chars.last().is_some_and(|(c, _)| *c == ' ') {
                        chars.pop();
                    }
                    if chars.last().is_some_and(|(c, _)| *c != '\n') {
                        chars.push((c, style));
                    }
                }
                // Indentation, also under blank lines that opened the text.
                ' ' | '\t' if broke && chars.last().is_none_or(|(c, _)| *c == '\n') => {}
                '\t' => chars.push((' ', style)),
                c if c.is_control() => {}
                c => chars.push((c, style)),
            }
        }
    }
    // A break with nothing after it is not one.
    if chars.last().is_some_and(|(c, _)| *c == '\n') {
        chars.pop();
    }
    // `\n` breaks the line and never draws.
    let mut lines: Vec<Line> = Vec::new();
    let mut at = 0usize;
    while at < chars.len() && lines.len() < max_lines {
        let last = lines.len() + 1 == max_lines;
        let (next, truncated) = take_line(&chars, at, text, em, max_width, (tracking, heavy));
        // A line of spaces that was cut (a space was its one break
        // opportunity, the word after it too wide): not a line; the word
        // starts the next, and breaks there.
        if truncated && chars[at..next].iter().all(|(c, _)| *c == ' ') {
            at = next.max(at + 1);
            while chars.get(at).is_some_and(|(c, _)| *c == ' ') {
                at += 1;
            }
            continue;
        }
        let mut runs: Vec<Run> = Vec::new();
        for &(c, style) in &chars[at..next] {
            if c == '\n' {
                continue;
            }
            if let Some(run) = runs.last_mut()
                && run.bold == style.bold
                && run.italic == style.italic
                && run.underline == style.underline
                && run.link == style.link
            {
                run.text.push(c);
                continue;
            }
            runs.push(Run {
                text: String::from(c),
                bold: style.bold,
                italic: style.italic,
                underline: style.underline,
                link: style.link,
            });
        }
        if truncated && last {
            ellipsize_runs(&mut runs, text, em, max_width, (tracking, heavy));
        }
        // An empty source still draws its line (a blank row keeps the
        // card's shape); an empty wrap of nothing draws nothing.
        if runs.is_empty() && next == at {
            break;
        }
        lines.push(Line {
            runs,
            x: i64::from(x),
            baseline: i64::from(y + lines.len() as u32 * line_h + ascent),
        });
        at = if next == at { at + 1 } else { next };
        // Skip the newline that ended the line, and leading spaces of
        // the next (a wrapped line never starts with a space).
        if chars.get(at).is_some_and(|(c, _)| *c == '\n') {
            at += 1;
        }
        skip_indent(&chars, &mut at, lines.len(), max_lines);
    }
    if lines.is_empty() && !chars.is_empty() {
        lines.push(Line {
            runs: Vec::new(),
            x: i64::from(x),
            baseline: i64::from(y + ascent),
        });
    }
    lines
}

/// Moves `at` past the spaces that would start a wrapped line (a wrapped
/// line never starts with a space), once some text has come before them.
fn skip_indent(chars: &[(char, Style)], at: &mut usize, lines: usize, max_lines: usize) {
    while lines < max_lines
        && chars.get(*at).is_some_and(|(c, _)| *c == ' ')
        && chars[..*at].iter().any(|(c, _)| *c != ' ' && *c != '\n')
    {
        *at += 1;
    }
}

/// One character's style in the wrap: what a [`Run`] carries besides its
/// text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Style {
    bold: bool,
    italic: bool,
    underline: bool,
    link: bool,
}

/// Takes one line from `chars` at `at`: the end index and whether text
/// remains past it. Breaks at spaces and after CJK characters;
/// hard-breaks a word wider than the line.
fn take_line(
    chars: &[(char, Style)],
    at: usize,
    text: &Text,
    em: f32,
    max_width: u32,
    (tracking, heavy): (f32, Face),
) -> (usize, bool) {
    let mut pen = 0.0f32;
    let mut break_at: Option<usize> = None;
    let mut i = at;
    while i < chars.len() {
        let (c, style) = chars[i];
        if c == '\n' {
            return (i, i + 1 < chars.len());
        }
        pen += text.advance_face(c, em, run_face(style.bold, style.italic, heavy)) + tracking;
        if pen.round() > max_width as f32 {
            // Over the edge: break at the last opportunity, else here
            // (a hard break: an overlong word still shows).
            if let Some(end) = break_at {
                return (end, true);
            }
            return (i.max(at + 1), true);
        }
        if c == ' ' {
            break_at = Some(i);
        } else if is_cjk(c) {
            break_at = Some(i + 1);
        }
        i += 1;
    }
    (i, false)
}

/// Whether `c` breaks after itself: CJK Unified, Hiragana, Katakana,
/// Hangul (the line breaking v1 does without a table crate).
fn is_cjk(c: char) -> bool {
    matches!(c,
        '\u{2e80}'..='\u{9fff}'
        | '\u{ac00}'..='\u{d7af}'
        | '\u{f900}'..='\u{faff}'
        | '\u{ff00}'..='\u{ffef}')
}

/// [`wrap_spans`] for one plain span with no control characters (so no
/// hard breaks): the source is sliced, never rebuilt a character at a time,
/// and each line's run is one owned slice of it. Same lines, runs and
/// baselines as [`wrap_spans_general`].
#[allow(clippy::too_many_arguments)] // Grouped arguments, as the card's helpers.
fn wrap_plain(
    source: &str,
    text: &Text,
    em: f32,
    max_width: u32,
    max_lines: usize,
    x: u32,
    y: u32,
    ascent: u32,
    line_h: u32,
    tracking: f32,
    heavy: Face,
) -> Vec<Line> {
    let face = run_face(false, false, heavy);
    let mut lines: Vec<Line> = Vec::new();
    let mut at = 0usize;
    while at < source.len() && lines.len() < max_lines {
        let last = lines.len() + 1 == max_lines;
        let (next, truncated) = take_line_plain(source, at, text, em, max_width, (tracking, face));
        // A line of spaces that was cut: see [`wrap_spans_general`].
        if truncated && source[at..next].bytes().all(|b| b == b' ') {
            at = next.max(at + 1);
            while source[at..].starts_with(' ') {
                at += 1;
            }
            continue;
        }
        let mut runs = Vec::new();
        if next > at {
            runs.push(Run {
                text: source[at..next].to_owned(),
                bold: false,
                italic: false,
                underline: false,
                link: false,
            });
        }
        if truncated && last {
            ellipsize_runs(&mut runs, text, em, max_width, (tracking, heavy));
        }
        if runs.is_empty() && next == at {
            break;
        }
        lines.push(Line {
            runs,
            x: i64::from(x),
            baseline: i64::from(y + lines.len() as u32 * line_h + ascent),
        });
        at = if next == at {
            at + source[at..].chars().next().map_or(1, char::len_utf8)
        } else {
            next
        };
        skip_plain_indent(source, &mut at, lines.len(), max_lines);
    }
    if lines.is_empty() && !source.is_empty() {
        lines.push(Line {
            runs: Vec::new(),
            x: i64::from(x),
            baseline: i64::from(y + ascent),
        });
    }
    lines
}

/// [`skip_indent`] over a plain source's bytes.
fn skip_plain_indent(source: &str, at: &mut usize, lines: usize, max_lines: usize) {
    while lines < max_lines
        && source[*at..].starts_with(' ')
        && source[..*at].chars().any(|c| c != ' ')
    {
        *at += 1;
    }
}

/// [`take_line`] over a plain source's bytes: the byte index the line ends
/// at, and whether the wrap cut it.
fn take_line_plain(
    source: &str,
    at: usize,
    text: &Text,
    em: f32,
    max_width: u32,
    (tracking, face): (f32, Face),
) -> (usize, bool) {
    let mut pen = 0.0f32;
    let mut break_at: Option<usize> = None;
    for (i, c) in source[at..].char_indices() {
        pen += text.advance_face(c, em, face) + tracking;
        if pen.round() > max_width as f32 {
            // Over the edge: break at the last opportunity, else here (a
            // hard break: an overlong word still shows).
            if let Some(end) = break_at {
                return (end, true);
            }
            return (if i == 0 { at + c.len_utf8() } else { at + i }, true);
        }
        if c == ' ' {
            break_at = Some(at + i);
        } else if is_cjk(c) {
            break_at = Some(at + i + c.len_utf8());
        }
    }
    (source.len(), false)
}

/// Ellipsizes the last run to fit `max_width`: appends "…" to the longest
/// fitting prefix.
fn ellipsize_runs(
    runs: &mut Vec<Run>,
    text: &Text,
    em: f32,
    max_width: u32,
    (tracking, heavy): (f32, Face),
) {
    // The "…" joins whichever run the cut lands in: reserve the widest face
    // a run can have.
    let ellipsis_w = runs
        .iter()
        .map(|run| text.measure_face(None, "…", em, run_face(run.bold, run.italic, heavy)))
        .fold(text.measure_face(None, "…", em, Face::BODY), u32::max)
        + tracking.max(0.0).ceil() as u32;
    if ellipsis_w > max_width {
        runs.clear();
        return;
    }
    let budget = max_width - ellipsis_w;
    let mut pen = 0.0f32;
    let mut end_run = runs.len();
    let mut end_char = 0usize;
    'outer: for (r, run) in runs.iter().enumerate() {
        for (k, c) in run.text.chars().enumerate() {
            pen += text.advance_face(c, em, run_face(run.bold, run.italic, heavy)) + tracking;
            if pen.round() > budget as f32 {
                end_run = r;
                end_char = k;
                break 'outer;
            }
        }
        end_char = run.text.chars().count();
        end_run = r;
    }
    runs.truncate(end_run + 1);
    if let Some(run) = runs.last_mut() {
        let kept: String = run.text.chars().take(end_char).collect();
        run.text = format!("{kept}…");
    }
}

/// Whether the span draws as accent text: `a` only (v1 draws links as
/// underlined accent, never clickable).
fn span_is_link(span: &crate::markup::Span) -> bool {
    span.underline && is_anchor_text(&span.text)
}

/// `a` tags parse with `underline` set; plain `u` text is not a link.
/// The parser does not keep the tag, so v1 treats every underline as
/// accent text and none as a link target: this returns false, and the
/// paint reads `underline` for the rule and `link` never. Kept as the
/// one place that changes when links become clickable.
fn is_anchor_text(_text: &str) -> bool {
    false
}

/// Ellipsizes `full` to `available` device pixels: the longest fitting
/// prefix with "…", or the empty string when even that does not fit.
pub fn ellipsize(full: &str, text: &Text, em: f32, available: u32) -> String {
    if text.measure(None, full, em) <= available {
        return full.to_owned();
    }
    let ellipsis_w = text.measure(None, "…", em);
    if ellipsis_w > available {
        return String::new();
    }
    let budget = available - ellipsis_w;
    let mut pen = 0.0f32;
    let mut len = 0usize;
    for c in full.chars() {
        pen += text.advance(c, em);
        if pen.round() > budget as f32 {
            break;
        }
        len += c.len_utf8();
    }
    format!("{}…", &full[..len])
}

#[cfg(test)]
mod tests;
