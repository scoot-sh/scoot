//! The single writer of window-management state.
//!
//! The public surface is spread over a few files by concern:
//! [`World::handle_event`] lives in `events.rs`, [`World::handle_action`] in
//! `actions.rs`, and [`World::arrange`] in `arrange.rs`. The tree they all
//! operate on is in `tree.rs`, fullscreen's rules in `fullscreen.rs`,
//! maximized's in `maximize.rs` and
//! floating's in `floating.rs` (moving and resizing in `floating_move.rs`,
//! the drawing order in `floating_order.rs`), and how a covering dialog
//! takes its parent's focus in `dialog_focus.rs`.

mod actions;
mod arrange;
mod dialog_focus;
mod events;
mod floating;
mod floating_move;
mod floating_order;
mod fullscreen;
mod maximize;
mod output_cycle;
mod reconnect;
mod strip;
mod tree;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

pub use arrange::{Arrangement, Placement};
pub use floating_move::FloatingGeometry;
pub use reconnect::{
    AdopterView, ColumnSnapshot, EvictedOutput, OutputSnapshot, WorkspaceSnapshot,
};
pub use strip::{Strip, StripColumn};

use crate::config::Config;
use crate::geometry::Rect;
use crate::types::{OutputId, WindowId, WindowInfo};
use tree::{Output, Slot, WindowState};

/// What one output's workspace list looks like right now, as
/// [`World::workspaces`] reports it.
///
/// Positions, not identities. A workspace has no name and no stable id in
/// this core: it is the `n`-th workspace of an output for exactly as long as
/// the list keeps that shape, and leaving an emptied workspace drops it,
/// which renumbers every one after it. Anything that hands these numbers to a
/// client has to re-read them rather than remember them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Workspaces {
    /// How many workspaces the output has. At least one for any output
    /// [`World::workspaces`] reports, since an output always ends in exactly
    /// one empty workspace -- only [`Workspaces::default`], which stands for
    /// "before there was an output at all", has none.
    pub count: usize,
    /// Which of them is active, always `< count`.
    pub active: usize,
}

/// Where a window sits in the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Location {
    output: usize,
    workspace: usize,
    slot: Slot,
}

/// All window-management state, for every output.
#[derive(Debug, Default)]
pub struct World {
    config: Config,
    windows: HashMap<WindowId, WindowState>,
    outputs: Vec<Output>,
    focused_output: usize,
    /// Windows that opened, or were orphaned, while there was no output.
    unplaced: Vec<WindowId>,
    /// The most recently opened window's workspace scroll from just before
    /// its column went in: what floating it before it has drawn anything
    /// puts back (see `World::float_window`), so a dialog that floats as it
    /// maps leaves the strip exactly as it found it. Overwritten by every
    /// open; read only for the window it names.
    last_open: Option<(WindowId, i32)>,
    /// Buffers `arrange` computes a floating drawing order in (see
    /// `floating_order.rs`), kept so a frame that needs one allocates
    /// nothing. Not state: nothing reads it between arrangements.
    order_scratch: floating_order::OrderScratchCell,
    /// How many adoptions have been tagged: the next workspace origin id
    /// `remove_output` mints. Opaque to everyone but the shell, which maps
    /// each live one back to the connector name it filed the eviction under.
    next_origin: u64,
    /// Bumped whenever adoption tags move or clear, so a shell publishing
    /// per-workspace names can tell "the tags changed" without rebuilding
    /// them on every refresh. `remove_output` and `restore_output` are the
    /// only writers; workspace drops need no bump, because a drop always
    /// changes the workspace count the shell already compares.
    origin_revision: u64,
}

impl World {
    pub fn new(config: Config) -> Self {
        Self {
            config: config.validated(),
            ..Self::default()
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Replaces the layout tunables on a live world: what a config reload
    /// drives, since nothing else writes `config` after `new`.
    ///
    /// Validated exactly like `new`, so a reloaded gap gets the same clamp
    /// the startup one did. Scroll offsets are then re-normalised, the way
    /// every `reshape` action ends in `fix_view`: a gap change moves usable
    /// edges, and a `view_x` that was correct for the old gap can leave the
    /// focused column off screen under the new one.
    ///
    /// A shorter incoming `column_widths` clamps every live column preset
    /// into it (`min(preset, len - 1)`), the same clamp
    /// [`Config::validated`](crate::Config::validated) already applies to
    /// `default_column_width`. Clamping rather than a proportional remap, so
    /// no window silently changes relative size: only a column that would
    /// otherwise index past the end of the new list moves, and it lands on
    /// the nearest surviving width. (Validation keeps the list non-empty, so
    /// `len - 1` is always a valid index.) `arrange` then stays in range for
    /// whatever this was handed -- a longer list, or an equal one, leaves
    /// every preset untouched.
    pub fn set_config(&mut self, config: Config) {
        let config = config.validated();
        let last = config.column_widths.len() - 1;
        for column in self
            .outputs
            .iter_mut()
            .flat_map(|output| &mut output.workspaces)
            .flat_map(|workspace| &mut workspace.columns)
        {
            column.preset = column.preset.min(last);
        }
        self.config = config;
        self.fix_all_views();
    }

    pub fn focused_window(&self) -> Option<WindowId> {
        self.outputs
            .get(self.focused_output)?
            .active_workspace()
            .focused_window()
    }

    pub fn focused_output(&self) -> Option<OutputId> {
        self.outputs.get(self.focused_output).map(|o| o.id)
    }

    /// One output's id by its position in the output list (0-based, creation
    /// order -- the order `OutputAdded` arrived in), or `None` past the end.
    ///
    /// What the positional output actions
    /// ([`Action::FocusOutputIndex`](crate::Action::FocusOutputIndex))
    /// resolve through, and what a shell's already-there fast path compares
    /// against without allocating a `Vec` of every output to answer it.
    pub fn output_at(&self, index: usize) -> Option<OutputId> {
        self.outputs.get(index).map(|o| o.id)
    }

    pub fn window_info(&self, id: WindowId) -> Option<&WindowInfo> {
        self.windows.get(&id).map(|w| &w.info)
    }

    /// Every known window, ordered by id.
    pub fn windows(&self) -> Vec<(WindowId, &WindowInfo)> {
        let mut all: Vec<_> = self.windows.iter().map(|(&id, w)| (id, &w.info)).collect();
        all.sort_by_key(|(id, _)| *id);
        all
    }

    /// Every output and its *whole* area, reserved edges included -- this is
    /// the screen as a platform or an agent describes it. What windows are
    /// actually laid out within is [`World::usable_areas`].
    pub fn outputs(&self) -> Vec<(OutputId, Rect)> {
        self.outputs.iter().map(|o| (o.id, o.area)).collect()
    }

    /// Every output's usable area -- its whole area minus whatever the
    /// platform reserved at the edges (see
    /// [`Event::OutputUsableAreaChanged`](crate::Event::OutputUsableAreaChanged))
    /// -- in the same order as [`World::outputs`].
    ///
    /// This is the bound a shell should measure a window against; identical
    /// to `outputs`'s rectangles until something reserves space.
    pub fn usable_areas(&self) -> Vec<Rect> {
        self.outputs.iter().map(|o| o.usable).collect()
    }

    /// One output's usable area, or `None` if it isn't known.
    ///
    /// Beside [`World::usable_areas`] rather than folded into it because the
    /// callers differ in how often they run: this one answers "did the
    /// reserved area actually change?" on every commit a bar makes, which is
    /// once a second for a clock and once a frame for anything animated, and
    /// allocating a `Vec` of every output to answer it would be an
    /// allocation per bar frame.
    pub fn usable_area(&self, id: OutputId) -> Option<Rect> {
        self.outputs.iter().find(|o| o.id == id).map(|o| o.usable)
    }

    /// One output's workspaces: how many it has and which one is active.
    ///
    /// Both numbers are read from the same borrow, so they cannot disagree
    /// with each other the way two separate accessors could -- a caller
    /// publishing them (scoot's `ext-workspace-v1` support does) would
    /// otherwise be able to observe an active index that belongs to a
    /// different count than the one it just read.
    ///
    /// `None` for an output this core doesn't know about.
    pub fn workspaces(&self, id: OutputId) -> Option<Workspaces> {
        let output = self.outputs.iter().find(|o| o.id == id)?;
        Some(Workspaces {
            count: output.workspaces.len(),
            active: output.active,
        })
    }

    /// Which adoption each of one output's workspaces came from, if any, in
    /// workspace order -- what the shell composes `ext-workspace-v1` origin
    /// names and IPC's adopted flags from. `None` for an unknown output.
    ///
    /// A per-request path (a `windows` listing, a workspace refresh that
    /// already found the tags changed), never a per-frame one.
    pub fn workspace_origins(&self, id: OutputId) -> Option<Vec<Option<u64>>> {
        self.outputs
            .iter()
            .find(|o| o.id == id)
            .map(|o| o.workspaces.iter().map(|ws| ws.origin).collect())
    }

    /// Which output and workspace `id` sits on, and which adoption that
    /// workspace came from, if any. `None` for an unknown window or one
    /// waiting in `unplaced`.
    ///
    /// A per-request path like [`World::workspace_origins`].
    pub fn window_workspace(&self, id: WindowId) -> Option<(OutputId, usize, Option<u64>)> {
        let loc = self.locate(id)?;
        let output = self.outputs.get(loc.output)?;
        let origin = output.workspaces.get(loc.workspace)?.origin;
        Some((output.id, loc.workspace, origin))
    }

    /// Where `id` sits in its workspace's strip: its column (0-based, strip
    /// order; `None` for a floating window) and how many columns that strip
    /// holds. `None` for an unknown window or one waiting in `unplaced`.
    ///
    /// What a window switcher shows beside each window, the way a minimap
    /// does. A per-request path like [`World::window_workspace`] (read once
    /// per window when a switcher opens), never a per-frame one, and it
    /// allocates nothing.
    pub fn window_column(&self, id: WindowId) -> Option<(Option<usize>, usize)> {
        let loc = self.locate(id)?;
        let workspace = self
            .outputs
            .get(loc.output)?
            .workspaces
            .get(loc.workspace)?;
        let column = match loc.slot {
            Slot::Tiled { column, .. } => Some(column),
            Slot::Floating { .. } => None,
        };
        Some((column, workspace.columns.len()))
    }

    /// How many windows sit on each of one output's workspaces, in workspace
    /// order -- what a bar's occupancy indicator reads, and what IPC's
    /// `workspace` event publishes. Writes one count per workspace into
    /// `counts` (cleared first) and answers the output's active workspace
    /// index, so one call carries the whole snapshot. Counts every window
    /// the core placed there, tiled and floating alike -- the same set
    /// [`World::window_workspace`] locates, so this always agrees with a
    /// `windows` listing built from that.
    ///
    /// A per-refresh path (every `apply` with an occupancy subscriber),
    /// never per frame: it walks each workspace's columns and floating
    /// layer once, filling the caller's buffer rather than allocating, so
    /// a steady state costs no allocation at all. `None` for an output
    /// this core doesn't know about, leaving `counts` cleared.
    pub fn workspace_window_counts(&self, id: OutputId, counts: &mut Vec<usize>) -> Option<usize> {
        counts.clear();
        let output = self.outputs.iter().find(|o| o.id == id)?;
        counts.extend(output.workspaces.iter().map(|workspace| {
            workspace
                .columns
                .iter()
                .map(|column| column.windows.len())
                .sum::<usize>()
                + workspace.floating.len()
        }));
        Some(output.active)
    }

    /// [`World::origin_revision`]'s value: what a shell publishing
    /// per-workspace names compares (beside the workspace count) to learn
    /// the tags changed without rebuilding them.
    pub fn origin_revision(&self) -> u64 {
        self.origin_revision
    }

    /// Mints the next workspace origin id. Wrapping rather than panicking:
    /// exhausting it takes one adoption per `u64`, and a compositor crash
    /// takes every client's unsaved state with it.
    fn mint_origin(&mut self) -> u64 {
        let origin = self.next_origin;
        self.next_origin = self.next_origin.wrapping_add(1);
        self.origin_revision = self.origin_revision.wrapping_add(1);
        origin
    }

    /// Notes that adoption tags were cleared, for
    /// [`World::origin_revision`]'s readers.
    fn cleared_origin(&mut self) {
        self.origin_revision = self.origin_revision.wrapping_add(1);
    }

    fn output_index(&self, id: OutputId) -> Option<usize> {
        self.outputs.iter().position(|o| o.id == id)
    }

    fn locate(&self, id: WindowId) -> Option<Location> {
        self.outputs.iter().enumerate().find_map(|(output, o)| {
            o.workspaces.iter().enumerate().find_map(|(workspace, ws)| {
                ws.slot_of(id).map(|slot| Location {
                    output,
                    workspace,
                    slot,
                })
            })
        })
    }

    /// Opens a window as a new column right of focus on output `o` -- or,
    /// for a window that was already floating while it waited for an output
    /// (see `World::unplaced`), on top of that output's floating layer.
    fn place_window(&mut self, id: WindowId, o: usize, focus: bool) {
        let preset = self.config.default_column_width;
        let floating = self.windows.get(&id).is_some_and(|w| w.floating.is_some());
        let output = &mut self.outputs[o];
        let ws = output.active_workspace_mut();
        if floating {
            ws.push_floating(id, focus);
        } else {
            self.last_open = Some((id, ws.view_x));
            ws.insert_column(id, preset, focus);
        }
        output.normalize();
        if focus {
            self.focused_output = o;
        }
        self.fix_view(o);
        if floating {
            // Any centre it had was measured against an output that is gone.
            self.recentre_floating(&[id]);
        }
    }

    fn focus_location(&mut self, loc: Location) {
        let output = &mut self.outputs[loc.output];
        output.active = loc.workspace;
        let ws = output.active_workspace_mut();
        match loc.slot {
            Slot::Tiled { column, index } => ws.focus(column, index),
            Slot::Floating { index } => ws.focus_floating(index),
        }
        output.normalize();
        self.focused_output = loc.output;
        self.fix_view(loc.output);
    }

    /// Carries the focused window to the target output's active workspace,
    /// and follows it there.
    ///
    /// The focused window is always on the focused output (that is what
    /// [`World::focused_window`] reads), so the source is never in doubt.
    /// Unknown output ids are ignored like out-of-range workspace indices,
    /// moving with no window focused does nothing, and moving to the output
    /// the window is already on does nothing -- the same three early returns
    /// the workspace-index move makes. The window keeps its column preset
    /// across (a width choice, not a per-output state), lands right of the
    /// target's focused column like a newly opened window, and the source
    /// output keeps whatever neighbour focus `take` leaves behind. A floating
    /// window stays floating: on top of the target's floating layer, focused,
    /// and re-centred there.
    ///
    /// A fullscreen window leaves fullscreen on the way (see
    /// [`Action::ToggleFullscreen`](crate::Action::ToggleFullscreen)); an
    /// ignored move leaves it alone. A maximized window leaves maximized on
    /// the way too (see
    /// [`Action::ToggleMaximize`](crate::Action::ToggleMaximize)).
    fn move_focused_window_to_output(&mut self, target: OutputId) {
        let Some(t) = self.output_index(target) else {
            return;
        };
        let Some(id) = self.focused_window() else {
            return;
        };
        let Some(loc) = self.locate(id) else {
            return;
        };
        if loc.output == t {
            return;
        }
        self.drop_fullscreen(id);
        self.drop_maximize(id);
        let ws = &self.outputs[loc.output].workspaces[loc.workspace];
        let preset = match loc.slot {
            Slot::Tiled { column, .. } => Some(ws.columns[column].preset),
            Slot::Floating { .. } => None,
        };
        self.remove_window(loc);
        let target = self.outputs[t].active_workspace_mut();
        match preset {
            Some(preset) => target.insert_column(id, preset, true),
            None => {
                // Re-centred on the new output: a centre measured against the
                // old one's area means nothing on a screen of another size.
                if let Some(floating) = self.windows.get_mut(&id).and_then(|w| w.floating.as_mut())
                {
                    floating.anchor = None;
                }
                target.push_floating(id, true);
            }
        }
        self.outputs[t].normalize();
        self.focused_output = t;
        self.fix_view(t);
    }

    /// Moves keyboard focus to another output: its active workspace's
    /// focused window becomes the focused window -- or nothing does, when
    /// that workspace is empty, which is what "focused" already means on an
    /// output with no windows (see [`World::focused_window`]). An unknown
    /// id is ignored, so focus can never strand on an output that isn't
    /// there. Nothing structural changes, so there is nothing to normalize;
    /// the re-scroll keeps the newly focused column in view, the way every
    /// other action ends in `fix_view`.
    fn focus_output(&mut self, target: OutputId) {
        let Some(o) = self.output_index(target) else {
            return;
        };
        self.focused_output = o;
        self.fix_view(o);
    }

    /// Activates one specific workspace of one specific output, and moves
    /// keyboard focus there -- the output-targeted half of
    /// [`Action::FocusWorkspaceIndex`], with the same out-of-range rule (an
    /// index the output doesn't have does nothing, and the target output's
    /// list is what the index counts within).
    ///
    /// An unknown output does nothing at all -- not even moving focus --
    /// so a stale id can never strand focus on an output that isn't there.
    /// Otherwise focus always follows, even onto the already-active
    /// workspace: a bar click is an interaction with that monitor, the way a
    /// click on a window focuses its output. On the already-focused output
    /// this ends where [`Output::focus_workspace_index`] does, which is what
    /// makes it exactly [`Action::FocusWorkspaceIndex`] there.
    fn focus_output_workspace_index(&mut self, target: OutputId, index: usize) {
        let Some(o) = self.output_index(target) else {
            return;
        };
        if index >= self.outputs[o].workspaces.len() {
            return;
        }
        self.outputs[o].focus_workspace_index(index);
        self.focused_output = o;
        self.fix_view(o);
    }

    /// Takes a window out of the tree, tidying the workspaces behind it.
    fn remove_window(&mut self, loc: Location) {
        let output = &mut self.outputs[loc.output];
        let ws = &mut output.workspaces[loc.workspace];
        match loc.slot {
            Slot::Tiled { column, index } => {
                ws.take(column, index);
            }
            Slot::Floating { index } => {
                ws.take_floating(index);
            }
        }
        output.normalize();
        self.fix_view(loc.output);
    }
}
