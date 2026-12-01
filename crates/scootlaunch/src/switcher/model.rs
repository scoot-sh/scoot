//! What the switcher shows, as pure state: the cards built from scoot's
//! `switcher` event, the selection, which cards fit on screen, and where
//! everything sits. No Wayland, no I/O, so every event order and every
//! geometry is tested directly.

use scoot_ipc::{SwitcherState, SwitcherWindow};
use scootui::color::Color;

use crate::index::Entry;

/// The most cards shown at once: past this the strip scrolls to keep the
/// selection in view. Seven 136 px cards and their gaps fit a 1280 px
/// output with room to spare.
pub const MAX_CARDS: usize = 7;
/// A card, in logical pixels.
pub const CARD_W: u32 = 136;
pub const CARD_H: u32 = 136;
/// The app icon's side on a card, and its top inset.
pub const ICON: u32 = 56;
pub const ICON_TOP: u32 = 18;
/// The panel's inset around the cards, and the gap between two: the
/// shared floating pad and the 8 px step (`scootui::surface`).
pub const PAD: u32 = scootui::surface::PAD;
pub const GAP: u32 = scootui::surface::STEP;
/// The title's inset from a card's sides.
pub const TITLE_INSET: u32 = 10;
/// The position strip under the title: at most this many column bars.
pub const MAX_BARS: usize = 8;
pub const BAR_W: u32 = 8;
pub const BAR_H: u32 = 4;
pub const BAR_GAP: u32 = 3;
/// The selected card's ring, in logical pixels: the focus ring's own
/// default width.
pub const RING: u32 = 2;
/// The text a nameless, titleless window shows.
const UNTITLED: &str = "Untitled";

/// One window's card.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// The window's id, what a click commits.
    pub id: u64,
    /// The key the app color is read with: the desktop id the window's
    /// `app_id` names, else the `app_id` (the launcher's own rule, so a
    /// card is the color of the app's launcher row and its notifications).
    pub app: String,
    /// The title, else the app id, else "Untitled".
    pub label: String,
    /// The app's name, what the letter tile is cut from when no icon
    /// loads: the desktop entry's `Name` its `app_id` names, else the
    /// `app_id`, else the label. A tile from the title would letter three
    /// terminals titled by their shell alike.
    pub name: String,
    /// The icon name to look up, if any.
    pub icon: Option<String>,
    /// 0-based workspace, column and column count: the position strip.
    pub workspace: usize,
    pub column: Option<usize>,
    pub columns: usize,
    pub floating: bool,
    /// The color the window's focus ring takes, from scoot.
    pub ring: Option<Color>,
}

impl Card {
    fn of(window: SwitcherWindow, apps: &[Entry]) -> Self {
        let app_id = window.app_id.trim();
        let title = window.title.trim();
        let label = if !title.is_empty() {
            title.to_owned()
        } else if !app_id.is_empty() {
            app_id.to_owned()
        } else {
            UNTITLED.to_owned()
        };
        let app = crate::windows::app_for(app_id, apps).unwrap_or_default();
        let name = apps
            .iter()
            .find(|entry| {
                !app.is_empty() && entry.id.strip_suffix(".desktop") == Some(app.as_str())
            })
            .map(|entry| entry.name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| {
                if app_id.is_empty() {
                    label.clone()
                } else {
                    app_id.to_owned()
                }
            });
        Self {
            id: window.id,
            app,
            name,
            label,
            icon: crate::windows::icon_for(app_id, apps),
            workspace: window.workspace,
            column: window.column,
            columns: window.columns,
            floating: window.floating,
            ring: Color::parse(&window.ring).ok(),
        }
    }
}

/// What an event changed for the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Nothing on screen moves.
    None,
    /// The strip should be on screen (now or still) and redrawn.
    Draw,
    /// The strip should go.
    Hide,
}

/// The switcher as the UI sees it.
#[derive(Debug, Default)]
pub struct Model {
    pub cycle: u64,
    pub open: bool,
    pub visible: bool,
    /// The output to show on, by connector name.
    pub output_name: Option<String>,
    pub selected: usize,
    pub cards: Vec<Card>,
}

impl Model {
    /// Folds one `switcher` state in. A state that carries no list keeps
    /// the cards held, unless it is for another cycle (a list was missed),
    /// which leaves no cards until one arrives.
    pub fn apply(&mut self, state: SwitcherState, apps: &[Entry]) -> Change {
        let was_shown = self.shown();
        let new_cycle = state.cycle != self.cycle;
        self.cycle = state.cycle;
        self.open = state.open;
        self.visible = state.visible;
        if state.output_name.is_some() || !state.open {
            self.output_name = state.output_name;
        }
        match state.windows {
            Some(windows) => {
                self.cards = windows
                    .into_iter()
                    .map(|window| Card::of(window, apps))
                    .collect();
            }
            None if new_cycle || !state.open => self.cards.clear(),
            None => {}
        }
        // The selection by id first: it survives a list that moved under
        // it. Then by index, clamped.
        self.selected = state
            .selected_id
            .and_then(|id| self.cards.iter().position(|card| card.id == id))
            .or(state.selected)
            .unwrap_or(0)
            .min(self.cards.len().saturating_sub(1));
        match (was_shown, self.shown()) {
            (_, true) => Change::Draw,
            (true, false) => Change::Hide,
            (false, false) => Change::None,
        }
    }

    /// Whether the strip is on screen.
    pub fn shown(&self) -> bool {
        self.open && self.visible && !self.cards.is_empty()
    }

    /// The cards on screen: at most `fit` (and [`MAX_CARDS`]), scrolled so
    /// the selection is in view, as centered as the ends allow.
    pub fn window(&self, fit: usize) -> std::ops::Range<usize> {
        let len = self.cards.len();
        let shown = fit.clamp(1, MAX_CARDS).min(len);
        if shown == len {
            return 0..len;
        }
        let start = self.selected.saturating_sub(shown / 2).min(len - shown);
        start..start + shown
    }
}

/// How many cards fit across `output_width` logical pixels, keeping a
/// margin of one card-gap's worth of pad on each side. At least one.
pub fn fit(output_width: u32) -> usize {
    let room = output_width.saturating_sub(2 * PAD + 2 * GAP);
    let per = CARD_W + GAP;
    ((room + GAP) / per).max(1) as usize
}

/// The panel's logical size for `shown` cards.
pub fn panel_size(shown: usize) -> (u32, u32) {
    let shown = shown.max(1) as u32;
    (
        2 * PAD + shown * CARD_W + (shown - 1) * GAP,
        2 * PAD + CARD_H,
    )
}

/// The `slot`th card's top-left corner in the panel, logical pixels.
pub fn card_origin(slot: usize) -> (u32, u32) {
    (PAD + slot as u32 * (CARD_W + GAP), PAD)
}

/// Which slot a logical point in the panel falls on, if any card.
pub fn slot_at(x: u32, y: u32, shown: usize) -> Option<usize> {
    if !(PAD..PAD + CARD_H).contains(&y) || x < PAD {
        return None;
    }
    let along = x - PAD;
    let slot = (along / (CARD_W + GAP)) as usize;
    let within = along % (CARD_W + GAP);
    (slot < shown && within < CARD_W).then_some(slot)
}

/// The position strip: how many column bars to draw for a strip of
/// `columns` columns, and which one is the window's (`None` for a floating
/// window, or none at all). A strip wider than [`MAX_BARS`] maps the
/// window's column proportionally onto the bars.
pub fn bars(column: Option<usize>, columns: usize) -> (usize, Option<usize>) {
    let count = columns.clamp(1, MAX_BARS);
    let lit = column.map(|column| {
        if columns <= MAX_BARS {
            column.min(count - 1)
        } else {
            (column * count / columns.max(1)).min(count - 1)
        }
    });
    (count, lit)
}
