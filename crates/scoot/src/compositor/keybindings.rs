//! The keyboard-shortcut table: vim motions for direction, Super as scoot's
//! own modifier. Matching is pure and unit-testable -- it takes a keysym and
//! the modifiers currently held, nothing live -- following the same shape as
//! `first_free` in `nested/buffers.rs` and `keysym_for_char` in `input.rs`.
//!
//! Matching uses each key's *unshifted* (level 0) keysym rather than the
//! shifted symbol xkb would otherwise produce (e.g. `Keysym::h`, never
//! `Keysym::H`), with Shift tracked as an ordinary modifier instead. That
//! sidesteps case entirely: a table keyed on shifted symbols would need
//! case-insensitive matching to treat `Super+Shift+h` and `Super+Shift+H` as
//! the same binding, and would still be wrong for keys whose shifted form
//! isn't a simple case change (e.g. `1` vs `!`). Binding by physical key
//! identity plus explicit modifiers is both simpler and how real WM
//! keybindings (e.g. niri, sway) already work.

use scoot_core::{Action, Horizontal, Vertical};
use scoot_ipc::{ShellAction, SwitcherStep};
use smithay::input::keyboard::{Keysym, ModifiersState};

/// The modifiers a keybinding can require. Lock states (`caps_lock`,
/// `num_lock`) aren't tracked -- a binding should still fire with Caps Lock
/// on -- so this is a deliberate projection of `ModifiersState`, not a
/// wrapper around it.
///
/// `Hash` is for `config.rs`'s bind loader, which groups parsed binds by
/// combo to detect two different combo strings (aliases, modifier order,
/// case) resolving to the same binding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub super_: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl From<&ModifiersState> for Modifiers {
    fn from(state: &ModifiersState) -> Self {
        Self {
            super_: state.logo,
            shift: state.shift,
            ctrl: state.ctrl,
            alt: state.alt,
        }
    }
}

const fn mods(super_: bool, shift: bool, ctrl: bool, alt: bool) -> Modifiers {
    Modifiers {
        super_,
        shift,
        ctrl,
        alt,
    }
}

const SUPER: Modifiers = mods(true, false, false, false);
const SUPER_SHIFT: Modifiers = mods(true, true, false, false);
const SUPER_ALT: Modifiers = mods(true, false, false, true);
const SUPER_CTRL: Modifiers = mods(true, false, true, false);
const SUPER_CTRL_SHIFT: Modifiers = mods(true, true, true, false);
const CTRL_ALT: Modifiers = mods(false, false, true, true);
const ALT: Modifiers = mods(false, false, false, true);
const ALT_SHIFT: Modifiers = mods(false, true, false, true);

/// What a keybinding can be bound to.
///
/// `Action` is the ordinary case: a window-management action, handled
/// identically by every backend via `State::act`. `ChangeVt` exists
/// separately, rather than as another `scoot_core::Action` variant, because
/// switching kernel virtual terminals is a Linux-session concern with no
/// meaning outside `--tty` -- `scoot_core` stays platform-independent on
/// purpose (this project's stated future goal is a macOS Accessibility-API
/// adapter that depends on that). See `tty::init` for where `ChangeVt`
/// bindings get added to the table, and `State::change_vt` for what handling
/// one actually does.
///
/// `Shell` is the third kind: an action scoot answers from its own focus
/// history rather than the layout core (`switcher next|prev|commit|cancel`
/// and `focus-recent N`, see `switcher.rs`). It shares the action grammar
/// (`scootctl::action`) with `Action`, so a bind and `scoot msg action`
/// spell it the same way, but never reaches `scoot_core`.
#[derive(Clone, Debug, PartialEq)]
pub enum Bound {
    Action(Action),
    ChangeVt(u32),
    Shell(ShellAction),
}

/// A `switcher` step as a bound target (no window: a key commits the
/// selection).
const fn switcher(step: SwitcherStep) -> Bound {
    Bound::Shell(ShellAction::Switcher { step, window: None })
}

/// The digit keys, in order: `DIGITS[i]` is the keycap for workspace index
/// `i` (keycap 1-based, core index 0-based, so `Super+3` is index 2). One
/// shared order for the default table below and its tests, so the two
/// cannot disagree about which key means which workspace.
const DIGITS: [Keysym; 9] = [
    Keysym::_1,
    Keysym::_2,
    Keysym::_3,
    Keysym::_4,
    Keysym::_5,
    Keysym::_6,
    Keysym::_7,
    Keysym::_8,
    Keysym::_9,
];

/// Per-bind opt-ins beyond the action itself: what a `[binds]` entry's
/// table form (`{ action = "...", repeat = true, allow_when_locked = true }`
/// -- see `config.rs`) asks for. Both default off, so a plain string bind
/// and every built-in default behaves exactly as before: fire once, and
/// never while the session is locked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BindFlags {
    /// Re-fire this bind while its key is held, at the seat keyboard's own
    /// repeat delay and rate (see `bind_repeat.rs`). Honored only for
    /// actions that are safe to repeat -- `quit` and `close` never repeat,
    /// even when flagged (see `config.rs`).
    pub repeat: bool,
    /// Let a `spawn` bind fire while the session is locked (volume,
    /// brightness and media keys -- see `bind_repeat.rs`). Honored only for
    /// `spawn`: any other action keeps today's refusal, even when flagged.
    pub allow_when_locked: bool,
}

/// A direction a scroll bind can name: the sign of the axis value clients
/// receive (positive vertical is `Down`, positive horizontal `Right`), so
/// "scroll-down" is whatever scrolls the user's apps down -- the natural-scroll
/// setting included, with no second knob here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollDir {
    Left,
    Right,
    Up,
    Down,
}

impl ScrollDir {
    /// The spelling a `[binds]` key uses, which is also the key name
    /// `scoot msg binds` prints.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Left => "scroll-left",
            Self::Right => "scroll-right",
            Self::Up => "scroll-up",
            Self::Down => "scroll-down",
        }
    }

    /// `scroll-left|right|up|down`, case-insensitively. No xkb keysym has one
    /// of these names (a test pins that), so the namespace is free.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Left, Self::Right, Self::Up, Self::Down]
            .into_iter()
            .find(|dir| name.eq_ignore_ascii_case(dir.name()))
    }
}

/// What a binding is triggered by: a key, or a scroll direction. The table
/// keeps both in one list so collision detection, unbinding, reload diffs and
/// the `binds` reply handle scroll binds the same way as key binds -- a second
/// table would need its own copy of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Key(Keysym),
    Scroll(ScrollDir),
}

// `Keysym` does not implement `Hash`; `config.rs`'s collision grouping needs
// one, and the raw code is the identity `Keysym`'s own equality uses.
impl std::hash::Hash for Trigger {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Self::Key(keysym) => {
                0u8.hash(state);
                keysym.raw().hash(state);
            }
            Self::Scroll(dir) => {
                1u8.hash(state);
                dir.hash(state);
            }
        }
    }
}

/// The default vim-motions-plus-Super table, `Vec` rather than a `HashMap`:
/// a couple dozen entries at most, checked once per keypress -- a linear
/// scan is simpler and not measurably slower. `config.rs` builds on this
/// directly (via `insert`/`extend`) to layer a config file's `[binds]` on
/// top, using `scoot_ipc::KeyCombo` to parse the string form.
#[derive(Clone, Debug)]
pub struct Keybindings {
    table: Vec<(Modifiers, Trigger, Bound, BindFlags)>,
    /// How many entries of `table` are scroll triggers. Kept by `insert` and
    /// `remove` so the scroll path pays one integer test per event when no
    /// scroll bind exists (the default), instead of a table scan.
    scrolls: usize,
}

impl Default for Keybindings {
    fn default() -> Self {
        let mut bindings = vec![
            (
                SUPER,
                Keysym::h,
                Bound::Action(Action::FocusColumn(Horizontal::Left)),
            ),
            (
                SUPER,
                Keysym::l,
                Bound::Action(Action::FocusColumn(Horizontal::Right)),
            ),
            (
                SUPER,
                Keysym::j,
                Bound::Action(Action::FocusWindow(Vertical::Down)),
            ),
            (
                SUPER,
                Keysym::k,
                Bound::Action(Action::FocusWindow(Vertical::Up)),
            ),
            (
                SUPER_SHIFT,
                Keysym::h,
                Bound::Action(Action::MoveColumn(Horizontal::Left)),
            ),
            (
                SUPER_SHIFT,
                Keysym::l,
                Bound::Action(Action::MoveColumn(Horizontal::Right)),
            ),
            (
                SUPER_SHIFT,
                Keysym::j,
                Bound::Action(Action::MoveWindow(Vertical::Down)),
            ),
            (
                SUPER_SHIFT,
                Keysym::k,
                Bound::Action(Action::MoveWindow(Vertical::Up)),
            ),
            (
                SUPER_ALT,
                Keysym::h,
                Bound::Action(Action::ConsumeOrExpel(Horizontal::Left)),
            ),
            (
                SUPER_ALT,
                Keysym::l,
                Bound::Action(Action::ConsumeOrExpel(Horizontal::Right)),
            ),
            (
                SUPER_CTRL,
                Keysym::j,
                Bound::Action(Action::FocusWorkspace(Vertical::Down)),
            ),
            (
                SUPER_CTRL,
                Keysym::k,
                Bound::Action(Action::FocusWorkspace(Vertical::Up)),
            ),
            (
                SUPER_CTRL_SHIFT,
                Keysym::j,
                Bound::Action(Action::MoveWindowToWorkspace(Vertical::Down)),
            ),
            (
                SUPER_CTRL_SHIFT,
                Keysym::k,
                Bound::Action(Action::MoveWindowToWorkspace(Vertical::Up)),
            ),
            (SUPER, Keysym::r, Bound::Action(Action::CycleColumnWidth)),
            // The chord most tiling compositors (i3, sway, Hyprland) put
            // fullscreen on.
            (SUPER, Keysym::f, Bound::Action(Action::ToggleFullscreen)),
            // Maximize beside it: the window fills the usable area (the bar
            // stays), rather than covering the whole output like fullscreen.
            (SUPER, Keysym::m, Bound::Action(Action::ToggleMaximize)),
            // The chords i3 and sway give floating: Shift+Space floats or
            // tiles the focused window, bare Space moves focus between the
            // floating windows and the tiled ones.
            (
                SUPER_SHIFT,
                Keysym::space,
                Bound::Action(Action::ToggleFloating),
            ),
            (
                SUPER,
                Keysym::space,
                Bound::Action(Action::ToggleFloatingFocus),
            ),
            (SUPER, Keysym::q, Bound::Action(Action::CloseFocused)),
            // The default terminal; rebind this combo in `[binds]` (see
            // config.rs) to launch something else instead.
            (
                SUPER,
                Keysym::Return,
                Bound::Action(Action::Spawn(vec!["foot".into()])),
            ),
            // The live keymap in the user's own terminal (`Super+Shift+/`,
            // niri's hotkey-overlay chord): `slash` is the key's unshifted
            // symbol, Shift the tracked modifier, so the chord is Shift plus
            // the `/` key on any layout. A dedicated action rather than a
            // `Spawn` of the pager pipeline: `sh -c` with a space-carrying
            // script has no `[binds]`-grammar spelling that parses back (see
            // `Action::ShowKeymap`'s doc). Which terminal opens is decided at
            // fire time from the live table's `Super+Return` bind (see the
            // `show_keymap` module) -- rebind `Super+Return` and the keymap
            // follows it.
            (
                SUPER_SHIFT,
                Keysym::slash,
                Bound::Action(Action::ShowKeymap),
            ),
            // Cycle the desktop look: the next catalog look, wrapping.
            // Fires once and never while locked (the default flags): a swap
            // repaints pixels the lock screen owns, so it waits for unlock.
            // The desktop visibly changes and the compositor emits its look
            // event; a bar look-name module names the new look, and a
            // degraded step (a font fell back, looks skipped) posts one
            // desktop notification through the user's daemon, since this
            // spawn's own output goes nowhere.
            (
                SUPER_SHIFT,
                Keysym::t,
                Bound::Action(Action::Spawn(vec![
                    "scoot".into(),
                    "look".into(),
                    "next".into(),
                ])),
            ),
            // Choose the look and its wallpaper: scootlaunch's look picker
            // (fuzzel's dmenu where scootlaunch is not installed), the
            // focus previewed live, Escape putting back what was there.
            // Never while locked (the default flags), like the cycle bind.
            (
                SUPER_SHIFT,
                Keysym::p,
                Bound::Action(Action::Spawn(vec![
                    "scoot".into(),
                    "look".into(),
                    "pick".into(),
                ])),
            ),
            // Deliberately not Super+Shift+q: that's one slipped Shift away
            // from Super+q (close-focused), and a slip shouldn't be able to
            // end the whole session.
            (SUPER_SHIFT, Keysym::e, Bound::Action(Action::Quit)),
            // The window switcher, on both chords people bring with them:
            // Alt+Tab (Windows, GNOME, KDE) and Super+Tab (the macOS
            // Cmd+Tab position, and scoot's own modifier). Shift reverses.
            // Held, Tab steps at the keyboard's repeat rate; releasing the
            // modifier focuses the selection (see `switcher.rs`). Under
            // `--nested` the host usually takes Alt+Tab first; Super+Tab
            // still reaches scoot.
            (ALT, Keysym::Tab, switcher(SwitcherStep::Next)),
            (ALT_SHIFT, Keysym::Tab, switcher(SwitcherStep::Prev)),
            (SUPER, Keysym::Tab, switcher(SwitcherStep::Next)),
            (SUPER_SHIFT, Keysym::Tab, switcher(SwitcherStep::Prev)),
            // Across outputs, stepping left and right through every screen in
            // geometry order (x, then y), wrapping around -- needing neither
            // an id nor a position (ids are never reused, so a replugged
            // monitor comes back under a fresh one; stepping from the focused
            // output is what keeps these binds reaching it -- see
            // `reconnect.rs` and
            // `site/src/content/docs/scoot/outputs.md#moving-across-outputs`). The `-index`
            // actions stay for fixed screens, bound manually. Bare Super
            // focuses, Shift carries the focused window and follows it
            // there: the same split the workspace digits keep.
            (
                SUPER,
                Keysym::comma,
                Bound::Action(Action::FocusOutputDirection(Horizontal::Left)),
            ),
            (
                SUPER,
                Keysym::period,
                Bound::Action(Action::FocusOutputDirection(Horizontal::Right)),
            ),
            (
                SUPER_SHIFT,
                Keysym::comma,
                Bound::Action(Action::MoveWindowToOutputDirection(Horizontal::Left)),
            ),
            (
                SUPER_SHIFT,
                Keysym::period,
                Bound::Action(Action::MoveWindowToOutputDirection(Horizontal::Right)),
            ),
        ];
        // Numbered workspaces, 1-based on the keycap and 0-based in the
        // core: `Super+3` focuses index 2, `Super+Shift+3` carries the
        // focused window to index 2 and follows it there. Bare Super for
        // focus and Shift for move match the relative pair's convention
        // (`Super+Ctrl+j` focuses, `Super+Ctrl+Shift+j` moves). Targeting a
        // workspace that doesn't exist yet does nothing -- it neither
        // creates one nor clamps to the last one, the same rule
        // `focus-workspace-index N` already keeps over IPC. Matching is by
        // unshifted keysym (see the module doc), so `Super+Shift+1` names
        // the `1` key with Shift held, not `!`.
        for (index, keysym) in DIGITS.into_iter().enumerate() {
            bindings.push((
                SUPER,
                keysym,
                Bound::Action(Action::FocusWorkspaceIndex(index)),
            ));
            bindings.push((
                SUPER_SHIFT,
                keysym,
                Bound::Action(Action::MoveWindowToWorkspaceIndex(index)),
            ));
        }
        // No built-in default opts into either flag: window management
        // stays fire-once and locked-out, and the hardware binds that do
        // opt in live in the desktop profile's keymap (`keys-home.nix`),
        // not in every scoot session.
        Self {
            table: bindings
                .into_iter()
                .map(|(mods, keysym, bound)| {
                    (mods, Trigger::Key(keysym), bound, BindFlags::default())
                })
                .collect(),
            scrolls: 0,
        }
    }
}

impl Keybindings {
    /// Every *key* binding in table order: the modifiers, the unshifted
    /// keysym, and what the combo is bound to. Scroll binds are left out
    /// (see [`Keybindings::iter_triggers`]); the built-in defaults hold none,
    /// so `--print-default-config` iterates this to spell the default
    /// `[binds]` table back out (see `config::default_config_toml`): table
    /// order is the hardcoded `Default` order, so the emitted file is
    /// byte-stable from run to run -- unlike the `HashMap` the file loader
    /// reads, which is why the loader refuses to arbitrate collisions rather
    /// than pick a file-order winner it cannot truthfully name.
    pub fn iter(&self) -> impl Iterator<Item = (Modifiers, Keysym, &Bound, BindFlags)> + '_ {
        self.table
            .iter()
            .filter_map(|(mods, trigger, bound, flags)| match trigger {
                Trigger::Key(keysym) => Some((*mods, *keysym, bound, *flags)),
                Trigger::Scroll(_) => None,
            })
    }

    /// Every binding, key and scroll, in table order -- what the `binds`
    /// reply lists.
    pub fn iter_triggers(
        &self,
    ) -> impl Iterator<Item = (Modifiers, Trigger, &Bound, BindFlags)> + '_ {
        self.table
            .iter()
            .map(|(mods, trigger, bound, flags)| (*mods, *trigger, bound, *flags))
    }

    /// What `keysym` held with exactly `mods` is bound to, if anything --
    /// the action and its per-bind flags together. One lookup, so the
    /// per-keypress hot path pays no second scan for the flags. Key binds
    /// only: a scroll bind never matches here, so the keymap pager's
    /// `Super+Return` lookup and the global-shortcut shadow check cannot see
    /// one.
    pub fn match_key(&self, keysym: Keysym, mods: Modifiers) -> Option<(Bound, BindFlags)> {
        self.lookup(Trigger::Key(keysym), mods)
    }

    /// [`Keybindings::match_key`] for any trigger, cloning the bound action.
    pub fn lookup(&self, trigger: Trigger, mods: Modifiers) -> Option<(Bound, BindFlags)> {
        self.find(trigger, mods)
            .map(|(bound, flags)| (bound.clone(), flags))
    }

    /// What scrolling `dir` with exactly `mods` held is bound to. Borrowed:
    /// this runs per scroll event, and a `spawn` bind's command must not be
    /// cloned for an event that fires nothing.
    pub fn match_scroll(&self, dir: ScrollDir, mods: Modifiers) -> Option<(&Bound, BindFlags)> {
        if self.scrolls == 0 {
            return None;
        }
        self.find(Trigger::Scroll(dir), mods)
    }

    /// Whether any scroll bind exists: the scroll path's whole cost when
    /// none does.
    pub fn has_scroll_binds(&self) -> bool {
        self.scrolls != 0
    }

    /// The shell action `keysym` held with exactly `mods` is bound to, if
    /// it is one: what an open window switcher asks of a key it does not
    /// know by itself (a rebound `alt+grave`), so the bind steps the cycle
    /// rather than reopening it. Copied out, so no allocation.
    pub fn shell_at(&self, keysym: Keysym, mods: Modifiers) -> Option<ShellAction> {
        match self.find(Trigger::Key(keysym), mods)? {
            (Bound::Shell(action), _) => Some(*action),
            _ => None,
        }
    }

    fn find(&self, trigger: Trigger, mods: Modifiers) -> Option<(&Bound, BindFlags)> {
        self.table
            .iter()
            .find(|(m, t, _, _)| *m == mods && *t == trigger)
            .map(|(_, _, bound, flags)| (bound, *flags))
    }

    /// Inserts a binding for this exact combo, in place of whatever (if
    /// anything) was already there, and returns that previous binding.
    ///
    /// This one operation is what both the config loader's rules fall out
    /// of: a user bind overriding a default is just `insert` called with
    /// the table already at its defaults; `--tty`'s VT-switch bindings
    /// overriding a colliding user bind (see `tty::init`) is the same
    /// `insert`, called later. A linear scan, like `match_key`: this table
    /// is too small for a `HashMap` index to be worth maintaining alongside
    /// it.
    pub fn insert(
        &mut self,
        mods: Modifiers,
        keysym: Keysym,
        bound: Bound,
        flags: BindFlags,
    ) -> Option<(Bound, BindFlags)> {
        self.insert_trigger(mods, Trigger::Key(keysym), bound, flags)
    }

    /// [`Keybindings::insert`] for any trigger.
    pub fn insert_trigger(
        &mut self,
        mods: Modifiers,
        trigger: Trigger,
        bound: Bound,
        flags: BindFlags,
    ) -> Option<(Bound, BindFlags)> {
        if let Some(slot) = self
            .table
            .iter_mut()
            .find(|(m, t, _, _)| *m == mods && *t == trigger)
        {
            let previous = (std::mem::replace(&mut slot.2, bound), slot.3);
            slot.3 = flags;
            Some(previous)
        } else {
            self.scrolls += usize::from(matches!(trigger, Trigger::Scroll(_)));
            self.table.push((mods, trigger, bound, flags));
            None
        }
    }

    /// Adds bindings on top of the table, each via `insert`. Used by
    /// `--tty` to add `Ctrl+Alt+F1`..`Ctrl+Alt+F12` VT-switch bindings
    /// without the headless/nested backends' tables gaining them too.
    ///
    /// Returns every binding that was displaced, as `(mods, keysym,
    /// previous_bound)` -- `--tty`'s caller must know, since a config-file
    /// bind landing on the same combo as a VT switch would otherwise
    /// silently shadow the one recovery path this project has on real
    /// hardware (see `config.rs`'s module doc).
    pub fn extend(
        &mut self,
        more: impl IntoIterator<Item = (Modifiers, Keysym, Bound)>,
    ) -> Vec<(Modifiers, Keysym, Bound)> {
        // Session-managed bindings (today only `--tty`'s VT switches) never
        // carry per-bind flags: they are layered on, not configured.
        more.into_iter()
            .filter_map(|(mods, keysym, bound)| {
                self.insert(mods, keysym, bound, BindFlags::default())
                    .map(|(previous, _)| (mods, keysym, previous))
            })
            .collect()
    }

    /// Removes the binding for this exact combo, if any, and returns it --
    /// the undo half of [`Keybindings::insert`]. What a config-file unbind
    /// (`"super+h" = "none"`, see `config.rs`) does to a default; removing
    /// a combo nothing holds is a no-op the caller reports loudly (see
    /// `apply_binds`), not an error here.
    pub fn remove(&mut self, mods: Modifiers, keysym: Keysym) -> Option<(Bound, BindFlags)> {
        self.remove_trigger(mods, Trigger::Key(keysym))
    }

    /// [`Keybindings::remove`] for any trigger.
    pub fn remove_trigger(
        &mut self,
        mods: Modifiers,
        trigger: Trigger,
    ) -> Option<(Bound, BindFlags)> {
        self.table
            .iter()
            .position(|(m, t, _, _)| *m == mods && *t == trigger)
            .map(|index| {
                let (_, _, bound, flags) = self.table.remove(index);
                self.scrolls -= usize::from(matches!(trigger, Trigger::Scroll(_)));
                (bound, flags)
            })
    }

    /// Whether this table binds exactly what `other` binds: same combos,
    /// same targets.
    ///
    /// What a reload compares its rebuilt table with before swapping it in,
    /// so a reload that changed nothing it was asked to can say so instead
    /// of claiming `binds` as applied. Order-independent by construction:
    /// `[binds]` is read out of a `HashMap` (see `config::apply_binds`),
    /// whose iteration order has no relationship to the file's, so two
    /// tables built from the same file can hold the same binds in a
    /// different `Vec` order. A derived `PartialEq` on the `Vec` would call
    /// those different; this does not. Duplicates cannot hide a difference
    /// either way: `insert` replaces, so neither table holds the same combo
    /// twice, and equal length plus every combo of one matching in the other
    /// is the same mapping.
    ///
    /// Cold path (one comparison per reload request), so the per-combo
    /// `match_key` scan is not load-bearing the way it is per keypress.
    ///
    /// Compares the flags too: a reload that only flips `repeat` or
    /// `allow_when_locked` must report `binds` as applied, not agree
    /// silently.
    pub fn same_bindings_as(&self, other: &Self) -> bool {
        self.table.len() == other.table.len()
            && self.table.iter().all(|(mods, trigger, bound, flags)| {
                other.lookup(*trigger, *mods) == Some((bound.clone(), *flags))
            })
    }

    /// `Ctrl+Alt+F1`..`Ctrl+Alt+F12`, bound to switching to VT 1..12.
    /// `--tty`-only (see `extend`'s doc); a free function rather than a
    /// method so it has no dependency on an existing `Keybindings` value.
    pub fn vt_switch_bindings() -> Vec<(Modifiers, Keysym, Bound)> {
        const FUNCTION_KEYS: [Keysym; 12] = [
            Keysym::F1,
            Keysym::F2,
            Keysym::F3,
            Keysym::F4,
            Keysym::F5,
            Keysym::F6,
            Keysym::F7,
            Keysym::F8,
            Keysym::F9,
            Keysym::F10,
            Keysym::F11,
            Keysym::F12,
        ];
        FUNCTION_KEYS
            .into_iter()
            .enumerate()
            .map(|(i, keysym)| (CTRL_ALT, keysym, Bound::ChangeVt(i as u32 + 1)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `match_key` without the flags: the pre-existing tests pin the action
    /// mapping, and the flags have their own tests below.
    fn matched(table: &Keybindings, keysym: Keysym, mods: Modifiers) -> Option<Bound> {
        table.match_key(keysym, mods).map(|(bound, _)| bound)
    }

    #[test]
    fn every_default_binding_matches_itself() {
        let table = Keybindings::default();
        for (mods, keysym, bound, _) in table.iter() {
            assert_eq!(matched(&table, keysym, mods), Some(bound.clone()));
        }
    }

    #[test]
    fn extend_adds_bindings_without_touching_the_defaults() {
        let mut table = Keybindings::default();
        let default_len = table.table.len();
        let displaced = table.extend(Keybindings::vt_switch_bindings());
        assert_eq!(table.table.len(), default_len + 12);
        assert!(displaced.is_empty(), "disjoint combos displace nothing");
        assert_eq!(
            matched(&table, Keysym::F2, CTRL_ALT),
            Some(Bound::ChangeVt(2))
        );
        // Every original binding is still there, unchanged.
        for (mods, keysym, bound, _) in Keybindings::default().iter() {
            assert_eq!(matched(&table, keysym, mods), Some(bound.clone()));
        }
    }

    #[test]
    fn insert_replaces_the_binding_for_the_same_combo_and_returns_the_old_one() {
        let mut table = Keybindings::default();
        let previous = table.insert(
            SUPER,
            Keysym::h,
            Bound::Action(Action::CloseFocused),
            BindFlags::default(),
        );
        assert_eq!(
            previous,
            Some((
                Bound::Action(Action::FocusColumn(Horizontal::Left)),
                BindFlags::default()
            ))
        );
        assert_eq!(
            matched(&table, Keysym::h, SUPER),
            Some(Bound::Action(Action::CloseFocused))
        );
        // Nothing was appended -- the table grew by zero entries.
        assert_eq!(table.table.len(), Keybindings::default().table.len());
    }

    #[test]
    fn insert_on_a_fresh_combo_adds_it_and_returns_none() {
        let mut table = Keybindings::default();
        let default_len = table.table.len();
        let previous = table.insert(
            CTRL_ALT,
            Keysym::F2,
            Bound::ChangeVt(2),
            BindFlags::default(),
        );
        assert_eq!(previous, None);
        assert_eq!(table.table.len(), default_len + 1);
    }

    #[test]
    fn extend_reports_every_binding_it_displaced() {
        let mut table = Keybindings::default();
        let displaced = table.extend([(SUPER, Keysym::h, Bound::ChangeVt(9))]);
        assert_eq!(
            displaced,
            vec![(
                SUPER,
                Keysym::h,
                Bound::Action(Action::FocusColumn(Horizontal::Left))
            )]
        );
    }

    #[test]
    fn vt_switch_bindings_cover_f1_through_f12_in_order() {
        let bindings = Keybindings::vt_switch_bindings();
        assert_eq!(bindings.len(), 12);
        for (i, (mods, _, bound)) in bindings.iter().enumerate() {
            assert_eq!(*mods, CTRL_ALT);
            assert_eq!(*bound, Bound::ChangeVt(i as u32 + 1));
        }
    }

    #[test]
    fn an_extra_held_modifier_misses() {
        let table = Keybindings::default();
        // Super+h is bound; Super+Ctrl+h is not -- a superset of modifiers
        // must not match a binding for a subset.
        assert_eq!(
            matched(&table, Keysym::h, mods(true, false, true, false)),
            None
        );
    }

    #[test]
    fn an_unbound_combo_misses() {
        let table = Keybindings::default();
        assert_eq!(matched(&table, Keysym::x, SUPER), None);
        assert_eq!(matched(&table, Keysym::h, Modifiers::default()), None);
    }

    #[test]
    fn numbered_workspaces_are_bound_by_default() {
        // Gap-1 pin: the keycap is 1-based, the core index 0-based, so
        // `Super+3` focuses index 2 and `Super+Shift+3` carries the focused
        // window to index 2.
        let table = Keybindings::default();
        for (i, keysym) in DIGITS.into_iter().enumerate() {
            assert_eq!(
                matched(&table, keysym, SUPER),
                Some(Bound::Action(Action::FocusWorkspaceIndex(i))),
                "Super+{}",
                i + 1
            );
            assert_eq!(
                matched(&table, keysym, SUPER_SHIFT),
                Some(Bound::Action(Action::MoveWindowToWorkspaceIndex(i))),
                "Super+Shift+{}",
                i + 1
            );
        }
    }

    #[test]
    fn output_focus_and_move_are_bound_by_default() {
        // Stepping across every screen in geometry order, wrapping -- bare
        // Super focuses, Shift carries the focused window and follows it
        // there: the same bare-focus / Shift-move split the workspace digits
        // keep. The `-index` halves stay for fixed screens, bound manually.
        let table = Keybindings::default();
        assert_eq!(
            matched(&table, Keysym::comma, SUPER),
            Some(Bound::Action(Action::FocusOutputDirection(
                Horizontal::Left
            ))),
            "Super+comma"
        );
        assert_eq!(
            matched(&table, Keysym::period, SUPER),
            Some(Bound::Action(Action::FocusOutputDirection(
                Horizontal::Right
            ))),
            "Super+period"
        );
        assert_eq!(
            matched(&table, Keysym::comma, SUPER_SHIFT),
            Some(Bound::Action(Action::MoveWindowToOutputDirection(
                Horizontal::Left
            ))),
            "Super+Shift+comma"
        );
        assert_eq!(
            matched(&table, Keysym::period, SUPER_SHIFT),
            Some(Bound::Action(Action::MoveWindowToOutputDirection(
                Horizontal::Right
            ))),
            "Super+Shift+period"
        );
    }

    #[test]
    fn super_f_toggles_fullscreen_by_default() {
        let table = Keybindings::default();
        assert_eq!(
            matched(&table, Keysym::f, SUPER),
            Some(Bound::Action(Action::ToggleFullscreen))
        );
    }

    #[test]
    fn super_m_toggles_maximize_by_default() {
        let table = Keybindings::default();
        assert_eq!(
            matched(&table, Keysym::m, SUPER),
            Some(Bound::Action(Action::ToggleMaximize))
        );
    }

    #[test]
    fn same_bindings_survives_build_order_and_spots_a_real_difference() {
        // `[binds]` is read out of a `HashMap`, so two tables built from
        // the same file can hold the same binds in a different `Vec` order
        // -- a derived `PartialEq` would call those different, and a reload
        // would claim `binds` as applied for changing nothing.
        let no_flags = BindFlags::default();
        let mut first = Keybindings::default();
        first.insert(
            SUPER,
            Keysym::n,
            Bound::Action(Action::CloseFocused),
            no_flags,
        );
        first.insert(
            SUPER_SHIFT,
            Keysym::m,
            Bound::Action(Action::CloseFocused),
            no_flags,
        );
        let mut second = Keybindings::default();
        second.insert(
            SUPER_SHIFT,
            Keysym::m,
            Bound::Action(Action::CloseFocused),
            no_flags,
        );
        second.insert(
            SUPER,
            Keysym::n,
            Bound::Action(Action::CloseFocused),
            no_flags,
        );
        assert!(first.same_bindings_as(&second));
        assert!(second.same_bindings_as(&first));

        let mut different = Keybindings::default();
        different.insert(SUPER, Keysym::n, Bound::Action(Action::Quit), no_flags);
        assert!(!first.same_bindings_as(&different));
        assert!(!different.same_bindings_as(&first));
        assert!(!Keybindings::default().same_bindings_as(&first));
    }

    #[test]
    fn no_default_binding_opts_into_either_flag() {
        // Window management stays fire-once and locked-out out of the box;
        // the hardware binds that opt in live in the desktop profile, not
        // in every session.
        let table = Keybindings::default();
        for (mods, keysym, _, flags) in table.iter() {
            assert_eq!(
                flags,
                BindFlags::default(),
                "{mods:?}+{} carries flags it should not",
                smithay::input::keyboard::xkb::keysym_get_name(keysym),
            );
        }
    }

    #[test]
    fn insert_stores_the_flags_and_returns_the_previous_ones() {
        let mut table = Keybindings::default();
        let flags = BindFlags {
            repeat: true,
            allow_when_locked: true,
        };
        assert_eq!(
            table.insert(SUPER, Keysym::h, Bound::Action(Action::CloseFocused), flags,),
            Some((
                Bound::Action(Action::FocusColumn(Horizontal::Left)),
                BindFlags::default(),
            )),
            "replacing a default reports the default's (empty) flags"
        );
        assert_eq!(
            table.match_key(Keysym::h, SUPER),
            Some((Bound::Action(Action::CloseFocused), flags)),
            "the stored flags come back with the binding"
        );
    }

    #[test]
    fn same_bindings_spots_a_flags_only_difference() {
        // A reload that only flips `repeat` must report `binds` as applied,
        // not agree silently -- which is what comparing the flags buys.
        let mut first = Keybindings::default();
        first.insert(
            SUPER,
            Keysym::n,
            Bound::Action(Action::CloseFocused),
            BindFlags {
                repeat: true,
                allow_when_locked: false,
            },
        );
        let mut second = Keybindings::default();
        second.insert(
            SUPER,
            Keysym::n,
            Bound::Action(Action::CloseFocused),
            BindFlags::default(),
        );
        assert!(!first.same_bindings_as(&second));
        assert!(!second.same_bindings_as(&first));
    }

    #[test]
    fn remove_takes_the_binding_out_and_returns_it() {
        let mut table = Keybindings::default();
        let default_len = table.table.len();
        assert_eq!(
            table.remove(SUPER, Keysym::h),
            Some((
                Bound::Action(Action::FocusColumn(Horizontal::Left)),
                BindFlags::default(),
            ))
        );
        assert_eq!(matched(&table, Keysym::h, SUPER), None);
        assert_eq!(table.table.len(), default_len - 1);
    }

    #[test]
    fn remove_on_an_unbound_combo_returns_none_and_changes_nothing() {
        let mut table = Keybindings::default();
        let default_len = table.table.len();
        assert_eq!(table.remove(SUPER, Keysym::x), None);
        assert_eq!(table.table.len(), default_len);
    }

    #[test]
    fn super_shift_slash_opens_the_keymap_by_default() {
        // The brief's chord (`Super+?`, niri's hotkey-overlay convention):
        // free because no default binds `slash` under any modifiers, and a
        // dedicated action because the pager pipeline has no grammar
        // spelling that parses back.
        let table = Keybindings::default();
        assert_eq!(
            matched(&table, Keysym::slash, SUPER_SHIFT),
            Some(Bound::Action(Action::ShowKeymap))
        );
    }

    #[test]
    fn super_shift_t_cycles_the_look_and_stays_locked_out() {
        // The look-cycle bind (D8): `scoot look next`, wrapping through
        // the catalog. Default flags, so a `spawn` without
        // `allow_when_locked` never fires while locked (see `shell.rs`):
        // a swap repaints pixels the lock screen owns.
        let table = Keybindings::default();
        assert_eq!(
            table.match_key(Keysym::t, SUPER_SHIFT),
            Some((
                Bound::Action(Action::Spawn(vec![
                    "scoot".into(),
                    "look".into(),
                    "next".into()
                ])),
                BindFlags::default(),
            ))
        );
    }

    #[test]
    fn super_shift_p_opens_the_look_picker_and_stays_locked_out() {
        // `scoot look pick`: scootlaunch's picker, or fuzzel's dmenu
        // without it. Default flags, as the cycle bind: a preview repaints
        // pixels the lock screen owns.
        let table = Keybindings::default();
        assert_eq!(
            table.match_key(Keysym::p, SUPER_SHIFT),
            Some((
                Bound::Action(Action::Spawn(vec![
                    "scoot".into(),
                    "look".into(),
                    "pick".into()
                ])),
                BindFlags::default(),
            ))
        );
        // Super+p alone stays free (the desktop profile's power-profile bind).
        assert_eq!(matched(&table, Keysym::p, SUPER), None);
    }

    #[test]
    fn modifiers_state_projects_only_the_four_tracked_fields() {
        let state = ModifiersState {
            logo: true,
            shift: true,
            caps_lock: true,
            num_lock: true,
            ..Default::default()
        };
        assert_eq!(
            Modifiers::from(&state),
            mods(true, true, false, false),
            "lock states must not leak into the tracked modifiers"
        );
    }
}
