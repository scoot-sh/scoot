//! The window switcher: a focus history, and `Alt+Tab` / `Super+Tab`
//! cycling through it.
//!
//! The compositor owns both halves, because only it sees every focus change
//! and every key: the history ([`Mru`]) is touched in `set_focus`, the one
//! place window focus moves (binds, clicks, IPC, activation, a taskbar, a
//! close refocusing), and a cycle ([`Cycle`]) is opened, stepped and closed
//! from the key path. The UI is a separate client (`scootlaunch
//! --switcher` by default, `[switcher] command`) that draws what the
//! `switcher` event says and nothing else: it takes no keyboard, so the
//! switcher works the same with the UI missing, crashed or slow.
//!
//! # A cycle
//!
//! - **Open.** A `switcher next` bind (or IPC action) snapshots the history
//!   (in `[switcher] scope`) and selects the previous window; `switcher
//!   prev` selects the least recent. With no window in scope nothing
//!   opens. Focus does not move while a cycle is open.
//! - **Step.** While open, scoot takes `Tab` (`Shift+Tab` back), the arrow
//!   keys, `Return` (commit) and `Escape` (cancel) itself, whatever is
//!   bound to them, and never forwards them. Holding `Tab` steps at the
//!   keyboard's repeat rate. A modifier press passes through; any other key
//!   cancels the cycle and is then handled as usual, so the keyboard is
//!   never stuck behind a cycle.
//! - **Commit.** A keyboard cycle commits when every modifier its bind held
//!   (less Shift) is released: focus moves to the selected window through
//!   the same `FocusWindowId` action IPC uses, switching workspace and
//!   output as needed. An IPC cycle commits only on `switcher commit`; ten
//!   seconds without a `switcher` action cancel it.
//! - **Show.** A keyboard cycle shows its UI only once it has been open for
//!   [`SHOW_DELAY`], so a quick tap flips to the previous window with no
//!   flash. An IPC cycle shows at once.
//!
//! A window closing mid-cycle leaves it (the selection stays on the same
//! window, or clamps); the last one closing cancels it. A lock, a VT
//! switch or session pause, and the removal of the cycle's output cancel
//! it. A reload changes `scope` and `command` from the next cycle on.
//!
//! # Cost
//!
//! Nothing at idle: no timer exists while no cycle is open, and the UI
//! client sits in `poll` with no timeout. A focus change is a search and a
//! rotation in a preallocated buffer; a step is an index move plus, with a
//! `switcher` subscriber, one small encode (the window list only goes out
//! when it changed). Opening a cycle refills a preallocated buffer and
//! inserts one timer source.

mod cycle;
mod mru;
mod settings;
mod ui;
mod wire;

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use scoot_core::{Action, WindowId};
use scoot_ipc::{ShellAction, SwitcherStep};
use smithay::input::keyboard::{Keysym, ModifiersState};
use smithay::reexports::calloop::RegistrationToken;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

pub(crate) use cycle::{Cycle, Direction, Origin, Removal};
pub(crate) use mru::Mru;
pub(crate) use settings::{ResolvedSwitcher, Scope, SwitcherFile, SwitcherSettings};
pub(crate) use ui::UiProcess;
pub(crate) use wire::Emit;

use super::State;
use super::keybindings::Modifiers;

/// How long a keyboard cycle stays open before its UI shows. A quick
/// `Alt+Tab` (press and release) takes 60 to 110 ms for most typists, so
/// below this a tap flips windows with no flash; above it the UI appears
/// before the hand is waiting for it (studies of perceived instantaneity
/// put the threshold near 100 to 150 ms). macOS and GNOME both delay their
/// switchers by a similar amount.
pub(crate) const SHOW_DELAY: Duration = Duration::from_millis(130);

/// How long an IPC cycle stays open without a `switcher` action before it
/// cancels: long enough for an agent to screenshot between steps, short
/// enough that a forgotten cycle does not keep `Tab` from the user.
pub(crate) const IPC_IDLE: Duration = Duration::from_secs(10);

/// The window switcher's whole state on [`State`].
#[derive(Debug, Default)]
pub(crate) struct Switcher {
    pub mru: Mru,
    pub cycle: Cycle,
    pub settings: SwitcherSettings,
    /// When an open keyboard cycle's UI shows.
    show_at: Option<Instant>,
    /// When an open IPC cycle cancels.
    idle_at: Option<Instant>,
    /// The one timer source an open cycle holds, removed when it closes.
    timer: Option<RegistrationToken>,
    /// The UI client scoot started, if any.
    pub ui: UiProcess,
    /// A new `switcher` subscriber is owed the current state: the frame
    /// tick sends it right after the `subscribed` reply.
    pub baseline_pending: bool,
    /// The event line, encoded in place and reused (see `wire.rs`).
    line: Vec<u8>,
}

/// What an open cycle does with one key press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CycleKey {
    Step(Direction),
    Commit,
    Cancel,
    /// A modifier: passes through untouched (it may be the one that
    /// reverses, or one the bind needs).
    Modifier,
    /// Anything else: cancels the cycle, then is handled as usual.
    Other,
}

/// What an open cycle does with `keysym` (the key's unshifted symbol)
/// pressed with `shift` held. Pure, so the key table is pinned directly.
pub(crate) fn cycle_key(keysym: Keysym, shift: bool) -> CycleKey {
    let back = if shift {
        Direction::Prev
    } else {
        Direction::Next
    };
    match keysym {
        Keysym::Tab | Keysym::ISO_Left_Tab => CycleKey::Step(back),
        Keysym::Right | Keysym::Down | Keysym::KP_Right | Keysym::KP_Down => {
            CycleKey::Step(Direction::Next)
        }
        Keysym::Left | Keysym::Up | Keysym::KP_Left | Keysym::KP_Up => {
            CycleKey::Step(Direction::Prev)
        }
        Keysym::Return | Keysym::KP_Enter => CycleKey::Commit,
        Keysym::Escape => CycleKey::Cancel,
        other if other.is_modifier_key() => CycleKey::Modifier,
        _ => CycleKey::Other,
    }
}

/// The modifiers a keyboard cycle waits on: the bind's own, less Shift
/// (which only reverses).
pub(crate) fn hold_of(mods: Modifiers) -> Modifiers {
    Modifiers {
        shift: false,
        ..mods
    }
}

/// Whether any modifier in `hold` is still pressed in `state`.
pub(crate) fn still_held(hold: Modifiers, state: &ModifiersState) -> bool {
    (hold.super_ && state.logo) || (hold.alt && state.alt) || (hold.ctrl && state.ctrl)
}

impl State {
    /// A window joined the session: it enters the history at the back, so
    /// the switcher reaches a window that has never been focused. A window
    /// that opens focused moves to the front in `set_focus`.
    pub(super) fn switcher_window_opened(&mut self, id: WindowId) {
        self.switcher.mru.add_back(id);
    }

    /// Window focus moved to `id`: the history's one writer of recency,
    /// called from `set_focus`.
    pub(super) fn switcher_focused(&mut self, id: WindowId) {
        self.switcher.mru.touch(id);
    }

    /// A window closed: it leaves the history, and an open cycle (keeping
    /// the selection on the same window, or clamping it). The last window
    /// of a cycle closing cancels it.
    pub(super) fn switcher_window_closed(&mut self, id: WindowId) {
        self.switcher.mru.remove(id);
        match self.switcher.cycle.remove(id) {
            Removal::Absent => {}
            Removal::Removed => self.emit_switcher(Emit::Full),
            Removal::Emptied => self.switcher_closed(None),
        }
    }

    /// Runs a shell action from a keybinding: `mods` are the bind's
    /// modifiers, what a keyboard cycle waits on.
    pub(super) fn run_shell_bind(&mut self, action: ShellAction, mods: Modifiers) {
        // Refused here as `act` refuses: nothing reaches a locked session --
        // except `lock`, which `run_lock_command` answers itself (it starts a
        // locker only when the one holding the lock is gone).
        if self.session_lock.is_locked() && action != ShellAction::Lock {
            return;
        }
        let _ = self.run_shell(
            action,
            Origin::Keyboard {
                hold: hold_of(mods),
            },
        );
    }

    /// Runs a shell action: what the binds and IPC share. `Err` carries a
    /// refusal IPC answers with.
    pub(super) fn run_shell(&mut self, action: ShellAction, origin: Origin) -> Result<(), String> {
        match action {
            ShellAction::FocusRecent { n } => {
                if let Some(id) = self.switcher.mru.get(n) {
                    self.act(Action::FocusWindowId(id));
                }
                Ok(())
            }
            ShellAction::Switcher { step, window } => match step {
                SwitcherStep::Next => {
                    self.switcher_step(Direction::Next, origin);
                    Ok(())
                }
                SwitcherStep::Prev => {
                    self.switcher_step(Direction::Prev, origin);
                    Ok(())
                }
                SwitcherStep::Commit => self.switcher_commit(window.map(WindowId)),
                SwitcherStep::Cancel => {
                    self.switcher_cancel();
                    Ok(())
                }
            },
            // The bind path gets here locked only over an abandoned lock
            // (`input.rs`); IPC answers a locked session's `lock` itself
            // (`ipc.rs`). Either way `run_lock_command` decides what runs.
            ShellAction::Lock => self.run_lock_command(),
        }
    }

    /// Whether running `action` will move window focus: what decides if an
    /// IPC request spends a clicked layer surface's keyboard focus (see
    /// `ipc.rs`). Answered before running it, since that run ends in the
    /// focus refresh the click would otherwise survive.
    pub(super) fn shell_moves_focus(&self, action: ShellAction) -> bool {
        match action {
            ShellAction::FocusRecent { n } => self.switcher.mru.get(n).is_some(),
            ShellAction::Switcher {
                step: SwitcherStep::Commit,
                window,
            } => {
                let cycle = &self.switcher.cycle;
                cycle.is_open() && window.is_none_or(|id| cycle.windows().contains(&WindowId(id)))
            }
            ShellAction::Switcher { .. } | ShellAction::Lock => false,
        }
    }

    /// Opens a cycle or moves its selection. A keyboard cycle whose bind
    /// holds no modifier (a bare key) commits at once: there is nothing to
    /// release.
    pub(super) fn switcher_step(&mut self, direction: Direction, origin: Origin) {
        let now = Instant::now();
        if self.switcher.cycle.is_open() {
            self.switcher.cycle.step(direction);
            // An IPC step shows the cycle at once and pushes its idle
            // deadline out -- before any re-arm below, which reads it.
            if matches!(origin, Origin::Ipc) {
                self.switcher.idle_at = Some(now + IPC_IDLE);
                self.switcher.show_at = None;
                self.switcher.cycle.set_visible();
            }
            // A step from the other source takes the cycle over: a key on
            // an IPC cycle makes it a keyboard one (committed on release),
            // an agent stepping a held cycle makes it an IPC one (closed
            // only by commit, cancel, a key or the idle deadline).
            if self.switcher.cycle.origin() != origin {
                self.switcher.cycle.set_origin(origin);
                self.arm_switcher_timer(now);
            }
            self.emit_switcher(Emit::Step);
        } else if !self.open_cycle(direction, origin, now) {
            return;
        }
        if let Origin::Keyboard { hold } = origin
            && hold == Modifiers::default()
        {
            let _ = self.switcher_commit(None);
        }
    }

    /// Opens a cycle over the history in scope. `false` when nothing is in
    /// scope (no cycle, no event, no UI).
    fn open_cycle(&mut self, direction: Direction, origin: Origin, now: Instant) -> bool {
        let focused_output = self.world.focused_output();
        let active = focused_output
            .and_then(|output| self.world.workspaces(output))
            .map(|workspaces| workspaces.active);
        let scope = self.switcher.settings.scope;
        let Self {
            switcher, world, ..
        } = self;
        let in_scope = |id: &WindowId| match world.window_workspace(*id) {
            None => false,
            Some((output, workspace, _)) => match scope {
                Scope::All => true,
                Scope::Output => Some(output) == focused_output,
                Scope::Workspace => Some(output) == focused_output && Some(workspace) == active,
            },
        };
        let opened = switcher.cycle.open(
            switcher.mru.iter().filter(in_scope),
            self.focus,
            direction,
            origin,
            focused_output,
        );
        if !opened {
            return false;
        }
        self.switcher.show_at = None;
        self.switcher.idle_at = None;
        match origin {
            Origin::Keyboard { .. } => self.switcher.show_at = Some(now + SHOW_DELAY),
            Origin::Ipc => {
                self.switcher.cycle.set_visible();
                self.switcher.idle_at = Some(now + IPC_IDLE);
            }
        }
        self.arm_switcher_timer(now);
        self.ensure_switcher_ui(now);
        self.emit_switcher(Emit::Full);
        true
    }

    /// Commits the open cycle: focuses `window` (which must be one of the
    /// cycle's) or the selection, and closes it.
    pub(super) fn switcher_commit(&mut self, window: Option<WindowId>) -> Result<(), String> {
        if !self.switcher.cycle.is_open() {
            return Err("no window switcher is open".to_owned());
        }
        if let Some(id) = window
            && !self.switcher.cycle.select(id)
        {
            return Err(format!("window {} is not in the open switcher", id.0));
        }
        let chosen = self.switcher.cycle.close();
        self.switcher_closed(chosen);
        if let Some(id) = chosen {
            self.act(Action::FocusWindowId(id));
        }
        Ok(())
    }

    /// Closes the open cycle without moving focus. Nothing when none is
    /// open, so every cancel path may call it unconditionally.
    pub(crate) fn switcher_cancel(&mut self) {
        if self.switcher.cycle.close().is_some() {
            self.switcher_closed(None);
        }
    }

    /// The tail every close shares: the timer goes, a held switcher step's
    /// repeat ends, and subscribers hear the outcome.
    fn switcher_closed(&mut self, committed: Option<WindowId>) {
        self.switcher.show_at = None;
        self.switcher.idle_at = None;
        if let Some(token) = self.switcher.timer.take() {
            self.loop_handle.remove(token);
        }
        if self
            .bind_repeat
            .as_ref()
            .is_some_and(|repeat| repeat.is_switcher_step())
        {
            self.cancel_bind_repeat();
        }
        self.emit_switcher(Emit::Closed(committed));
    }

    /// What an open cycle does with a key press: `Some` when the key was
    /// the cycle's (step, commit or cancel) and must not reach anything
    /// else, `None` when it passes on (a modifier, or any other key, which
    /// cancels the cycle first).
    pub(super) fn switcher_key(&mut self, keysym: Keysym, mods: Modifiers) -> Option<CycleKey> {
        let mut key = cycle_key(keysym, mods.shift);
        // The modifiers a keyboard take-over waits on: the ones held now,
        // or, for a bound key, the bind's own.
        let mut hold = hold_of(mods);
        if key == CycleKey::Other
            && let Some((bound, bind_mods)) = self.bound_cycle_key(keysym, mods)
        {
            key = bound;
            hold = hold_of(bind_mods);
        }
        match key {
            CycleKey::Step(direction) => {
                // A key with a modifier held takes an IPC cycle over: it
                // becomes a keyboard one, committed when that modifier
                // comes up. A bare key (or Shift alone) steps an IPC cycle
                // and leaves it the agent's.
                let origin = match self.switcher.cycle.origin() {
                    Origin::Ipc if hold != Modifiers::default() => Origin::Keyboard { hold },
                    origin => origin,
                };
                self.switcher_step(direction, origin);
            }
            CycleKey::Commit => {
                let _ = self.switcher_commit(None);
            }
            CycleKey::Cancel => self.switcher_cancel(),
            CycleKey::Modifier => return None,
            CycleKey::Other => {
                self.switcher_cancel();
                return None;
            }
        }
        Some(key)
    }

    /// What a key the cycle does not know by itself is bound to, when that
    /// is a switcher step: `Some((key, the bind's modifiers))`. The exact
    /// combo first; then, with Shift held, the combo without it, reversed
    /// -- Shift turns a rebound step around the way it turns Tab around.
    fn bound_cycle_key(&self, keysym: Keysym, mods: Modifiers) -> Option<(CycleKey, Modifiers)> {
        let as_key = |action: ShellAction, reverse: bool| match action {
            ShellAction::Switcher { step, .. } => match (step, reverse) {
                (SwitcherStep::Next, false) | (SwitcherStep::Prev, true) => {
                    Some(CycleKey::Step(Direction::Next))
                }
                (SwitcherStep::Next, true) | (SwitcherStep::Prev, false) => {
                    Some(CycleKey::Step(Direction::Prev))
                }
                (SwitcherStep::Commit, _) => Some(CycleKey::Commit),
                (SwitcherStep::Cancel, _) => Some(CycleKey::Cancel),
            },
            ShellAction::FocusRecent { .. } | ShellAction::Lock => None,
        };
        if let Some(key) = self
            .keybindings
            .shell_at(keysym, mods)
            .and_then(|action| as_key(action, false))
        {
            return Some((key, mods));
        }
        if mods.shift {
            let unshifted = Modifiers {
                shift: false,
                ..mods
            };
            if let Some(key) = self
                .keybindings
                .shell_at(keysym, unshifted)
                .and_then(|action| as_key(action, true))
            {
                return Some((key, unshifted));
            }
        }
        None
    }

    /// After every key event while a keyboard cycle is open: commits once
    /// none of the bind's modifiers is held. One branch when no cycle is
    /// open.
    pub(super) fn switcher_check_release(&mut self, state: &ModifiersState) {
        if !self.switcher.cycle.is_open() {
            return;
        }
        if let Origin::Keyboard { hold } = self.switcher.cycle.origin()
            && !still_held(hold, state)
        {
            let _ = self.switcher_commit(None);
        }
    }

    /// Closes a keyboard cycle without switching once none of its
    /// modifiers is held. Two callers: a virtual keyboard that went away
    /// mid-cycle (destroyed or disconnected), and a virtual key with
    /// `[virtual_input] binds` off (see `virtual_key`). Neither release is
    /// the user confirming a choice, so neither picks a window.
    pub(super) fn switcher_cancel_if_released(&mut self, state: &ModifiersState) {
        if let Origin::Keyboard { hold } = self.switcher.cycle.origin()
            && self.switcher.cycle.is_open()
            && !still_held(hold, state)
        {
            self.switcher_cancel();
        }
    }

    /// Re-fires a held switcher step: only into an open cycle, so a repeat
    /// that outlives its cycle (the modifier came up first) never opens a
    /// new one.
    pub(super) fn repeat_shell(&mut self, action: ShellAction) {
        if let ShellAction::Switcher {
            step: step @ (SwitcherStep::Next | SwitcherStep::Prev),
            ..
        } = action
            && self.switcher.cycle.is_open()
            && !self.session_lock.is_locked()
        {
            let direction = if step == SwitcherStep::Next {
                Direction::Next
            } else {
                Direction::Prev
            };
            let origin = self.switcher.cycle.origin();
            self.switcher_step(direction, origin);
        }
    }

    /// Inserts the cycle's one timer source if it has none: it fires at the
    /// show deadline (keyboard) or the idle deadline (IPC).
    fn arm_switcher_timer(&mut self, now: Instant) {
        if self.switcher.timer.is_some() {
            return;
        }
        let Some(due) = self.switcher_deadline() else {
            return;
        };
        match self.loop_handle.insert_source(
            Timer::from_duration(due.saturating_duration_since(now)),
            switcher_timeout,
        ) {
            Ok(token) => self.switcher.timer = Some(token),
            // Without the timer a keyboard cycle never shows its UI (it
            // still commits on release) and an IPC cycle never times out
            // (it still closes on commit, cancel or a key): degraded, not
            // stuck.
            Err(error) => tracing::error!(%error, "could not arm the switcher timer"),
        }
    }

    /// The next deadline an open cycle has: showing, or idling out.
    fn switcher_deadline(&self) -> Option<Instant> {
        if !self.switcher.cycle.is_open() {
            return None;
        }
        match self.switcher.cycle.origin() {
            Origin::Keyboard { .. } if !self.switcher.cycle.is_visible() => self.switcher.show_at,
            Origin::Keyboard { .. } => None,
            Origin::Ipc => self.switcher.idle_at,
        }
    }

    /// The timer's firing, against an explicit clock so tests drive it.
    pub(super) fn note_switcher_timeout(&mut self, now: Instant) -> TimeoutAction {
        if !self.switcher.cycle.is_open() {
            self.switcher.timer = None;
            return TimeoutAction::Drop;
        }
        match self.switcher.cycle.origin() {
            Origin::Keyboard { .. } => {
                if let Some(show_at) = self.switcher.show_at
                    && now >= show_at
                    && !self.switcher.cycle.is_visible()
                {
                    self.switcher.cycle.set_visible();
                    self.switcher.show_at = None;
                    self.emit_switcher(Emit::Step);
                }
            }
            Origin::Ipc => {
                if self.switcher.idle_at.is_some_and(|idle_at| now >= idle_at) {
                    tracing::debug!("the IPC window switcher idled out; cancelling it");
                    // The close removes the source itself; dropping it
                    // here as well would remove it twice.
                    self.switcher.timer = None;
                    self.switcher_cancel();
                    return TimeoutAction::Drop;
                }
            }
        }
        match self.switcher_deadline() {
            Some(due) => TimeoutAction::ToDuration(due.saturating_duration_since(now)),
            None => {
                self.switcher.timer = None;
                TimeoutAction::Drop
            }
        }
    }
}

/// The calloop callback: [`State::note_switcher_timeout`] at the timer's
/// own firing time.
fn switcher_timeout(now: Instant, _: &mut (), state: &mut State) -> TimeoutAction {
    state.note_switcher_timeout(now)
}

/// Whether `action` is a switcher step (`next`/`prev`): what repeats while
/// its key is held.
pub(crate) fn is_step(action: ShellAction) -> bool {
    matches!(
        action,
        ShellAction::Switcher {
            step: SwitcherStep::Next | SwitcherStep::Prev,
            ..
        }
    )
}

/// The shell action one step direction re-fires as.
pub(crate) fn step_action(direction: Direction) -> ShellAction {
    ShellAction::Switcher {
        step: match direction {
            Direction::Next => SwitcherStep::Next,
            Direction::Prev => SwitcherStep::Prev,
        },
        window: None,
    }
}
