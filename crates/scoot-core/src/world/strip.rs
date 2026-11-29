//! A read of one output's active strip: each column's place and width, how
//! many windows it stacks, which one has focus and where the view sits.
//! What a bar's column minimap draws, and what scoot's `columns` IPC event
//! publishes. Read-only: nothing here changes the world.

use super::World;
use crate::types::{OutputId, WindowId};

/// One column of an output's active strip, as [`World::active_strip`]
/// reports it. Strip coordinates: logical pixels from the strip's left
/// edge, the first column at 0 and the layout gap between neighbours, the
/// same space [`Strip::view_x`] scrolls through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripColumn {
    /// The column's left edge in the strip.
    pub x: i32,
    /// Its width: its preset's share of the view, or the output's whole
    /// width while its focused window is fullscreen, or the view's while
    /// it is maximized -- exactly what [`World::arrange`] places it at.
    pub width: i32,
    /// How many windows it stacks (at least one: an emptied column is
    /// dropped).
    pub windows: usize,
    /// The column's focused window: the one focus lands on when the column
    /// is focused, which is how a client names the column to focus it.
    pub window: WindowId,
}

/// The rest of [`World::active_strip`]'s answer, beside its columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip {
    /// The output's active workspace, 0-based.
    pub workspace: usize,
    /// The strip's focused column, `None` when it has no columns. The
    /// strip's own focus: while a floating window holds the workspace's
    /// focus this is still the column focus returns to.
    pub focused: Option<usize>,
    /// The scroll offset: the strip coordinate at the view's left edge.
    pub view_x: i32,
    /// The view's width: the output's usable width less the layout gap at
    /// each side, the room the columns' proportions are shares of.
    pub view_width: i32,
}

impl World {
    /// One output's active strip: writes its columns, left to right, into
    /// `columns` (cleared first) and answers the rest. `None` for an output
    /// this core doesn't know about, leaving `columns` cleared.
    ///
    /// A per-refresh path (every `apply` with a `columns` subscriber),
    /// never per frame: one walk of the active workspace's columns, the
    /// widths measured by the same formula [`World::arrange`] places them
    /// with, into the caller's buffer, so a steady state allocates nothing.
    pub fn active_strip(&self, id: OutputId, columns: &mut Vec<StripColumn>) -> Option<Strip> {
        columns.clear();
        let output = self.outputs.iter().find(|o| o.id == id)?;
        let ws = output.workspaces.get(output.active)?;
        // The same room `place_strip` lays the columns out in, and the
        // same walk as `layout::starts` (inlined to fill the caller's
        // buffer; a test pins the two together).
        let available = output.usable.inset(self.config.gap).w;
        let mut x: i32 = 0;
        for (index, column) in ws.columns.iter().enumerate() {
            if index > 0 {
                x = x.saturating_add(self.config.gap);
            }
            let width = self.column_span(column, available, output.area.w).width;
            // A column is never empty (an emptied one is dropped); skipped
            // rather than trusted, so a broken invariant costs a column in
            // a minimap, never a panic -- and the walk still steps past its
            // width, so the columns after it keep their places.
            if let Some(&window) = column
                .windows
                .get(column.focused)
                .or_else(|| column.windows.first())
            {
                columns.push(StripColumn {
                    x,
                    width,
                    windows: column.windows.len(),
                    window,
                });
            }
            x = x.saturating_add(width);
        }
        Some(Strip {
            workspace: output.active,
            focused: (!ws.columns.is_empty()).then_some(ws.focused),
            view_x: ws.view_x,
            view_width: available,
        })
    }
}
