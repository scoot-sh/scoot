//! The deck: a stack of two or more cards collapsed behind the newest.
//!
//! Inspired by web toast stacks (Sonner), with notification semantics
//! kept: the newest card shows in full, and up to [`MAX_SHEETS`] of the
//! cards under it show only as sheets peeking [`SHEET_PEEK`] px below it,
//! each [`SHEET_INSET`] px narrower a side, drawn as that card's own edge
//! (its ring and its app-washed fill, a step dimmer per level), so the stack
//! reads as depth instead of a column. Critical cards never collapse: they
//! break out and show in full above the deck. The pill under the deck
//! counts every card not shown in full. While the pointer is on the stack
//! the popup lays it out as a list instead (it fans out), and the motion
//! layers carry the cards between the two.
//!
//! Pure over the list layout it collapses: no Wayland, no clock. Runs at
//! layout time (it allocates), never per repaint; the repaint draws a sheet
//! as two rounded fills, about `2 × radius + peek` rows each.

use scootui::color::Color;
use scootui::text::Text;

use super::layout::{self, Card, GAP, PILL_H, Rect, Stack, meta_em};
use crate::config::Config;
use crate::look::Look;

/// How far each sheet shows below the one in front, in logical pixels.
pub const SHEET_PEEK: u32 = 9;
/// How much narrower each sheet is than the one in front, per side, in
/// logical pixels.
pub const SHEET_INSET: u32 = 8;
/// The most sheets drawn behind the front card; the pill counts the rest.
pub const MAX_SHEETS: usize = 2;
/// How far each sheet's fill steps from its card's own fill toward the
/// background, out of 255, per level: depth without turning grey.
pub const SHEET_DIM: u8 = 20;

/// One sheet behind the front card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sheet {
    /// The sheet's rectangle: its top hides under the card in front, only
    /// its bottom edge shows.
    pub rect: Rect,
    /// The ring of the card it stands for.
    pub ring: Color,
    /// The fill of the card it stands for (its app's wash), a step toward
    /// the background per level.
    pub fill: Color,
}

/// `stack` (a list layout of `live`, not yet inset) collapsed into a deck.
/// `critical` says which cards break out. A stack with nothing to collapse
/// (one card, or every card past the first critical) comes back as it was.
pub fn collapse(
    stack: Stack,
    critical: impl Fn(u32) -> bool,
    config: &Config,
    look: &Look,
    text: &Text,
    em: f32,
) -> Stack {
    let collapsible = stack.cards.iter().filter(|card| !critical(card.id)).count();
    if collapsible < 2 {
        return stack;
    }
    let Stack {
        width,
        pad,
        cards,
        hidden,
        relabel_ms,
        ..
    } = stack;
    let mut front_seen = false;
    let mut kept = Vec::with_capacity(cards.len());
    // The collapsed cards' own fills and rings, nearest first: each sheet
    // is the edge of the card it stands for.
    let mut behind: Vec<(Color, Color)> = Vec::new();
    for card in cards {
        if critical(card.id) {
            kept.push(card);
        } else if !front_seen {
            front_seen = true;
            kept.push(card);
        } else {
            behind.push((card.fill.0, card.inks.ring));
        }
    }
    let rest = behind.len();
    // Breakouts above, the front card last: stable within each group.
    kept.sort_by_key(|card| !critical(card.id));
    let mut y = 0u32;
    for card in &mut kept {
        let dy = i64::from(y) - i64::from(card.rect.y);
        shift(card, dy);
        y = y.saturating_add(card.rect.height + GAP);
    }
    layout::dedupe_times(&mut kept);
    let mut deck = Stack {
        width,
        height: y.saturating_sub(GAP),
        pad,
        hidden: hidden + rest,
        pill: None,
        input: Vec::new(),
        sheets: Vec::new(),
        relabel_ms,
        cards: kept,
    };
    let front = deck
        .cards
        .iter()
        .rfind(|card| !critical(card.id))
        .map(|card| card.rect);
    let sheets = rest.min(MAX_SHEETS) as u32;
    if let Some(front) = front
        && sheets > 0
    {
        let radius = look.card_radius(config.radius);
        let height = (2 * radius + SHEET_PEEK * sheets).max(2 * SHEET_PEEK);
        let bottom = front.y + front.height;
        // Back to front: the deepest sheet is painted first.
        for level in (1..=sheets).rev() {
            let inset = (SHEET_INSET * level).min(width / 4);
            let sheet_bottom = bottom + SHEET_PEEK * level;
            let (fill, ring) = behind
                .get(level as usize - 1)
                .copied()
                .unwrap_or((look.surface, look.over_surface(look.ladder().hairline)));
            deck.sheets.push(Sheet {
                rect: Rect {
                    x: front.x + inset,
                    y: sheet_bottom.saturating_sub(height),
                    width: front.width.saturating_sub(2 * inset),
                    height,
                },
                ring,
                fill: fill.mix(look.theme.background, SHEET_DIM.saturating_mul(level as u8)),
            });
        }
        deck.height = bottom + SHEET_PEEK * sheets;
    }
    let mut input: Vec<Rect> = deck.cards.iter().map(|card| card.rect).collect();
    if let (Some(front), true) = (front, sheets > 0) {
        // The band the sheets show in is part of the stack: the pointer on
        // it fans the deck out.
        input.push(Rect {
            x: front.x,
            y: front.y + front.height,
            width: front.width,
            height: SHEET_PEEK * sheets,
        });
    }
    if !deck.cards.is_empty() {
        let y = deck.height + GAP;
        let pill = layout::make_pill(y, deck.hidden, width, config, text, meta_em(em), look);
        input.push(pill.rect);
        deck.pill = Some(pill);
        deck.height = y + PILL_H;
    }
    deck.input = input;
    deck
}

/// Moves every rectangle and line of `card` down by `dy` (up when
/// negative), stopping at zero rather than wrapping.
fn shift(card: &mut Card, dy: i64) {
    let move_y = |y: u32| (i64::from(y) + dy).clamp(0, i64::from(u32::MAX)) as u32;
    card.each(|rect| rect.y = move_y(rect.y), |line| line.baseline += dy);
}

#[cfg(test)]
mod tests;
