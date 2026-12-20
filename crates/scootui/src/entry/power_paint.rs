//! The greeter's power row, drawn: the lab auth kit's `PowerActions`.
//!
//! - The row: Suspend, Restart and Shut down as [`ICON_BUTTON`] icon
//!   buttons [`POWER_GAP`] apart, right- and bottom-aligned to the
//!   caller's anchor (the screen's corner, [`POWER_INSET`] in). A lead
//!   slot (the session chip, drawn by the caller) sits [`POWER_GAP`]
//!   before them.
//! - The armed confirm replaces the whole row, lead slot and all: one
//!   capsule [`CONFIRM_PAD`] round a bare Cancel and the danger action
//!   ([`CONFIRM_PAD`] apart), the question ("Shut down now?") at the
//!   buttons' size and weight [`CONFIRM_LEAD`] in from its left end and
//!   [`CONFIRM_ASK_GAP`] plus the pad before Cancel. The capsule has the
//!   controls' frosted fill, hairline, lit top edge on a dark look and
//!   contact shadow. The confirm's focused button always draws the ring:
//!   the lab focuses Cancel as a keyboard focus whatever armed it.
//!
//! [`PowerPainter::damage`] covers every state the widget can draw from
//! one anchor (the row with its focus labels and both confirms), so a
//! swap between them, a hover or a ring is one rect. [`PowerPainter::paint`]
//! allocates nothing once the labels' glyphs are cached.
//!
//! [`POWER_INSET`]: crate::surface::auth::POWER_INSET

use super::button::{
    ButtonKind, ButtonPainter, ButtonView, ControlState, WHITE, contact_shadow, control_alpha,
    hairline_alpha, reach, shadow_ink,
};
use super::field::FieldStyle;
use super::icon_button::{IconButtonPainter, IconButtonView, union};
use super::maths::grown;
use super::power::{ConfirmFocus, PowerAction, PowerActions};
use super::ring::{clamp_scale, px};
use crate::paint::{Canvas, Shadow, Span};
use crate::region::Rect;
use crate::surface::auth::{BUTTON_HEIGHT, BUTTON_TEXT, CONTROL_WEIGHT};
use crate::text::{Face, Text};
use crate::theme::StateColors;

/// Between the row's buttons, and before the lead slot.
pub const POWER_GAP: u32 = 12;
/// Round the confirm's buttons inside its capsule, and between them.
pub const CONFIRM_PAD: u32 = 4;
/// From the capsule's left end to the question.
pub const CONFIRM_LEAD: u32 = 18;
/// After the question, before the group's own gap.
pub const CONFIRM_ASK_GAP: u32 = 10;

/// What a pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerHit {
    /// A row button (disabled ones too: [`PowerActions::press`] ignores
    /// those).
    Row(PowerAction),
    /// The confirm's Cancel.
    Cancel,
    /// The confirm's action.
    Action,
    /// The confirm's capsule outside its buttons: input for the revert,
    /// no button.
    Capsule,
}

/// Where the armed confirm's parts sit, in device pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmLayout {
    pub capsule: Rect,
    /// The question's pen.
    pub question_x: u32,
    pub cancel: Rect,
    pub action: Rect,
}

/// Where the widget's parts sit for one state, in device pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerLayout {
    /// The caller's lead slot (the session chip), as wide as asked and as
    /// tall as the row: `None` when none was asked for or while the
    /// confirm replaces the row.
    pub lead: Option<Rect>,
    /// Suspend, Restart and Shut down ([`PowerAction::index`]). Kept
    /// while armed, though not drawn.
    pub row: [Rect; 3],
    /// The confirm, while one is armed.
    pub confirm: Option<ConfirmLayout>,
}

fn contains(r: Rect, x: u32, y: u32) -> bool {
    x >= r.x && x - r.x < r.width && y >= r.y && y - r.y < r.height
}

impl PowerLayout {
    /// What the pointer at `(x, y)` is over: the confirm's parts while it
    /// is armed, else a row button. The lead slot is the caller's.
    pub fn hit(&self, x: u32, y: u32) -> Option<PowerHit> {
        if let Some(c) = self.confirm {
            return if contains(c.cancel, x, y) {
                Some(PowerHit::Cancel)
            } else if contains(c.action, x, y) {
                Some(PowerHit::Action)
            } else if contains(c.capsule, x, y) {
                Some(PowerHit::Capsule)
            } else {
                None
            };
        }
        PowerAction::ALL
            .into_iter()
            .find(|a| self.row.get(a.index()).is_some_and(|r| contains(*r, x, y)))
            .map(PowerHit::Row)
    }
}

/// One frame of the power row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerView<'a> {
    pub power: &'a PowerActions,
    /// The row button that draws the keyboard-focus ring and label
    /// ([`AuthChain::ring_on`](super::AuthChain::ring_on) for its stop).
    /// Ignored while armed: the confirm rings its focused button.
    pub ring: Option<PowerAction>,
    /// What the pointer is over.
    pub hover: Option<PowerHit>,
    /// What the pointer, Enter or Space holds down.
    pub pressed: Option<PowerHit>,
    pub reduced_motion: bool,
}

impl PowerView<'_> {
    fn state(&self, hit: PowerHit) -> ControlState {
        if self.pressed == Some(hit) {
            ControlState::Pressed
        } else if self.hover == Some(hit) {
            ControlState::Hover
        } else {
            ControlState::Rest
        }
    }
}

/// Draws the power row. Build once per look and scale, paint every frame.
/// Where the caller's lead slot (the session chip) sits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LeadSlot {
    /// On the row's line, [`POWER_GAP`] before the first button.
    #[default]
    Before,
    /// On a line of its own above the row and its focus labels, for a
    /// screen too narrow for both on one line: lined up with the row's
    /// start (`at_start`, the bottom-left corner) or its end.
    Above { at_start: bool },
    /// On a line of its own under the row and its focus labels: a row in
    /// a top corner ([`PowerPainter::set_labels_below`]), lined up as
    /// `Above` is.
    Below { at_start: bool },
}

#[derive(Debug, Clone)]
pub struct PowerPainter {
    icons: IconButtonPainter,
    buttons: ButtonPainter,
    shadow: Shadow,
    scale: f32,
    lead_slot: LeadSlot,
    /// The confirm without its question: Cancel and the action alone,
    /// for a corner too narrow for the whole sentence.
    compact: bool,
    /// The row's buttons show their focus labels.
    labels: bool,
}

impl PowerPainter {
    /// A painter for `style` at `scale` (device pixels per logical, times
    /// the text scale; clamped to 1..=4). Allocates the shadows' tables;
    /// [`Self::paint`] does not.
    pub fn new(style: FieldStyle, scale: f32) -> Self {
        let scale = clamp_scale(scale);
        let mut shadow = contact_shadow(&style, scale);
        let height = Self::capsule_height(scale);
        // The capsule is never narrower than tall: one corner radius.
        shadow.prepare(height / 2, [(height, height)]);
        Self {
            // Over the buttons: the row sits at the screen's bottom edge,
            // nearer to it than a label under a button reaches.
            icons: IconButtonPainter::new(style, scale).with_label_above(),
            buttons: ButtonPainter::new(style, scale),
            shadow,
            scale,
            lead_slot: LeadSlot::Before,
            compact: false,
            labels: true,
        }
    }

    /// How far a control's drawing reaches past its box, per side
    /// `(left, top, right, bottom)`: its focus ring and contact shadow.
    pub fn reach(&self) -> (u32, u32, u32, u32) {
        reach(self.scale)
    }

    /// Whether the focus labels go under the buttons: a row in a top
    /// corner, whose labels over them would leave the screen.
    pub fn set_labels_below(&mut self, below: bool) {
        self.icons.set_label_above(!below);
    }

    /// Whether the row's buttons show a label over the focused one: off
    /// where the label would reach the card's text (the icon still says
    /// what the button does, and its confirm names the action).
    pub fn set_row_labels(&mut self, labels: bool) {
        self.labels = labels;
    }

    /// The focus label for `action`'s button: none while labels are off.
    fn row_label(&self, action: PowerAction) -> &'static str {
        if self.labels { action.label() } else { "" }
    }

    /// Whether the confirm leaves its question out ([`Self::confirm`]):
    /// Cancel and the action's own button say what it asks.
    pub fn set_compact_confirm(&mut self, compact: bool) {
        self.compact = compact;
    }

    /// Where [`Self::layout`] and [`Self::paint`] put the lead slot.
    pub fn set_lead_slot(&mut self, slot: LeadSlot) {
        self.lead_slot = slot;
    }

    pub fn style(&self) -> &FieldStyle {
        self.buttons.style()
    }

    fn capsule_height(scale: f32) -> u32 {
        px(BUTTON_HEIGHT, scale) + 2 * px(CONFIRM_PAD, scale)
    }

    fn em(&self) -> f32 {
        px(BUTTON_TEXT, self.scale) as f32
    }

    /// The row's three buttons with the bottom-right corner at
    /// `(right, bottom)`.
    fn row(&self, right: u32, bottom: u32) -> [Rect; 3] {
        let side = self.icons.side();
        let step = side.saturating_add(px(POWER_GAP, self.scale));
        let y = bottom.saturating_sub(side);
        let x0 = right.saturating_sub(side);
        let at = |back: u32| Rect {
            x: x0.saturating_sub(step.saturating_mul(back)),
            y,
            width: side,
            height: side,
        };
        [at(2), at(1), at(0)]
    }

    /// The left edge of the row's first button with the widget's
    /// bottom-right corner at `(right, bottom)`: on one line, the lead
    /// slot ends [`POWER_GAP`] before it.
    pub fn row_start(&self, right: u32, bottom: u32) -> u32 {
        self.row(right, bottom)[0].x
    }

    /// The confirm for `action` with its bottom-right corner at
    /// `(right, bottom)`.
    fn confirm(&self, text: &Text, action: PowerAction, right: u32, bottom: u32) -> ConfirmLayout {
        let pad = px(CONFIRM_PAD, self.scale);
        let height = Self::capsule_height(self.scale);
        let (cancel_w, button_h) = self.buttons.size(text, "Cancel");
        let (action_w, _) = self.buttons.size(text, action.label());
        let (asked, lead, after) = if self.compact {
            (0, pad, 0)
        } else {
            (
                text.measure_face(
                    None,
                    action.question(),
                    self.em(),
                    Face::weight(CONTROL_WEIGHT),
                ),
                px(CONFIRM_LEAD, self.scale),
                px(CONFIRM_ASK_GAP, self.scale).saturating_add(pad),
            )
        };
        let width = lead
            .saturating_add(asked)
            .saturating_add(after)
            .saturating_add(cancel_w)
            .saturating_add(pad)
            .saturating_add(action_w)
            .saturating_add(pad)
            .max(height);
        let x = right.saturating_sub(width);
        let y = bottom.saturating_sub(height);
        let question_x = x.saturating_add(lead);
        let cancel_x = question_x.saturating_add(asked).saturating_add(after);
        let action_x = cancel_x.saturating_add(cancel_w).saturating_add(pad);
        ConfirmLayout {
            capsule: Rect {
                x,
                y,
                width,
                height,
            },
            question_x,
            cancel: Rect {
                x: cancel_x,
                y: y.saturating_add(pad),
                width: cancel_w,
                height: button_h,
            },
            action: Rect {
                x: action_x,
                y: y.saturating_add(pad),
                width: action_w,
                height: button_h,
            },
        }
    }

    /// Where everything sits for `power`'s state, with the widget's
    /// bottom-right corner at `(right, bottom)` and a lead slot `lead`
    /// device pixels wide (0 for none) before the row.
    pub fn layout(
        &self,
        text: &Text,
        power: &PowerActions,
        right: u32,
        bottom: u32,
        lead: u32,
    ) -> PowerLayout {
        let row = self.row(right, bottom);
        let confirm = power
            .armed()
            .map(|action| self.confirm(text, action, right, bottom));
        let lead = (confirm.is_none() && lead > 0).then(|| match self.lead_slot {
            LeadSlot::Before => {
                let end = row[0].x.saturating_sub(px(POWER_GAP, self.scale));
                let x = end.saturating_sub(lead);
                Rect {
                    x,
                    y: row[0].y,
                    width: end - x,
                    height: row[0].height,
                }
            }
            LeadSlot::Below { at_start } => {
                // Under the lowest a focus label under a button reaches.
                let bottom = PowerAction::ALL
                    .iter()
                    .zip(row)
                    .map(|(action, r)| {
                        let d = self.label_damage(text, *action, r, &row);
                        d.y + d.height
                    })
                    .max()
                    .unwrap_or(row[0].y + row[0].height);
                let y = bottom + px(POWER_GAP, self.scale);
                let x = if at_start {
                    row[0].x
                } else {
                    right.saturating_sub(lead)
                };
                Rect {
                    x,
                    y,
                    width: lead,
                    height: row[0].height,
                }
            }
            LeadSlot::Above { at_start } => {
                // Above the highest a focus label over a button reaches.
                let top = PowerAction::ALL
                    .iter()
                    .zip(row)
                    .map(|(action, r)| self.label_damage(text, *action, r, &row).y)
                    .min()
                    .unwrap_or(row[0].y);
                let y = top.saturating_sub(px(POWER_GAP, self.scale) + row[0].height);
                let x = if at_start {
                    row[0].x
                } else {
                    right.saturating_sub(lead)
                };
                Rect {
                    x,
                    y,
                    width: lead,
                    height: row[0].height,
                }
            }
        });
        PowerLayout { lead, row, confirm }
    }

    /// What any change of the widget anchored at `(right, bottom)`
    /// repaints: every row button with its ring, label and shadow, and
    /// either confirm's capsule and buttons. The lead slot is the
    /// caller's.
    pub fn damage(&self, text: &Text, right: u32, bottom: u32) -> Rect {
        union(
            self.row_damage(text, right, bottom),
            self.confirm_damage(text, right, bottom),
        )
    }

    /// What the row's button `r` for `action` draws, its label kept
    /// within the row's end as painted (and its start, or a lead slot's
    /// before it: both are covered).
    fn label_damage(&self, text: &Text, action: PowerAction, r: Rect, row: &[Rect; 3]) -> Rect {
        let end = row[2].x.saturating_add(self.icons.side());
        let label = self.row_label(action);
        union(
            self.icons.damage_within(text, label, r.x, r.y, (0, end)),
            self.icons
                .damage_within(text, label, r.x, r.y, (row[0].x, end)),
        )
    }

    /// What the row's buttons draw, their rings, labels and shadows
    /// included, anchored at `(right, bottom)`.
    pub fn row_damage(&self, text: &Text, right: u32, bottom: u32) -> Rect {
        let row = self.row(right, bottom);
        PowerAction::ALL
            .iter()
            .zip(row)
            .map(|(action, r)| self.label_damage(text, *action, r, &row))
            .reduce(union)
            .unwrap_or(Rect {
                x: right,
                y: bottom,
                width: 1,
                height: 1,
            })
    }

    /// What any action's confirm draws (as compact as set), its shadow and
    /// the buttons' rings included, anchored at `(right, bottom)`.
    pub fn confirm_damage(&self, text: &Text, right: u32, bottom: u32) -> Rect {
        let reach = reach(self.scale);
        PowerAction::ALL
            .iter()
            .map(|&action| {
                let c = self.confirm(text, action, right, bottom);
                union(
                    grown(c.capsule, reach),
                    union(
                        self.buttons.damage(text, "Cancel", c.cancel.x, c.cancel.y),
                        self.buttons
                            .damage(text, action.label(), c.action.x, c.action.y),
                    ),
                )
            })
            .reduce(union)
            .unwrap_or(Rect {
                x: right,
                y: bottom,
                width: 1,
                height: 1,
            })
    }

    /// Draws `view` with the widget's bottom-right corner at
    /// `(right, bottom)` and a lead slot `lead` wide, over what the canvas
    /// holds. Anything past the canvas is clipped. Allocates nothing once
    /// `text` has the labels' glyphs cached.
    pub fn paint(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        view: &PowerView<'_>,
        right: u32,
        bottom: u32,
        lead: u32,
    ) {
        let power = view.power;
        let layout = self.layout(text, power, right, bottom, lead);
        let (Some(action), Some(c)) = (power.armed(), layout.confirm) else {
            // A focus label stays between the row's ends (the lead slot's
            // start, when there is one): in the corner the row's end is
            // the inset from the screen's edge.
            let side = self.icons.side();
            let start = match (layout.lead, self.lead_slot) {
                (Some(lead), LeadSlot::Before) => lead.x,
                _ => layout.row[0].x,
            };
            let span = (start, layout.row[2].x.saturating_add(side));
            for action in PowerAction::ALL {
                let Some(r) = layout.row.get(action.index()) else {
                    continue;
                };
                let allowed = power.allows(action);
                let state = if allowed {
                    view.state(PowerHit::Row(action))
                } else {
                    ControlState::Disabled
                };
                let v = IconButtonView {
                    icon: action.icon(),
                    label: self.row_label(action),
                    state,
                    focus_visible: allowed && view.ring == Some(action),
                    reduced_motion: view.reduced_motion,
                };
                self.icons.paint_within(canvas, text, &v, r.x, r.y, span);
            }
            return;
        };
        let drawn = grown(c.capsule, reach(self.scale));
        if drawn.x >= canvas.width() || drawn.y >= canvas.height() {
            return;
        }
        self.paint_capsule(canvas, text, action, c);
        let focus = power.confirm_focus();
        let cancel = ButtonView {
            kind: ButtonKind::Bare,
            state: view.state(PowerHit::Cancel),
            label: "Cancel",
            focus_visible: focus == Some(ConfirmFocus::Cancel),
            elapsed_ms: 0,
            reduced_motion: view.reduced_motion,
        };
        let act = ButtonView {
            kind: ButtonKind::Danger,
            state: view.state(PowerHit::Action),
            label: action.label(),
            focus_visible: focus == Some(ConfirmFocus::Action),
            ..cancel
        };
        self.buttons
            .paint(canvas, text, &cancel, c.cancel.x, c.cancel.y);
        self.buttons
            .paint(canvas, text, &act, c.action.x, c.action.y);
    }

    /// The capsule and the question.
    fn paint_capsule(
        &self,
        canvas: &mut Canvas<'_>,
        text: &mut Text,
        action: PowerAction,
        c: ConfirmLayout,
    ) {
        let s = *self.style();
        let rect = c.capsule;
        let radius = rect.height / 2;
        self.shadow.paint(canvas, rect, radius, shadow_ink(&s));
        canvas.fill_rounded_gradient(rect, radius, s.surface, s.surface, control_alpha(&s));
        canvas.stroke_rounded(
            rect,
            radius,
            px(1, self.scale).max(1),
            s.foreground,
            hairline_alpha(&s),
        );
        if s.dark && !s.high_contrast {
            canvas.edge_light(rect, radius, WHITE, StateColors::HIGHLIGHT);
        }
        if self.compact {
            return;
        }
        let em = self.em();
        let baseline = i64::from(rect.y) + text.metrics(em).baseline(rect.height);
        let clip = Span {
            x: rect.x,
            width: rect.width,
        };
        text.draw_tracked(
            canvas,
            None,
            action.question(),
            (em, Face::weight(CONTROL_WEIGHT), 0.0),
            i64::from(c.question_x),
            baseline,
            s.foreground,
            clip,
        );
    }
}
