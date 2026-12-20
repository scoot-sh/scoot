//! Where everything goes on one output: pure geometry over the output's
//! logical size, its scale and the text side, straight from the visual
//! spec (`https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234`, "Coordinates"). Restyling the screen is
//! a change here plus its tests, not in the drawing or Wayland code.
//!
//! Two layouts. **Editorial** (the default): one text column on the text
//! side's edge, from the date kicker over a large clock down to the user
//! row, the field and the message row. **Hero** (the fallback when the
//! output is narrower than 1.25:1 or the text side is `center`): the
//! clock and date centered in the upper part, the user stack (avatar,
//! name, field, message) centered under it.
//!
//! Every number is the spec's, in logical pixels, then multiplied by the
//! scale into device pixels. Every value saturates: a zero-sized or absurd
//! output gives empty boxes, never a panic or an overflow.
//!
//! Two regions change after the first frame and are repainted on their
//! own: the **clock** (kicker or date plus the time) and, on the output
//! that holds the keyboard, the **card** (avatar, name, field, message row
//! and the field's ring glow).

use crate::entry::{FieldGeometry, RowShare};
use crate::surface::auth;
use crate::surface::auth::{GLOW_CENTER_PCT, GLOW_RADIUS_PCT};

#[cfg(test)]
mod tests;

/// An axis-aligned box in device pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn right(self) -> u32 {
        self.x.saturating_add(self.w)
    }

    pub fn bottom(self) -> u32 {
        self.y.saturating_add(self.h)
    }

    pub fn is_empty(self) -> bool {
        self.w == 0 || self.h == 0
    }

    /// The smallest box holding both (an empty box adds nothing).
    pub fn union(self, other: Rect) -> Rect {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Rect {
            x,
            y,
            w: right - x,
            h: bottom - y,
        }
    }

    /// This box cut to a `width` x `height` surface.
    pub fn clip(self, width: u32, height: u32) -> Rect {
        let x = self.x.min(width);
        let y = self.y.min(height);
        Rect {
            x,
            y,
            w: self.right().min(width) - x,
            h: self.bottom().min(height) - y,
        }
    }

    /// This box grown by `by` on every side (saturating at 0).
    pub fn grow(self, by: u32) -> Rect {
        Rect {
            x: self.x.saturating_sub(by),
            y: self.y.saturating_sub(by),
            w: self.w.saturating_add(by.saturating_mul(2)),
            h: self.h.saturating_add(by.saturating_mul(2)),
        }
    }

    /// This box seen from `origin`: moved up and left by it (saturating
    /// at 0), as a surface placed at `origin` sees it.
    pub fn relative_to(self, origin: Rect) -> Rect {
        Rect {
            x: self.x.saturating_sub(origin.x),
            y: self.y.saturating_sub(origin.y),
            ..self
        }
    }

    /// The smallest box holding this one whose edges are all multiples
    /// of `scale`, cut to a `width` x `height` surface: a box a subsurface
    /// at that buffer scale can cover exactly (its position and size are
    /// whole logical px).
    pub fn align_out(self, scale: u32, width: u32, height: u32) -> Rect {
        let scale = scale.max(1);
        let rect = self.clip(width, height);
        if rect.is_empty() {
            return Rect::default();
        }
        let x = rect.x / scale * scale;
        let y = rect.y / scale * scale;
        let right = rect.right().div_ceil(scale).saturating_mul(scale);
        let bottom = rect.bottom().div_ceil(scale).saturating_mul(scale);
        Rect {
            x,
            y,
            w: right - x,
            h: bottom - y,
        }
        .clip(width, height)
    }
}

/// Which side the text column sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Left,
    Right,
    /// Hero.
    Center,
}

/// How a line's text sits in its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    End,
    Center,
}

/// One line of text: its box, its size and its alignment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Line {
    pub rect: Rect,
    pub em: f32,
    pub align: Align,
}

/// The user stack on the keyboard's output.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Card {
    /// Everything below, with the field's reach (ring, shadow, lift and
    /// shake, from the auth kit's `FieldGeometry::state_damage`) and the
    /// message row's: the region a keystroke repaints.
    pub rect: Rect,
    /// The avatar disc's box (a circle).
    pub avatar: Rect,
    pub name: Line,
    /// The field's capsule, at rest (the kit's painter lifts it when
    /// active).
    pub field: Rect,
    /// The output is shorter than 900 logical px: the compact field.
    pub compact: bool,
    /// The message row under the field: as wide as the field, from the
    /// row's top, room for every line the kit can put there.
    pub message: Line,
    /// One device pixel at this scale, at least 1 (hairlines).
    pub px: u32,
}

/// The whole screen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Layout {
    pub width: u32,
    pub height: u32,
    /// Editorial (`Left`/`Right`) or hero (`Center`).
    pub side: Side,
    /// The clock's region (kicker or date, and the time).
    pub clock: Rect,
    pub time: Line,
    /// The date: the small capitals kicker above the time (editorial), or
    /// the date line under it (hero).
    pub date: Line,
    /// Whether `date` is the kicker (capitals, tracked).
    pub kicker: bool,
    /// The text's bounding box: what the scrim solver reads under.
    pub column: Rect,
    /// The time's ink width in device px: the lab's estimate until
    /// [`Layout::fit_clock`] gives the loaded face's own. The glow is
    /// sized from it.
    pub clock_ink: u32,
    pub card: Option<Card>,
}

/// The accent's bloom behind the clock, in device px.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glow {
    pub x: u32,
    pub y: u32,
    pub radius: u32,
}

impl Layout {
    /// Widen the clock's box to `ink` device px, the time's measured width
    /// in the face actually loaded (the layout's own estimate is the lab's
    /// 0.62 em a digit, which a wider `--font` exceeds), growing away from
    /// the text side's edge and staying on screen. The clock region and
    /// the solver column follow, so the repaint restores everything the
    /// time can draw.
    pub fn fit_clock(&mut self, ink: u32) {
        self.clock_ink = ink;
        let time = &mut self.time.rect;
        if ink <= time.w {
            return;
        }
        let grow = ink - time.w;
        match self.time.align {
            Align::Start => time.w = ink,
            Align::End => {
                time.x = time.x.saturating_sub(grow);
                time.w = ink;
            }
            Align::Center => {
                time.x = time.x.saturating_sub(grow / 2);
                time.w = ink;
            }
        }
        *time = time.clip(self.width, self.height);
        self.clock = self.clock.union(*time).clip(self.width, self.height);
        self.column = self.column.union(*time).clip(self.width, self.height);
    }

    /// The part of the time's line its ink covers: [`Layout::clock_ink`]
    /// wide (at most the line), placed by the line's alignment, on the
    /// output.
    pub fn time_ink(&self) -> Rect {
        let time = self.time.rect.clip(self.width, self.height);
        let ink = self.clock_ink.min(time.w);
        let x = match self.time.align {
            Align::Start => time.x,
            Align::End => time.right() - ink,
            Align::Center => time.x + (time.w - ink) / 2,
        };
        Rect { x, w: ink, ..time }
    }

    /// The text and everything the card can say under its field (its
    /// message row's region, as many lines as its painter repaints), cut
    /// to the output: what a control laid over the screen keeps off.
    pub fn text_extent(&self) -> Rect {
        self.card
            .map_or(self.column, |card| self.column.union(card.message.rect))
            .clip(self.width, self.height)
    }

    /// The glow behind the clock (the auth kit's tokens): centered on the
    /// time's ink, [`GLOW_CENTER_PCT`] of the way down its line, with a
    /// radius of [`GLOW_RADIUS_PCT`] of the ink's width. `None` with no
    /// time line or no ink.
    pub fn glow(&self) -> Option<Glow> {
        let ink = self.time_ink();
        if ink.is_empty() {
            return None;
        }
        let pct = |v: u32, pct: u32| (u64::from(v) * u64::from(pct) + 50) / 100;
        let x = ink.x.saturating_add(ink.w / 2);
        let y = ink.y.saturating_add(pct(ink.h, GLOW_CENTER_PCT) as u32);
        let radius = u32::try_from(pct(self.clock_ink, GLOW_RADIUS_PCT)).unwrap_or(u32::MAX);
        Some(Glow { x, y, radius })
    }

    /// How far the message row's two lines reach past the output's foot at
    /// scale `s`, and how far everything can move up.
    fn overflow(&self, s: f32) -> (u32, u32) {
        let margin = dev(FIT_MARGIN, s);
        let Some(card) = self.card else {
            return (0, 0);
        };
        let foot = card
            .message
            .rect
            .y
            .saturating_add(dev(MESSAGE_LINE * MESSAGE_ROWS, s))
            .saturating_add(margin);
        (
            foot.saturating_sub(self.height),
            self.clock.y.saturating_sub(margin),
        )
    }

    /// The regions cut to the output.
    fn on_screen(mut self) -> Layout {
        self.clock = self.clock.clip(self.width, self.height);
        self.column = self.column.clip(self.width, self.height);
        if let Some(card) = self.card.as_mut() {
            card.rect = card.rect.clip(self.width, self.height);
        }
        self
    }

    /// Everything `by` px higher.
    fn raise(&mut self, by: u32) {
        let boxes = [
            &mut self.time.rect,
            &mut self.date.rect,
            &mut self.clock,
            &mut self.column,
        ];
        let card = self.card.as_mut().map(|card| {
            [
                &mut card.avatar,
                &mut card.name.rect,
                &mut card.field,
                &mut card.message.rect,
                &mut card.rect,
            ]
        });
        for rect in boxes.into_iter().chain(card.into_iter().flatten()) {
            rect.y = rect.y.saturating_sub(by);
        }
    }

    /// This layout for a card that names nobody: no avatar, and the name's
    /// line over the avatar's place too.
    pub fn without_avatar(mut self) -> Layout {
        if let Some(card) = self.card.as_mut() {
            if self.side != Side::Center {
                let name = card.name.rect;
                let line = name.union(card.avatar);
                card.name.rect = Rect {
                    x: line.x,
                    w: line.w,
                    ..name
                };
            }
            card.avatar = Rect::default();
        }
        self
    }

    /// A [`fitted`] layout at scale `s` with a label above its field: the
    /// avatar and the name a little higher, to leave it room.
    pub fn with_label(mut self, s: f32) -> Layout {
        if let Some(card) = self.card.as_mut() {
            // Within the card's own region: a band-local layout's clock may
            // not be in this band at all.
            let room = card.avatar.y.saturating_sub(card.rect.y);
            let by = dev(LABEL_RISE, s).min(room);
            card.avatar.y = card.avatar.y.saturating_sub(by);
            card.name.rect.y = card.name.rect.y.saturating_sub(by);
        }
        self
    }

    /// Every region that ever changes after the first frame.
    pub fn dynamic(&self) -> Rect {
        let card = self.card.map(|c| c.rect).unwrap_or_default();
        self.clock.union(card)
    }

    /// This layout as a surface covering `band` sees it: every box moved
    /// by `band`'s origin, the size `band`'s. What the band's painters
    /// draw from, so a paint into the band lands where the same paint
    /// into the whole frame would. Only the boxes `band` holds are worth
    /// painting from: one above or left of it clamps at its edge.
    ///
    /// Both structs are taken apart field by field, with no `..`: a box
    /// added to either later must be placed here, or this does not
    /// compile.
    pub fn within(&self, band: Rect) -> Layout {
        let line = |line: Line| Line {
            rect: line.rect.relative_to(band),
            ..line
        };
        let Layout {
            width: _,
            height: _,
            side,
            clock,
            time,
            date,
            kicker,
            column,
            clock_ink,
            card,
        } = *self;
        let card = card.map(|card| {
            let Card {
                rect,
                avatar,
                name,
                field,
                compact,
                message,
                px,
            } = card;
            Card {
                rect: rect.relative_to(band),
                avatar: avatar.relative_to(band),
                name: line(name),
                field: field.relative_to(band),
                compact,
                message: line(message),
                px,
            }
        });
        Layout {
            width: band.w,
            height: band.h,
            side,
            clock: clock.relative_to(band),
            time: line(time),
            date: line(date),
            kicker,
            column: column.relative_to(band),
            clock_ink,
            card,
        }
    }
}

/// How far the avatar's contact shadow reaches past its disc, logical px
/// (its deepest side, below).
const AVATAR_SHADOW: f32 = 10.0;

/// `value` logical px at `scale`, rounded to device px, saturating.
fn dev(value: f32, scale: f32) -> u32 {
    let v = value * scale;
    if v.is_finite() && v > 0.0 {
        v.round().min(1_000_000.0) as u32
    } else {
        0
    }
}

/// The clock's size for an output `h` logical px tall:
/// `clamp(round(H × 0.15 / 8) × 8, 72, 200)`.
pub fn clock_px(h: f32) -> f32 {
    ((h * 0.15 / 8.0).round() * 8.0).clamp(72.0, 200.0)
}

/// The clock's ink width estimate (0.62 em a digit, 0.32 em the colon),
/// as the lab uses for the solver column.
fn clock_ink(clock: f32) -> f32 {
    clock * (0.62 * 4.0 + 0.32)
}

/// Whether an output of this logical size takes the editorial layout for
/// `side`: not for `center`, and not narrower than 1.25:1.
pub fn editorial(lw: f32, lh: f32, side: Side) -> bool {
    side != Side::Center && lh > 0.0 && lw / lh >= 1.25
}

/// Lay out a `width` x `height` buffer at integer `scale`, with the text
/// on `side`. `with_card`: this output shows the user stack.
pub fn layout(width: u32, height: u32, scale: u32, side: Side, with_card: bool) -> Layout {
    placed(width, height, scale.clamp(1, 16) as f32, side, with_card).on_screen()
}

/// Every box at any scale `s`, whether or not the output holds it.
fn placed(width: u32, height: u32, s: f32, side: Side, with_card: bool) -> Layout {
    let (lw, lh) = (width as f32 / s, height as f32 / s);
    let side = if editorial(lw, lh, side) {
        side
    } else {
        Side::Center
    };
    let mut out = match side {
        Side::Center => hero(lw, lh, s, with_card),
        _ => editorial_layout(lw, lh, s, side, with_card),
    };
    out.width = width;
    out.height = height;
    out
}

/// The room a fitted screen keeps above its first line and under its last,
/// logical px.
const FIT_MARGIN: f32 = 8.0;
/// How far the user row moves up from a field with a label above it,
/// logical px.
const LABEL_RISE: f32 = 8.0;
/// How far a text scale that does not fit comes down at a time.
const FIT_STEP: f32 = 0.05;

/// [`layout`] with everything drawn `text_scale` times larger, made to fit:
/// a screen too short for the spec's places moves up until its message row
/// shows, and a text scale that still has no room comes down. So does the
/// output's own scale where the card has no room at it, to 1 at the least,
/// the smallest the painters draw. Returns the layout and the scale it is drawn at.
pub fn fitted(width: u32, height: u32, scale: u32, text_scale: f32, side: Side) -> (Layout, f32) {
    let base = scale.clamp(1, 16) as f32;
    let mut zoom = if text_scale.is_finite() {
        text_scale.clamp(1.0, 2.0)
    } else {
        1.0
    };
    let least = 1.0 / base;
    loop {
        let s = (base * zoom).max(1.0);
        let mut out = placed(width, height, s, side, true);
        let (over, room) = out.overflow(s);
        let wide = out.card.is_none_or(|c| c.field.right() <= width);
        if zoom <= least || (over <= room && wide) {
            out.raise(over.min(room));
            if let Some(card) = out.card.as_mut() {
                // Where a labelled card's user row goes is the card's too.
                let free = out.clock.bottom().min(card.rect.y);
                let top = card.rect.y.saturating_sub(dev(LABEL_RISE, s)).max(free);
                card.rect.h = card.rect.bottom() - top;
                card.rect.y = top;
            }
            return (out.on_screen(), s);
        }
        // Through 1 exactly: the output's scale, where that fits.
        let floor = if zoom > 1.0 { 1.0 } else { least };
        zoom = (zoom - FIT_STEP).max(floor);
    }
}

/// The field's size for an output `lh` tall: 360 x 48, or 320 x 44 under
/// 900 px.
fn field_size(lh: f32) -> (f32, f32) {
    if lh < 900.0 {
        (320.0, 44.0)
    } else {
        (360.0, 48.0)
    }
}

/// One line of the message row (the kit's `MESSAGE_LINE`). The layout
/// keeps two of them under the field (a PAM message wraps to two, then
/// ends in an ellipsis); the card's region holds [`ROW_LINES`].
pub const MESSAGE_LINE: f32 = auth::MESSAGE_LINE as f32;
const MESSAGE_ROWS: f32 = 2.0;
/// The lines the kit's message painter may repaint under the field: an
/// error's two, "Caps Lock is on", and a quieter line's two.
pub const ROW_LINES: u32 = 5;
/// Shorter outputs take the compact field (the kit's rule).
const COMPACT_BELOW: f32 = auth::COMPACT_BELOW as f32;

fn editorial_layout(lw: f32, lh: f32, s: f32, side: Side, with_card: bool) -> Layout {
    let clock = clock_px(lh);
    let x = ((lw * 0.08 / 8.0).round() * 8.0).min(240.0);
    let kicker_top = (lh * 0.46).round();
    let clock_top = kicker_top + 16.0 + (clock * 0.12).round();
    let user_top = clock_top + clock + (clock * 0.4).round();
    let (field_w, field_h) = field_size(lh);
    let field_top = user_top + 40.0 + 24.0;
    let message_top = field_top + field_h + 12.0;
    let ink = clock_ink(clock);
    let column_w = field_w.max(ink);
    let message_w = column_w;
    // A box `w` wide starting `x` from the text side's edge.
    let place = |w: f32| match side {
        Side::Right => (lw - x - w).max(0.0),
        _ => x,
    };
    let align = if side == Side::Right {
        Align::End
    } else {
        Align::Start
    };
    let rect = |left: f32, top: f32, w: f32, h: f32| Rect {
        x: dev(left, s),
        y: dev(top, s),
        w: dev(w, s),
        h: dev(h, s),
    };
    let date = Line {
        rect: rect(place(column_w), kicker_top, column_w, 16.0),
        em: 13.0 * s,
        align,
    };
    let time = Line {
        rect: rect(place(column_w), clock_top, column_w, clock),
        em: clock * s,
        align,
    };
    let clock_region = date.rect.union(time.rect);
    let card = with_card.then(|| {
        let avatar_x = match side {
            Side::Right => lw - x - 40.0,
            _ => x,
        };
        let name_w = (column_w - 52.0).max(0.0);
        let name_x = match side {
            Side::Right => (avatar_x - 12.0 - name_w).max(0.0),
            _ => x + 52.0,
        };
        let field = rect(place(field_w), field_top, field_w, field_h);
        let message = Line {
            rect: rect(
                place(message_w),
                message_top,
                message_w,
                MESSAGE_LINE * MESSAGE_ROWS,
            ),
            em: 14.0 * s,
            align,
        };
        let avatar = rect(avatar_x, user_top, 40.0, 40.0);
        let name = Line {
            rect: rect(name_x, user_top + 8.0, name_w, 24.0),
            em: 20.0 * s,
            align,
        };
        card(avatar, name, field, lh, message, s)
    });
    let column_bottom = message_top + 20.0;
    Layout {
        width: 0,
        height: 0,
        side,
        clock: clock_region,
        time,
        date,
        kicker: true,
        column: rect(
            place(column_w),
            kicker_top,
            column_w,
            column_bottom - kicker_top,
        ),
        clock_ink: dev(ink, s),
        card,
    }
}

fn hero(lw: f32, lh: f32, s: f32, with_card: bool) -> Layout {
    let clock = clock_px(lh);
    let clock_top = (lh * 0.26).round();
    let date_px = (clock * 0.14).round();
    let date_line = (date_px * 1.3).round();
    let date_top = clock_top + clock + 8.0;
    let (field_w, field_h) = field_size(lh);
    let avatar = if lh < 900.0 { 56.0 } else { 64.0 };
    let user_top = (lh * 0.6).round();
    let name_top = user_top + avatar + 12.0;
    let field_top = name_top + 24.0 + 16.0;
    let message_top = field_top + field_h + 12.0;
    let ink = clock_ink(clock);
    let column_w = field_w.max(ink);
    let message_w = column_w;
    let center = |w: f32| ((lw - w) / 2.0).max(0.0);
    let rect = |left: f32, top: f32, w: f32, h: f32| Rect {
        x: dev(left, s),
        y: dev(top, s),
        w: dev(w, s),
        h: dev(h, s),
    };
    let time = Line {
        rect: rect(center(column_w), clock_top, column_w, clock),
        em: clock * s,
        align: Align::Center,
    };
    let date = Line {
        rect: rect(center(column_w), date_top, column_w, date_line),
        em: date_px * s,
        align: Align::Center,
    };
    let card = with_card.then(|| {
        let field = rect(center(field_w), field_top, field_w, field_h);
        let message = Line {
            rect: rect(
                center(message_w),
                message_top,
                message_w,
                MESSAGE_LINE * MESSAGE_ROWS,
            ),
            em: 14.0 * s,
            align: Align::Center,
        };
        let name = Line {
            rect: rect(center(message_w), name_top, message_w, 24.0),
            em: 20.0 * s,
            align: Align::Center,
        };
        let avatar_rect = rect(center(avatar), user_top, avatar, avatar);
        card(avatar_rect, name, field, lh, message, s)
    });
    Layout {
        width: 0,
        height: 0,
        side: Side::Center,
        clock: time.rect.union(date.rect),
        time,
        date,
        kicker: false,
        column: rect(
            center(column_w),
            clock_top,
            column_w,
            message_top + 20.0 - clock_top,
        ),
        clock_ink: dev(ink, s),
        card,
    }
}

/// The card from its placed parts, on an output `lh` logical px tall.
/// The field and its row are the auth kit's: their reach comes from its
/// geometry at this scale, so the card's region holds whatever the kit's
/// painters can draw.
fn card(avatar: Rect, name: Line, field: Rect, lh: f32, message: Line, s: f32) -> Card {
    let compact = lh < COMPACT_BELOW;
    // The widest the field can draw: a layout chip, an error read first
    // in two lines, the field's own two lines after it.
    let geometry = FieldGeometry::new(s, compact, true).with_row(RowShare::First(2));
    let reach = geometry.state_damage(field.x, field.y);
    let reach = Rect {
        x: reach.x,
        y: reach.y,
        w: reach.width,
        h: reach.height,
    };
    // The message row: the field's width, from the row's top, as many
    // lines as the kit's message painter repaints (its damage).
    let row_line = dev(MESSAGE_LINE, s);
    let message = Line {
        rect: Rect {
            x: field.x,
            y: geometry.row_top(field.y),
            w: field.w,
            h: row_line.saturating_mul(ROW_LINES),
        },
        ..message
    };
    // The avatar's contact shadow (the kit's `0 2px 8px`: 8 px either
    // side, 6 above, 10 below, `AvatarPainter::damage`) reaches past it.
    let rect = avatar
        .grow(dev(AVATAR_SHADOW, s))
        .union(name.rect)
        .union(reach)
        .union(message.rect);
    Card {
        rect,
        avatar,
        name,
        field,
        compact,
        message,
        px: dev(1.0, s).max(1),
    }
}
