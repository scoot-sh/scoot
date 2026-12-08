//! Toasts: brief, history-free confirmations for scoot's own actions and
//! for shell scripts that ask over IPC.
//!
//! Note what is *not* here: nothing is stored, nothing enters the
//! notification center, and nothing is drawn by the compositor (it has no
//! text surface). A toast is one [`scoot_ipc::Toast`] line put on the
//! `toast` event kind; scootnotify subscribes and draws it on a corner. So
//! a toast costs nothing at idle (no subscriber, no encode) and nothing per
//! frame.
//!
//! The gates live here so every producer -- the request, a failed reload, a
//! look change -- applies the same `[toast]` table. A source the config
//! turns off composes nothing and emits nothing; the request still answers
//! success, because the caller asked for a confirmation, not for the
//! settings.

use scoot_ipc::{EventKind, Response, Toast, encode};

use super::State;
use crate::compositor::toast;

impl State {
    /// Composes the toast a request or an action would show, without
    /// emitting it: `Err` names a bad request (an unknown source with no
    /// line, an empty line, an unusable source name). The config gates are
    /// not part of this: a caller that wants "would this show?" asks
    /// [`ToastSettings::allows`](crate::compositor::toast::ToastSettings::allows).
    pub(crate) fn compose_toast(
        &self,
        source: &str,
        message: Option<&str>,
        value: Option<u32>,
        max: Option<u32>,
        muted: bool,
    ) -> Result<Toast, String> {
        toast::event(&self.toast, source, message, value, max, muted).ok_or_else(|| {
            if toast::source_name(source).is_none() {
                format!(
                    "toast source `{source}` must be 1 to {} letters, digits, `-` or `_`",
                    toast::SOURCE_MAX_CHARS
                )
            } else {
                format!(
                    "toast source `{source}` needs a message (`scoot msg toast SOURCE MESSAGE`)"
                )
            }
        })
    }

    /// Shows an already-composed `toast` to every `toast` subscriber. The
    /// caller has applied the `[toast]` gate. Returns whether a subscriber
    /// was there to take it: a caller that has a fallback (the volume OSD)
    /// can tell "nobody is drawing toasts" from "the user turned this one
    /// off". One encode of the caller's response, no clone.
    pub(crate) fn emit_toast_response(&mut self, response: &Response) -> bool {
        if !self
            .subscribers
            .iter()
            .any(|subscriber| subscriber.wants(EventKind::Toast))
        {
            return false;
        }
        let Ok(line) = encode(response) else {
            return false;
        };
        self.emit(EventKind::Toast, &line);
        true
    }

    /// [`emit_toast_response`](State::emit_toast_response) for a composed
    /// [`Toast`], applying the `[toast]` gate first.
    pub(crate) fn emit_toast(&mut self, toast: Toast) -> bool {
        if !self.toast.allows(&toast.source) {
            return false;
        }
        self.emit_toast_response(&Response::Toast(toast))
    }

    /// A reload that could not load or validate its file: the user gets a
    /// line even when they triggered it with SIGHUP and no client sees the
    /// error reply.
    pub(crate) fn toast_reload_failed(&mut self, message: &str) {
        let line = format!("Reload failed: {message}");
        if let Ok(toast) = self.compose_toast("reload", Some(&line), None, None, false) {
            self.emit_toast(toast);
        }
    }

    /// A reload that applied but has something to say: the first field it
    /// refused as restart-only, else the first user key that fell back to
    /// the look. A clean reload says nothing (a toast on every reload would
    /// be noise).
    pub(crate) fn toast_reload_report(&mut self, refused: &[String], invalid: &[String]) {
        let line = if let Some(first) = refused.first() {
            // `refused` entries are full sentences (`field (reason)`),
            // including failures that are not restart-only, so say them
            // as they are rather than inventing a restart.
            format!("Reload: {first}")
        } else if let Some(first) = invalid.first() {
            format!("Reload: `{first}` is invalid, using the look's value")
        } else {
            return;
        };
        if let Ok(toast) = self.compose_toast("reload", Some(&line), None, None, false) {
            self.emit_toast(toast);
        }
    }

    /// A look identity change: the toast this ticket absorbed from the
    /// optional "look changed" one.
    pub(crate) fn toast_look_changed(&mut self, name: Option<&str>) {
        let line = match name {
            Some(name) => format!("Look changed to {name}"),
            None => String::from("Look changed"),
        };
        if let Ok(toast) = self.compose_toast("look", Some(&line), None, None, false) {
            self.emit_toast(toast);
        }
    }
}
