//! Keys into the password field: the seat keyboard (scootui's, which
//! decodes any layout through xkbcommon, with Compose for dead keys and
//! timer-driven repeat), plus what only a locker needs on top: the
//! Control modifier, the layout names for the layout line, and the key
//! table (Enter submits, Escape and Ctrl+U clear, edit keys edit,
//! printable text types, everything else is ignored).
//!
//! **No input method, ever.** scootlock never binds `zwp_text_input` or
//! any IME protocol: a password must not pass through another client.
//! Dead keys and compose sequences work through the XKB Compose table
//! for the session locale instead, inside this process.
//!
//! The per-key UTF-8 buffer lives on this struct and is wiped after every
//! key that may have put a character of the password in it.
//!
//! This is the thin adapter the shared scootui input components (the
//! secure field, the caps/layout indicator) will replace.

use std::ffi::OsString;
use std::os::fd::{AsFd, OwnedFd};

use scootui::entry::{PasswordEntry, SecretStore};
use scootui::keyboard::{KeyOutput, KeyState, KeyboardSeat, MIN_TEXT_BYTES, read_keymap_bytes};
use wayland_client::WEnum;
use wayland_client::protocol::wl_keyboard;
use xkbcommon::xkb;

use crate::sys::mem::wipe;

#[cfg(test)]
mod tests;

const KEY_RETURN: u32 = 0xff0d;
const KEY_KP_ENTER: u32 = 0xff8d;
const KEY_ESCAPE: u32 = 0xff1b;

/// The most layouts whose names are kept, and the most characters each.
const MAX_LAYOUTS: usize = 8;
const MAX_LAYOUT_NAME: usize = 48;

/// What a key did to the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Enter: check the password.
    Submit,
    /// Escape or Ctrl+U: the field was cleared.
    Cancel,
    /// The field's text or caret changed.
    Edited,
    /// Something the screen shows changed (Caps Lock, the layout).
    Indicators,
    /// Nothing to do.
    Ignored,
}

/// The seat keyboard plus the locker's extras.
pub struct Input {
    seat: KeyboardSeat,
    text: [u8; MIN_TEXT_BYTES],
    ctrl_mask: u32,
    ctrl: bool,
    layouts: Vec<String>,
    group: u32,
    caps: bool,
    locale: OsString,
}

impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Input")
            .field("ctrl", &self.ctrl)
            .field("layouts", &self.layouts)
            .field("group", &self.group)
            .field("caps", &self.caps)
            .finish_non_exhaustive()
    }
}

/// The session's `LC_CTYPE` locale for Compose: `LC_ALL`, `LC_CTYPE`,
/// `LANG`, else `C`.
pub fn session_locale() -> OsString {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .filter_map(std::env::var_os)
        .find(|v| !v.is_empty())
        .unwrap_or_else(|| OsString::from("C"))
}

impl Input {
    pub fn new(locale: OsString) -> Self {
        Self {
            seat: KeyboardSeat::new(),
            text: [0; MIN_TEXT_BYTES],
            // The usual Control bit until a keymap says otherwise.
            ctrl_mask: 1 << 2,
            ctrl: false,
            layouts: Vec::new(),
            group: 0,
            caps: false,
            locale,
        }
    }

    /// Caps Lock is on.
    pub fn caps_lock(&self) -> bool {
        self.caps
    }

    /// The active layout's name, when the keymap has more than one.
    pub fn layout_name(&self) -> Option<&str> {
        if self.layouts.len() < 2 {
            return None;
        }
        self.layouts.get(self.group as usize).map(String::as_str)
    }

    /// Whether the seat's keyboard focus is on one of our surfaces.
    pub fn has_focus(&self) -> bool {
        self.seat.has_focus()
    }

    /// The repeat timer to poll, while a repeatable key is held.
    pub fn repeat_fd(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.seat.repeat_fd()
    }

    /// Learn a keymap's layout names and Control bit (the seat compiles
    /// its own copy for decoding). A keymap this cannot compile keeps
    /// what was known.
    fn learn_keymap(&mut self, fd: &OwnedFd) {
        let Ok(text) = read_keymap_bytes(fd.as_fd()) else {
            return;
        };
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let Some(keymap) = xkb::Keymap::new_from_string(
            &context,
            text,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        ) else {
            return;
        };
        self.layouts = keymap
            .layouts()
            .take(MAX_LAYOUTS)
            .map(|name| {
                name.chars()
                    .filter(|c| !c.is_control() && !crate::auth::note::is_format_control(*c))
                    .take(MAX_LAYOUT_NAME)
                    .collect()
            })
            .collect();
        let ctrl = keymap.mod_get_index(xkb::MOD_NAME_CTRL);
        if ctrl < 32 {
            self.ctrl_mask = 1 << ctrl;
        }
    }

    /// Feed one `wl_keyboard` event. `entry` is edited only when
    /// `accepts_typing`; Enter and Escape are reported either way (the
    /// caller decides what they may do now).
    pub fn on_event<S: SecretStore>(
        &mut self,
        event: wl_keyboard::Event,
        entry: &mut PasswordEntry<S>,
        accepts_typing: bool,
    ) -> KeyAction {
        use wl_keyboard::Event as Kb;
        match event {
            Kb::Keymap { format, fd, .. } => {
                self.learn_keymap(&fd);
                let format: u32 = format.into();
                if let Err(error) = self.seat.keymap_event(format, fd.as_fd()) {
                    scoot_rt::print::warn(format_args!(
                        "scootlock: the keymap refuses to load ({error}); keeping the last one"
                    ));
                }
                self.seat.set_compose_locale(&self.locale);
                self.refresh_indicators();
                // The layout list may have changed with the keymap.
                KeyAction::Indicators
            }
            Kb::Enter { .. } => {
                self.seat.enter();
                self.ctrl = false;
                KeyAction::Indicators
            }
            Kb::Leave { .. } => {
                self.seat.leave();
                self.ctrl = false;
                KeyAction::Ignored
            }
            Kb::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                self.seat
                    .modifiers_event(mods_depressed, mods_latched, mods_locked, group);
                self.ctrl = mods_depressed & self.ctrl_mask != 0;
                let group_changed = group != self.group;
                self.group = group;
                match self.refresh_indicators() {
                    KeyAction::Ignored if group_changed && self.layouts.len() > 1 => {
                        KeyAction::Indicators
                    }
                    action => action,
                }
            }
            Kb::RepeatInfo { rate, delay } => {
                self.seat.repeat_info_event(rate, delay);
                KeyAction::Ignored
            }
            Kb::Key { key, state, .. } => {
                let state: u32 = match state {
                    WEnum::Value(state) => state.into(),
                    WEnum::Unknown(raw) => raw,
                };
                let Some(state) = key_state(state) else {
                    return KeyAction::Ignored;
                };
                let output = self.seat.key_event(key, state, &mut self.text);
                let action = match output {
                    Some(out) if state != KeyState::Released => {
                        self.apply(out, entry, accepts_typing)
                    }
                    _ => KeyAction::Ignored,
                };
                wipe(&mut self.text);
                action
            }
            _ => KeyAction::Ignored,
        }
    }

    /// The repeat timer fired: repeat the held key (Backspace held).
    pub fn on_repeat<S: SecretStore>(
        &mut self,
        entry: &mut PasswordEntry<S>,
        accepts_typing: bool,
    ) -> KeyAction {
        let action = match self.seat.tick(&mut self.text) {
            Some((_, out)) => self.apply(out, entry, accepts_typing),
            None => KeyAction::Ignored,
        };
        wipe(&mut self.text);
        action
    }

    /// Re-read Caps Lock: [`KeyAction::Indicators`] when it changed.
    fn refresh_indicators(&mut self) -> KeyAction {
        let caps = self.seat.caps_lock();
        if caps == self.caps {
            return KeyAction::Ignored;
        }
        self.caps = caps;
        KeyAction::Indicators
    }

    fn apply<S: SecretStore>(
        &mut self,
        out: KeyOutput,
        entry: &mut PasswordEntry<S>,
        accepts_typing: bool,
    ) -> KeyAction {
        let text = self
            .text
            .get(..out.text_len)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("");
        apply_key(
            out.keysym,
            out.repeat,
            self.ctrl,
            text,
            entry,
            accepts_typing,
        )
    }
}

fn key_state(raw: u32) -> Option<KeyState> {
    match raw {
        0 => Some(KeyState::Released),
        1 => Some(KeyState::Pressed),
        2 => Some(KeyState::Repeated),
        _ => None,
    }
}

/// The key table, pure over a decoded key (the unit tests drive it).
pub fn apply_key<S: SecretStore>(
    keysym: u32,
    repeat: bool,
    ctrl: bool,
    text: &str,
    entry: &mut PasswordEntry<S>,
    accepts_typing: bool,
) -> KeyAction {
    // The entry itself drops edits while a check runs (or the policy is
    // disabled), not only this table: a lockout still accepts typing, so
    // a half-typed password survives it and only Enter waits.
    entry.set_disabled(!accepts_typing);
    match keysym {
        // A held Enter or Escape does not repeat its action.
        KEY_RETURN | KEY_KP_ENTER if !repeat => return KeyAction::Submit,
        KEY_ESCAPE if !repeat => {
            if accepts_typing {
                entry.clear();
            }
            return KeyAction::Cancel;
        }
        KEY_RETURN | KEY_KP_ENTER | KEY_ESCAPE => return KeyAction::Ignored,
        _ => {}
    }
    if !accepts_typing {
        return KeyAction::Ignored;
    }
    if ctrl && (keysym == u32::from(b'u') || keysym == u32::from(b'U') || keysym == 0x15) {
        entry.clear();
        return KeyAction::Cancel;
    }
    if entry.apply_key(keysym, ctrl, if ctrl { "" } else { text }) {
        KeyAction::Edited
    } else {
        KeyAction::Ignored
    }
}
