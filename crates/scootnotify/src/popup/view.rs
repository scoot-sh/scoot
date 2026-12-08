//! The stack as the control socket shows it: the surface's placement and
//! every card's rectangles, so an agent can aim at the close button or a
//! card's button the way `msg center` lets it aim at the panel's rows.
//!
//! Rectangles are `[x, y, width, height]` in logical pixels relative to
//! the stack's surface (the shadow's room included), at rest. Only cards
//! (and the pill) wholly inside the configured surface are listed: the
//! compositor clamps a stack taller than its output, so a clipped
//! rectangle would be a coordinate the pointer cannot land on. The
//! compositor places a layer surface, so the reply names what decides
//! that: the corner it is anchored to (`edge` and `side`), its `margin`,
//! its `size` and the `output` it entered. `scootnotify msg stack` adds
//! output-global rectangles (`global`) under scoot, which reports each
//! output's usable area (`scoot msg outputs`); see the docs. A card in an
//! entrance animation is reported where the layout puts it and is a
//! target when it settles; an exiting card is already closing. A card
//! mid-drag is reported at its rest place.

use serde::Serialize;

use super::{App, Popup};
use crate::view::layout::{Card, Rect};

/// The stack's placement and card geometry.
#[derive(Debug, Serialize)]
pub struct StackView {
    /// The surface is up (a card is, or is still leaving).
    pub open: bool,
    /// The card stack's corner: the edge it is anchored to.
    pub edge: &'static str,
    /// The card stack's corner: the side it is anchored to.
    pub side: &'static str,
    /// The output the surface entered, once the compositor said (null
    /// otherwise).
    pub output: Option<String>,
    /// Logical pixels from the anchored edges: top, right, bottom, left.
    pub margin: [u32; 4],
    /// The surface's logical size, once configured (null otherwise).
    pub size: Option<[u32; 2]>,
    /// The visible cards, newest first.
    pub cards: Vec<CardView>,
    /// The "Clear all" pill's hit box, under two or more live cards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pill: Option<RectView>,
}

/// One card and the parts of it that take a click.
#[derive(Debug, Serialize)]
pub struct CardView {
    /// The notification id (`msg go`, `msg dismiss`, `msg invoke`).
    pub id: u32,
    /// The whole card.
    pub rect: [i64; 4],
    /// The close box.
    pub close: RectView,
    /// The action buttons, left to right.
    pub buttons: Vec<ButtonView>,
}

/// A rectangle alone, named so a client can hang more beside it later.
#[derive(Debug, Serialize)]
pub struct RectView {
    pub rect: [i64; 4],
}

/// One action button.
#[derive(Debug, Serialize)]
pub struct ButtonView {
    /// The action key `ActionInvoked` carries.
    pub key: String,
    /// The drawn label.
    pub label: String,
    pub rect: [i64; 4],
}

/// The four coordinates as JSON numbers.
fn rect(rect: Rect) -> [i64; 4] {
    [
        i64::from(rect.x),
        i64::from(rect.y),
        i64::from(rect.width),
        i64::from(rect.height),
    ]
}

/// One card's geometry.
fn card(card: &Card) -> CardView {
    CardView {
        id: card.id,
        rect: rect(card.rect),
        close: RectView {
            rect: rect(card.close),
        },
        buttons: card
            .buttons
            .iter()
            .map(|button| ButtonView {
                key: button.key.clone(),
                label: button.label.clone(),
                rect: rect(button.rect),
            })
            .collect(),
    }
}

impl Popup {
    /// The stack as the control socket shows it. Allocates (the view), as
    /// the center's view does: it runs when asked, never per frame.
    pub fn view(&self) -> StackView {
        view(&self.app)
    }

    /// The card the pointer or a touch rests on, if any: the daemon asks
    /// so the bar's minimap can mark its source column. Cheap, no I/O.
    pub fn hovered_card(&self) -> Option<u32> {
        super::hovered_card(self.app.hover)
    }
}

/// The view of `app`: the socket's reply body, and what the unit tests
/// build without a compositor.
pub(super) fn view(app: &App) -> StackView {
    let output = app
        .entered
        .as_ref()
        .and_then(|entered| {
            app.outputs
                .iter()
                .find(|(_, output, _)| output == entered)
                .map(|(_, _, name)| name.clone())
        })
        .filter(|name| !name.is_empty())
        .or_else(|| app.config.output.clone());
    // The compositor clamps a stack taller than its output. The configured
    // size is that clamp; only a rectangle wholly inside it is a target a
    // click can land on (the rest are clipped, not drawn).
    let (width, height) = app
        .configured_size
        .or(app.content_size)
        .map_or((app.stack.width, app.stack.height), |size| {
            (size.width, size.height)
        });
    let inside = |rect: Rect| {
        rect.x.saturating_add(rect.width) <= width && rect.y.saturating_add(rect.height) <= height
    };
    StackView {
        open: app.live.is_some(),
        edge: match app.config.anchor {
            crate::config::Anchor::TopLeft | crate::config::Anchor::TopRight => "top",
            crate::config::Anchor::BottomLeft | crate::config::Anchor::BottomRight => "bottom",
        },
        side: match app.config.anchor {
            crate::config::Anchor::TopLeft | crate::config::Anchor::BottomLeft => "left",
            crate::config::Anchor::TopRight | crate::config::Anchor::BottomRight => "right",
        },
        output,
        margin: app.margin_sent,
        size: app.configured_size.map(|size| [size.width, size.height]),
        cards: app
            .stack
            .cards
            .iter()
            .filter(|card| inside(card.rect))
            .map(card)
            .collect(),
        pill: app
            .stack
            .pill
            .as_ref()
            .filter(|pill| inside(pill.rect))
            .map(|pill| RectView {
                rect: rect(pill.rect),
            }),
    }
}
