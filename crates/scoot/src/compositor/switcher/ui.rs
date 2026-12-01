//! Starting the switcher's UI client.
//!
//! scoot starts `[switcher] command` when a cycle opens and no UI it
//! started is alive, and never otherwise: the client then stays, idle in
//! `poll` on its two sockets, and follows every later cycle from the
//! `switcher` event. So a session pays one process start, on its first
//! `Alt+Tab`, and nothing per cycle.
//!
//! The UI is decoration, never a dependency. A missing binary is one
//! warning (then debug lines), a UI that dies is started again at the next
//! cycle at most every [`RESPAWN_INTERVAL`], and the switcher itself
//! (cycling, committing, every key) works the same without one.

use std::process::Stdio;
use std::time::{Duration, Instant};

use crate::compositor::State;

/// The shortest gap between two starts: a UI that dies on start-up is not
/// restarted in a loop by someone holding `Tab`.
pub(crate) const RESPAWN_INTERVAL: Duration = Duration::from_secs(2);

/// The UI process scoot started, if any.
#[derive(Debug, Default)]
pub(crate) struct UiProcess {
    pid: Option<u32>,
    last_start: Option<Instant>,
    /// A failed start was warned about: later ones log at debug, so a
    /// missing binary is one warning per session, not one per `Alt+Tab`.
    warned: bool,
}

impl UiProcess {
    /// The started UI's pid, while scoot believes it alive.
    #[cfg(test)]
    pub(crate) fn pid(&self) -> Option<u32> {
        self.pid
    }
}

impl State {
    /// Starts the UI client unless one scoot started is still alive (the
    /// reaper has not collected it), the command is empty, or the last
    /// start was under [`RESPAWN_INTERVAL`] ago.
    pub(super) fn ensure_switcher_ui(&mut self, now: Instant) {
        let ui = &self.switcher.ui;
        if ui
            .pid
            .is_some_and(|pid| self.spawned_children.contains(&pid))
        {
            return;
        }
        if ui
            .last_start
            .is_some_and(|last| now.saturating_duration_since(last) < RESPAWN_INTERVAL)
        {
            return;
        }
        let Some((program, args)) = self.switcher.settings.command.split_first() else {
            return;
        };
        let mut child = self.session_command(program.as_ref());
        // It reads nothing from scoot's stdin; its output goes where every
        // child's does.
        child.args(args).stdin(Stdio::null());
        self.switcher.ui.last_start = Some(now);
        match child.spawn() {
            Ok(child) => {
                // Reaped like every child `spawn` starts (see
                // `child_reaper.rs`); its absence from this set is how the
                // next cycle learns it died.
                let pid = child.id();
                self.spawned_children.insert(pid);
                self.switcher.ui.pid = Some(pid);
                self.switcher.ui.warned = false;
                tracing::debug!(pid, "started the window switcher UI");
            }
            Err(error) => {
                self.switcher.ui.pid = None;
                let command = self.switcher.settings.command.join(" ");
                if self.switcher.ui.warned {
                    tracing::debug!(%command, %error, "could not start the window switcher UI");
                } else {
                    self.switcher.ui.warned = true;
                    tracing::warn!(
                        %command,
                        %error,
                        "could not start the window switcher UI ([switcher] command); \
                         the switcher still works, without one"
                    );
                }
            }
        }
    }
}
