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
//! ring ┬ pad 14
//!      ├ header 20: [tile 20] 8 [app name …] 8 [21:06] [×] (22 box, 4 into the pad)
//!      ├ 6, rule 1 (the hairline), 8
//!      ├ summary (bold, 2 lines) · body (5 lines)
//!      ├ 6, progress 6            (with `value`)
//!      ├ 10, buttons 26           (with actions)
//!      └ pad 14
//! ```
//!
//! Cards are [`GAP`] apart, newest first, and a stack of two or more ends
//! in a "N more · Clear all" pill on the anchored side.

use scootui::paint::Pad;
use scootui::text::{Face, Text};

use scootui::color::Color;

use super::clock::Wall;
use crate::bus::hints::Urgency;
use crate::config::{Anchor, Config, TimeStyle};
use crate::look::style::{Accent, DOT_GAP, DOT_PX, PILL_INSET};
use crate::look::{CardMark, CardShape, Look};
use crate::model::store::Notification;

/// The content pad inside the ring, in logical pixels.
pub const PAD: u32 = 14;
/// The gap between cards, and above the pill, in logical pixels: the gaps
/// click through (the input region is the cards' union).
pub const GAP: u32 = 10;
/// The header row's height, in logical pixels.
pub const HEADER_H: u32 = 20;
/// The app tile (the decoded icon, or the app's letter on its accent), in
/// logical pixels on a side.
pub const TILE_PX: u32 = 20;
/// The app tile's corner radius, in logical pixels (never past the card's).
pub const TILE_RADIUS: u32 = 6;
/// The gap between the header's items, in logical pixels.
pub const HEAD_GAP: u32 = 8;
/// The close button's hit box, in logical pixels on a side.
pub const CLOSE_PX: u32 = 22;
/// How far the close box reaches into the right pad, so its glyph lines up
/// with the content edge rather than the box.
pub const CLOSE_OVERHANG: u32 = 4;
/// The close glyph, in logical pixels on a side, centered in its box.
pub const CLOSE_GLYPH: u32 = 10;
/// The space above the header rule, in logical pixels.
pub const RULE_ABOVE: u32 = 6;
/// The space below the header rule, in logical pixels.
pub const RULE_BELOW: u32 = 8;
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
/// card's).
pub const BUTTON_RADIUS: u32 = 7;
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
    /// emboldening). See [`face`].
    pub bold: bool,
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
    /// The app name, ellipsized to the header's room (header text size).
    pub app: Line,
    /// The time as drawn (header text size): [`Card::time_label`], or
    /// nothing when the card above in the stack shows the same label
    /// ([`dedupe_times`]).
    pub time: Line,
    /// The card's time label in full, written at this layout: "now", "4m"
    /// or the arrival time.
    pub time_label: String,
    /// The close button's hit box (the glyph is centered in it).
    pub close: Rect,
    /// The hairline under the header.
    pub rule: Rect,
    /// The image's square at the right of the text, when the notification
    /// carries one (`image-data` or `image-path`).
    pub image: Option<Rect>,
    /// The dot of `card.mark = "dot"`, before the app name.
    pub dot: Option<Rect>,
    /// The summary, wrapped to at most 2 lines with an ellipsis.
    pub summary: Vec<Line>,
    /// The body, wrapped to at most `body_lines` with an ellipsis.
    pub body: Vec<Line>,
    /// At most 4 buttons (`default` is never a button).
    pub buttons: Vec<Button>,
    /// The progress bar fill, 0 to 100 (`value`).
    pub progress: Option<u8>,
    /// The progress bar's rectangle (the track; the fill is the first
    /// `progress` percent of it).
    pub progress_bar: Option<Rect>,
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
    /// The card fill's top and bottom colors: the look's fill stops with
    /// the app's color washed into the top ([`WASH_ALPHA`]) when the look
    /// draws app accents. Resolved at layout.
    pub fill: (Color, Color),
}

/// How much of the app's accent tints the top of its card's fill, out of
/// 255: a soft wash that says whose card it is before the tile is read.
pub const WASH_ALPHA: u8 = 18;
/// The lit top edge's strength on a dark card, out of 255: one row of white
/// inside the ring.
pub const EDGE_LIGHT_ALPHA: u8 = 22;
/// A surface darker than this relative luminance gets the lit edge.
pub const EDGE_LIGHT_MAX_LUMINANCE: f64 = 0.2;

/// A card's fill stops: the look's, with `accent` washed into the top
/// when the look draws app accents.
pub fn card_fill(look: &Look, accent: Color) -> (Color, Color) {
    let (top, bottom) = look.fill_stops();
    if look.app_accent {
        (top.mix(accent, WASH_ALPHA), bottom)
    } else {
        (top, bottom)
    }
}

/// A card's colors past its accent, each resolved once at layout from the
/// look and the card's urgency: the repaint reads them and blends nothing
/// it could have mixed ahead of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inks {
    /// The ring: the state ladder's hairline over the surface, or `urgent`
    /// on a critical card.
    pub ring: Color,
    /// The header rule: the hairline over the surface.
    pub rule: Color,
    /// A hovered button or close: the ladder's hover over the surface.
    pub hover: Color,
    /// The app name and the body: `dim` where it reads at 4.5:1 on both
    /// fill stops, else the foreground ([`Look::body_ink`], over the card's
    /// own fill).
    pub body: Color,
    /// The lit top edge's alpha: [`EDGE_LIGHT_ALPHA`] on a dark surface, 0
    /// (none drawn) on a light one.
    pub edge: u8,
}

impl Inks {
    /// The colors `look` gives a card of `urgency` filled with `fill`.
    pub fn of(look: &Look, urgency: Urgency, fill: (Color, Color)) -> Self {
        let ladder = look.ladder();
        let dim = look.theme.dim;
        let reads = |on: Color| dim.contrast_ratio(on) >= crate::look::style::ACCENT_CONTRAST;
        let body = if look.body_ink() == dim && reads(fill.0) && reads(fill.1) {
            dim
        } else {
            look.theme.foreground
        };
        let rule = look.over_surface(ladder.hairline);
        Self {
            ring: if urgency == Urgency::Critical {
                look.theme.urgent
            } else {
                rule
            },
            rule,
            hover: look.over_surface(ladder.hover),
            body,
            edge: if look.surface.luminance() < EDGE_LIGHT_MAX_LUMINANCE {
                EDGE_LIGHT_ALPHA
            } else {
                0
            },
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
        rect(&mut self.rule);
        self.dot.iter_mut().for_each(&mut rect);
        self.image.iter_mut().for_each(&mut rect);
        self.progress_bar.iter_mut().for_each(&mut rect);
        for button in &mut self.buttons {
            rect(&mut button.rect);
        }
        line(&mut self.app);
        line(&mut self.time);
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
    let mut relabel_ms: Option<u64> = None;
    for note in live.iter().rev().take(max_visible) {
        let top = y + border + PAD;
        // The header: the tile, the dot, the app name, the time, close.
        let icon = Rect {
            x: content_x,
            y: top,
            width: TILE_PX,
            height: TILE_PX,
        };
        let close = Rect {
            x: (content_right + CLOSE_OVERHANG).saturating_sub(CLOSE_PX),
            y: (top + HEADER_H / 2).saturating_sub(CLOSE_PX / 2),
            width: CLOSE_PX,
            height: CLOSE_PX,
        };
        let glyph_left = close.x + (CLOSE_PX - CLOSE_GLYPH) / 2;
        let baseline = meta_m.centered(top, HEADER_H);
        let (time_text, next) = match config.time_style {
            TimeStyle::Relative => wall.relative(note.created_ms, now_ms),
            TimeStyle::Absolute => (wall.label(note.created_ms, now_ms), None),
        };
        if let Some(next) = next {
            relabel_ms = Some(relabel_ms.map_or(next, |at: u64| at.min(next)));
        }

        let time_w = text.measure(None, &time_text, meta);
        let time_x = glyph_left.saturating_sub(HEAD_GAP + time_w);
        let mut app_x = content_x + TILE_PX + HEAD_GAP;
        let dot = (look.mark == CardMark::Dot).then(|| {
            let dot = Rect {
                x: app_x,
                y: (top + HEADER_H / 2).saturating_sub(DOT_PX / 2),
                width: DOT_PX,
                height: DOT_PX,
            };
            app_x += DOT_PX + DOT_GAP;
            dot
        });
        let app_room = time_x.saturating_sub(app_x + HEAD_GAP);
        let app = plain(
            ellipsize(&note.app_name, text, meta, app_room),
            app_x,
            baseline,
        );
        let time = plain(time_text.clone(), time_x, baseline);
        let rule = Rect {
            x: content_x,
            y: top + HEADER_H + RULE_ABOVE,
            width: content_w,
            height: 1,
        };
        let content_top = rule.y + 1 + RULE_BELOW;
        let mut card_y = content_top;
        // The image takes the right of the text column, top-aligned with
        // the summary; the text wraps in what is left.
        let image = (note.image != crate::model::store::Icon::None
            && content_w > IMAGE_PX + IMAGE_GAP + IMAGE_PX)
            .then(|| Rect {
                x: content_right - IMAGE_PX,
                y: content_top,
                width: IMAGE_PX,
                height: IMAGE_PX,
            });
        let text_w = if image.is_some() {
            content_w - IMAGE_PX - IMAGE_GAP
        } else {
            content_w
        };
        let summary = wrap_spans(
            &summary_runs(&note.summary, look.title_strikes() > 1),
            text,
            em,
            text_w,
            2,
            content_x,
            card_y,
            body_m.line_baseline(),
            body_m.line_h,
            tracking,
            look.title_face(),
        );
        card_y += summary.len() as u32 * body_m.line_h;
        let spans = crate::markup::parse(&note.body);
        let body = wrap_spans(
            &spans,
            text,
            em,
            text_w,
            body_lines,
            content_x,
            card_y,
            body_m.line_baseline(),
            body_m.line_h,
            0.0,
            Face::Bold,
        );
        card_y += body.len() as u32 * body_m.line_h;
        if let Some(image) = image {
            card_y = card_y.max(image.y + image.height);
        }
        let progress_bar = note.value.map(|_| {
            card_y += PROGRESS_ABOVE;
            let bar = Rect {
                x: content_x,
                y: card_y,
                width: content_w,
                height: PROGRESS_H,
            };
            card_y += PROGRESS_H;
            bar
        });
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
            let natural: Vec<u32> = shown
                .iter()
                .map(|pair| text.measure(None, &pair.label, label_em) + 2 * BUTTON_PAD_X)
                .collect();
            let total = natural.iter().fold(gaps, |sum, w| sum.saturating_add(*w));
            // Each button as wide as its label when they all fit on one
            // row, else an equal share each with the label ellipsized.
            let share =
                (total > content_w).then(|| content_w.saturating_sub(gaps) / shown.len() as u32);
            let mut bx = content_x;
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
        let h = card_y + PAD + border - y;
        let rect = Rect {
            x: 0,
            y,
            width,
            height: h,
        };
        let accent = card_accent(note, look);
        let fill = card_fill(look, accent.fill);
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
            time,
            time_label: time_text,
            close,
            rule,
            image,
            dot,
            summary,
            body,
            buttons,
            progress: note.value,
            progress_bar,
            accent,
            primary,
            inks: Inks::of(look, note.urgency, fill),
            fill,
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
        relabel_ms,
    }
}

/// Blanks each card's time where the card above it in the stack draws the
/// same label, so a burst of cards that all arrived "now" says it once.
/// Runs again after the deck reorders the cards.
pub(crate) fn dedupe_times(cards: &mut [Card]) {
    let mut shown: Option<&str> = None;
    for card in cards.iter_mut() {
        let same = shown == Some(card.time_label.as_str());
        let want = if same { "" } else { card.time_label.as_str() };
        if let Some(run) = card.time.runs.first_mut()
            && run.text != want
        {
            run.text.clear();
            run.text.push_str(want);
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

/// A card's accent: `urgent` on a critical card, the app's own color
/// when the look asks for app accents and the app has a name, else the
/// look's `accent`; each with the ink its letter reads in.
fn card_accent(note: &Notification, look: &Look) -> Accent {
    let (surface, fg) = (look.surface, look.theme.foreground);
    if note.urgency == Urgency::Critical {
        return Accent::on(look.theme.urgent, fg, surface);
    }
    look.app_accent
        .then(|| crate::look::style::app_accent(&note.app_name, surface, fg))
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

/// The face a run is drawn and measured in.
pub fn face(bold: bool) -> Face {
    if bold { Face::Bold } else { Face::Regular }
}

/// The summary as one run, bold when `title.weight` asks for weight above
/// regular (a regular weight has no strike to add either way).
fn summary_runs(summary: &str, bold: bool) -> Vec<crate::markup::Span> {
    vec![crate::markup::Span {
        text: summary.to_owned(),
        bold,
        italic: false,
        underline: false,
    }]
}

/// Wraps markup spans into at most `max_lines` lines of styled runs.
#[allow(clippy::too_many_arguments)] // A layout helper with one job.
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
    // Flatten to characters with their style: the wrap owns this (layout
    // time, never the repaint).
    let mut chars: Vec<(char, bool, bool, bool)> = Vec::new();
    for span in spans {
        // `img` alt text already reads as text; control characters other
        // than tab never reach the screen.
        for c in span.text.chars().filter(|c| !c.is_control() || *c == '\t') {
            chars.push((
                if c == '\t' { ' ' } else { c },
                span.bold,
                span.underline,
                span_is_link(span),
            ));
        }
    }
    // Hard newlines in the body break lines (the spec's bodies carry
    // them); `\n` never draws.
    let mut lines: Vec<Line> = Vec::new();
    let mut at = 0usize;
    while at < chars.len() && lines.len() < max_lines {
        let last = lines.len() + 1 == max_lines;
        let (next, truncated) = take_line(&chars, at, text, em, max_width, (tracking, heavy));
        let mut runs: Vec<Run> = Vec::new();
        for (c, bold, underline, link) in &chars[at..next] {
            if *c == '\n' {
                continue;
            }
            if let Some(run) = runs.last_mut()
                && run.bold == *bold
                && run.underline == *underline
                && run.link == *link
            {
                run.text.push(*c);
                continue;
            }
            runs.push(Run {
                text: String::from(*c),
                bold: *bold,
                underline: *underline,
                link: *link,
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
        if chars.get(at).is_some_and(|(c, _, _, _)| *c == '\n') {
            at += 1;
        }
        while lines.len() < max_lines
            && chars.get(at).is_some_and(|(c, _, _, _)| *c == ' ')
            && chars[..at]
                .iter()
                .any(|(c, _, _, _)| *c != ' ' && *c != '\n')
        {
            at += 1;
        }
    }
    // Trailing newline: the ellipsis already covers the overflow; a body
    // of only newlines draws one blank line.
    if lines.is_empty() && !chars.is_empty() {
        lines.push(Line {
            runs: Vec::new(),
            x: i64::from(x),
            baseline: i64::from(y + ascent),
        });
    }
    lines
}

/// Takes one line from `chars` at `at`: the end index and whether text
/// remains past it. Breaks at spaces and after CJK characters;
/// hard-breaks a word wider than the line.
fn take_line(
    chars: &[(char, bool, bool, bool)],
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
        let (c, bold, _, _) = chars[i];
        if c == '\n' {
            return (i, i + 1 < chars.len());
        }
        pen += text.advance_face(c, em, if bold { heavy } else { Face::Regular }) + tracking;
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

/// Ellipsizes the last run to fit `max_width`: appends "…" to the
/// longest fitting prefix.
fn ellipsize_runs(
    runs: &mut Vec<Run>,
    text: &Text,
    em: f32,
    max_width: u32,
    (tracking, heavy): (f32, Face),
) {
    // The "…" joins whichever run the cut lands in: reserve the wider face.
    let ellipsis_w = text
        .measure_face(None, "…", em, Face::Regular)
        .max(text.measure_face(None, "…", em, heavy))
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
            let face = if run.bold { heavy } else { Face::Regular };
            pen += text.advance_face(c, em, face) + tracking;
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
