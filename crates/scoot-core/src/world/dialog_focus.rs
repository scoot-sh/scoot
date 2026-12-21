//! A fullscreen or maximized dialog takes its parent's focus.
//!
//! A floating dialog is drawn above its parent (see `floating_order.rs`).
//! A fullscreen one -- or a maximized one, over a parent that is not
//! fullscreen -- covers the parent, so focus left on the parent would send
//! keys, the close bind and IPC to a window that cannot be seen, behind the
//! modal dialog blocking it. So wherever focus lands, it moves on to the
//! covering dialog: [`World::settle_dialog_focus`] runs after every action
//! and every event that can move focus or change what covers it, for every
//! output's active workspace (an output's own focus is what it shows). The
//! focused window is then always the one on top.
//!
//! The focus steps that would land on a covered window only to bounce back
//! skip it instead: cycling the floating layer passes over it, and from the
//! dialog covering the strip's focused window a column step goes on to the
//! neighbouring column and a vertical step to the window above or below in
//! the column, so the opposite step comes back.

use super::World;
use super::floating::MAX_PARENT_WALK;
use super::floating_order::OrderScratch;
use super::tree::Workspace;
use crate::messages::{Horizontal, Vertical};
use crate::types::WindowId;

impl World {
    /// The stack index of the dialog covering `focused` on `ws`: of its
    /// floating descendants that are fullscreen -- or maximized, unless
    /// `focused` is fullscreen (a maximized dialog fills only the usable
    /// area, above a fullscreen parent that stays visible around it) -- the
    /// one drawn on top. Being on top, it has no covering dialog of its own,
    /// so one step settles focus.
    ///
    /// Cost: one map lookup per floating window, plus the drawing order
    /// (allocation-free, O(n log n)) only when one of them is fullscreen or
    /// maximized.
    pub(super) fn covering_dialog(&self, ws: &Workspace, focused: WindowId) -> Option<usize> {
        let parent_fullscreen = self.is_fullscreen(focused);
        let covers = |id: WindowId| {
            id != focused
                && self.windows.get(&id).is_some_and(|window| {
                    window.fullscreen.is_some()
                        || (!parent_fullscreen && window.maximized.is_some())
                })
        };
        if !ws.floating.iter().any(|&id| covers(id)) {
            return None;
        }
        // Reentrancy cannot happen (nothing here arranges); the fallback is
        // there so a future caller costs an allocation, never a panic.
        let mut fresh = OrderScratch::default();
        let mut held = self.order_scratch.try_borrow_mut();
        let scratch = match held.as_deref_mut() {
            Ok(scratch) => scratch,
            Err(_) => &mut fresh,
        };
        // Descent at any depth through floating dialogs, and through tiled
        // windows as `descends_from` walks them: the drawing order's own
        // reading of "a dialog of `focused`".
        self.drawing_order(ws, Some(focused), scratch);
        scratch.order.iter().rev().copied().find(|&index| {
            scratch.dialog_of_covering[index]
                && ws.floating.get(index).is_some_and(|&id| covers(id))
        })
    }

    /// Moves every output's focus off a window its own dialog covers, onto
    /// that dialog (see the module doc). Never leaves an output without
    /// focus: it only ever moves focus to a window there.
    ///
    /// Bounded: one step settles a dialog tree linked through floating
    /// windows, a second one a dialog whose link runs through a tiled window
    /// (drawn by its stack place, not above the dialog it descends from), and
    /// parent links that loop (each window the other's dialog) stop after
    /// [`MAX_PARENT_WALK`] steps on one of them.
    pub(super) fn settle_dialog_focus(&mut self) {
        for o in 0..self.outputs.len() {
            for _ in 0..MAX_PARENT_WALK {
                let ws = self.outputs[o].active_workspace();
                let Some(index) = ws
                    .focused_window()
                    .and_then(|focused| self.covering_dialog(ws, focused))
                else {
                    break;
                };
                // The strip's focus, and so its view, stays as it is.
                self.outputs[o].active_workspace_mut().focus_floating(index);
            }
        }
    }

    /// The floating layer's focus step (see `Workspace::cycle_floating`),
    /// passing over windows a dialog of their own covers: focusing one would
    /// only move focus on to its dialog, which with `Up` undoes the step
    /// for good. At most [`MAX_PARENT_WALK`] windows are passed over per
    /// step, so a pathological stack costs a bounded step (the next one goes
    /// on from there).
    pub(super) fn cycle_floating_focus(&mut self, dir: Vertical) {
        let o = self.focused_output;
        if o >= self.outputs.len() {
            return;
        }
        for _ in 0..MAX_PARENT_WALK {
            self.outputs[o].active_workspace_mut().cycle_floating(dir);
            let ws = self.outputs[o].active_workspace();
            let covered = ws
                .floating
                .last()
                .is_some_and(|&top| self.covering_dialog(ws, top).is_some());
            if !covered {
                break;
            }
        }
        self.fix_view(o);
    }

    /// Whether the focused output's focus is on the dialog covering its
    /// strip's focused window: leaving the floating layer for the strip as
    /// it stands would only come straight back to it.
    fn focus_covers_strip_window(&self) -> bool {
        let Some(ws) = self
            .outputs
            .get(self.focused_output)
            .map(|o| o.active_workspace())
        else {
            return false;
        };
        let top = ws.floating.last().copied();
        ws.floating_has_focus()
            && top.is_some()
            && ws.strip_focused_window().is_some_and(|strip| {
                self.covering_dialog(ws, strip)
                    .and_then(|index| ws.floating.get(index).copied())
                    == top
            })
    }

    /// Leaves the floating layer for the strip without stepping (see
    /// `Action::FocusColumn`) -- unless focus is on the dialog covering the
    /// strip's focused window, which would take it straight back: then the
    /// step goes on to the neighbouring column.
    pub(super) fn leave_floating_focus(&mut self, dir: Horizontal) {
        let covers = self.focus_covers_strip_window();
        self.toggle_floating_focus();
        if covers {
            let o = self.focused_output;
            self.outputs[o].active_workspace_mut().focus_column(dir);
            self.fix_view(o);
        }
    }

    /// The vertical focus step with a floating window focused: it cycles the
    /// floating layer (`cycle_floating_focus`) -- unless focus is on the
    /// dialog covering the strip's focused window and that window has a
    /// neighbour in its column that way. Then the step goes there, so a
    /// vertical step that landed on the dialog is undone by the opposite one.
    pub(super) fn vertical_floating_focus(&mut self, dir: Vertical) {
        let o = self.focused_output;
        let moves = self.focus_covers_strip_window()
            && self.outputs[o]
                .active_workspace()
                .focused_column()
                .is_some_and(|column| match dir {
                    Vertical::Up => column.focused > 0,
                    Vertical::Down => column.focused + 1 < column.windows.len(),
                });
        if !moves {
            self.cycle_floating_focus(dir);
            return;
        }
        // Within the column, so the view stays: a fullscreen or maximized
        // window left behind is ended, and re-scrolled, by `settle_fullscreen`
        // and `settle_maximize`.
        let ws = self.outputs[o].active_workspace_mut();
        ws.floating_focused = false;
        ws.focus_window(dir);
    }
}
