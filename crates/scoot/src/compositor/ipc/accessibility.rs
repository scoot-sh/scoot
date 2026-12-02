//! Accessibility events: the session's `[accessibility]` settings, for the
//! shell apps that follow them (scootnotify, scootlaunch and scootbar turn
//! their frosted and translucent surfaces opaque under
//! `reduce-transparency`).
//!
//! **A subscription starts with the current snapshot**, as `columns` does
//! (`columns.rs`): an app needs the value before its first paint, and a
//! query beside the subscription would race a reload. Subscribing marks the
//! snapshot owed; the frame tick sends it right after the `subscribed`
//! reply ([`State::flush_accessibility_events`]). A reload that changes a
//! value marks it owed the same way, so every subscriber hears each change
//! once. Subscribers already listening get a newcomer's baseline too, a
//! snapshot equal to the one they hold.
//!
//! Cold path only: a subscription or a reload. Nothing here runs per
//! frame or per input event.

use scoot_ipc::{Accessibility, EventKind, Response, encode};

use super::State;

impl State {
    /// What `Request::Subscribe` does when `accessibility` is among the
    /// kinds: the snapshot is owed, and the tick sends it.
    pub(super) fn baseline_accessibility(&mut self) {
        self.accessibility_pending = true;
        self.ensure_ticking();
    }

    /// A reload's `[accessibility]`: swaps the live settings, and owes the
    /// subscribers the new snapshot when they changed. Returns whether
    /// they did.
    pub(crate) fn set_accessibility(&mut self, next: Accessibility) -> bool {
        if self.accessibility == next {
            return false;
        }
        self.accessibility = next;
        if self
            .subscribers
            .iter()
            .any(|subscriber| subscriber.wants(EventKind::Accessibility))
        {
            self.accessibility_pending = true;
            self.ensure_ticking();
        }
        true
    }

    /// Sends the owed snapshot to every `accessibility` subscriber. Called
    /// once per frame tick, before the subscriber tails drain. Tests drive
    /// this directly instead of the timer.
    pub fn flush_accessibility_events(&mut self) {
        if !std::mem::take(&mut self.accessibility_pending) {
            return;
        }
        if let Ok(line) = encode(&Response::Accessibility(self.accessibility)) {
            self.emit(EventKind::Accessibility, &line);
        }
    }

    /// Whether the snapshot is waiting for the tick (see `frame_tick`).
    pub fn accessibility_events_pending(&self) -> bool {
        self.accessibility_pending
    }
}
