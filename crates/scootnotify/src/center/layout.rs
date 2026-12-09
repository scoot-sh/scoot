//! The notification center's geometry: groups to rectangles, text to lines.
//!
//! Pure over its inputs (the grouped history, the collapsed groups, the
//! do-not-disturb status, the look, the wall clock's zone): no Wayland, no
//! clock read. Runs when the content changes (the ring's revision, a
//! collapse, the mode, a re-theme, a new size, a relative time turning
//! over) and never per frame: the repaint replays the stored lines and the
//! scroll offset moves them.
//!
//! The panel carries the Wash card's language (inspired by Hokum's calm
//! list, taken further): each app's notifications sit in one block washed
//! with the app's color, led by its glowing tile, with no hairlines; space
//! and the wash part the groups. Top to bottom, logical pixels at the
//! look's 13 px text, on the desktop's one 12 px gap:
//!
//! ```text
//! ring ┬ pad 16
//!      ├ title row 28: Notifications  3 new ··· [Clear all] [switch 34×20]
//!      ├ status 4 + 18 (do-not-disturb or quiet hours, meta size)
//!      ├ gap 12
//!      ├ body (scrolls past the output's room), 12 from the ring either side:
//!      │   block: pad 12 ┬ [tile 36, its halo] 14 ┬ head 20: app  n ··· [⌄ 22][× 22]
//!      │                 │                        ├ entry: pad 6
//!      │                 │                        │   summary (the title face)  ··· [× 22]
//!      │                 │                        │   body ≤ 2 lines
//!      │                 │                        │   6, progress 6
//!      │                 │                        │   8, buttons 24
//!      │                 │                        │   4, meta: [! | •] 2m ("Go to app →" under the pointer)
//!      │                 │                        │ pad 6
//!      │                 │                        └ collapsed: its newest summary, 22
//!      │                 └ pad 12 (6 past the last entry's own)
//!      │   gap 12 between blocks
//!      └ gap 12
//! ```
//!
//! A block's text column starts at its tile and the gap past it; the title
//! row lines up with the tiles. A row's hover and focus fill reach
//! [`FOCUS_INSET`] past its text either side.

use scootui::app_color::Accent;
use scootui::color::Color;
use scootui::paint::Pad;
use scootui::text::Text;

use super::groups::{self, Group};
use super::nav::Target;
use crate::bus::hints::Urgency;
use crate::config::TimeStyle;
use crate::look::Look;
use crate::model::dnd::{Source, Status};
use crate::model::history::HistoryEntry;
use crate::model::schedule::{Schedule, hhmm};
use crate::view::clock::Wall;
use crate::view::layout::{
    self as card, Button, CLOSE_GLYPH, Line, Metrics, Rect, ellipsize, plain, tile_letter,
};

/// The title row's pad from the ring above it: the shared floating-surface
/// pad, as the cards'.
pub const PAD: u32 = scootui::surface::PAD;
/// The desktop's one gap: a block's edge from the ring, between blocks,
/// and under the title area.
pub const GAP: u32 = scootui::surface::GAP;
/// The title row's height.
pub const TITLE_H: u32 = 28;
/// The Clear all button's height and its label's pad either side.
pub const CLEAR_H: u32 = 24;
pub const CLEAR_PAD_X: u32 = 10;
/// The do-not-disturb switch: track and knob.
pub const SWITCH_W: u32 = 34;
pub const SWITCH_H: u32 = 20;
pub const KNOB: u32 = 14;
/// The status line under the title, and the space above it.
pub const STATUS_H: u32 = 18;
pub const STATUS_ABOVE: u32 = 4;
/// The moon before the status text, on a side.
pub const MOON_PX: u32 = 10;
/// A block's pad inside its edge.
pub const BLOCK_PAD: u32 = GAP;
/// A group's app tile, its corner radius and the gap past it: the card's.
pub const TILE_PX: u32 = card::TILE_PX;
pub const TILE_RADIUS: u32 = card::TILE_RADIUS;
pub const TILE_GAP: u32 = card::TILE_GAP;
/// How far a block's text column starts past its content edge: the tile
/// and its gap.
pub const INDENT: u32 = TILE_PX + TILE_GAP;
/// A group's head line beside the tile: the app name, the count, the
/// chevron and the clear button.
pub const HEAD_H: u32 = 20;
/// A head line's buttons and an entry's dismiss button, on a side.
pub const ICON_BOX: u32 = 22;
/// A collapsed group's peek line.
pub const PEEK_H: u32 = 22;
/// An entry's pad above and below (two entries' text sit a gap apart).
pub const ENTRY_PAD_Y: u32 = 6;
/// Body lines per entry.
pub const BODY_LINES: usize = 2;
/// Above an entry's meta line.
pub const META_ABOVE: u32 = 4;
/// The unread dot before the meta text, on a side, and the gap past a
/// mark (the dot or the critical badge).
pub const DOT_PX: u32 = 6;
pub const MARK_GAP: u32 = 6;
/// A critical entry's "!" badge before its meta text: the card's badge.
pub const BADGE_PX: u32 = card::BADGE_PX;
/// The progress bar: above it, and its height (the card's).
pub const PROGRESS_ABOVE: u32 = card::PROGRESS_ABOVE;
pub const PROGRESS_H: u32 = card::PROGRESS_H;
/// Action buttons: above, height, label pad, gap, at most this many.
pub const BUTTON_ABOVE: u32 = 8;
pub const BUTTON_H: u32 = 24;
pub const BUTTON_PAD_X: u32 = 10;
pub const BUTTON_GAP: u32 = 6;
pub const MAX_BUTTONS: usize = 3;
/// A row's fill past its text either side, and its radius.
pub const FOCUS_INSET: u32 = scootui::surface::ROW_INSET;
pub const FOCUS_RADIUS: u32 = scootui::surface::ROW_RADIUS;
/// A critical entry's row: the look's `urgent` over the block at this
/// strength, out of 255, under its "!" badge (urgency is never color
/// alone).
pub const URGENT_TINT: u8 = 28;
/// The empty state's height.
pub const EMPTY_H: u32 = 72;
/// The body never shrinks below this, however short the output.
pub const MIN_BODY_H: u32 = 48;
/// The title.
pub const TITLE: &str = "Notifications";
/// The title row's clear button.
pub const CLEAR_ALL: &str = "Clear all";
/// The empty state.
pub const EMPTY: &str = "No notifications";

/// Everything a layout reads.
pub struct Input<'a> {
    pub groups: &'a [Group<'a>],
    /// Collapsed groups, by app name.
    pub collapsed: &'a [String],
    /// Entries that were unread at some point while the panel has been
    /// open: their dot stays for the open's whole life, though showing
    /// them marks them seen (and empties the bell's badge).
    pub fresh: &'a [u64],
    pub dnd: Status,
    pub schedule: Option<Schedule>,
    /// The panel's width (`[center] width_px`).
    pub width: u32,
    /// The ring's width (`border_px`, as the cards').
    pub border: u32,
    /// The corner radius (the cards' `radius`, or the look's).
    pub radius: u32,
    /// The tallest the surface may be (the output's room, from the
    /// compositor); 0 caps nothing.
    pub max_height: u32,
    /// The shortest the surface is, past its content (a dismissal holds
    /// the panel's height while its rows close the gap); 0 holds nothing.
    /// Never past `max_height`.
    pub min_height: u32,
    /// The shadow's room around the panel.
    pub pad: Pad,
    /// CLOCK_REALTIME ms now: the relative times, and which arrival times
    /// show as a date.
    pub now_ms: u64,
    /// The cards' `time_style`: "now", "4m" (relative) or the clock time.
    pub time_style: TimeStyle,
}

/// The title row.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub title: Line,
    /// "N new", while anything is unread.
    pub count: Option<Line>,
    /// Clear all: its button and label, while history holds anything.
    pub clear: Option<(Rect, Line)>,
    /// The do-not-disturb switch's track.
    pub switch: Rect,
    /// Whether the switch is on.
    pub on: bool,
    /// The status line and the moon before it.
    pub status: Option<(Rect, Line)>,
    /// Where the title area ends (the body starts a gap below).
    pub bottom: u32,
}

/// One group's block and head line.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupRow {
    pub app: String,
    /// The block: the head line and every entry under it, a gap in from
    /// the ring (content coordinates, as the row's).
    pub block: Rect,
    pub tile: Rect,
    pub letter: char,
    pub accent: Accent,
    /// The app's color washed across the block's left
    /// ([`scootui::surface::WASH_ALPHA`]); none with app accents off.
    pub wash: Option<Color>,
    pub name: Line,
    /// The entry count, drawn past the name when the group holds more
    /// than one (a single entry needs no count, and no chevron).
    pub count: Line,
    pub entries: usize,
    /// The group's quiet ink (the count, the times, the peek): `dim`, else
    /// the body ink, else the foreground, the first that reads at 4.5:1 on
    /// every fill the group's text sits on ([`quiet_ink`]).
    pub quiet: Color,
    /// The group's body ink: the look's body ink, else the foreground, on
    /// the same fills.
    pub body: Color,
    pub chevron: Rect,
    pub clear: Rect,
    pub collapsed: bool,
    /// A collapsed group's newest summary.
    pub peek: Option<Line>,
}

/// One entry.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryRow {
    pub key: u64,
    pub open: bool,
    /// Critical: the urgent tint under the row and the "!" badge.
    pub critical: bool,
    /// The group's accent (the dot), and the urgent accent (the badge).
    pub accent: Accent,
    pub urgent: Accent,
    pub summary: Line,
    pub body: Vec<Line>,
    /// The progress bar's track and its value (0 to 100).
    pub progress: Option<(Rect, u8)>,
    pub buttons: Vec<Button>,
    /// The first button's fill, and hovered.
    pub primary: (Color, Color),
    /// The meta line's time ("now", "4m", the clock time).
    pub time: Line,
    /// What the meta line says under the pointer: "Go to app →".
    pub go: Line,
    /// The unread dot before the meta text (none on a critical entry,
    /// whose badge stands there).
    pub dot: Option<Rect>,
    /// A critical entry's "!" badge before the meta text.
    pub badge: Option<Rect>,
    /// The dismiss button, top right: shown under the pointer or the
    /// focus, a hit box of its own.
    pub dismiss: Rect,
    /// The group's inks ([`GroupRow::quiet`], [`GroupRow::body`]).
    pub quiet: Color,
    pub body_ink: Color,
}

/// What a row is.
#[derive(Debug, Clone, PartialEq)]
pub enum RowKind {
    Group(Box<GroupRow>),
    Entry(Box<EntryRow>),
    Empty(Line),
}

/// One row of the body, in content coordinates: `x` as on the surface,
/// `y` from the body's top before scrolling.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The row's box: what the focus fills and the pointer hits.
    pub rect: Rect,
    pub kind: RowKind,
    /// The row's targets and their hit boxes, the row's own first.
    pub targets: Vec<(Target, Rect)>,
}

impl Row {
    /// What the row stands for across layouts: its group or its entry
    /// (the empty state stands for nothing).
    pub fn key(&self) -> Option<RowKey<'_>> {
        match &self.kind {
            RowKind::Group(group) => Some(RowKey::Group(&group.app)),
            RowKind::Entry(entry) => Some(RowKey::Entry(entry.key)),
            RowKind::Empty(_) => None,
        }
    }
}

/// A row's identity across layouts (see [`Row::key`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKey<'a> {
    Group(&'a str),
    Entry(u64),
}

/// The laid-out panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// The surface size, the shadow's room included.
    pub width: u32,
    pub height: u32,
    pub pad: Pad,
    /// The panel's own box (ring included), in surface coordinates.
    pub frame: Rect,
    pub radius: u32,
    pub header: Header,
    /// The title row's targets (Clear all, the switch), surface coordinates.
    pub header_targets: Vec<(Target, Rect)>,
    /// The body's viewport, in surface coordinates.
    pub body: Rect,
    /// The body's full height: past `body.height` it scrolls.
    pub content_h: u32,
    pub rows: Vec<Row>,
    /// The content's left and right edges inside the blocks (the tiles'
    /// left edge, and the dismiss and clear buttons' right).
    pub content_x: u32,
    pub content_w: u32,
    /// When a relative time on the panel next turns over (CLOCK_REALTIME
    /// ms): the center lays out again then, and not before.
    pub relabel_ms: Option<u64>,
}

impl Panel {
    /// The furthest the body scrolls.
    pub fn max_scroll(&self) -> u32 {
        self.content_h.saturating_sub(self.body.height)
    }

    /// Every row's targets, the title row first: what the keyboard walks.
    pub fn target_rows(&self) -> Vec<Vec<Target>> {
        std::iter::once(self.header_targets.iter().map(|(t, _)| t.clone()).collect())
            .chain(
                self.rows
                    .iter()
                    .map(|row| row.targets.iter().map(|(t, _)| t.clone()).collect()),
            )
            .collect()
    }

    /// The row holding `target`, if it is in the body.
    pub fn row_of(&self, target: &Target) -> Option<&Row> {
        self.rows
            .iter()
            .find(|row| row.targets.iter().any(|(t, _)| t == target))
    }

    /// The scroll that shows `target` whole, from `scroll`: unchanged
    /// when it already shows (or is not in the body).
    pub fn scroll_to(&self, target: &Target, scroll: u32) -> u32 {
        let Some(row) = self.row_of(target) else {
            return scroll;
        };
        let top = row.rect.y;
        let bottom = row.rect.y.saturating_add(row.rect.height);
        let scroll = if top < scroll {
            top
        } else if bottom > scroll.saturating_add(self.body.height) {
            bottom.saturating_sub(self.body.height)
        } else {
            scroll
        };
        scroll.min(self.max_scroll())
    }

    /// What the point `(x, y)` (surface logical pixels) is on at
    /// `scroll`: a target, or nothing. A point on a row but on none of
    /// its buttons is the row's own target; a point on a block between its
    /// rows (the tile's column under the head line) is nothing.
    pub fn hit(&self, x: i64, y: i64, scroll: u32) -> Option<Target> {
        if let Some((target, _)) = self.header_targets.iter().find(|(_, r)| inside(*r, x, y)) {
            return Some(target.clone());
        }
        if !inside(self.body, x, y) {
            return None;
        }
        let cy = y - i64::from(self.body.y) + i64::from(scroll);
        let row = self.rows.iter().find(|row| inside(row.rect, x, cy))?;
        row.targets
            .iter()
            .skip(1)
            .find(|(_, r)| inside(*r, x, cy))
            .or(row.targets.first())
            .map(|(target, _)| target.clone())
    }
}

/// Whether `(x, y)` is inside `rect` (its right and bottom edges out).
fn inside(rect: Rect, x: i64, y: i64) -> bool {
    x >= i64::from(rect.x)
        && y >= i64::from(rect.y)
        && x < i64::from(rect.x) + i64::from(rect.width)
        && y < i64::from(rect.y) + i64::from(rect.height)
}

/// A block's corner radius inside a panel rounded by `radius`: the panel's
/// less half the gap it sits in by, never under the row radius, never past
/// the panel's own.
pub fn block_radius(radius: u32) -> u32 {
    scootui::surface::inner_radius(radius, GAP / 2)
        .max(FOCUS_RADIUS)
        .min(radius)
}

/// A block's fill over the panel: the foreground at half the ladder's
/// `hover` step (the surface lift a card under the pointer takes), so the
/// block reads one step up from the panel, as a card on the desktop does.
pub fn block_alpha(look: &Look) -> u8 {
    look.ladder().hover.alpha / 2
}

/// Lays out the panel (see the module docs). Allocates: content change
/// only, never per repaint.
pub fn layout(input: &Input<'_>, text: &Text, look: &Look, wall: &Wall) -> Panel {
    let em = look.font_size_px;
    let meta = card::meta_em(em);
    let label_em = card::button_em(em);
    let body_m = Metrics::of(text, em);
    let meta_m = Metrics::of(text, meta);
    let pad = input.pad;
    let border = input.border;
    let width = input
        .width
        .max(2 * (border + GAP + BLOCK_PAD) + INDENT + 2 * ICON_BOX + 2 * GAP);
    let block_x = pad.left + border + GAP;
    let block_w = width.saturating_sub(2 * (border + GAP));
    let content_x = block_x + BLOCK_PAD;
    let content_w = block_w.saturating_sub(2 * BLOCK_PAD);
    let content_right = content_x + content_w;

    let top = pad.top + border + PAD;
    let baseline = body_m.centered(top, TITLE_H);
    let title_w = text.measure_face(None, TITLE, em, scootui::text::Face::BOLD);
    let title = card_line(TITLE, content_x, baseline, true);
    let unread: usize = input.groups.iter().map(Group::unread).sum();
    let count = (unread > 0).then(|| {
        plain(
            format!("{unread} new"),
            content_x + title_w + 8,
            meta_m.centered(top, TITLE_H),
        )
    });
    let switch = Rect {
        x: content_right.saturating_sub(SWITCH_W),
        y: top + (TITLE_H - SWITCH_H) / 2,
        width: SWITCH_W,
        height: SWITCH_H,
    };
    let any = input.groups.iter().any(|group| !group.entries.is_empty());
    let clear = any.then(|| {
        let w = text.measure(None, CLEAR_ALL, label_em) + 2 * CLEAR_PAD_X;
        let rect = Rect {
            x: switch.x.saturating_sub(8 + w),
            y: top + (TITLE_H - CLEAR_H) / 2,
            width: w,
            height: CLEAR_H,
        };
        let label = plain(
            CLEAR_ALL.to_owned(),
            rect.x + CLEAR_PAD_X,
            Metrics::of(text, label_em).centered(rect.y, CLEAR_H),
        );
        (rect, label)
    });
    let mut y = top + TITLE_H;
    let status = status_text(input.dnd, input.schedule, wall, input.now_ms).map(|line| {
        y += STATUS_ABOVE;
        let moon = Rect {
            x: content_x,
            y: y + (STATUS_H - MOON_PX) / 2,
            width: MOON_PX,
            height: MOON_PX,
        };
        let text_x = content_x + MOON_PX + 6;
        let room = content_right.saturating_sub(text_x);
        let line = plain(
            ellipsize(&line, text, meta, room),
            text_x,
            meta_m.centered(y, STATUS_H),
        );
        y += STATUS_H;
        (moon, line)
    });
    let header_bottom = y;
    let body_top = y + GAP;
    let mut header_targets = Vec::with_capacity(2);
    if let Some((rect, _)) = &clear {
        header_targets.push((Target::ClearAll, *rect));
    }
    header_targets.push((Target::Dnd, switch));

    // The body, in content coordinates.
    let geometry = Geometry {
        block_x,
        block_w,
        content_x,
        content_right,
        text_x: content_x + INDENT,
    };
    let fonts = Fonts {
        text,
        em,
        meta,
        label_em,
        body_m,
        meta_m,
        title: (look.title_face(), look.title_tracking()),
    };
    let clock = Clock {
        wall,
        now_ms: input.now_ms,
        style: input.time_style,
    };
    let mut rows = Vec::new();
    let mut boundaries = Vec::new();
    let mut cy = 0u32;
    for (index, group) in input.groups.iter().enumerate() {
        if index > 0 {
            cy += GAP;
        }
        let collapsed = input.collapsed.iter().any(|app| app == group.app);
        cy = group_rows(
            group,
            collapsed,
            input.fresh,
            cy,
            (&geometry, &fonts, &clock, look),
            &mut rows,
            &mut boundaries,
        );
    }
    if rows.is_empty() {
        let line = plain(
            EMPTY.to_owned(),
            content_x + content_w.saturating_sub(text.measure(None, EMPTY, em)) / 2,
            body_m.centered(0, EMPTY_H),
        );
        let rect = Rect {
            x: content_x,
            y: 0,
            width: content_w,
            height: EMPTY_H,
        };
        rows.push(Row {
            rect,
            kind: RowKind::Empty(line),
            targets: Vec::new(),
        });
        cy = EMPTY_H;
    }
    let content_h = cy;
    let bottom = GAP + border;
    let natural = body_top
        .saturating_add(content_h)
        .saturating_add(bottom)
        .saturating_add(pad.bottom);
    let natural = natural.max(input.min_height.min(if input.max_height == 0 {
        u32::MAX
    } else {
        input.max_height
    }));
    let height = if input.max_height == 0 {
        natural
    } else {
        let floor = body_top + MIN_BODY_H.min(content_h) + bottom + pad.bottom;
        natural.min(input.max_height.max(floor))
    };
    let body = Rect {
        x: pad.left + border,
        y: body_top,
        width: width.saturating_sub(2 * border),
        height: height.saturating_sub(body_top + bottom + pad.bottom),
    };
    let frame = Rect {
        x: pad.left,
        y: pad.top,
        width,
        height: height.saturating_sub(pad.top + pad.bottom),
    };
    Panel {
        width: width + pad.left + pad.right,
        height,
        pad,
        frame,
        radius: input.radius,
        header: Header {
            title,
            count,
            clear,
            switch,
            on: input.dnd.dnd.holds(),
            status,
            bottom: header_bottom,
        },
        header_targets,
        body,
        content_h,
        rows,
        content_x,
        content_w,
        relabel_ms: card::snap_relabel(&boundaries),
    }
}

/// Where a block's parts go across the panel.
struct Geometry {
    block_x: u32,
    block_w: u32,
    content_x: u32,
    content_right: u32,
    /// The text column's left edge (past the tile and its gap).
    text_x: u32,
}

/// The faces and sizes the rows set text in.
struct Fonts<'a> {
    text: &'a Text,
    em: f32,
    meta: f32,
    label_em: f32,
    body_m: Metrics,
    meta_m: Metrics,
    /// The summary's face and tracking ([`Look::title_face`],
    /// [`Look::title_tracking`]), as it draws.
    title: (scootui::text::Face, f32),
}

/// What the times read from.
struct Clock<'a> {
    wall: &'a Wall,
    now_ms: u64,
    style: TimeStyle,
}

/// Lays out one group's block from `cy` into `rows` (its head line, then its
/// entries unless `collapsed`), the times' turnovers into `boundaries`.
/// Returns where the block ends.
#[allow(clippy::type_complexity)] // Grouped arguments, as the card's helpers.
fn group_rows(
    group: &Group<'_>,
    collapsed: bool,
    fresh: &[u64],
    cy: u32,
    (g, f, clock, look): (&Geometry, &Fonts<'_>, &Clock<'_>, &Look),
    rows: &mut Vec<Row>,
    boundaries: &mut Vec<u64>,
) -> u32 {
    let ladder = look.ladder();
    let (surface, fg) = (look.surface, look.theme.foreground);
    let accent = group_accent(group, look);
    let urgent = Accent::on(look.theme.urgent, fg, surface);
    let wash = card::card_wash(look, accent.fill);
    let critical = group
        .entries
        .iter()
        .any(|entry| entry.urgency == Urgency::Critical);
    let (quiet, body_ink) = group_inks(look, wash, g, critical);
    let text_w = g.content_right.saturating_sub(g.text_x);
    let head_y = cy + BLOCK_PAD;
    let tile = Rect {
        x: g.content_x,
        y: head_y,
        width: TILE_PX,
        height: TILE_PX,
    };
    let clear_box = Rect {
        x: (g.content_right + 4).saturating_sub(ICON_BOX),
        y: (head_y + HEAD_H / 2).saturating_sub(ICON_BOX / 2),
        width: ICON_BOX,
        height: ICON_BOX,
    };
    let chevron = Rect {
        x: clear_box.x.saturating_sub(ICON_BOX + 2),
        ..clear_box
    };
    let count_text = group.entries.len().to_string();
    let count_w = f.text.measure(None, &count_text, f.meta);
    let name_room = chevron.x.saturating_sub(g.text_x + 8 + 6 + count_w);
    let name = ellipsize(groups::label(group.app), f.text, f.meta, name_room);
    let name_w = f.text.measure(None, &name, f.meta);
    let head_base = f.meta_m.centered(head_y, HEAD_H);
    let count = plain(count_text, g.text_x + name_w + 6, head_base);
    let name = plain(name, g.text_x, head_base);
    let mut head = Rect {
        x: g.text_x.saturating_sub(FOCUS_INSET),
        y: head_y.saturating_sub(FOCUS_INSET),
        width: text_w + 2 * FOCUS_INSET,
        height: HEAD_H + FOCUS_INSET,
    };
    let peek = collapsed.then(|| {
        let newest = group.entries.first().map_or("", |e| e.summary.as_str());
        let newest = card::one_line(newest);
        let more = group.entries.len().saturating_sub(1);
        let line = if more > 0 {
            format!("{newest} · {more} more")
        } else {
            newest.into_owned()
        };
        let peek = plain(
            ellipsize(&line, f.text, f.em, text_w),
            g.text_x,
            f.body_m.centered(head_y + HEAD_H, PEEK_H),
        );
        head.height += PEEK_H;
        peek
    });
    let head_at = rows.len();
    rows.push(Row {
        rect: head,
        targets: vec![
            (Target::Group(group.app.to_owned()), head),
            (Target::GroupClear(group.app.to_owned()), clear_box),
        ],
        kind: RowKind::Group(Box::new(GroupRow {
            app: group.app.to_owned(),
            block: Rect {
                x: g.block_x,
                y: cy,
                width: g.block_w,
                height: 0,
            },
            tile,
            letter: tile_letter(group.app),
            accent,
            wash,
            name,
            count,
            entries: group.entries.len(),
            quiet,
            body: body_ink,
            chevron,
            clear: clear_box,
            collapsed,
            peek,
        })),
    });
    let mut ey = head.y + head.height;
    if !collapsed {
        let primary = (
            surface.mix(accent.fill, ladder.selected.alpha),
            surface.mix(
                accent.fill,
                ladder.selected.alpha.saturating_add(ladder.hover.alpha),
            ),
        );
        for entry in &group.entries {
            let unread = !entry.seen || fresh.contains(&entry.key);
            let row = entry_row(
                entry,
                unread,
                ey,
                (g, f, clock),
                (accent, urgent, primary, quiet, body_ink),
                boundaries,
            );
            ey += row.rect.height;
            rows.push(row);
        }
    }
    // The block ends a pad below its last text (the entries' own pad
    // counts toward it) and never above the tile's own pad.
    let end = (ey + BLOCK_PAD - ENTRY_PAD_Y).max(head_y + TILE_PX + BLOCK_PAD);
    if let Some(Row {
        kind: RowKind::Group(group),
        ..
    }) = rows.get_mut(head_at)
    {
        group.block.height = end - cy;
    }
    end
}

/// One entry's row at `ey` (content coordinates).
#[allow(clippy::type_complexity)] // Grouped arguments, as the card's helpers.
fn entry_row(
    entry: &HistoryEntry,
    unread: bool,
    ey: u32,
    (g, f, clock): (&Geometry, &Fonts<'_>, &Clock<'_>),
    (accent, urgent, primary, quiet, body_ink): (Accent, Accent, (Color, Color), Color, Color),
    boundaries: &mut Vec<u64>,
) -> Row {
    let x = g.text_x;
    let right = g.content_right;
    let w = right.saturating_sub(x);
    let critical = entry.urgency == Urgency::Critical;
    let top = ey + ENTRY_PAD_Y;
    let line_base = f.body_m.line_baseline();
    // The summary never runs under the dismiss button, shown or not, so
    // nothing reflows under the pointer.
    let summary_room = w.saturating_sub(ICON_BOX);
    let summary_text = ellipsize_title(
        &card::one_line(&entry.summary),
        f.text,
        f.em,
        f.title,
        summary_room,
    );
    let summary = card_line(
        &summary_text,
        x,
        i64::from(top) + i64::from(line_base),
        true,
    );
    let dismiss = Rect {
        x: (right + 4).saturating_sub(ICON_BOX),
        y: (top + f.body_m.line_h / 2).saturating_sub(ICON_BOX / 2),
        width: ICON_BOX,
        height: ICON_BOX,
    };
    let mut y = top + f.body_m.line_h;
    let spans = [crate::markup::Span {
        text: entry.body.clone(),
        bold: false,
        italic: false,
        underline: false,
    }];
    let body = if entry.body.is_empty() {
        Vec::new()
    } else {
        card::wrap_spans(
            &spans,
            f.text,
            f.em,
            w,
            BODY_LINES,
            x,
            y,
            line_base,
            f.body_m.line_h,
            0.0,
            scootui::text::Face::BOLD,
        )
    };
    y += body.len() as u32 * f.body_m.line_h;
    let progress = entry.value.map(|value| {
        y += PROGRESS_ABOVE;
        let bar = Rect {
            x,
            y,
            width: w,
            height: PROGRESS_H,
        };
        y += PROGRESS_H;
        (bar, value.min(100))
    });
    let mut buttons = Vec::new();
    let mut targets = Vec::new();
    if entry.open {
        let shown: Vec<_> = entry
            .actions
            .iter()
            .filter(|pair| pair.key != "default")
            .take(MAX_BUTTONS)
            .collect();
        if !shown.is_empty() {
            y += BUTTON_ABOVE;
            let mut bx = x;
            for pair in shown {
                if bx >= right {
                    break;
                }
                let natural = f.text.measure(None, &pair.label, f.label_em) + 2 * BUTTON_PAD_X;
                let bw = natural.min(right.saturating_sub(bx)).max(1);
                let rect = Rect {
                    x: bx,
                    y,
                    width: bw,
                    height: BUTTON_H,
                };
                buttons.push(Button {
                    key: pair.key.clone(),
                    rect,
                    label: ellipsize(
                        &pair.label,
                        f.text,
                        f.label_em,
                        bw.saturating_sub(2 * BUTTON_PAD_X).max(1),
                    ),
                });
                targets.push((Target::Action(entry.key, pair.key.clone()), rect));
                bx = bx.saturating_add(bw + BUTTON_GAP);
            }
            y += BUTTON_H;
        }
    }
    y += META_ABOVE;
    let meta_h = f.meta_m.line_h.max(if critical { BADGE_PX } else { 0 });
    let meta_base = f.meta_m.centered(y, meta_h);
    let mut meta_x = x;
    let badge = critical.then(|| {
        let badge = Rect {
            x: meta_x,
            y: y + (meta_h - BADGE_PX) / 2,
            width: BADGE_PX,
            height: BADGE_PX,
        };
        meta_x += BADGE_PX + MARK_GAP;
        badge
    });
    let dot = (unread && !critical).then(|| {
        let dot = Rect {
            x: meta_x,
            y: y + (meta_h - DOT_PX) / 2,
            width: DOT_PX,
            height: DOT_PX,
        };
        meta_x += DOT_PX + MARK_GAP;
        dot
    });
    let (label, next) = match clock.style {
        TimeStyle::Relative => clock.wall.relative(entry.created_ms, clock.now_ms),
        TimeStyle::Absolute => (clock.wall.label(entry.created_ms, clock.now_ms), None),
    };
    if let Some(next) = next {
        boundaries.push(next);
    }
    let meta_room = right.saturating_sub(meta_x);
    let time = plain(
        ellipsize(&label, f.text, f.meta, meta_room),
        meta_x,
        meta_base,
    );
    let arrow = if f.text.has_glyph('\u{2192}') {
        '\u{2192}'
    } else if f.text.has_glyph('\u{203a}') {
        '\u{203a}'
    } else {
        '>'
    };
    // The daemon's own card has no window to go to: the pointer leaves
    // its meta line as it is.
    let go = if crate::refused::is_own(&entry.app_name) {
        time.clone()
    } else {
        plain(
            ellipsize(
                &format!("Go to {} {arrow}", groups::label(&entry.app_name)),
                f.text,
                f.meta,
                meta_room,
            ),
            meta_x,
            meta_base,
        )
    };
    y += meta_h;
    let rect = Rect {
        x: x.saturating_sub(FOCUS_INSET),
        y: ey,
        width: w + 2 * FOCUS_INSET,
        height: y + ENTRY_PAD_Y - ey,
    };
    targets.insert(0, (Target::Entry(entry.key), rect));
    targets.push((Target::Dismiss(entry.key), dismiss));
    Row {
        rect,
        kind: RowKind::Entry(Box::new(EntryRow {
            key: entry.key,
            open: entry.open,
            critical,
            accent,
            urgent,
            summary,
            body,
            progress,
            buttons,
            primary,
            time,
            go,
            dot,
            badge,
            dismiss,
            quiet,
            body_ink,
        })),
        targets,
    }
}

/// A one-run line, bold or not.
fn card_line(text: &str, x: u32, baseline: i64, bold: bool) -> Line {
    let mut line = plain(text.to_owned(), x, baseline);
    if let Some(run) = line.runs.first_mut() {
        run.bold = bold;
    }
    line
}

/// [`ellipsize`] measured as the summary draws: in `face`, every character
/// stepped `tracking` extra (the cards' summary measures so too).
fn ellipsize_title(
    full: &str,
    text: &Text,
    em: f32,
    (face, tracking): (scootui::text::Face, f32),
    available: u32,
) -> String {
    let width =
        text.measure_face(None, full, em, face) as f32 + Text::tracking_extra(full, tracking);
    if width.round() <= available as f32 {
        return full.to_owned();
    }
    // The "…" is stepped too; a negative tracking never widens the room.
    let ellipsis = text.measure_face(None, "…", em, face) + tracking.max(0.0).ceil() as u32;
    if ellipsis > available {
        return String::new();
    }
    let budget = available - ellipsis;
    let mut pen = 0.0f32;
    let mut len = 0usize;
    for c in full.chars() {
        pen += text.advance_face(c, em, face) + tracking;
        if pen.round() > budget as f32 {
            break;
        }
        len += c.len_utf8();
    }
    format!("{}…", &full[..len])
}

/// Every fill a group's text can sit on: the block over either stop of
/// the panel's fill, bare and under the wash where the text column starts
/// (the wash is strongest there of anywhere text sits), each plain,
/// hovered and focused, and, when the group holds a critical entry, each
/// again under the urgent tint.
pub fn group_bases(
    look: &Look,
    wash: Option<Color>,
    text_at: u32,
    width: u32,
    critical: bool,
) -> Vec<Color> {
    let ladder = look.ladder();
    let fg = look.theme.foreground;
    let (top, bottom) = look.fill_stops();
    let alpha = scootui::surface::wash_at(text_at, width);
    let mut bases = Vec::with_capacity(24);
    for fill in [top, bottom] {
        let block = fill.mix(fg, block_alpha(look));
        let washed = wash.map_or(block, |wash| block.mix(wash, alpha));
        for base in [block, washed] {
            for step in [None, Some(ladder.hover.alpha), Some(ladder.selected.alpha)] {
                let under = step.map_or(base, |alpha| base.mix(fg, alpha));
                bases.push(under);
                if critical {
                    bases.push(under.mix(look.theme.urgent, URGENT_TINT));
                }
            }
        }
    }
    bases
}

/// The ink a quiet line reads in on `bases`: `dim`, else the body ink, else
/// the foreground, the first at 4.5:1 on all of them.
pub fn quiet_ink(look: &Look, bases: &[Color]) -> Color {
    let reads = |ink: Color| bases.iter().all(|base| ink.contrast_ratio(*base) >= 4.5);
    [look.theme.dim, look.body_ink()]
        .into_iter()
        .find(|ink| reads(*ink))
        .unwrap_or(look.theme.foreground)
}

/// A group's quiet and body inks over its block (see [`group_bases`]).
fn group_inks(look: &Look, wash: Option<Color>, g: &Geometry, critical: bool) -> (Color, Color) {
    let at = g.text_x.saturating_sub(g.block_x);
    let bases = group_bases(look, wash, at, g.block_w, critical);
    let quiet = quiet_ink(look, &bases);
    let body = if bases
        .iter()
        .all(|base| look.body_ink().contrast_ratio(*base) >= 4.5)
    {
        look.body_ink()
    } else {
        look.theme.foreground
    };
    (quiet, body)
}

/// A group's accent: the app's own color (`card.app-accent`, keyed as its
/// cards are), else the look's `accent`, each with the letter's ink.
fn group_accent(group: &Group<'_>, look: &Look) -> Accent {
    let (surface, fg) = (look.surface, look.theme.foreground);
    // The newest entry that names its desktop entry keys the color, as
    // its card's did; else the app name the group shares.
    let desktop_entry = group
        .entries
        .iter()
        .map(|entry| entry.desktop_entry.as_str())
        .find(|desktop| !desktop.trim().is_empty())
        .unwrap_or("");
    let app = card::identity(desktop_entry, group.app);
    look.app_accent
        .then(|| scootui::app_color::app_accent(app, surface, fg))
        .flatten()
        .unwrap_or_else(|| Accent::on(look.theme.accent, fg, surface))
}

/// The status line: what holds notifications, and until when.
fn status_text(
    dnd: Status,
    schedule: Option<Schedule>,
    wall: &Wall,
    now_ms: u64,
) -> Option<String> {
    let at = |secs: i64| {
        wall.label(
            u64::try_from(secs).unwrap_or(0).saturating_mul(1000),
            now_ms,
        )
    };
    let window = |s: Schedule| {
        format!(
            "{}–{}",
            String::from_utf8_lossy(&hhmm(s.from_minutes())),
            String::from_utf8_lossy(&hhmm(s.to_minutes()))
        )
    };
    match (dnd.dnd.holds(), dnd.source, dnd.until) {
        (true, Source::Schedule, Some(until)) => Some(format!("Quiet hours until {}", at(until))),
        (true, _, Some(until)) => Some(format!("Do not disturb until {}", at(until))),
        (true, _, None) => Some(String::from("Do not disturb is on")),
        (false, _, _) => schedule.map(|s| format!("Quiet hours {}", window(s))),
    }
}

/// The close glyph's side, as the cards draw it.
pub const GLYPH_PX: u32 = CLOSE_GLYPH;

#[cfg(test)]
mod tests;
