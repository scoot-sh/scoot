//! The switcher's state on the wire: the `switcher` reply and event.
//!
//! The event is serialized straight from live state ([`StateOut`]) into
//! one reused buffer (`Switcher::line`), then written to each subscriber
//! from that borrow: a step, a show and a close allocate nothing once the
//! buffer is warm, and an open allocates nothing either (titles and app ids
//! are serialized from the core's own strings, the ring color from a stack
//! buffer). What can still allocate: the buffer growing the first time a
//! longer list is sent (kept after), and a subscriber whose socket is
//! backed up queueing its tail (see `Outbound::send_slice`). The `switcher`
//! *request* answers an owned [`SwitcherState`] ([`State::switcher_state`]),
//! and a test pins that the two say the same thing.

use scoot_core::WindowId;
use scoot_ipc::{EventKind, SwitcherState, SwitcherWindow};
use serde::Serialize;
use serde::ser::{SerializeMap, SerializeSeq, Serializer};

use crate::compositor::State;
use crate::compositor::chrome_fade::Chrome;
use crate::compositor::decorations::tint_toward_app;

/// The longest title a switcher window carries, in bytes: a card shows a
/// line of it, and this bounds the event whatever a client names its
/// window.
pub(crate) const TITLE_MAX: usize = 256;

/// The event buffer's first size: a 64-window list with long titles fits
/// in a few of these, and the buffer keeps whatever it grew to.
const LINE_CAPACITY: usize = 4096;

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

/// The ring color window `app_id` takes when focused under `chrome`, as
/// `#rrggbb` in a stack buffer: the same tinted color the render path
/// draws (`tinted_ring_color`), or the plain active color with no tint (or
/// no app id). Callers pass [`State::session_chrome`], the look's ring,
/// not a fade frame: a client keeps what it is sent for the whole cycle.
pub(crate) fn ring_hex(chrome: Chrome, app_id: &str) -> [u8; 7] {
    let color = if chrome.tint > 0.0 {
        tint_toward_app(chrome.active, chrome.tint, app_id)
    } else {
        None
    }
    .unwrap_or(chrome.active);
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = *b"#000000";
    for (i, value) in [byte(color.r), byte(color.g), byte(color.b)]
        .into_iter()
        .enumerate()
    {
        out[1 + 2 * i] = HEX[usize::from(value >> 4)];
        out[2 + 2 * i] = HEX[usize::from(value & 0xf)];
    }
    out
}

/// Which event to send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Emit {
    /// The whole state, window list and output included: an open, a window
    /// leaving, a subscriber's baseline.
    Full,
    /// The selection or visibility moved: `cycle`, `open`, `visible`,
    /// `selected`, `selected_id` only. A client keeps the rest it has.
    Step,
    /// The switcher closed, on `committed` or cancelled (`None`).
    Closed(Option<WindowId>),
}

/// The switcher state serialized from live state, never copied: the same
/// JSON an owned `Response::Switcher(SwitcherState)` encodes to.
struct StateOut<'a> {
    state: &'a State,
    emit: Emit,
}

impl Serialize for StateOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let state = self.state;
        let cycle = &state.switcher.cycle;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("type", "switcher")?;
        map.serialize_entry("cycle", &cycle.serial())?;
        map.serialize_entry("open", &cycle.is_open())?;
        map.serialize_entry("visible", &cycle.is_visible())?;
        if self.emit == Emit::Full
            && let Some(output) = cycle.output()
        {
            map.serialize_entry("output", &output.0)?;
            if let Some(found) = state.outputs.get(output) {
                map.serialize_entry("output_name", &found.name())?;
            }
        }
        if let Some(selected) = cycle.selected() {
            map.serialize_entry("selected", &selected)?;
        }
        if let Some(id) = cycle.selected_id() {
            map.serialize_entry("selected_id", &id.0)?;
        }
        if self.emit == Emit::Full && cycle.is_open() {
            map.serialize_entry("windows", &WindowsOut(state))?;
        }
        if let Emit::Closed(Some(id)) = self.emit {
            map.serialize_entry("committed", &id.0)?;
        }
        map.end()
    }
}

/// The open cycle's windows, serialized in place.
struct WindowsOut<'a>(&'a State);

impl Serialize for WindowsOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let windows = self.0.switcher.cycle.windows();
        let mut seq = serializer.serialize_seq(Some(windows.len()))?;
        for &id in windows {
            seq.serialize_element(&WindowOut { state: self.0, id })?;
        }
        seq.end()
    }
}

/// One window of a card, serialized from the core's own strings.
struct WindowOut<'a> {
    state: &'a State,
    id: WindowId,
}

impl Serialize for WindowOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (state, id) = (self.state, self.id);
        let info = state.world.window_info(id);
        let app_id = info.map_or("", |info| info.app_id.as_str());
        let title = info.map_or("", |info| clip_title(&info.title));
        let (output, workspace) = state
            .world
            .window_workspace(id)
            .map_or((0, 0), |(output, workspace, _)| (output.0, workspace));
        let (column, columns) = state.world.window_column(id).unwrap_or((None, 0));
        let ring = ring_hex(state.session_chrome(), app_id);
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("id", &id.0)?;
        map.serialize_entry("app_id", app_id)?;
        map.serialize_entry("title", title)?;
        map.serialize_entry("output", &output)?;
        map.serialize_entry("workspace", &workspace)?;
        if let Some(column) = column {
            map.serialize_entry("column", &column)?;
        }
        map.serialize_entry("columns", &columns)?;
        map.serialize_entry("floating", &state.world.is_floating(id))?;
        map.serialize_entry("fullscreen", &state.world.is_fullscreen(id))?;
        // Only ASCII hex digits were written.
        map.serialize_entry("ring", std::str::from_utf8(&ring).unwrap_or(""))?;
        map.end()
    }
}

impl State {
    /// Whether anyone follows the switcher: the gate before building an
    /// event at all.
    pub(crate) fn wants_switcher_events(&self) -> bool {
        self.subscribers
            .iter()
            .any(|subscriber| subscriber.wants(EventKind::Switcher))
    }

    /// The switcher's whole state, owned: the `switcher` request's answer
    /// (a request, not the input path, so it may allocate).
    pub(crate) fn switcher_state(&self) -> SwitcherState {
        let cycle = &self.switcher.cycle;
        let windows = cycle.is_open().then(|| {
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
            committed: None,
        }
    }

    /// One window as a card describes it, owned.
    fn switcher_window(&self, id: WindowId) -> SwitcherWindow {
        let info = self.world.window_info(id);
        let (output, workspace) = self
            .world
            .window_workspace(id)
            .map_or((0, 0), |(output, workspace, _)| (output.0, workspace));
        let (column, columns) = self.world.window_column(id).unwrap_or((None, 0));
        let app_id = info.map(|info| info.app_id.clone()).unwrap_or_default();
        let ring = ring_hex(self.session_chrome(), &app_id);
        SwitcherWindow {
            id: id.0,
            title: info
                .map(|info| clip_title(&info.title).to_owned())
                .unwrap_or_default(),
            app_id,
            output,
            workspace,
            column,
            columns,
            floating: self.world.is_floating(id),
            fullscreen: self.world.is_fullscreen(id),
            ring: String::from_utf8_lossy(&ring).into_owned(),
        }
    }

    /// Sends the switcher's state to every `switcher` subscriber, encoded
    /// into the reused buffer. Nothing is built without a subscriber.
    pub(crate) fn emit_switcher(&mut self, emit: Emit) {
        if !self.wants_switcher_events() {
            return;
        }
        let mut line = std::mem::take(&mut self.switcher.line);
        if line.capacity() == 0 {
            line.reserve(LINE_CAPACITY);
        }
        let encoded = scoot_ipc::encode_into(&mut line, &StateOut { state: self, emit });
        if encoded.is_ok() {
            self.emit_bytes(EventKind::Switcher, &line);
        }
        self.switcher.line = line;
    }

    /// The line [`State::emit_switcher`] would send, for the tests that
    /// check it against the owned state.
    #[cfg(test)]
    pub(crate) fn switcher_line(&self, emit: Emit) -> String {
        let mut line = Vec::new();
        scoot_ipc::encode_into(&mut line, &StateOut { state: self, emit }).expect("encodes");
        String::from_utf8(line).expect("UTF-8 JSON")
    }

    /// A new `switcher` subscriber is owed the current state, sent on the
    /// frame tick right after its `subscribed` reply (subscribers already
    /// listening get the same full state; it changes nothing for them).
    pub(crate) fn flush_switcher_baseline(&mut self) {
        if std::mem::take(&mut self.switcher.baseline_pending) {
            self.emit_switcher(Emit::Full);
        }
    }
}
