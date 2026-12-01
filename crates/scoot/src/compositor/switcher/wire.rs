//! The switcher's state on the wire: the `switcher` reply and event.

use scoot_core::WindowId;
use scoot_ipc::{EventKind, Response, SwitcherState, SwitcherWindow, encode};

use crate::compositor::State;
use crate::compositor::decorations::{Appearance, tinted_ring_color};

/// The longest title a switcher window carries, in bytes: a card shows a
/// line of it, and this bounds the event whatever a client names its
/// window.
pub(crate) const TITLE_MAX: usize = 256;

/// `title` cut to at most [`TITLE_MAX`] bytes, on a character boundary.
pub(crate) fn clip_title(title: &str) -> &str {
    if title.len() <= TITLE_MAX {
        return title;
    }
    let mut end = TITLE_MAX;
    while !title.is_char_boundary(end) {
        end -= 1;
    }
    &title[..end]
}

/// The ring color window `app_id` takes when focused, as `#rrggbb`: the
/// same tinted color the render path draws (`tinted_ring_color`), or the
/// plain active color with no tint (or no app id).
fn ring_hex(appearance: &Appearance, app_id: &str) -> String {
    let color = if appearance.focus_ring_app_tint > 0.0 {
        tinted_ring_color(appearance, app_id)
    } else {
        None
    }
    .unwrap_or(appearance.focus_ring_active_color);
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    )
}

impl State {
    /// Whether anyone follows the switcher: the gate before building an
    /// event at all.
    pub(crate) fn wants_switcher_events(&self) -> bool {
        self.subscribers
            .iter()
            .any(|subscriber| subscriber.wants(EventKind::Switcher))
    }

    /// The switcher's state. `with_windows` adds the window list (an open,
    /// a removal, a baseline, the query); a step leaves it out.
    pub(crate) fn switcher_state(
        &self,
        with_windows: bool,
        committed: Option<WindowId>,
    ) -> SwitcherState {
        let cycle = &self.switcher.cycle;
        let windows = (with_windows && cycle.is_open()).then(|| {
            cycle
                .windows()
                .iter()
                .map(|&id| self.switcher_window(id))
                .collect()
        });
        SwitcherState {
            cycle: cycle.serial(),
            open: cycle.is_open(),
            visible: cycle.is_visible(),
            output: cycle.output().map(|output| output.0),
            output_name: cycle
                .output()
                .and_then(|output| self.outputs.get(output))
                .map(|output| output.name()),
            selected: cycle.selected(),
            selected_id: cycle.selected_id().map(|id| id.0),
            windows,
            committed: committed.map(|id| id.0),
        }
    }

    /// One window as a card describes it. A window the core no longer
    /// places (it cannot be: a closing window leaves the cycle first)
    /// reads as empty rather than failing the event.
    fn switcher_window(&self, id: WindowId) -> SwitcherWindow {
        let info = self.world.window_info(id);
        let (output, workspace) = self
            .world
            .window_workspace(id)
            .map_or((0, 0), |(output, workspace, _)| (output.0, workspace));
        let (column, columns) = self.world.window_column(id).unwrap_or((None, 0));
        SwitcherWindow {
            id: id.0,
            app_id: info.map(|info| info.app_id.clone()).unwrap_or_default(),
            title: info
                .map(|info| clip_title(&info.title).to_owned())
                .unwrap_or_default(),
            output,
            workspace,
            column,
            columns,
            floating: self.world.is_floating(id),
            fullscreen: self.world.is_fullscreen(id),
            ring: ring_hex(&self.appearance, info.map_or("", |info| &info.app_id)),
        }
    }

    /// Sends the switcher's state to every `switcher` subscriber. Nothing
    /// is built without one.
    pub(crate) fn emit_switcher(&mut self, with_windows: bool, committed: Option<WindowId>) {
        if !self.wants_switcher_events() {
            return;
        }
        let state = self.switcher_state(with_windows, committed);
        if let Ok(line) = encode(&Response::Switcher(state)) {
            self.emit(EventKind::Switcher, &line);
        }
    }

    /// A new `switcher` subscriber is owed the current state, sent on the
    /// frame tick right after its `subscribed` reply (subscribers already
    /// listening get the same full state; it changes nothing for them).
    pub(crate) fn flush_switcher_baseline(&mut self) {
        if std::mem::take(&mut self.switcher.baseline_pending) {
            self.emit_switcher(true, None);
        }
    }
}
