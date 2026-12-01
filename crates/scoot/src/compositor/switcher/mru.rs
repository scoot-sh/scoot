//! The focus history: window ids, most recently focused first.
//!
//! A fixed-capacity buffer allocated once, at [`Mru::new`], and updated in
//! place: a focus change is a search plus a rotation of the prefix it found
//! the id in, so the focus path (every `apply` that moves window focus)
//! never allocates. Past [`MRU_CAPACITY`] windows the least recent one
//! falls off the end; a window that fell off comes back the next time it
//! takes focus.

use scoot_core::WindowId;

/// How many windows the history remembers. Far more than anyone cycles
/// through with `Alt+Tab` (the switcher shows the first
/// [`CYCLE_CAPACITY`](super::CYCLE_CAPACITY)), and small enough that the
/// linear search on a focus change is a few cache lines.
pub(crate) const MRU_CAPACITY: usize = 256;

#[derive(Debug)]
pub(crate) struct Mru {
    ids: Vec<WindowId>,
}

impl Default for Mru {
    fn default() -> Self {
        Self::new()
    }
}

impl Mru {
    pub(crate) fn new() -> Self {
        Self {
            ids: Vec::with_capacity(MRU_CAPACITY),
        }
    }

    /// `id` took focus: it moves to the front. An id not yet listed is
    /// inserted there, dropping the least recent one when the history is
    /// full. Never grows the buffer past its capacity.
    pub(crate) fn touch(&mut self, id: WindowId) {
        match self.ids.iter().position(|&listed| listed == id) {
            Some(0) => {}
            Some(at) => self.ids[..=at].rotate_right(1),
            None => {
                if self.ids.len() == MRU_CAPACITY {
                    self.ids.pop();
                }
                self.ids.insert(0, id);
            }
        }
    }

    /// `id` opened without focus: it joins at the back (the least recent
    /// end), so the switcher still reaches a window that has never been
    /// focused. Nothing happens when it is already listed or the history
    /// is full.
    pub(crate) fn add_back(&mut self, id: WindowId) {
        if self.ids.len() < MRU_CAPACITY && !self.ids.contains(&id) {
            self.ids.push(id);
        }
    }

    /// `id` closed: it leaves the history.
    pub(crate) fn remove(&mut self, id: WindowId) {
        if let Some(at) = self.ids.iter().position(|&listed| listed == id) {
            self.ids.remove(at);
        }
    }

    /// `id`'s rank: 0 for the most recent. `None` when it is not listed.
    pub(crate) fn rank(&self, id: WindowId) -> Option<usize> {
        self.ids.iter().position(|&listed| listed == id)
    }

    /// The window at rank `n`, if the history is that long.
    pub(crate) fn get(&self, n: usize) -> Option<WindowId> {
        self.ids.get(n).copied()
    }

    /// Every listed id, most recent first.
    pub(crate) fn iter(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.ids.iter().copied()
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.ids.len()
    }

    /// The buffer's capacity: pinned by the tests to prove nothing on the
    /// focus path ever grew it.
    #[cfg(test)]
    pub(crate) fn capacity(&self) -> usize {
        self.ids.capacity()
    }
}
