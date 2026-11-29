//! The notification center's geometry: groups to rectangles, text to lines.
//!
//! Pure over its inputs (the grouped history, the collapsed groups, the
//! do-not-disturb status, the look, the wall clock's zone): no Wayland, no
//! clock read. Runs when the content changes (the ring's revision, a
//! collapse, the mode, a re-theme, a new size) and never per frame: the
//! repaint replays the stored lines and the scroll offset moves them.
//!
//! The panel, top to bottom (logical pixels at the look's 13 px text), the
//! card's anatomy reused: its ring and fill, the app tile, its hairline and
//! its quiet buttons:
//!
//! ```text
//! ring ┬ pad 16
//!      ├ title row 28: Notifications  3 new ··· [Clear all] [switch 34×20]
//!      ├ status 4 + 18 (do-not-disturb or quiet hours, meta size)
//!      ├ 8, rule 1, 6
//!      ├ body (scrolls past the output's room):
//!      │   group 28: [tile 20] 8 [app] 6 [n] ··· [⌄ 22][× 22]
//!      │     collapsed: its newest summary, 22
//!      │     entry: 6 | [dot] summary ··· 07:42 | body ≤ 2 lines | 6 buttons 24 | 6
//!      │   6, hairline, 6 between groups
//!      └ pad 16
//! ```
//!
//! Entries hang under the app name (the tile and its gap). The focused
//! row's fill reaches [`FOCUS_INSET`] past the content either side.

use scootui::color::Color;
use scootui::paint::Pad;
use scootui::text::Text;

use super::groups::{self, Group};
use super::nav::Target;
use crate::look::Look;
use crate::model::dnd::{Source, Status};
use crate::model::history::HistoryEntry;
use crate::model::schedule::{Schedule, hhmm};
use crate::view::clock::Wall;
use crate::view::layout::{
    self as card, Button, CLOSE_GLYPH, Line, Metrics, Rect, ellipsize, plain, tile_letter,
};
use scootui::app_color::Accent;

/// The content pad inside the ring: the shared floating-surface pad, as
/// the cards'.
pub const PAD: u32 = scootui::surface::PAD;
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
/// Around the rule under the title.
pub const RULE_ABOVE: u32 = 8;
pub const RULE_BELOW: u32 = 6;
/// A group's header row.
pub const GROUP_H: u32 = 28;
/// A collapsed group's peek line.
pub const PEEK_H: u32 = 22;
/// A group header's buttons (the chevron, the clear), on a side.
pub const ICON_BOX: u32 = 22;
/// Between groups, either side of their hairline.
pub const GROUP_GAP: u32 = 6;
/// How far entries hang in: the tile and its gap.
pub const INDENT: u32 = TILE_PX + 8;
/// A group's app tile, in logical pixels on a side (the center keeps the
/// header-row tile until its own wash redesign).
pub const TILE_PX: u32 = 20;
/// The group tile's corner radius, in logical pixels.
pub const TILE_RADIUS: u32 = 6;
/// An entry's pad above and below.
pub const ENTRY_PAD_Y: u32 = 6;
/// Body lines per entry.
pub const BODY_LINES: usize = 2;
/// The unread dot, on a side.
pub const DOT_PX: u32 = 6;
/// Action buttons: above, height, label pad, gap, at most this many.
pub const BUTTON_ABOVE: u32 = 6;
pub const BUTTON_H: u32 = 24;
pub const BUTTON_PAD_X: u32 = 10;
pub const BUTTON_GAP: u32 = 6;
pub const MAX_BUTTONS: usize = 3;
/// The focused row's fill past the content either side, and its radius.
pub const FOCUS_INSET: u32 = scootui::surface::ROW_INSET;
pub const FOCUS_RADIUS: u32 = scootui::surface::ROW_RADIUS;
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
    /// The shadow's room around the panel.
    pub pad: Pad,
    /// CLOCK_REALTIME ms now: which arrival times show as a date.
    pub now_ms: u64,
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
    /// The rule under the title.
    pub rule: Rect,
}

/// One group header.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupRow {
    pub app: String,
    pub tile: Rect,
    pub letter: char,
    pub accent: Accent,
    /// The app's color washed across the header row's left, as across a
    /// card ([`scootui::surface::WASH_ALPHA`]); none with app accents off.
    pub wash: Option<Color>,
    pub name: Line,
    pub count: Line,
    /// The count's ink: `dim`, else the body ink, else the foreground,
    /// the first that reads at 4.5:1 under the wash where the count sits
    /// (on the plain row and under its hover and focus fills).
    pub count_ink: Color,
    pub chevron: Rect,
    pub clear: Rect,
    pub collapsed: bool,
    /// A collapsed group's newest summary.
    pub peek: Option<Line>,
    /// The peek's ink: [`header_ink`] with no wash (the wash stops at the
    /// header row), so it reads on the plain, hovered and focused row.
    pub peek_ink: Color,
    /// The hairline above the group (none on the first).
    pub rule: Option<Rect>,
}

/// One entry.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryRow {
    pub key: u64,
    pub open: bool,
    /// The unread dot, in the group's accent.
    pub dot: Option<Rect>,
    pub accent: Accent,
    pub summary: Line,
    pub time: Line,
    pub body: Vec<Line>,
    pub buttons: Vec<Button>,
    /// The first button's fill, and hovered.
    pub primary: (Color, Color),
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
    /// The content's left and right edges (the focus fill and the rules
    /// reach from these).
    pub content_x: u32,
    pub content_w: u32,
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
    /// its buttons is the row's own target.
    pub fn hit(&self, x: i64, y: i64, scroll: u32) -> Option<Target> {
        let inside = |rect: Rect, x: i64, y: i64| {
            x >= i64::from(rect.x)
                && y >= i64::from(rect.y)
                && x < i64::from(rect.x) + i64::from(rect.width)
                && y < i64::from(rect.y) + i64::from(rect.height)
        };
        if let Some((target, _)) = self.header_targets.iter().find(|(_, r)| inside(*r, x, y)) {
            return Some(target.clone());
        }
        if !inside(self.body, x, y) {
            return None;
        }
        let cy = y - i64::from(self.body.y) + i64::from(scroll);
        let row = self.rows.iter().find(|row| {
            let wide = Rect {
                x: self.content_x.saturating_sub(FOCUS_INSET),
                width: self.content_w + 2 * FOCUS_INSET,
                ..row.rect
            };
            inside(wide, x, cy)
        })?;
        row.targets
            .iter()
            .skip(1)
            .find(|(_, r)| inside(*r, x, cy))
            .or(row.targets.first())
            .map(|(target, _)| target.clone())
    }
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
    let width = input
        .width
        .max(2 * (PAD + input.border) + 2 * ICON_BOX + INDENT);
    let content_x = pad.left + input.border + PAD;
    let content_w = width.saturating_sub(2 * (input.border + PAD));
    let content_right = content_x + content_w;
    let ladder = look.ladder();
    let (surface, fg) = (look.surface, look.theme.foreground);

    // The title row.
    let top = pad.top + input.border + PAD;
    let baseline = body_m.centered(top, TITLE_H);
    let title_w = text.measure_face(None, TITLE, em, scootui::text::Face::Bold);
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
    y += RULE_ABOVE;
    let rule = Rect {
        x: content_x,
        y,
        width: content_w,
        height: 1,
    };
    y += 1 + RULE_BELOW;
    let body_top = y;
    let mut header_targets = Vec::with_capacity(2);
    if let Some((rect, _)) = &clear {
        header_targets.push((Target::ClearAll, *rect));
    }
    header_targets.push((Target::Dnd, switch));

    // The body, in content coordinates.
    let mut rows = Vec::new();
    let mut cy = 0u32;
    for (index, group) in input.groups.iter().enumerate() {
        let collapsed = input.collapsed.iter().any(|app| app == group.app);
        let rule = (index > 0).then(|| {
            cy += GROUP_GAP;
            let rule = Rect {
                x: content_x,
                y: cy,
                width: content_w,
                height: 1,
            };
            cy += 1 + GROUP_GAP;
            rule
        });
        let accent = group_accent(group, look);
        let tile = Rect {
            x: content_x,
            y: cy + (GROUP_H - TILE_PX) / 2,
            width: TILE_PX,
            height: TILE_PX,
        };
        let clear_box = Rect {
            x: (content_right + 4).saturating_sub(ICON_BOX),
            y: cy + (GROUP_H - ICON_BOX) / 2,
            width: ICON_BOX,
            height: ICON_BOX,
        };
        let chevron = Rect {
            x: clear_box.x.saturating_sub(ICON_BOX + 2),
            ..clear_box
        };
        let name_x = content_x + INDENT;
        let count_text = group.entries.len().to_string();
        let count_w = text.measure(None, &count_text, meta);
        let name_room = chevron.x.saturating_sub(name_x + 8 + 6 + count_w);
        let name = ellipsize(groups::label(group.app), text, meta, name_room);
        let name_w = text.measure(None, &name, meta);
        let gbase = meta_m.centered(cy, GROUP_H);
        let count_x = name_x + name_w + 6;
        let wash = look.app_accent.then_some(accent.fill);
        let wash_w = content_w + 2 * FOCUS_INSET;
        let count_ink = header_ink(
            look,
            wash,
            scootui::surface::wash_at(count_x.saturating_sub(content_x) + FOCUS_INSET, wash_w),
        );
        let count = plain(count_text, count_x, gbase);
        let name = plain(name, name_x, gbase);
        let mut height = GROUP_H;
        let peek = collapsed.then(|| {
            let newest = group.entries.first().map_or("", |e| e.summary.as_str());
            let more = group.entries.len().saturating_sub(1);
            let line = if more > 0 {
                format!("{newest} · {more} more")
            } else {
                newest.to_owned()
            };
            let room = content_right.saturating_sub(name_x);
            let peek = plain(
                ellipsize(&line, text, em, room),
                name_x,
                body_m.centered(cy + GROUP_H, PEEK_H),
            );
            height += PEEK_H;
            peek
        });
        let rect = Rect {
            x: content_x,
            y: cy,
            width: content_w,
            height,
        };
        rows.push(Row {
            rect,
            targets: vec![
                (Target::Group(group.app.to_owned()), rect),
                (Target::GroupClear(group.app.to_owned()), clear_box),
            ],
            kind: RowKind::Group(Box::new(GroupRow {
                app: group.app.to_owned(),
                tile,
                letter: tile_letter(group.app),
                accent,
                wash,
                name,
                count,
                count_ink,
                chevron,
                clear: clear_box,
                collapsed,
                peek,
                peek_ink: header_ink(look, None, 0),
                rule,
            })),
        });
        cy += height;
        if collapsed {
            continue;
        }
        let primary = (
            surface.mix(accent.fill, ladder.selected.alpha),
            surface.mix(
                accent.fill,
                ladder.selected.alpha.saturating_add(ladder.hover.alpha),
            ),
        );
        for entry in &group.entries {
            let unread = !entry.seen || input.fresh.contains(&entry.key);
            let row = entry_row(
                entry,
                unread,
                (cy, content_x, content_w),
                (text, em, meta, label_em),
                (body_m, meta_m),
                (wall, input.now_ms),
                (accent, primary),
            );
            cy += row.rect.height;
            rows.push(row);
        }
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
    let bottom = PAD + input.border;
    let natural = body_top
        .saturating_add(content_h)
        .saturating_add(bottom)
        .saturating_add(pad.bottom);
    let height = if input.max_height == 0 {
        natural
    } else {
        let floor = body_top + MIN_BODY_H.min(content_h) + bottom + pad.bottom;
        natural.min(input.max_height.max(floor))
    };
    let body = Rect {
        x: content_x,
        y: body_top,
        width: content_w,
        height: height.saturating_sub(body_top + bottom + pad.bottom),
    };
    let frame = Rect {
        x: pad.left,
        y: pad.top,
        width,
        height: height.saturating_sub(pad.top + pad.bottom),
    };
    let _ = fg;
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
            rule,
        },
        header_targets,
        body,
        content_h,
        rows,
        content_x,
        content_w,
    }
}

/// One entry's row at `cy` (content coordinates).
#[allow(clippy::type_complexity)] // Grouped arguments, as the card's helpers.
fn entry_row(
    entry: &HistoryEntry,
    unread: bool,
    (cy, content_x, content_w): (u32, u32, u32),
    (text, em, meta, label_em): (&Text, f32, f32, f32),
    (body_m, meta_m): (Metrics, Metrics),
    (wall, now_ms): (&Wall, u64),
    (accent, primary): (Accent, (Color, Color)),
) -> Row {
    let x = content_x + INDENT;
    let right = content_x + content_w;
    let w = right.saturating_sub(x);
    let top = cy + ENTRY_PAD_Y;
    let time_text = wall.label(entry.created_ms, now_ms);
    let time_w = text.measure(None, &time_text, meta);
    let line_base = body_m.line_baseline();
    let time = plain(
        time_text,
        right.saturating_sub(time_w),
        i64::from(top) + i64::from(line_base),
    );
    let room = w.saturating_sub(time_w + 8);
    let summary_text = ellipsize_bold(&entry.summary, text, em, room);
    let summary = card_line(
        &summary_text,
        x,
        i64::from(top) + i64::from(line_base),
        true,
    );
    let dot = unread.then(|| Rect {
        x: content_x + (TILE_PX - DOT_PX) / 2,
        y: top + body_m.line_h / 2 - DOT_PX / 2,
        width: DOT_PX,
        height: DOT_PX,
    });
    let mut y = top + body_m.line_h;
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
            text,
            em,
            w,
            BODY_LINES,
            x,
            y,
            line_base,
            body_m.line_h,
            0.0,
            scootui::text::Face::Bold,
        )
    };
    y += body.len() as u32 * body_m.line_h;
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
                let natural = text.measure(None, &pair.label, label_em) + 2 * BUTTON_PAD_X;
                let bw = natural.min(right.saturating_sub(bx)).max(1);
                if bx >= right {
                    break;
                }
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
                        text,
                        label_em,
                        bw.saturating_sub(2 * BUTTON_PAD_X).max(1),
                    ),
                });
                targets.push((Target::Action(entry.key, pair.key.clone()), rect));
                bx = bx.saturating_add(bw + BUTTON_GAP);
            }
            y += BUTTON_H;
        }
    }
    let _ = meta_m;
    let rect = Rect {
        x: content_x,
        y: cy,
        width: content_w,
        height: y + ENTRY_PAD_Y - cy,
    };
    targets.insert(0, (Target::Entry(entry.key), rect));
    Row {
        rect,
        kind: RowKind::Entry(Box::new(EntryRow {
            key: entry.key,
            open: entry.open,
            dot,
            accent,
            summary,
            time,
            body,
            buttons,
            primary,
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

/// [`ellipsize`] measured in the bold face (the summary draws bold).
fn ellipsize_bold(full: &str, text: &Text, em: f32, available: u32) -> String {
    use scootui::text::Face;
    if text.measure_face(None, full, em, Face::Bold) <= available {
        return full.to_owned();
    }
    let ellipsis = text.measure_face(None, "…", em, Face::Bold);
    if ellipsis > available {
        return String::new();
    }
    let budget = available - ellipsis;
    let mut pen = 0.0f32;
    let mut len = 0usize;
    for c in full.chars() {
        pen += text.advance_face(c, em, Face::Bold);
        if pen.round() > budget as f32 {
            break;
        }
        len += c.len_utf8();
    }
    format!("{}…", &full[..len])
}

/// A group header's quiet ink under `wash` at `alpha`: `dim`, else the
/// body ink, else the foreground, the first that reads at 4.5:1 on the
/// plain row and under its hover and focus fills. Resolved at layout.
pub fn header_ink(look: &Look, wash: Option<Color>, alpha: u8) -> Color {
    let ladder = look.ladder();
    let bases = [
        look.surface,
        look.over_surface(ladder.hover),
        look.over_surface(ladder.selected),
    ];
    let reads = |ink: Color| {
        bases.iter().all(|base| {
            let under = wash.map_or(*base, |wash| base.mix(wash, alpha));
            ink.contrast_ratio(under) >= 4.5
        })
    };
    [look.theme.dim, look.body_ink()]
        .into_iter()
        .find(|ink| reads(*ink))
        .unwrap_or(look.theme.foreground)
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
