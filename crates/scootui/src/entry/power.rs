//! The greeter's power row, as state: the lab auth kit's `PowerActions`
//! (`lab/src/scene/auth/PowerActions.vue`).
//!
//! - **Suspend** acts at once: it is harmless and instantly reversible.
//! - **Restart** and **Shut down** arm an inline confirm in place of the
//!   row ("Restart now?", a bare Cancel holding keyboard focus, the tinted
//!   action). The action goes through only on its own button, and only
//!   [`CONFIRM_GUARD_MS`] after arming: the second half of a double click
//!   or a double Enter is ignored.
//! - Cancel, Escape, a Tab out of the confirm, and
//!   [`CONFIRM_REVERT_MS`] with no input all close it with nothing done.
//!   Any key or pointer press while it is open restarts that wait. It
//!   shows no countdown, and the revert is the only wake it asks for.
//!   Input that arrives after the wait ran out, before the app's tick,
//!   finds it closed ([`PowerOutcome::Disarmed`]): the revert is checked
//!   first, so a stale confirm never acts.
//! - An action the system does not offer ([`PowerCan`]) is disabled:
//!   skipped by focus, its presses ignored. Withdrawing the armed one
//!   closes the confirm.
//!
//! The widget never performs anything. [`PowerOutcome::Perform`] hands
//! the action to the app, which calls logind (or a configured command)
//! and says what happened.
//!
//! ## With the focus chain
//!
//! Each row button is a [`StopKind::Button`] stop in the screen's
//! [`AuthChain`](super::AuthChain), built with [`PowerActions::stop`]:
//! disabled when not offered, `open` while its confirm is armed. Enter or
//! Space on a row stop ([`ChainOutcome::Activate`](super::ChainOutcome))
//! is [`PowerActions::press`]. While the confirm is armed, feed every key
//! to [`PowerActions::key`] first. It keeps Tab and Shift+Tab inside the
//! confirm (Cancel, then the action) and answers [`PowerOutcome::Pass`]
//! for a Tab that leaves it. Give that key to the chain, which reports
//! [`ChainOutcome::LeftOpen`](super::ChainOutcome), and call
//! [`PowerActions::cancel`]. The chain's focus stays on the stop that
//! armed the confirm while it is open, so when the confirm closes in place
//! (Cancel, Escape, the revert, the action), focus is back on the button
//! that opened it with no move. A click on another stop
//! ([`AuthChain::pointer_focus`](super::AuthChain::pointer_focus)) reports
//! the same `LeftOpen`: [`cancel`](PowerActions::cancel) then too, one
//! popup at a time.
//!
//! Times are milliseconds on any clock the caller keeps, as a `u32` that
//! wraps (as [`Attempt`](super::Attempt)'s). Nothing here reads a clock
//! or allocates.

use super::auth_chain::{KEY_ISO_LEFT_TAB, KEY_KP_SPACE, KEY_SPACE, KeyMods, Stop, StopKind};
use super::elapsed::elapsed_ms;
use super::icon_glyph::AuthIcon;
use super::line::{KEY_ESCAPE, KEY_KP_ENTER, KEY_RETURN, KEY_TAB};
use crate::surface::auth::{CONFIRM_GUARD_MS, CONFIRM_REVERT_MS};

/// One power action, in the row's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Suspend,
    Restart,
    ShutDown,
}

impl PowerAction {
    /// The row, left to right.
    pub const ALL: [Self; 3] = [Self::Suspend, Self::Restart, Self::ShutDown];

    /// The button's label and the confirm's action: "Restart", never
    /// "Reboot", across the desktop.
    pub fn label(self) -> &'static str {
        match self {
            Self::Suspend => "Suspend",
            Self::Restart => "Restart",
            Self::ShutDown => "Shut down",
        }
    }

    /// The confirm's question. Suspend never asks one.
    pub fn question(self) -> &'static str {
        match self {
            Self::Suspend => "Suspend now?",
            Self::Restart => "Restart now?",
            Self::ShutDown => "Shut down now?",
        }
    }

    /// The row button's glyph.
    pub fn icon(self) -> AuthIcon {
        match self {
            Self::Suspend => AuthIcon::Suspend,
            Self::Restart => AuthIcon::Restart,
            Self::ShutDown => AuthIcon::ShutDown,
        }
    }

    /// Whether the action arms a confirm rather than acting at once.
    pub fn confirms(self) -> bool {
        self != Self::Suspend
    }

    /// Its place in [`Self::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
}

/// Which actions the system offers (logind's `CanSuspend`, `CanReboot`,
/// `CanPowerOff`, or a configured command). All are offered by default,
/// as in the lab: only a known "no" disables one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerCan {
    pub suspend: bool,
    pub restart: bool,
    pub shut_down: bool,
}

impl Default for PowerCan {
    fn default() -> Self {
        Self {
            suspend: true,
            restart: true,
            shut_down: true,
        }
    }
}

impl PowerCan {
    /// Whether `action` is offered.
    pub fn allows(self, action: PowerAction) -> bool {
        match action {
            PowerAction::Suspend => self.suspend,
            PowerAction::Restart => self.restart,
            PowerAction::ShutDown => self.shut_down,
        }
    }
}

/// Which of the confirm's two buttons holds focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmFocus {
    /// Cancel: where focus lands when the confirm arms.
    Cancel,
    /// The tinted action.
    Action,
}

/// What a press, key or tick did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerOutcome {
    /// No action, and nothing the caller must act on or repaint (a
    /// disabled action, a guarded activation, a key the confirm swallows).
    /// The revert's wait may have restarted: input while armed does that,
    /// and [`PowerActions::next_wake`] says when it is due.
    Ignored,
    /// Not the confirm's key: a Tab leaving it, or any key with nothing
    /// armed. Give it to the focus chain.
    Pass,
    /// The confirm opened for this action with Cancel focused: mark its
    /// stop open and repaint.
    Armed(PowerAction),
    /// Focus moved between Cancel and the action: repaint.
    Moved,
    /// The confirm closed with nothing done (Cancel, Escape, the revert,
    /// a Tab out, the action withdrawn): mark the stop closed and repaint.
    Disarmed(PowerAction),
    /// Perform this action now. The confirm, if any, is already closed.
    Perform(PowerAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Armed {
    action: PowerAction,
    focus: ConfirmFocus,
    /// When it armed: the guard runs from here.
    at: u32,
    /// The last input while armed: the revert runs from here.
    input: u32,
}

/// The power row's state: what is offered, and the armed confirm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PowerActions {
    can: PowerCan,
    armed: Option<Armed>,
}

impl PowerActions {
    /// The row with `can` offered and nothing armed.
    pub fn new(can: PowerCan) -> Self {
        Self { can, armed: None }
    }

    /// What is offered.
    pub fn can(&self) -> PowerCan {
        self.can
    }

    /// Whether `action` is offered.
    pub fn allows(&self, action: PowerAction) -> bool {
        self.can.allows(action)
    }

    /// The system's offer changed. Withdrawing the armed action closes
    /// its confirm ([`PowerOutcome::Disarmed`]).
    pub fn set_can(&mut self, can: PowerCan) -> PowerOutcome {
        self.can = can;
        match self.armed {
            Some(armed) if !can.allows(armed.action) => self.disarm(),
            _ => PowerOutcome::Ignored,
        }
    }

    /// The action whose confirm is open, if one is.
    pub fn armed(&self) -> Option<PowerAction> {
        self.armed.map(|a| a.action)
    }

    /// Which confirm button holds focus, while one is open.
    pub fn confirm_focus(&self) -> Option<ConfirmFocus> {
        self.armed.map(|a| a.focus)
    }

    /// The focus-chain stop for `action`'s row button: enabled when
    /// offered, open while its confirm is armed.
    pub fn stop(&self, action: PowerAction) -> Stop {
        Stop {
            kind: StopKind::Button,
            enabled: self.allows(action),
            open: self.armed() == Some(action),
            busy: false,
        }
    }

    /// `action`'s row button was activated (a click, or Enter or Space on
    /// its stop) at `now`. Suspend is performed at once; Restart and Shut
    /// down arm their confirm. Ignored for an action not offered, and while
    /// a confirm is open (the row is not shown).
    pub fn press(&mut self, action: PowerAction, now: u32) -> PowerOutcome {
        if let Some(over) = self.expire(now) {
            return over;
        }
        if self.armed.is_some() || !self.allows(action) {
            return PowerOutcome::Ignored;
        }
        if !action.confirms() {
            return PowerOutcome::Perform(action);
        }
        self.armed = Some(Armed {
            action,
            focus: ConfirmFocus::Cancel,
            at: now,
            input: now,
        });
        PowerOutcome::Armed(action)
    }

    /// The confirm's action button was activated at `now`: performed and
    /// closed, unless it armed less than [`CONFIRM_GUARD_MS`] ago (then
    /// ignored, and the confirm stays open). Ignored with nothing armed.
    pub fn confirm(&mut self, now: u32) -> PowerOutcome {
        if let Some(over) = self.expire(now) {
            return over;
        }
        let Some(armed) = self.armed.as_mut() else {
            return PowerOutcome::Ignored;
        };
        armed.input = now;
        // A stamp just before the arming (two clocks read out of order)
        // reads 0 here: inside the guard, never past it.
        if elapsed_ms(now, armed.at) < CONFIRM_GUARD_MS {
            return PowerOutcome::Ignored;
        }
        let action = armed.action;
        self.armed = None;
        if self.allows(action) {
            PowerOutcome::Perform(action)
        } else {
            PowerOutcome::Disarmed(action)
        }
    }

    /// Cancel was activated, or the caller closes the confirm (a Tab out
    /// of it, a pointer focus elsewhere): closed with nothing done.
    /// Ignored with nothing armed.
    pub fn cancel(&mut self) -> PowerOutcome {
        self.disarm()
    }

    /// A pointer press anywhere in the widget at `now`: restarts the
    /// revert's wait while a confirm is open. Answers
    /// [`PowerOutcome::Disarmed`] when the confirm's wait had already run
    /// out (no tick came between): the input is too late to keep it.
    pub fn input(&mut self, now: u32) -> PowerOutcome {
        if let Some(over) = self.expire(now) {
            return over;
        }
        if let Some(armed) = self.armed.as_mut() {
            armed.input = now;
        }
        PowerOutcome::Ignored
    }

    /// A key at `now` while focus is in the power row. With nothing armed,
    /// every key is the chain's ([`PowerOutcome::Pass`]). While a confirm
    /// is open, every key restarts its wait, and:
    ///
    /// - Escape cancels it.
    /// - Enter or Space activates the focused button (Cancel, or the
    ///   action under the guard).
    /// - Tab moves from Cancel to the action, Shift+Tab back; a Tab past
    ///   either end is [`PowerOutcome::Pass`], for the chain to leave by.
    /// - Any other key is swallowed: an open confirm takes every key but
    ///   a Tab out, as an open stop does in the chain.
    pub fn key(&mut self, keysym: u32, mods: KeyMods, now: u32) -> PowerOutcome {
        if let Some(over) = self.expire(now) {
            return over;
        }
        let Some(armed) = self.armed.as_mut() else {
            return PowerOutcome::Pass;
        };
        armed.input = now;
        let shortcut = mods.ctrl || mods.alt || mods.logo;
        let tab = keysym == KEY_TAB || keysym == KEY_ISO_LEFT_TAB;
        if tab && !shortcut {
            let back = keysym == KEY_ISO_LEFT_TAB || mods.shift;
            return match (armed.focus, back) {
                (ConfirmFocus::Cancel, false) => {
                    armed.focus = ConfirmFocus::Action;
                    PowerOutcome::Moved
                }
                (ConfirmFocus::Action, true) => {
                    armed.focus = ConfirmFocus::Cancel;
                    PowerOutcome::Moved
                }
                _ => PowerOutcome::Pass,
            };
        }
        if keysym == KEY_ESCAPE {
            return self.disarm();
        }
        let enter = keysym == KEY_RETURN || keysym == KEY_KP_ENTER;
        let space = keysym == KEY_SPACE || keysym == KEY_KP_SPACE;
        if (enter || space) && !shortcut {
            return match armed.focus {
                ConfirmFocus::Cancel => self.disarm(),
                ConfirmFocus::Action => self.confirm(now),
            };
        }
        PowerOutcome::Ignored
    }

    /// The caller's clock reached `now`: a confirm with no input for
    /// [`CONFIRM_REVERT_MS`] closes, with nothing done.
    pub fn tick(&mut self, now: u32) -> PowerOutcome {
        match self.armed {
            Some(armed) if elapsed_ms(now, armed.input) >= CONFIRM_REVERT_MS => self.disarm(),
            _ => PowerOutcome::Ignored,
        }
    }

    /// Milliseconds from `now` until the next [`Self::tick`] that changes
    /// anything: the revert, while a confirm is open; `None` otherwise.
    pub fn next_wake(&self, now: u32) -> Option<u32> {
        let armed = self.armed?;
        Some(CONFIRM_REVERT_MS.saturating_sub(elapsed_ms(now, armed.input)))
    }

    /// The revert, run before any input at `now` is taken: a press, key or
    /// activation that arrives after the wait ran out, with no tick in
    /// between, finds the confirm already closed. `Some(Disarmed)` then,
    /// and the input is spent on closing it; `None` while it still holds.
    fn expire(&mut self, now: u32) -> Option<PowerOutcome> {
        match self.tick(now) {
            PowerOutcome::Ignored => None,
            over => Some(over),
        }
    }

    fn disarm(&mut self) -> PowerOutcome {
        match self.armed.take() {
            Some(armed) => PowerOutcome::Disarmed(armed.action),
            None => PowerOutcome::Ignored,
        }
    }
}
