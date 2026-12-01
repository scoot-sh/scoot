//! One switcher cycle as pure state: the snapshot of windows it cycles
//! through, the selection, and how it closes. No Wayland, no clock, no I/O,
//! so every ordering of steps, closes and removals is testable directly.
//!
//! The snapshot is a buffer allocated once (at [`Cycle::new`]) and refilled
//! in place on every open, so stepping, removing and reopening never
//! allocate.

use scoot_core::{OutputId, WindowId};

use crate::compositor::keybindings::Modifiers;

/// The most windows one cycle holds: the [`CYCLE_CAPACITY`] most recent in
/// scope. Bounds the switcher event's size (one card per window) and the
/// UI's work; nobody tabs past sixty-four windows.
pub(crate) const CYCLE_CAPACITY: usize = 64;

/// Which way a step moves the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    /// Toward less recent windows (`Tab`).
    Next,
    /// Toward more recent windows (`Shift+Tab`).
    Prev,
}

/// What opened the cycle, which decides how it closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A keybinding: it commits once every modifier in `hold` is released
    /// (the bind's modifiers less Shift, which only reverses). An empty
    /// `hold` commits on the step itself.
    Keyboard { hold: Modifiers },
    /// An IPC `switcher` action: it closes only on `commit`, `cancel`, a
    /// closing key, or the idle timeout.
    Ipc,
}

/// How removing a window changed an open cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Removal {
    /// The window was not in the cycle (or none is open).
    Absent,
    /// It left the cycle; the selection was kept on the same window when
    /// it survived, and clamped into range otherwise.
    Removed,
    /// It was the cycle's last window: the cycle closed.
    Emptied,
}

#[derive(Debug)]
pub(crate) struct Cycle {
    windows: Vec<WindowId>,
    selected: usize,
    open: bool,
    /// A fresh number per open, so a client tells a new cycle from the last.
    serial: u64,
    origin: Origin,
    output: Option<OutputId>,
    visible: bool,
}

impl Default for Cycle {
    fn default() -> Self {
        Self::new()
    }
}

impl Cycle {
    pub(crate) fn new() -> Self {
        Self {
            windows: Vec::with_capacity(CYCLE_CAPACITY),
            selected: 0,
            open: false,
            serial: 0,
            origin: Origin::Ipc,
            output: None,
            visible: false,
        }
    }

    /// Opens a cycle over `candidates` (most recent first; the first
    /// [`CYCLE_CAPACITY`] are kept). `Next` selects the window after the
    /// focused one -- the previous window, when the focused window leads
    /// the list -- and `Prev` the least recent. Answers `false`, opening
    /// nothing, when there are no candidates.
    pub(crate) fn open(
        &mut self,
        candidates: impl Iterator<Item = WindowId>,
        focused: Option<WindowId>,
        direction: Direction,
        origin: Origin,
        output: Option<OutputId>,
    ) -> bool {
        self.windows.clear();
        self.windows.extend(candidates.take(CYCLE_CAPACITY));
        if self.windows.is_empty() {
            self.open = false;
            return false;
        }
        let len = self.windows.len();
        self.selected = match direction {
            Direction::Next if len > 1 && Some(self.windows[0]) == focused => 1,
            Direction::Next => 0,
            Direction::Prev => len - 1,
        };
        self.open = true;
        self.serial = self.serial.wrapping_add(1);
        self.origin = origin;
        self.output = output;
        self.visible = false;
        true
    }

    /// Moves the selection one window, wrapping at either end.
    pub(crate) fn step(&mut self, direction: Direction) {
        let len = self.windows.len();
        if !self.open || len == 0 {
            return;
        }
        self.selected = match direction {
            Direction::Next => (self.selected + 1) % len,
            Direction::Prev => (self.selected + len - 1) % len,
        };
    }

    /// Selects `id`, answering whether it is in the cycle.
    pub(crate) fn select(&mut self, id: WindowId) -> bool {
        match self.windows.iter().position(|&listed| listed == id) {
            Some(at) if self.open => {
                self.selected = at;
                true
            }
            _ => false,
        }
    }

    /// Takes `id` out of an open cycle: a window that closed mid-cycle.
    pub(crate) fn remove(&mut self, id: WindowId) -> Removal {
        if !self.open {
            return Removal::Absent;
        }
        let Some(at) = self.windows.iter().position(|&listed| listed == id) else {
            return Removal::Absent;
        };
        self.windows.remove(at);
        if self.windows.is_empty() {
            self.open = false;
            return Removal::Emptied;
        }
        if at < self.selected {
            self.selected -= 1;
        }
        self.selected = self.selected.min(self.windows.len() - 1);
        Removal::Removed
    }

    /// Closes the cycle, answering the selected window (what a commit
    /// focuses). `None` when none was open.
    pub(crate) fn close(&mut self) -> Option<WindowId> {
        if !self.open {
            return None;
        }
        self.open = false;
        self.visible = false;
        self.windows.get(self.selected).copied()
    }

    /// Turns an open keyboard cycle into an IPC one or back, when a step
    /// from the other source arrives mid-cycle.
    pub(crate) fn set_origin(&mut self, origin: Origin) {
        self.origin = origin;
    }

    pub(crate) fn set_visible(&mut self) {
        if self.open {
            self.visible = true;
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn is_visible(&self) -> bool {
        self.open && self.visible
    }

    pub(crate) fn origin(&self) -> Origin {
        self.origin
    }

    pub(crate) fn serial(&self) -> u64 {
        self.serial
    }

    pub(crate) fn output(&self) -> Option<OutputId> {
        self.output.filter(|_| self.open)
    }

    /// The selected window's position, while open.
    pub(crate) fn selected(&self) -> Option<usize> {
        self.open.then_some(self.selected)
    }

    pub(crate) fn selected_id(&self) -> Option<WindowId> {
        if self.open {
            self.windows.get(self.selected).copied()
        } else {
            None
        }
    }

    /// The cycle's windows, most recent first; empty while closed.
    pub(crate) fn windows(&self) -> &[WindowId] {
        if self.open { &self.windows } else { &[] }
    }

    #[cfg(test)]
    pub(crate) fn capacity(&self) -> usize {
        self.windows.capacity()
    }
}
