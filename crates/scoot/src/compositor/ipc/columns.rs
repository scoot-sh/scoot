//! Strip events: each output's active columns, for a bar's column minimap.
//!
//! A `columns` subscription carries [`ColumnsSnapshot`](scoot_ipc::ColumnsSnapshot)
//! whenever an output's active strip moves -- a column opened, closed,
//! resized or restacked, focus moved to another column, the strip scrolled,
//! the active workspace switched, or the usable area changed. Each event is
//! a full snapshot of its output, read off the core by
//! [`scoot_core::World::active_strip`].
//!
//! It rides the same choke point as the workspace occupancy event
//! (`workspace.rs`): every change to the layout ends in `State::apply`,
//! which calls [`State::refresh_column_snapshots`]. The cost rules are that
//! module's:
//!
//! - **Coalesced** to at most one event per output per frame tick: a change
//!   only marks the output's snapshot, the tick carries the latest
//!   ([`State::flush_column_events`]), and a change that reverts before the
//!   tick unmarks.
//! - **Cheap with no subscriber**: one walk of the subscriber list, nothing
//!   read off the core and nothing built.
//! - **Allocation-free on the mark path**: the core fills a reused scratch
//!   buffer, which is compared against the published snapshot in place and
//!   copied into the output's pending slot, whose buffer is kept across
//!   ticks (each column's `app_id`, protocol 15, is read off the core's
//!   window info and copied into the column's kept string); the tick swaps a sent snapshot into the published record rather
//!   than copying it. Connector names are read off smithay's `Output` (an
//!   owned `String`) once per output and cached by id, so a mark copies the
//!   cached name into the slot's own buffer. Encoding the line is the one
//!   allocation, once per changed output per tick.
//!
//! **Unlike `workspace`, a subscription starts with a snapshot of every
//! output.** A bar has to draw something before the first change, and a
//! query beside the subscription would race it (a change between the two
//! would be lost). So subscribing forgets the published record and marks
//! every output: the next tick sends each output's snapshot, which the
//! subscriber reads right after its `subscribed` reply. Subscribers already
//! listening get that round too, a snapshot equal to what they hold.

use scoot_core::OutputId;
use scoot_ipc::{ColumnInfo, ColumnsSnapshot, EventKind, Response, encode};

use super::State;

impl State {
    /// Whether any subscriber wants strip snapshots: the gate every refresh
    /// takes before reading the core at all.
    pub(super) fn wants_column_events(&self) -> bool {
        self.subscribers
            .iter()
            .any(|subscriber| subscriber.wants(EventKind::Columns))
    }

    /// Re-reads every output's active strip and marks what moved since it
    /// was last sent. Called at the end of `State::apply`, beside the
    /// workspace refresh. Only marks: the frame tick carries the marked
    /// snapshots out.
    pub(crate) fn refresh_column_snapshots(&mut self) {
        if !self.wants_column_events() {
            return;
        }
        let mut newly_marked = false;
        for index in 0..self.outputs.len() {
            let Some((id, output)) = self.outputs.at(index) else {
                continue;
            };
            let Some(strip) = self.world.active_strip(id, &mut self.column_scratch) else {
                // Unknown to the core: the workspace refresh skips it too.
                continue;
            };
            let scratch = &self.column_scratch;
            let world = &self.world;
            // A column's app: its focused window's `app_id`, borrowed from
            // the core (no copy unless it differs from what was sent).
            let app_of = |column: &scoot_core::StripColumn| {
                world
                    .window_info(column.window)
                    .map_or("", |info| info.app_id.as_str())
            };
            let same = |told: &ColumnsSnapshot| {
                told.workspace == strip.workspace
                    && told.focused == strip.focused
                    && told.view_x == strip.view_x
                    && told.view_width == strip.view_width
                    && told.columns.len() == scratch.len()
                    && told.columns.iter().zip(scratch).all(|(told, now)| {
                        told.x == now.x
                            && told.width == now.width
                            && told.windows == now.windows
                            && told.window == now.window.0
                            && told.app_id == app_of(now)
                    })
            };
            let changed = !self
                .columns_published
                .iter()
                .find(|entry| entry.output == id.0)
                .is_some_and(same);
            let marked = self
                .columns_pending
                .iter()
                .position(|entry| entry.output == id.0);
            if !changed {
                // Back where it was sent: nothing to carry.
                if let Some(position) = marked {
                    self.columns_pending.swap_remove(position);
                }
                continue;
            }
            let slot = match marked {
                Some(position) => &mut self.columns_pending[position],
                None => {
                    // A slot kept from an earlier tick, else a new one: the
                    // spare buffers are reused, so churn past the
                    // high-water mark allocates nothing.
                    let mut slot = self.columns_spare.pop().unwrap_or_else(|| ColumnsSnapshot {
                        output: 0,
                        name: String::new(),
                        workspace: 0,
                        focused: None,
                        view_x: 0,
                        view_width: 0,
                        columns: Vec::new(),
                    });
                    slot.output = id.0;
                    // The name, read off the output once per output and
                    // cached: `Output::name` hands back a new `String`.
                    let cached = match self.column_names.iter().position(|(o, _)| *o == id.0) {
                        Some(at) => at,
                        None => {
                            self.column_names.push((id.0, output.name()));
                            self.column_names.len() - 1
                        }
                    };
                    slot.name.clear();
                    if let Some((_, name)) = self.column_names.get(cached) {
                        slot.name.push_str(name);
                    }
                    self.columns_pending.push(slot);
                    newly_marked = true;
                    let last = self.columns_pending.len() - 1;
                    &mut self.columns_pending[last]
                }
            };
            slot.workspace = strip.workspace;
            slot.focused = strip.focused;
            slot.view_x = strip.view_x;
            slot.view_width = strip.view_width;
            // In place: a kept column's `app_id` buffer is reused, so a
            // steady strip allocates nothing past its high-water mark.
            slot.columns.truncate(self.column_scratch.len());
            for (index, column) in self.column_scratch.iter().enumerate() {
                let app = self
                    .world
                    .window_info(column.window)
                    .map_or("", |info| info.app_id.as_str());
                match slot.columns.get_mut(index) {
                    Some(told) => {
                        told.x = column.x;
                        told.width = column.width;
                        told.windows = column.windows;
                        told.window = column.window.0;
                        told.app_id.clear();
                        told.app_id.push_str(app);
                    }
                    None => slot.columns.push(ColumnInfo {
                        x: column.x,
                        width: column.width,
                        windows: column.windows,
                        window: column.window.0,
                        app_id: app.to_owned(),
                    }),
                }
            }
        }
        if newly_marked {
            // The tick may have dropped itself on a quiet screen.
            self.ensure_ticking();
        }
    }

    /// What `Request::Subscribe` does when `columns` is among the kinds:
    /// forgets what was published, so the next refresh marks every output,
    /// and marks them now. The tick then sends each output's snapshot to
    /// every `columns` subscriber, the newcomer's baseline.
    pub(super) fn baseline_column_snapshots(&mut self) {
        self.columns_spare.append(&mut self.columns_published);
        self.refresh_column_snapshots();
    }

    /// Forgets the snapshots of a removed output, so a later refresh never
    /// emits for it. Called from `State::remove_output`.
    pub(crate) fn forget_column_output(&mut self, id: OutputId) {
        self.column_names.retain(|(output, _)| *output != id.0);
        for list in [&mut self.columns_published, &mut self.columns_pending] {
            if let Some(position) = list.iter().position(|entry| entry.output == id.0) {
                self.columns_spare.push(list.swap_remove(position));
            }
        }
    }

    /// Drops every marked snapshot: the last `columns` subscriber is gone,
    /// and the next subscription starts from a fresh baseline anyway.
    pub(super) fn clear_column_events(&mut self) {
        self.columns_spare.append(&mut self.columns_pending);
    }

    /// Sends every marked strip snapshot to the `columns` subscribers, and
    /// records it as published. Called once per frame tick, before the
    /// subscriber tails drain. Tests drive this directly instead of the
    /// timer.
    pub fn flush_column_events(&mut self) {
        while let Some(snapshot) = self.columns_pending.pop() {
            let response = Response::Columns(snapshot);
            if let Ok(line) = encode(&response) {
                self.emit(EventKind::Columns, &line);
            }
            let Response::Columns(snapshot) = response else {
                continue;
            };
            match self
                .columns_published
                .iter_mut()
                .find(|entry| entry.output == snapshot.output)
            {
                Some(told) => {
                    // The old record's buffers go back to the spares.
                    let old = std::mem::replace(told, snapshot);
                    self.columns_spare.push(old);
                }
                None => self.columns_published.push(snapshot),
            }
        }
    }

    /// Whether strip snapshots are waiting for the tick: what keeps the
    /// frame timer alive until they go out (see `frame_tick`).
    pub fn column_events_pending(&self) -> bool {
        !self.columns_pending.is_empty()
    }
}
