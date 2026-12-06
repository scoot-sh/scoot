//! Window-management actions as they appear on the wire.
//!
//! These mirror `scoot_core::Action` but are versioned with the protocol, so
//! the core can evolve without breaking clients.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Horizontal {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vertical {
    Up,
    Down,
}

/// One step of the window switcher (`scoot msg action switcher STEP`):
/// what the `Alt+Tab` / `Super+Tab` binds send, and what an agent drives
/// the switcher with when no keyboard is involved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitcherStep {
    /// Open the switcher on the previous window, or select the next one.
    Next,
    /// Open the switcher on the least recent window, or select the
    /// previous one.
    Prev,
    /// Focus the selected window (or the one `window` names) and close.
    Commit,
    /// Close without moving focus.
    Cancel,
}

/// The actions scoot answers itself rather than passing to the layout core
/// -- from its own focus history, or by running the lock command: what an
/// [`Action`] that has no `scoot_core::Action` twin converts to (see
/// `convert.rs`). Plain data, no heap, so a keybinding holding one costs
/// nothing to fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellAction {
    /// [`Action::FocusRecent`].
    FocusRecent { n: usize },
    /// [`Action::Switcher`].
    Switcher {
        step: SwitcherStep,
        window: Option<u64>,
    },
    /// [`Action::Lock`].
    Lock,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    FocusColumn {
        direction: Horizontal,
    },
    /// Focus the column at `index` (0-based, strip order) and scroll the
    /// view so its left edge sits at the usable edge, clamped to the strip
    /// -- the wire half of `scoot_core::Action::ScrollViewToColumn`. The
    /// aligned half of `FocusColumn`'s stepping: focusing a neighbour that
    /// is already visible moves nothing, so a swipe that steps focus eases
    /// back. With a floating window focused it leaves the floating layer
    /// like `FocusWindowId`. Out of range does nothing, like `FocusWorkspaceIndex`.
    /// Additive: a client that never sends this tag decodes exactly as
    /// before, so no `PROTOCOL_VERSION` bump.
    ScrollViewToColumn {
        index: usize,
    },
    FocusWindow {
        direction: Vertical,
    },
    FocusWindowId {
        id: u64,
    },
    /// Focus the window at rank `n` of the focus history: 0 is the most
    /// recently focused window (the focused one, when a window is focused),
    /// 1 the one before it. The rank is the `recent` field `windows`
    /// reports. Like `FocusWindowId` it switches workspace and output to
    /// reach the window. Past the end does nothing. Answered by scoot from
    /// its own history, never by the layout core. Additive: a client that
    /// never sends this tag decodes exactly as before, so no
    /// `PROTOCOL_VERSION` bump.
    FocusRecent {
        n: usize,
    },
    /// Drive the window switcher: `next`/`prev` open it (or move the
    /// selection), `commit` focuses the selected window and closes it,
    /// `cancel` closes it without moving focus. `window` on `commit` names
    /// the window to focus instead of the selection (what a click on a
    /// card sends); it must be one of the open switcher's windows, and is
    /// ignored on the other steps. A switcher opened here has no modifier
    /// to release: it stays open until `commit` or `cancel`, a key that
    /// closes it, or 10 seconds without a `switcher` action (then it
    /// cancels). Additive: no `PROTOCOL_VERSION` bump for this tag.
    Switcher {
        step: SwitcherStep,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window: Option<u64>,
    },
    MoveColumn {
        direction: Horizontal,
    },
    MoveWindow {
        direction: Vertical,
    },
    ConsumeOrExpel {
        direction: Horizontal,
    },
    CycleColumnWidth,
    /// Set the focused column's width to one specific entry of the session's
    /// `column_widths` list, by its position in that list (0-based; out of
    /// range does nothing, like `FocusWorkspaceIndex`) -- the wire half of
    /// `scoot_core::Action::SetColumnWidth`. The absolute half of
    /// `CycleColumnWidth`'s stepping: cycling cannot land on a width, it can
    /// only step past it. Additive: a client that never sends this tag
    /// decodes exactly as before, so no `PROTOCOL_VERSION` bump.
    SetColumnWidth {
        index: usize,
    },
    FocusWorkspace {
        direction: Vertical,
    },
    /// One specific workspace of the focused output, by its position in the
    /// workspace list (0-based; out of range does nothing) -- the wire half
    /// of `scoot_core::Action::FocusWorkspaceIndex`, which is what
    /// `ext-workspace-v1`'s `activate` already drives. Stepping
    /// (`FocusWorkspace`) cannot express this: workspaces are renumbered
    /// whenever an empty one is dropped.
    FocusWorkspaceIndex {
        index: usize,
    },
    /// One specific workspace of one specific output, by the output id
    /// `scoot msg outputs` reports and the workspace's 0-based position in
    /// that output's list -- the wire half of
    /// `scoot_core::Action::FocusOutputWorkspaceIndex`. What
    /// `focus-workspace-index N --output ID` sends; without the flag it
    /// sends `FocusWorkspaceIndex`, which keeps meaning the focused
    /// output's list. The switch moves keyboard focus to that output, the
    /// way a click on a window focuses its output -- even onto the
    /// already-active workspace -- while an unknown id or a stale index
    /// does nothing at all, not even moving focus.
    ///
    /// A sibling tag rather than an optional field on `FocusWorkspaceIndex`,
    /// deliberately: an older server fails a tag it never saw as a decode
    /// error (answered with an ordinary `Error`, the connection stays --
    /// see `unknown_action_tags_are_rejected_like_unknown_request_types`),
    /// while an extra field on the old tag would decode silently and
    /// switch the focused output's workspace instead of the one named.
    /// Additive like every other action tag: a client that never sends
    /// this tag decodes exactly as before, so no `PROTOCOL_VERSION` bump.
    FocusOutputWorkspaceIndex {
        output: u64,
        index: usize,
    },
    MoveWindowToWorkspace {
        direction: Vertical,
    },
    /// Carry the focused window to one specific workspace of the focused
    /// output, by its position in the workspace list (0-based; out of range
    /// leaves the window where it is, like `FocusWorkspaceIndex` leaves
    /// focus where it is) -- the wire half of
    /// `scoot_core::Action::MoveWindowToWorkspaceIndex`. Additive: a client
    /// that never sends this tag decodes exactly as before, so no
    /// `PROTOCOL_VERSION` bump.
    MoveWindowToWorkspaceIndex {
        index: usize,
    },
    /// Carry the focused window to the *active* workspace of another output,
    /// by the output id `scoot msg outputs` reports (not a position: output
    /// ids are stable for the session, unlike workspace indices) -- the
    /// wire half of `scoot_core::Action::MoveFocusedWindowToOutput`. An
    /// unknown id leaves the window where it is, like an out-of-range
    /// workspace index. Additive: a client that never sends this tag
    /// decodes exactly as before, so no `PROTOCOL_VERSION` bump.
    MoveFocusedWindowToOutput {
        output: u64,
    },
    /// Move keyboard focus to another output, by the output id `scoot msg
    /// outputs` reports -- the wire half of
    /// `scoot_core::Action::FocusOutput`. An unknown id does nothing.
    /// Additive like the move above: no `PROTOCOL_VERSION` bump.
    FocusOutput {
        output: u64,
    },
    /// Move keyboard focus to another output by its position in the output
    /// list (0-based, creation order: the first screen, the second screen)
    /// -- the wire half of `scoot_core::Action::FocusOutputIndex`. What the
    /// old default `Super+comma` / `Super+period` binds sent, before those
    /// binds stepped relatively instead (see `FocusOutputDirection`); the
    /// actions stay for anyone who wants a fixed screen, so they keep
    /// reaching a monitor that was unplugged and plugged back in (which
    /// comes back under a fresh id). Out of range does nothing, like an
    /// unknown id. Additive like the id form: no `PROTOCOL_VERSION` bump.
    FocusOutputIndex {
        index: usize,
    },
    /// Move keyboard focus to the output left or right of the focused one,
    /// wrapping around (left of the leftmost is the rightmost) -- the wire
    /// half of `scoot_core::Action::FocusOutputDirection`, and what the
    /// default `Super+comma` / `Super+period` binds send. With one output
    /// there is nowhere to go, so either direction does nothing; with two,
    /// either names the other. The ring is geometry order (x, then y), which
    /// today equals creation order. Additive: a client that never sends this
    /// tag decodes exactly as before, so no `PROTOCOL_VERSION` bump.
    FocusOutputDirection {
        direction: Horizontal,
    },
    /// Carry the focused window left or right to the neighbouring output's
    /// active workspace and follow it there -- the wire half of
    /// `scoot_core::Action::MoveWindowToOutputDirection`, and what the
    /// default `Super+Shift+comma` / `Super+Shift+period` binds send. Same
    /// ring and wrap as `FocusOutputDirection`; with one output the window
    /// stays where it is. Additive: no `PROTOCOL_VERSION` bump.
    MoveWindowToOutputDirection {
        direction: Horizontal,
    },
    /// Carry the focused window to the *active* workspace of the output at
    /// position `index` in the output list (0-based, creation order), and
    /// follow it there -- the wire half of
    /// `scoot_core::Action::MoveFocusedWindowToOutputIndex`. What the old
    /// default `Super+Shift+comma` / `Super+Shift+period` binds sent, before
    /// those binds carried relatively instead (see
    /// `MoveWindowToOutputDirection`); the actions stay for anyone who wants
    /// a fixed screen. Out of
    /// range leaves the window where it is. Additive: no `PROTOCOL_VERSION`
    /// bump.
    MoveFocusedWindowToOutputIndex {
        index: usize,
    },
    /// Put the focused window into fullscreen, or take it out -- the wire
    /// half of `scoot_core::Action::ToggleFullscreen`, whose doc has the
    /// rules (it covers its output edge to edge, bars included, while its
    /// column is focused; leaving restores the layout exactly; moving the
    /// window ends it). With no window focused, does nothing. Additive: a
    /// client that never sends this tag decodes exactly as before, so no
    /// `PROTOCOL_VERSION` bump.
    ToggleFullscreen,
    /// Put one specific window into fullscreen (`fullscreen: true`) or take
    /// it out, by the id `scoot msg windows` reports -- the absolute half of
    /// `ToggleFullscreen`, and the wire half of
    /// `scoot_core::Action::SetFullscreen`. Idempotent where the toggle is
    /// not: an agent that wants a window fullscreen need not read its state
    /// first. It does not move focus, so a window in a column that is not
    /// focused is fullscreen but does not cover the output until its column
    /// is focused. An unknown id does nothing, and so does a window stacked
    /// under another in its column (only a column's focused window may be
    /// fullscreen). Additive like the toggle: no `PROTOCOL_VERSION` bump.
    SetFullscreen {
        id: u64,
        fullscreen: bool,
    },
    /// Put the focused window into maximized (filling its output's usable
    /// area, bar visible), or take it out -- the wire half of
    /// `scoot_core::Action::ToggleMaximize`, whose doc has the rules. With
    /// no window focused, does nothing. Additive: a client that never sends
    /// this tag decodes exactly as before, so no `PROTOCOL_VERSION` bump.
    ToggleMaximize,
    /// Put one specific window into maximized (`maximized: true`) or take
    /// it out, by the id `scoot msg windows` reports -- the absolute half of
    /// `ToggleMaximize`, and the wire half of
    /// `scoot_core::Action::SetMaximized`. Idempotent where the toggle is
    /// not: an agent that wants a window maximized need not read its state
    /// first. It does not move focus, so a window in a column that is not
    /// focused is maximized but does not fill the usable area until its
    /// column is focused. An unknown id does nothing, and so does a window
    /// stacked under another in its column (only a column's focused window
    /// may be maximized). Additive like the toggle: no `PROTOCOL_VERSION`
    /// bump.
    SetMaximized {
        id: u64,
        maximized: bool,
    },
    /// Float the focused window above its workspace's scrolling strip, or
    /// put it back in the strip as a column right of the strip's focused one
    /// -- the wire half of `scoot_core::Action::ToggleFloating`, whose doc
    /// has the rules (a floating window is centred on its parent or output,
    /// sizes itself, and is raised when focused). With no window focused,
    /// does nothing. Additive: a client that never sends this tag decodes
    /// exactly as before, so no `PROTOCOL_VERSION` bump.
    ToggleFloating,
    /// Float one specific window (`floating: true`) or put it back in the
    /// strip, by the id `scoot msg windows` reports -- the absolute half of
    /// `ToggleFloating`, and the wire half of
    /// `scoot_core::Action::SetFloating`. Idempotent where the toggle is not,
    /// and it does not move focus. An unknown id does nothing. Additive like
    /// the toggle: no `PROTOCOL_VERSION` bump.
    SetFloating {
        id: u64,
        floating: bool,
    },
    /// Move focus between the focused workspace's floating windows (the top
    /// one) and its strip (the strip's focused window) -- the wire half of
    /// `scoot_core::Action::ToggleFloatingFocus`. Does nothing when the other
    /// side is empty. Additive: no `PROTOCOL_VERSION` bump.
    ToggleFloatingFocus,
    /// Move a floating window so its top-left corner is at `x`, `y`, in the
    /// same global logical coordinates `scoot msg windows` reports `rect` in
    /// -- the wire half of `scoot_core::Action::MoveFloating`. Clamped
    /// inside the usable area of the output it lands on (`windows` then
    /// reports where it went); a position over another output moves it to
    /// that output's active workspace. It does not move focus (unless the
    /// window was focused, when focus goes with it to another output). An
    /// unknown id, a tiled window and a fullscreen one do nothing. Additive:
    /// a client that never sends this tag decodes exactly as before, so no
    /// `PROTOCOL_VERSION` bump.
    MoveFloating {
        id: u64,
        x: i32,
        y: i32,
    },
    /// Ask a floating window to take `width` x `height` logical pixels,
    /// keeping its top-left corner -- the wire half of
    /// `scoot_core::Action::ResizeFloating` with the bottom-right edges
    /// moving. Clamped to the window's own minimum and maximum size and to
    /// the room between its top-left corner and the usable area's bottom
    /// right (the room wins over a minimum that does not fit), and to at
    /// least 1; the window draws the new size when it
    /// answers the configure, so `windows` reports it a frame or so later.
    /// An unknown id, a tiled window and a fullscreen one do nothing.
    /// Additive like the move: no `PROTOCOL_VERSION` bump.
    ResizeFloating {
        id: u64,
        width: u32,
        height: u32,
    },
    CloseFocused,
    Spawn {
        command: Vec<String>,
    },
    /// Open the live keymap for the user: the shell spawns a terminal running
    /// `scoot msg binds` in a pager -- which terminal is decided at fire time
    /// (`xdg-terminal-exec`, else the live `Super+Return` terminal, else
    /// `foot`; see the keybindings page) -- the wire half of
    /// `scoot_core::Action::ShowKeymap`, which expands to the directive
    /// carrying that request. A unit like `Quit`: bound by default to
    /// `Super+Shift+/`, rebindable to any combo, refused while locked like
    /// any other action. Additive: a client that never sends this tag
    /// decodes exactly as before, so no `PROTOCOL_VERSION` bump.
    ShowKeymap,
    /// Lock the session: run the compositor's `[lock] command` (scootlock
    /// by default). Answered by scoot itself, never by the layout core. A
    /// unit like `Quit`, bound by default to `Super+Escape`. The one action
    /// not refused while locked: over a live locker it does nothing and
    /// answers `ok`, so "make sure the session is locked" can be sent
    /// blind; over an abandoned lock (the locker died) it runs the command,
    /// whose locker takes the lock over. A command
    /// that did not start answers an `error`. Additive: a client that never
    /// sends this tag decodes exactly as before, so no `PROTOCOL_VERSION`
    /// bump.
    Lock,
    Quit,
}

impl Action {
    /// The shell-answered half of this action, if it is one: the actions
    /// with no `scoot_core::Action` twin. `None` for every core action.
    pub fn as_shell(&self) -> Option<ShellAction> {
        match self {
            Self::FocusRecent { n } => Some(ShellAction::FocusRecent { n: *n }),
            Self::Switcher { step, window } => Some(ShellAction::Switcher {
                step: *step,
                window: *window,
            }),
            Self::Lock => Some(ShellAction::Lock),
            _ => None,
        }
    }
}

impl From<ShellAction> for Action {
    fn from(action: ShellAction) -> Self {
        match action {
            ShellAction::FocusRecent { n } => Self::FocusRecent { n },
            ShellAction::Switcher { step, window } => Self::Switcher { step, window },
            ShellAction::Lock => Self::Lock,
        }
    }
}
