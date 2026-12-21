//! Applying what a user or agent asked for.

use super::World;
use super::output_cycle::neighbour_output;
use super::tree::Output;
use crate::messages::{Action, Effect};
use crate::types::WindowId;

impl World {
    /// Apply something a user or agent asked for. Returns the imperative
    /// leftovers for the shell; placement is read back through
    /// [`World::arrange`].
    pub fn handle_action(&mut self, action: Action) -> Vec<Effect> {
        let effects = self.apply_action(action);
        self.settle_dialog_focus();
        effects
    }

    /// [`World::handle_action`] before focus settles on a covering dialog.
    fn apply_action(&mut self, action: Action) -> Vec<Effect> {
        let presets = self.config.column_widths.len();
        // A focused floating window leaves the strip's actions no column to act
        // on (see `Action::ToggleFloating`): the two focus steps act on the
        // floating layer instead, and the rest do nothing.
        if self.floating_has_focus() {
            match action {
                // Leave the floating layer for the strip, without stepping
                // (unless that lands under the dialog being left).
                Action::FocusColumn(dir) => self.leave_floating_focus(dir),
                Action::FocusWindow(dir) => self.vertical_floating_focus(dir),
                Action::MoveColumn(_)
                | Action::MoveWindow(_)
                | Action::ConsumeOrExpel(_)
                | Action::CycleColumnWidth
                | Action::SetColumnWidth(_) => {}
                other => return self.handle_any_focus(other, presets),
            }
            self.settle_fullscreen();
            self.settle_maximize();
            return Vec::new();
        }
        self.handle_any_focus(action, presets)
    }

    /// Every action, applied with the strip's focus -- and the ones that do
    /// not care where focus is, applied either way.
    fn handle_any_focus(&mut self, action: Action, presets: usize) -> Vec<Effect> {
        match action {
            Action::FocusColumn(dir) => {
                self.reshape(|o| o.active_workspace_mut().focus_column(dir))
            }
            Action::ScrollViewToColumn(index) => self.scroll_view_to_column(index),
            Action::MoveColumn(dir) => self.reshape(|o| o.active_workspace_mut().move_column(dir)),
            Action::FocusWindow(dir) => {
                self.reshape(|o| o.active_workspace_mut().focus_window(dir))
            }
            Action::MoveWindow(dir) => self.reshape(|o| o.active_workspace_mut().move_window(dir)),
            Action::ConsumeOrExpel(dir) => {
                let focused = self.focused_window();
                let mut moved = false;
                self.reshape(|o| moved = o.active_workspace_mut().consume_or_expel(dir));
                if moved && let Some(id) = focused {
                    self.leave_fullscreen_for_move(id);
                    self.leave_maximize_for_move(id);
                }
            }
            Action::CycleColumnWidth => {
                // Ignored while the focused window is maximized: the preset is restored
                // untouched on leave (see `Action::ToggleMaximize`), so stepping it
                // underneath would only surprise.
                if !self
                    .focused_window()
                    .is_some_and(|id| self.is_maximized(id))
                {
                    self.forget_learned_widths();
                    self.reshape(|o| o.active_workspace_mut().cycle_preset(presets));
                }
            }
            Action::SetColumnWidth(index) => {
                // The range check is repeated here so an ignored index changes nothing,
                // not even learned widths: `forget_learned_widths` would otherwise narrow
                // a column whose preset never moved.
                // Ignored while maximized, like the cycling case above.
                if !self
                    .focused_window()
                    .is_some_and(|id| self.is_maximized(id))
                    && index < presets
                {
                    self.forget_learned_widths();
                    self.reshape(|o| o.active_workspace_mut().set_preset(index, presets));
                }
            }
            Action::FocusWorkspace(dir) => self.reshape(|o| o.focus_workspace(dir)),
            // Indexes the focused output's workspaces. With several outputs that is
            // ambiguous; `World::workspaces` has the same caveat.
            Action::FocusWorkspaceIndex(index) => self.reshape(|o| o.focus_workspace_index(index)),
            // Can't go through `reshape`, which only touches the focused output's
            // tree and never moves focus to another output (see the action's doc).
            Action::FocusOutputWorkspaceIndex { output, index } => {
                self.focus_output_workspace_index(output, index)
            }
            Action::MoveWindowToWorkspace(dir) => {
                let mut moved = None;
                self.reshape(|o| moved = o.move_focused_window_to_workspace(dir));
                if let Some(id) = moved {
                    self.leave_fullscreen_for_move(id);
                    self.leave_maximize_for_move(id);
                }
            }
            Action::MoveWindowToWorkspaceIndex(index) => {
                let mut moved = None;
                self.reshape(|o| moved = o.move_focused_window_to_workspace_index(index));
                if let Some(id) = moved {
                    self.leave_fullscreen_for_move(id);
                    self.leave_maximize_for_move(id);
                }
            }
            // Cross-output: these cannot go through `reshape`, which only
            // touches the focused output's tree.
            Action::MoveFocusedWindowToOutput(id) => self.move_focused_window_to_output(id),
            Action::FocusOutput(id) => self.focus_output(id),
            // The index counts outputs in creation order (the order `OutputAdded`
            // arrived in). Out of range does nothing, like an unknown id.
            Action::MoveFocusedWindowToOutputIndex(index) => {
                if let Some(id) = self.output_at(index) {
                    self.move_focused_window_to_output(id);
                }
            }
            Action::FocusOutputIndex(index) => {
                if let Some(id) = self.output_at(index) {
                    self.focus_output(id);
                }
            }
            // The neighbour in the geometry-order ring (see `output_cycle`), wrapping.
            // With one output there is none and both do nothing.
            Action::FocusOutputDirection(direction) => {
                if let Some(focused) = self.focused_output()
                    && let Some(id) = neighbour_output(&self.outputs, focused, direction)
                {
                    self.focus_output(id);
                }
            }
            Action::MoveWindowToOutputDirection(direction) => {
                if let Some(focused) = self.focused_output()
                    && let Some(id) = neighbour_output(&self.outputs, focused, direction)
                {
                    self.move_focused_window_to_output(id);
                }
            }
            Action::FocusWindowId(id) => {
                if let Some(loc) = self.locate(id) {
                    self.focus_location(loc);
                }
            }
            Action::ToggleFullscreen => self.toggle_fullscreen(),
            Action::SetFullscreen { id, fullscreen } => self.set_fullscreen(id, fullscreen),
            Action::ToggleMaximize => self.toggle_maximize(),
            Action::SetMaximized { id, maximized } => self.set_maximize(id, maximized),
            Action::ToggleFloating => self.toggle_floating(),
            Action::SetFloating { id, floating } => self.set_floating(id, floating, None),
            Action::ToggleFloatingFocus => self.toggle_floating_focus(),
            Action::MoveFloating { id, x, y } => self.move_floating(id, x, y),
            Action::ResizeFloating { id, size, edges } => self.resize_floating(id, size, edges),
            Action::CloseFocused => {
                return self
                    .focused_window()
                    .map(Effect::Close)
                    .into_iter()
                    .collect();
            }
            Action::Spawn(command) => return vec![Effect::Spawn(command)],
            // Kept out of `Spawn`: the core names no terminal, shell or pager (the
            // `scoot` crate's `show_keymap` module does), and the pager pipeline has
            // no `[binds]` spelling that parses back (see `Action::ShowKeymap`).
            Action::ShowKeymap => return vec![Effect::ShowKeymap],
            Action::Quit => return vec![Effect::Quit],
        }
        self.settle_fullscreen();
        self.settle_maximize();
        Vec::new()
    }

    /// A move carried the focused window somewhere new: it leaves fullscreen
    /// (without the scroll restore, which described the layout it left), and
    /// the output it is on now re-scrolls around its narrower column.
    fn leave_fullscreen_for_move(&mut self, id: WindowId) {
        if self.is_fullscreen(id) {
            self.drop_fullscreen(id);
            if let Some(loc) = self.locate(id) {
                self.fix_view(loc.output);
            }
        }
    }

    /// [`World::leave_fullscreen_for_move`]'s half for maximized: the same
    /// moves that end fullscreen end maximized (see
    /// [`Action::ToggleMaximize`](crate::Action::ToggleMaximize)).
    fn leave_maximize_for_move(&mut self, id: WindowId) {
        if self.is_maximized(id) {
            self.drop_maximize(id);
            if let Some(loc) = self.locate(id) {
                self.fix_view(loc.output);
            }
        }
    }

    /// Changes the focused output's tree, then scrolls focus back into view.
    fn reshape(&mut self, change: impl FnOnce(&mut Output)) {
        let o = self.focused_output;
        if let Some(output) = self.outputs.get_mut(o) {
            change(output);
            self.fix_view(o);
        }
    }

    /// Choosing a width on purpose overrides any widths learned from frames.
    fn forget_learned_widths(&mut self) {
        let Some(column) = self
            .outputs
            .get(self.focused_output)
            .and_then(|o| o.active_workspace().focused_column())
        else {
            return;
        };
        for id in &column.windows {
            if let Some(window) = self.windows.get_mut(id) {
                window.learned_min.w = 0;
            }
        }
    }
}
