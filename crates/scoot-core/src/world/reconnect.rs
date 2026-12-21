//! Giving a reconnected output its workspaces back.
//!
//! When an output goes away its workspaces are adopted by the focused output
//! ([`World::remove_output`](super::World::remove_output), in `events.rs`),
//! and they stay there. When the same monitor comes back, the shell hands
//! those workspaces back with [`World::restore_output`]: the same workspaces,
//! active index and column order -- but only for the windows that are still
//! where the adoption put them. A window the user has since moved elsewhere
//! by hand stays where it is, and a closed window drops out.
//!
//! The shell (which owns connector identity -- a Wayland concept this core
//! must not know) records the [`EvictedOutput`] [`World::evict_output`]
//! answers keyed by that identity, and hands it back when an output with a
//! matching identity is added. The core's half goes by workspace identity,
//! not position: `adopt` tags each adopted workspace with the record it
//! belongs to and its place in that record
//! ([`Adoption`](super::tree::Adoption)), so another monitor's block going
//! home first, or a workspace emptying out in front, renumbers the adopter's
//! list without losing anything. A window counts as unmoved while it is on
//! the workspace the adoption put it on, in the same layer, and anything else
//! -- a hand move, a close -- keeps it where it is. That bias is deliberate:
//! failing to restore a window leaves it one move away, while yanking a
//! window the user arranged would undo their work.

use super::World;
use super::tree::{Adoption, Column, Slot, Workspace};
use crate::types::{OutputId, WindowId};

/// One column as it was when its output went away: its windows in order, the
/// width preset they shared, and which window had focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnSnapshot {
    pub windows: Vec<WindowId>,
    pub preset: usize,
    pub focused: usize,
}

/// One workspace as it was when its output went away: its columns in order
/// with the focused column, and its floating layer bottom-first with whether
/// it had focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceSnapshot {
    pub columns: Vec<ColumnSnapshot>,
    pub focused: usize,
    pub floating: Vec<WindowId>,
    pub floating_focused: bool,
}

/// An output's workspaces as they were when it went away: the non-empty ones
/// in order (the adoption drops empties, so this is what actually moved), and
/// the output's active index. The index counts within the full list the
/// output had -- trailing empty workspace included -- so restoring clamps it
/// rather than trusting it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputSnapshot {
    pub workspaces: Vec<WorkspaceSnapshot>,
    pub active: usize,
}

/// Everything [`World::evict_output`] reports about one removed output: what
/// left, who adopted it, and where the adopted block starts in the adopter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvictedOutput {
    pub snapshot: OutputSnapshot,
    pub adopted_by: Option<OutputId>,
    /// The workspace index in the adopter the adopted block started at, in
    /// the list as the removal left it (after its focus switch and its
    /// normalize). `0` with no adopter (the windows wait in `unplaced`
    /// instead). A report for the shell's events, not where the block is
    /// later: the restore finds the block by its tags.
    pub adopted_at: usize,
    /// The opaque id this adoption minted: the origin the adopted workspaces
    /// were tagged with, for the shell to map back to a connector name, and
    /// the id their [`Adoption`](super::tree::Adoption) tags carry. `None`
    /// when nothing was adopted.
    pub origin: Option<u64>,
    /// Where the adopter was looking before the adoption, for the restore to
    /// return to. `None` when the removal switched nothing (focus was
    /// elsewhere, so the adopter never moved) or when the view workspace was
    /// emptied and the switch dropped it -- in both cases the restore leaves
    /// the adopter's active workspace alone.
    pub adopter_active: Option<AdopterView>,
}

/// Where the adopter was looking before an adoption.
///
/// A mark on the workspace itself rather than an index, deliberately:
/// another monitor's block going home, or a workspace emptying out, renumbers
/// the adopter's list before this record's restore runs, and an index would
/// then land on a workspace the user was not looking at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdopterView {
    /// The workspace carrying this mark: the restore activates it while it
    /// is still on the adopter, and leaves the view alone once it is gone.
    Marked(u64),
    /// The trailing empty workspace: the restore activates whatever the
    /// trailing empty workspace is then.
    Trailing,
}

/// What [`World::remove_output`](super::World::remove_output) did with the
/// removed output's workspaces. The event path drops it; `evict_output`
/// keeps it.
pub(super) struct Removal {
    pub(super) adopted_by: Option<OutputId>,
    pub(super) adopted_at: usize,
    pub(super) origin: Option<u64>,
    pub(super) adopter_active: Option<AdopterView>,
}

/// One window still where the adoption put it, on its way back: its position
/// on the adopter *now* for the take (a workspace, then a column and an index
/// down it, or a floating-stack index).
struct Carry {
    wid: WindowId,
    ws: usize,
    column: Option<usize>,
    index: usize,
}

/// One snapshot workspace with only the windows still in place: rebuilt
/// columns (windows kept, preset, the snapshot's focused window and its
/// index), the snapshot's focused column, and the kept floating windows.
struct Rebuilt {
    columns: Vec<RebuiltColumn>,
    focused: usize,
    focused_wid: Option<WindowId>,
    floating: Vec<WindowId>,
    floating_focused: bool,
}

struct RebuiltColumn {
    windows: Vec<WindowId>,
    preset: usize,
    focused: usize,
    focused_wid: Option<WindowId>,
}

impl World {
    /// Removes output `id` like [`Event::OutputRemoved`](crate::Event), and
    /// answers what left and where it went -- the record the shell keeps
    /// keyed by connector identity until the monitor comes back. `None` for
    /// an unknown output, which changes nothing.
    pub fn evict_output(&mut self, id: OutputId) -> Option<EvictedOutput> {
        let evicted = self.evict(id);
        // The adopter may now show a workspace that was not shown before (the
        // removed output's active one, when focus was elsewhere), where a
        // dialog may have gone fullscreen over the window that has its focus.
        self.settle_dialog_focus();
        evicted
    }

    fn evict(&mut self, id: OutputId) -> Option<EvictedOutput> {
        let o = self.output_index(id)?;
        let snapshot = self.snapshot_output_index(o);
        let removal = self.remove_output(id);
        Some(EvictedOutput {
            snapshot,
            adopted_by: removal.adopted_by,
            adopted_at: removal.adopted_at,
            origin: removal.origin,
            adopter_active: removal.adopter_active,
        })
    }

    /// Moves an evicted output's workspaces onto output `id` -- the output
    /// added for the returning monitor -- for every window still where the
    /// adoption put it.
    ///
    /// Each snapshot window is restored only when it is still on its adopted
    /// workspace, in the same layer (tiled or floating) the adoption put it
    /// in -- or still waiting in `unplaced` when nothing adopted it. The
    /// adopted workspace is found by the tag the adoption gave it, wherever
    /// the adopter's list has moved it since. A window the user moved
    /// elsewhere by hand (another output, another workspace), a window they
    /// floated or un-floated, and a closed window all stay where they are; a
    /// workspace left with nothing kept is dropped, and an empty snapshot
    /// restores nothing at all. The restored workspaces keep their column
    /// order, presets and floating order; the output's active index is the
    /// snapshot's, clamped.
    ///
    /// Focus follows a carried window home: when the focused window is among
    /// the windows moved back, it stays focused on the returned monitor.
    /// Otherwise focus stays where it was -- a replugged monitor must not
    /// steal it, and a standby cycle while the user works on the panel leaves
    /// the panel exactly as it was.
    ///
    /// The adopter goes back to its pre-adopt view
    /// ([`EvictedOutput::adopter_active`], found by its mark, and skipped
    /// when that workspace is gone) only while it is still showing the
    /// adopted block, and only when the focused window went home with it or
    /// the workspace it shows is left empty. Otherwise its view stays where it is: a window the
    /// user opened on an adopted workspace and works in keeps the screen and
    /// the focus. When the user has since switched the adopter elsewhere, its
    /// active workspace is left alone too.
    ///
    /// The adoption's tags come off the adopter's remaining workspaces either
    /// way: a restore ends the association, so a workspace the user kept
    /// there stops claiming a monitor that is back.
    ///
    /// Unknown outputs (new or adopter) are ignored, as is restoring onto
    /// the adopter itself: there is nothing to pull back to itself.
    /// Hands the record back: how many still-open windows actually moved.
    pub fn restore_output(&mut self, id: OutputId, evicted: EvictedOutput) -> usize {
        let moved = self.restore(id, evicted);
        // The returned output shows the snapshot's active workspace, which
        // was not shown while it was away: a dialog there may have gone
        // fullscreen over the window that has its focus meanwhile.
        self.settle_dialog_focus();
        moved
    }

    fn restore(&mut self, id: OutputId, evicted: EvictedOutput) -> usize {
        // `adopted_at` is the record's report of where the block was, not
        // where it is: the block is found by its tags below.
        let EvictedOutput {
            snapshot,
            adopted_by,
            adopted_at: _,
            origin,
            adopter_active,
        } = evicted;
        if snapshot.workspaces.is_empty() {
            return 0;
        }
        let Some(n) = self.output_index(id) else {
            return 0;
        };
        if adopted_by == Some(id) {
            return 0;
        }
        let a = adopted_by.and_then(|by| self.output_index(by));
        // Where each snapshot workspace is on the adopter now, found by the
        // tag the adoption gave it rather than by position: restoring
        // another monitor's block, or a workspace in front emptying out,
        // renumbers the adopter's list since the record was made. `None`
        // for one that emptied out and was dropped, and for every one with
        // no live adopter.
        let block: Vec<Option<usize>> = (0..snapshot.workspaces.len())
            .map(|index| {
                let (ax, origin) = a.zip(origin)?;
                self.outputs[ax].adopted_workspace(Adoption { origin, index })
            })
            .collect();
        // Decided before the takes, which empty the block and let normalize
        // move the active workspace: focus follows a carried window home,
        // and the adopter can return to its pre-adopt view only while it is
        // still showing the adopted block.
        let focused = self.focused_window();
        let shows_block = a.is_some_and(|ax| {
            adopter_active.is_some() && block.contains(&Some(self.outputs[ax].active))
        });
        // A restore against a live adopter ends the association, whatever
        // moves: the adopter's leftovers stop naming the returned monitor.
        if let (Some(ax), Some(origin)) = (a, origin) {
            self.outputs[ax].clear_origin(origin);
            self.cleared_origin();
        }

        // Phase 1, read-only: which snapshot windows are still on their adopted
        // workspace (`block`, above). Nothing here mutates, so every position
        // it reads still holds in phase 2.
        //
        // Workspace-level, not exact paths: taking a hand-moved window out of its
        // column shifts its old neighbours, and an exact check would strand them
        // too. A window counts as unmoved while it is on the adopted workspace it
        // landed on, in the same layer (a window the user floated or un-floated by
        // hand keeps that state). Anything else stays where it is.
        let mut carries: Vec<Carry> = Vec::new();
        let mut rebuilt: Vec<Rebuilt> = Vec::with_capacity(snapshot.workspaces.len());
        for (ws, adopted_here) in snapshot.workspaces.iter().zip(block.iter().copied()) {
            let mut columns = Vec::with_capacity(ws.columns.len());
            for col in ws.columns.iter() {
                let mut kept = Vec::with_capacity(col.windows.len());
                for wid in col.windows.iter() {
                    // One `locate` per window: closed windows (no location)
                    // and windows anywhere but their adopted workspace fall
                    // through to the ignore arm. The take position for an
                    // `unplaced` window is never read (phase 2 removes those
                    // by id), so it carries a dummy.
                    match (a, self.locate(*wid)) {
                        (Some(ax), Some(loc))
                            if loc.output == ax && Some(loc.workspace) == adopted_here =>
                        {
                            if let Slot::Tiled { column, index } = loc.slot {
                                carries.push(Carry {
                                    wid: *wid,
                                    ws: loc.workspace,
                                    column: Some(column),
                                    index,
                                });
                                kept.push(*wid);
                            }
                        }
                        (None, _) if self.unplaced.contains(wid) => {
                            carries.push(Carry {
                                wid: *wid,
                                ws: 0,
                                column: Some(0),
                                index: 0,
                            });
                            kept.push(*wid);
                        }
                        _ => {}
                    }
                }
                if !kept.is_empty() {
                    columns.push(RebuiltColumn {
                        windows: kept,
                        preset: col.preset,
                        focused: col.focused,
                        focused_wid: col.windows.get(col.focused).copied(),
                    });
                }
            }
            let mut floating = Vec::with_capacity(ws.floating.len());
            for wid in ws.floating.iter() {
                match (a, self.locate(*wid)) {
                    (Some(ax), Some(loc))
                        if loc.output == ax && Some(loc.workspace) == adopted_here =>
                    {
                        if let Slot::Floating { index } = loc.slot {
                            carries.push(Carry {
                                wid: *wid,
                                ws: loc.workspace,
                                column: None,
                                index,
                            });
                            floating.push(*wid);
                        }
                    }
                    (None, _) if self.unplaced.contains(wid) => {
                        carries.push(Carry {
                            wid: *wid,
                            ws: 0,
                            column: None,
                            index: 0,
                        });
                        floating.push(*wid);
                    }
                    _ => {}
                }
            }
            rebuilt.push(Rebuilt {
                columns,
                focused: ws.focused,
                focused_wid: ws
                    .columns
                    .get(ws.focused)
                    .and_then(|col| col.windows.get(col.focused).copied()),
                floating,
                floating_focused: ws.floating_focused,
            });
        }
        if carries.is_empty() {
            return 0;
        }
        let carried_focus = focused.is_some_and(|wid| carries.iter().any(|carry| carry.wid == wid));

        // Phase 2: take them off the adopter or out of `unplaced`.
        //
        // Descending indices, so each take names a position the earlier ones did
        // not shift: floating lists and columns are disjoint, and each take
        // addresses one workspace, so one sort of the whole list is enough.
        if let Some(ax) = a {
            let mut takes: Vec<(usize, Option<usize>, usize)> = carries
                .iter()
                .map(|carry| (carry.ws, carry.column, carry.index))
                .collect();
            takes.sort_by(|x, y| y.cmp(x));
            for (ws, column, index) in takes {
                let sws = &mut self.outputs[ax].workspaces[ws];
                match column {
                    Some(c) => {
                        sws.take(c, index);
                    }
                    None => {
                        sws.take_floating(index);
                    }
                }
            }
        } else {
            let kept: Vec<WindowId> = carries.iter().map(|carry| carry.wid).collect();
            self.unplaced.retain(|wid| !kept.contains(wid));
        }
        // Read after the takes, before any normalize moves the active index:
        // the adopter goes back only when the focus went home with the block
        // or its view is now empty, never away from a window the user kept
        // working in there (see the doc above).
        let return_adopter = shows_block
            && (carried_focus
                || a.is_some_and(|ax| {
                    let adopter = &self.outputs[ax];
                    adopter
                        .workspaces
                        .get(adopter.active)
                        .is_some_and(Workspace::is_empty)
                }));

        // Phase 3: rebuild the workspaces in snapshot order. Focus follows
        // the focused window when it survived, and clamps to what did
        // otherwise; a workspace left with nothing kept is dropped. When
        // the session's focused window is carried home, its rebuilt
        // workspace focuses it rather than the snapshot's window -- the
        // session follows the window, so the window must hold the focus.
        // The record kept the presets of unplug time; a reload since may
        // have shortened the width list, which `set_config` clamped only for
        // the live columns.
        let last_preset = self.config.column_widths.len() - 1;
        let mut moved_floating: Vec<WindowId> = Vec::new();
        let mut restored: Vec<Workspace> = Vec::with_capacity(rebuilt.len());
        for ws in rebuilt {
            if ws.columns.is_empty() && ws.floating.is_empty() {
                continue;
            }
            let followed = focused.filter(|wid| {
                ws.columns.iter().any(|column| column.windows.contains(wid))
                    || ws.floating.contains(wid)
            });
            let mut columns = Vec::with_capacity(ws.columns.len());
            let mut focused = 0;
            for (c, column) in ws.columns.into_iter().enumerate() {
                let j = followed
                    .and_then(|wid| column.windows.iter().position(|w| *w == wid))
                    .or_else(|| {
                        column
                            .focused_wid
                            .and_then(|wid| column.windows.iter().position(|w| *w == wid))
                    })
                    .unwrap_or_else(|| column.focused.min(column.windows.len() - 1));
                if followed
                    .or(ws.focused_wid)
                    .is_some_and(|wid| column.windows.contains(&wid))
                {
                    focused = c;
                }
                columns.push(Column {
                    windows: column.windows,
                    focused: j,
                    preset: column.preset.min(last_preset),
                });
            }
            if !columns.is_empty() {
                focused = followed
                    .or(ws.focused_wid)
                    .and_then(|wid| columns.iter().position(|col| col.windows.contains(&wid)))
                    .unwrap_or_else(|| ws.focused.min(columns.len() - 1));
            }
            moved_floating.extend(ws.floating.iter().copied());
            let floating_focused = (followed.is_some_and(|wid| ws.floating.contains(&wid))
                || ws.floating_focused)
                && !ws.floating.is_empty();
            restored.push(Workspace {
                columns,
                focused,
                view_x: 0,
                floating: ws.floating,
                floating_focused,
                // Home again: a restored workspace names no monitor, and
                // belongs to no record.
                origin: None,
                adoption: None,
                view_mark: None,
            });
        }
        // Structural, not defensive: `carries` is non-empty (returned above
        // otherwise), and every carry lands in exactly one rebuilt workspace
        // -- so at least one restored workspace survives the empty filter.
        debug_assert!(!restored.is_empty());
        let output = &mut self.outputs[n];
        let at = output.workspaces.len() - 1;
        output.workspaces.splice(at..at, restored);
        output.active = snapshot.active.min(output.workspaces.len() - 1);
        output.normalize();
        self.fix_view(n);
        if let Some(ax) = a {
            self.outputs[ax].normalize();
            if return_adopter {
                // Found, not computed: a marked view is the workspace the
                // user was looking at wherever the list has moved it, and
                // one that has gone (emptied out, or carried home with
                // another monitor's block) leaves the view alone rather
                // than switching somewhere unasked. A trailing sitter goes
                // back to whatever the trailing empty workspace is now --
                // reached only when focus went home or the view emptied.
                let adopter = &mut self.outputs[ax];
                let index = match adopter_active {
                    Some(AdopterView::Marked(mark)) => adopter
                        .workspaces
                        .iter()
                        .position(|ws| ws.view_mark == Some(mark)),
                    Some(AdopterView::Trailing) => Some(adopter.workspaces.len() - 1),
                    None => None,
                };
                if let Some(index) = index {
                    adopter.active = index;
                    // The adopted workspace just left may have survived the
                    // normalize above only because it was active: leaving it
                    // behind strands a stray empty workspace, so normalize
                    // again around the returned-to view.
                    adopter.normalize();
                }
            }
            self.fix_view(ax);
        }
        // A centre measured against the old output's area means nothing on a
        // screen of another size -- the same re-centring the removal does on
        // the way out.
        self.recentre_floating_on_output(n, &moved_floating);
        // Focus follows a carried window home (see the doc above): the
        // rebuild already focuses it within its workspace, and the output's
        // active index is the snapshot's, which held focus when the session
        // was looking at the removed output.
        if carried_focus {
            self.focused_output = n;
        }
        carries.len()
    }

    /// One output's non-empty workspaces in order, with its active index.
    fn snapshot_output_index(&self, o: usize) -> OutputSnapshot {
        let output = &self.outputs[o];
        let workspaces = output
            .workspaces
            .iter()
            .filter(|ws| !ws.is_empty())
            .map(|ws| WorkspaceSnapshot {
                columns: ws
                    .columns
                    .iter()
                    .map(|column| ColumnSnapshot {
                        windows: column.windows.clone(),
                        preset: column.preset,
                        focused: column.focused,
                    })
                    .collect(),
                focused: ws.focused,
                floating: ws.floating.clone(),
                floating_focused: ws.floating_focused,
            })
            .collect();
        OutputSnapshot {
            workspaces,
            active: output.active,
        }
    }
}
