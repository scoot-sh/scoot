//! Applying what a platform shell observed.

use super::World;
use super::reconnect::{AdopterView, Removal};
use super::tree::{Output, WindowState, Workspace};
use crate::geometry::{Rect, Size};
use crate::messages::Event;
use crate::types::{OutputId, WindowId, WindowInfo};

/// Pixels of disagreement ignored when learning minimums, so rounding and
/// fractional scaling don't read as a refusal to shrink.
const FRAME_TOLERANCE: i32 = 2;

impl World {
    /// Apply something a platform shell observed.
    ///
    /// Returns whether the event changed the arrangement in a way the shell
    /// has not yet pushed out. Only [`Event::FrameObserved`] can answer
    /// true: a frame that raised a window's learned minimum (re-scrolling
    /// its workspace) or moved a floating window. Every other event's caller
    /// already re-applies unconditionally, so they answer false -- the
    /// return is only meaningful for frames, and exists so the shell can
    /// apply exactly when a frame changed something, never per commit
    /// unconditionally (commits arrive at frame rate).
    pub fn handle_event(&mut self, event: Event) -> bool {
        // Frames and usable-area reports arrive at frame rate and move no
        // focus and no fullscreen or maximized state: they skip the settle.
        let settles = !matches!(
            event,
            Event::FrameObserved { .. } | Event::OutputUsableAreaChanged { .. }
        );
        let changed = self.apply_event(event);
        if settles {
            self.settle_dialog_focus();
        }
        changed
    }

    /// [`World::handle_event`] before focus settles on a covering dialog.
    fn apply_event(&mut self, event: Event) -> bool {
        match event {
            Event::OutputAdded { id, area } | Event::OutputChanged { id, area } => {
                self.upsert_output(id, area);
                false
            }
            Event::OutputUsableAreaChanged { id, area } => {
                self.set_usable_area(id, area);
                false
            }
            Event::OutputRemoved { id } => {
                self.remove_output(id);
                false
            }
            Event::WindowOpened {
                id,
                info,
                output,
                focus,
            } => {
                self.open_window(id, info, output, focus);
                false
            }
            Event::WindowChanged { id, info } => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.info = info;
                    self.fix_all_views();
                }
                false
            }
            Event::WindowClosed { id } => {
                self.close_window(id);
                false
            }
            Event::FrameObserved {
                id,
                requested,
                actual,
            } => self.learn_from_frame(id, requested, actual),
            Event::FocusObserved { id } => {
                if let Some(loc) = self.locate(id) {
                    self.focus_location(loc);
                    self.settle_fullscreen();
                    self.settle_maximize();
                }
                false
            }
            Event::FullscreenRequested { id, fullscreen } => {
                self.set_fullscreen(id, fullscreen);
                false
            }
            Event::MaximizeRequested { id, maximized } => {
                self.set_maximize(id, maximized);
                false
            }
            Event::FloatingRequested { id, floating, size } => {
                self.set_floating(id, floating, size);
                false
            }
        }
    }

    /// Forgets a window and takes it out of the tree. A focused floating
    /// window hands focus back to its parent when it can (see
    /// `World::refocus_after_floating_close`).
    fn close_window(&mut self, id: WindowId) {
        let Some(window) = self.windows.remove(&id) else {
            return;
        };
        self.unplaced.retain(|&w| w != id);
        if self.last_open.is_some_and(|(opened, _)| opened == id) {
            self.last_open = None;
        }
        let Some(loc) = self.locate(id) else {
            return;
        };
        // Decided before the removal, which may normalize the workspace list
        // (see `World::refocus_target`).
        let refocus = self.refocus_target(loc, window.info.parent);
        self.remove_window(loc);
        if let Some(parent) = refocus {
            self.refocus_after_floating_close(loc.output, loc.workspace, parent);
        }
    }

    /// Adds an output, or updates its area if it is already known.
    fn upsert_output(&mut self, id: OutputId, area: Rect) {
        if let Some(o) = self.output_index(id) {
            let changed = self.outputs[o].area != area;
            self.outputs[o].set_area(area);
            self.fix_view(o);
            if changed {
                let floating = self.floating_on_output(o);
                self.recentre_floating_on_output(o, &floating);
            }
            return;
        }
        self.outputs.push(Output::new(id, area));
        let o = self.outputs.len() - 1;
        for window in std::mem::take(&mut self.unplaced) {
            self.place_window(window, o, false);
        }
    }

    /// Narrows an output's usable area to what the platform left over.
    ///
    /// Only re-scrolls when the area really changed: a bar that repeats its
    /// exclusive zone on every frame it draws (the common case -- a clock
    /// redraws once a second) must not cost a re-layout each time.
    fn set_usable_area(&mut self, id: OutputId, area: Rect) {
        let Some(o) = self.output_index(id) else {
            return;
        };
        if self.outputs[o].set_usable(area) {
            self.fix_view(o);
        }
    }

    /// The removed output's workspaces join the focused output, after its own.
    /// With no output left to take them, their windows wait, as single
    /// columns, for the next output.
    ///
    /// When the session was looking at the removed output, its view follows:
    /// the adopter activates the adopted workspace that held the focused
    /// window (or the one at the removed output's active position, when
    /// nothing there had focus) and keeps focus on it. The adopter's own
    /// previous workspace keeps its index, one keystroke away. When focus was
    /// elsewhere, nothing on the adopter changes, as before -- a monitor
    /// dropping in standby while the user works on the panel leaves the
    /// panel exactly as it was.
    ///
    /// Answers what it did with them: the adopter, if any, the workspace
    /// index in it the adopted block starts at (a report for the shell's
    /// events: [`World::restore_output`](super::World::restore_output) finds
    /// the block by the tags `adopt` put on it, not by this index), the
    /// opaque origin the adoption minted, and where the adopter was looking
    /// before.
    pub(super) fn remove_output(&mut self, id: OutputId) -> Removal {
        let Some(o) = self.output_index(id) else {
            return Removal {
                adopted_by: None,
                adopted_at: 0,
                origin: None,
                adopter_active: None,
            };
        };
        // Decided before the removal: was the session looking at this
        // output, and at which window and workspace.
        let focused_here = self.focused_output == o;
        let focused_wid = focused_here.then(|| self.focused_window()).flatten();
        let removed_active = self.outputs[o].active;
        let removed = self.outputs.remove(o);
        if self.focused_output > o {
            self.focused_output -= 1;
        }
        self.focused_output = self
            .focused_output
            .min(self.outputs.len().saturating_sub(1));
        let target = self.focused_output;
        // Re-centred once they are on the output that takes them (see
        // `World::recentre_floating`); unplaced ones are handled by
        // `World::place_window` when an output appears.
        let floating: Vec<WindowId> = removed
            .workspaces
            .iter()
            .flat_map(|ws| ws.floating.iter().copied())
            .collect();
        // Minted only when something actually moves: an empty adoption tags
        // nothing.
        let origin = removed
            .workspaces
            .iter()
            .any(|ws| !ws.is_empty())
            .then(|| self.mint_origin());
        // Where the removed output was looking, in its own terms: the
        // ordinal of its active workspace among its non-empty ones, for the
        // no-focused-window fallback below.
        let mut nonempty_before = 0;
        let mut nonempty_total = 0;
        for (index, ws) in removed.workspaces.iter().enumerate() {
            if !ws.is_empty() {
                if index < removed_active {
                    nonempty_before += 1;
                }
                nonempty_total += 1;
            }
        }
        match self.outputs.get_mut(target) {
            Some(output) => {
                // Before the adopt: the adopted block starts where the
                // trailing empty workspace is now. Every output ends in
                // exactly one (`Output::normalize`), so this always has one
                // to read.
                let adopted_at = output.workspaces.len() - 1;
                let adopted_by = output.id;
                // The adopter's view before the switch below, read before
                // the adopt moves it.
                let before_switch = output.active;
                output.adopt(removed.workspaces, origin.unwrap_or(0));
                // How many workspaces in front of `end` the switch's
                // normalize will drop: every inactive empty one. The
                // adopted workspaces are never empty, and the switch moves
                // the active workspace into the block, so these are exactly
                // the positions the block shifts by.
                let dropped_before = |workspaces: &[Workspace], end: usize| {
                    workspaces[..end.min(workspaces.len())]
                        .iter()
                        .filter(|ws| ws.is_empty())
                        .count()
                };
                let mut adopted_here = adopted_at;
                let mut adopter_active = None;
                // The switch itself: the session was looking at the removed
                // output, so the adopter shows the adopted workspace that
                // held the focused window and keeps focus on it. Otherwise
                // nothing on the adopter changes.
                if focused_here && nonempty_total > 0 {
                    // The previous view, for the restore to return to. A
                    // trailing sitter goes back to the trailing empty; an
                    // emptied workspace the switch drops has no view to
                    // return to; anything else is marked, for the restore to
                    // find again however the list has been renumbered by
                    // then (keeping a mark an earlier switch away from it
                    // left, which that record still names).
                    let trailing = output.workspaces.len() - 1;
                    let view = before_switch
                        + if before_switch == adopted_at {
                            nonempty_total
                        } else {
                            0
                        };
                    if view == trailing {
                        adopter_active = Some(AdopterView::Trailing);
                    } else {
                        if let Some(origin) = origin.filter(|_| !output.workspaces[view].is_empty())
                        {
                            let mark = *output.workspaces[view].view_mark.get_or_insert(origin);
                            adopter_active = Some(AdopterView::Marked(mark));
                        }
                        adopted_here = adopted_at - dropped_before(&output.workspaces, adopted_at);
                    }
                    match focused_wid
                        .and_then(|wid| self.locate(wid))
                        .filter(|loc| loc.output == target)
                    {
                        Some(loc) => self.focus_location(loc),
                        // No focused window (the removed output's active
                        // workspace was empty): show the adopted workspace
                        // at the position the session was looking at.
                        None => {
                            let switch_to = adopted_at + nonempty_before.min(nonempty_total - 1);
                            self.outputs[target].focus_workspace_index(switch_to);
                            self.fix_view(target);
                        }
                    }
                }
                self.fix_view(target);
                self.recentre_floating_on_output(target, &floating);
                Removal {
                    adopted_by: Some(adopted_by),
                    adopted_at: adopted_here,
                    origin,
                    adopter_active,
                }
            }
            None => {
                self.unplaced.extend(removed.into_windows());
                Removal {
                    adopted_by: None,
                    adopted_at: 0,
                    origin: None,
                    adopter_active: None,
                }
            }
        }
    }

    fn open_window(
        &mut self,
        id: WindowId,
        info: WindowInfo,
        output: Option<OutputId>,
        focus: bool,
    ) {
        if self.windows.contains_key(&id) {
            return;
        }
        self.windows.insert(id, WindowState::new(info));
        let target = output
            .and_then(|o| self.output_index(o))
            .or_else(|| (!self.outputs.is_empty()).then_some(self.focused_output));
        match target {
            Some(o) => self.place_window(id, o, focus),
            None => self.unplaced.push(id),
        }
    }

    /// Raises a window's learned minimum when it settled larger than it was
    /// asked to be, capped to the usable area of its output.
    ///
    /// Returns whether the frame changed the arrangement: a raised minimum
    /// (which re-scrolls the workspace) or a moved floating window. The
    /// shell applies exactly then, never per frame unconditionally.
    ///
    /// Not while the window is fullscreen or maximized: a frame sized for the
    /// whole output (or the usable area) says nothing about how narrow the
    /// window can be in its column, and learning from one would widen that
    /// column for good once it leaves.
    ///
    /// Nor while it floats: a floating window's frame is the size it chose,
    /// not a refusal to take one the strip asked for. What it drew is kept
    /// for every window (`WindowState::drawn`), which is what a floating
    /// window is placed at.
    fn learn_from_frame(&mut self, id: WindowId, requested: Size, actual: Size) -> bool {
        let Some(window) = self.windows.get_mut(&id) else {
            return false;
        };
        let drawn = Size::new(actual.w.max(0), actual.h.max(0));
        // Read off the borrow already held, not with a second map lookup:
        // this runs per commit, at frame rate, and a floating window's
        // steady state must stay a no-op (see `flush_window_commits`).
        let before = window
            .floating
            .map(|floating| (window.drawn, floating.request));
        window.drawn = drawn;
        if window.floating.is_some() {
            // A fullscreen or maximized frame is the output's (or usable
            // area's) size by design, not a window too large for its usable
            // area.
            if window.fullscreen.is_none() && window.maximized.is_none() {
                self.floating_frame(id, actual);
            }
            return self.floating_size(id) != before;
        }
        if self.is_fullscreen(id) || self.is_maximized(id) {
            return false;
        }
        let Some(loc) = self.locate(id) else {
            return false;
        };
        // `usable`, not `area`: the cap is "as large as this window could
        // legitimately be", and a window can never legitimately fill the
        // strip a bar reserved.
        let limit = self.outputs[loc.output]
            .usable
            .inset(self.config.gap)
            .size();
        let Some(window) = self.windows.get_mut(&id) else {
            return false;
        };
        let learn = |requested: i32, actual: i32, current: i32, limit: i32| {
            if actual > requested + FRAME_TOLERANCE {
                actual.min(limit).max(current)
            } else {
                current
            }
        };
        let learned = Size::new(
            learn(requested.w, actual.w, window.learned_min.w, limit.w),
            learn(requested.h, actual.h, window.learned_min.h, limit.h),
        );
        if learned != window.learned_min {
            window.learned_min = learned;
            self.fix_all_views();
            return true;
        }
        false
    }
}
