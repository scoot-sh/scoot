//! Keys into the screen's field: the seat keyboard (scootui's, which
//! decodes any layout through xkbcommon, with Compose for dead keys and
//! timer-driven repeat), plus what only such a screen needs on top: the
//! Control modifier, the layout names for the layout line, and the key
//! table (Enter submits, Escape and Ctrl+U clear, edit keys edit,
//! printable text types, everything else is ignored).
//!
//! **No input method, ever.** Neither screen binds `zwp_text_input` or
//! any IME protocol: a password must not pass through another client.
//! Dead keys and compose sequences work through the XKB Compose table
//! for the session locale instead, inside this process.
//!
//! The per-key UTF-8 buffer lives on this struct and is wiped after every
//! key that may have put a character of the password in it.

use std::ffi::OsString;
use std::os::fd::{AsFd, OwnedFd};

use crate::entry::{Entry, PasswordEntry, SecretStore};
use crate::keyboard::{KeyOutput, KeyState, KeyboardSeat, MIN_TEXT_BYTES, read_keymap_bytes};
use wayland_client::WEnum;
use wayland_client::protocol::wl_keyboard;
use xkbcommon::xkb;

use scootbg_mem::wipe;

#[cfg(test)]
mod tests;

const KEY_RETURN: u32 = 0xff0d;
const KEY_KP_ENTER: u32 = 0xff8d;
const KEY_ESCAPE: u32 = 0xff1b;
const KEY_TAB: u32 = 0xff09;
const KEY_LEFT_TAB: u32 = 0xfe20;

/// The most layouts whose names are kept, and the most characters each.
const MAX_LAYOUTS: usize = 8;
const MAX_LAYOUT_NAME: usize = 48;

/// What keys edit.
pub trait KeyTarget {
    /// Empties it.
    fn clear(&mut self);
    /// One key; whether it was an edit.
    fn apply_key(&mut self, keysym: u32, ctrl: bool, text: &str) -> bool;
}

impl<S: SecretStore> KeyTarget for PasswordEntry<S> {
    fn clear(&mut self) {
        PasswordEntry::clear(self);
    }

    fn apply_key(&mut self, keysym: u32, ctrl: bool, text: &str) -> bool {
        PasswordEntry::apply_key(self, keysym, ctrl, text)
    }
}

impl KeyTarget for Entry {
    fn clear(&mut self) {
        Entry::clear(self);
    }

    fn apply_key(&mut self, keysym: u32, ctrl: bool, text: &str) -> bool {
        Entry::apply_key(self, keysym, ctrl, text)
    }
}

/// What a key did to the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Enter: check the password.
    Submit,
    /// Escape: the field was cleared.
    Cancel,
    /// Ctrl+U: the field was cleared.
    Cleared,
    /// Tab: on to the next field, where there is one.
    Next,
    /// Shift+Tab: back to the one before.
    Previous,
    /// The field's text or caret changed.
    Edited,
    /// Something the screen shows changed (Caps Lock, the layout).
    Indicators,
    /// Super+Alt+S: turn the screen reader on or off. Never typed into
    /// the field.
    ScreenReader,
    /// Nothing to do.
    Ignored,
}

/// The modifiers held (or locked) when a key came.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub caps_lock: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Super.
    pub logo: bool,
    pub num_lock: bool,
}

/// One key as it came, for a screen reader to be handed
/// ([`Input::take_key`]): never the text it typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyNote {
    /// Pressed, or repeated while held; false for a release.
    pub pressed: bool,
    pub keysym: u32,
    /// The kernel's keycode (`wl_keyboard`'s; X's is 8 more).
    pub evdev: u32,
    pub modifiers: Modifiers,
}

/// The seat keyboard plus the locker's extras.
pub struct Input {
    seat: KeyboardSeat,
    text: [u8; MIN_TEXT_BYTES],
    ctrl_mask: u32,
    ctrl: bool,
    /// Super and Alt's bits, and whether both are held.
    chord_mask: (u32, u32),
    chord: bool,
    layouts: Vec<String>,
    group: u32,
    caps: bool,
    num: bool,
    compose: ComposeFrom,
    /// The program, before its warnings.
    app: &'static str,
    /// Shift's, Lock's and Num Lock's bits, as the keymap has them.
    other_masks: (u32, u32, u32),
    /// Every modifier bit in effect (depressed, latched or locked).
    mods: u32,
    /// The last key decoded, until taken.
    last_key: Option<KeyNote>,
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

/// Where the Compose table comes from after each keymap.
enum ComposeFrom {
    /// The session locale's, as libxkbcommon finds it: `$XCOMPOSEFILE`,
    /// the user's own XCompose files, then the system's for the locale.
    Locale(OsString),
    /// A fixed table and nothing else, so a developer's XCompose cannot
    /// change what a test types.
    #[cfg(test)]
    Buffer(&'static str),
}

impl Input {
    pub fn new(app: &'static str, locale: OsString) -> Self {
        Self::with_compose(app, ComposeFrom::Locale(locale))
    }

    /// An input whose Compose table is compiled from `buffer` alone,
    /// never from the host's or the user's files.
    #[cfg(test)]
    fn with_compose_buffer(app: &'static str, buffer: &'static str) -> Self {
        Self::with_compose(app, ComposeFrom::Buffer(buffer))
    }

    fn with_compose(app: &'static str, compose: ComposeFrom) -> Self {
        Self {
            seat: KeyboardSeat::new(),
            text: [0; MIN_TEXT_BYTES],
            // The usual Control bit until a keymap says otherwise.
            ctrl_mask: 1 << 2,
            ctrl: false,
            // The usual Mod4 (Super) and Mod1 (Alt) bits, likewise.
            chord_mask: (1 << 6, 1 << 3),
            chord: false,
            layouts: Vec::new(),
            group: 0,
            caps: false,
            num: false,
            compose,
            app,
            // The usual Shift, Lock and Mod2 bits, likewise.
            other_masks: (1 << 0, 1 << 1, 1 << 4),
            mods: 0,
            last_key: None,
        }
    }

    /// The key the last event or repeat decoded, once: what a screen
    /// reader is handed, so it can say what the key typed.
    pub fn take_key(&mut self) -> Option<KeyNote> {
        self.last_key.take()
    }

    /// The modifiers in effect now.
    fn modifiers(&self) -> Modifiers {
        let (shift, lock, num) = self.other_masks;
        let (logo, alt) = self.chord_mask;
        let on = |mask: u32| self.mods & mask != 0;
        Modifiers {
            shift: on(shift),
            caps_lock: on(lock),
            ctrl: on(self.ctrl_mask),
            alt: on(alt),
            logo: on(logo),
            num_lock: on(num),
        }
    }

    /// Notes `out`, decoded from `evdev`, for [`Self::take_key`].
    fn note(&mut self, evdev: u32, out: KeyOutput, pressed: bool) {
        self.last_key = Some(KeyNote {
            pressed,
            keysym: out.keysym,
            evdev,
            modifiers: self.modifiers(),
        });
    }

    /// Caps Lock is on.
    pub fn caps_lock(&self) -> bool {
        self.caps
    }

    /// Num Lock is on.
    pub fn num_lock(&self) -> bool {
        self.num
    }

    /// The active layout's name, when it has one and the keymap more than one.
    pub fn layout_name(&self) -> Option<&str> {
        if self.layouts.len() < 2 {
            return None;
        }
        self.layouts
            .get(self.group as usize)
            .map(String::as_str)
            .filter(|name| !name.is_empty())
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
        // By index: the crate's `layouts()` crashes on one without a name.
        self.layouts = (0..keymap.num_layouts())
            .take(MAX_LAYOUTS)
            .map(|layout| {
                let name = keymap.layout_get_name(layout);
                crate::bound_text::bound_text(name, &crate::bound_text::NAME)
                    .chars()
                    .take(MAX_LAYOUT_NAME)
                    .collect()
            })
            .collect();
        let ctrl = keymap.mod_get_index(xkb::MOD_NAME_CTRL);
        if ctrl < 32 {
            self.ctrl_mask = 1 << ctrl;
        }
        let (logo, alt) = (
            keymap.mod_get_index(xkb::MOD_NAME_LOGO),
            keymap.mod_get_index(xkb::MOD_NAME_ALT),
        );
        if logo < 32 && alt < 32 {
            self.chord_mask = (1 << logo, 1 << alt);
        }
        let bit = |name: &str| {
            let index = keymap.mod_get_index(name);
            if index < 32 { 1u32 << index } else { 0 }
        };
        self.other_masks = (
            bit(xkb::MOD_NAME_SHIFT),
            bit(xkb::MOD_NAME_CAPS),
            bit(xkb::MOD_NAME_NUM),
        );
    }

    /// Feed one `wl_keyboard` event. `entry` is edited only when
    /// `accepts_typing`; Enter and Escape are reported either way (the
    /// caller decides what they may do now).
    pub fn on_event(
        &mut self,
        event: wl_keyboard::Event,
        entry: &mut (impl KeyTarget + ?Sized),
        accepts_typing: bool,
    ) -> KeyAction {
        use wl_keyboard::Event as Kb;
        match event {
            Kb::Keymap { format, fd, .. } => {
                self.learn_keymap(&fd);
                let format: u32 = format.into();
                if let Err(error) = self.seat.keymap_event(format, fd.as_fd()) {
                    scoot_rt::print::warn(format_args!(
                        "{}: the keymap refuses to load ({error}); keeping the last one",
                        self.app
                    ));
                }
                match &self.compose {
                    ComposeFrom::Locale(locale) => self.seat.set_compose_locale(locale),
                    #[cfg(test)]
                    ComposeFrom::Buffer(buffer) => self.seat.set_compose_buffer(buffer),
                }
                self.refresh_indicators();
                // The layout list may have changed with the keymap.
                KeyAction::Indicators
            }
            Kb::Enter { .. } => {
                self.seat.enter();
                self.ctrl = false;
                self.chord = false;
                KeyAction::Indicators
            }
            Kb::Leave { .. } => {
                self.seat.leave();
                self.ctrl = false;
                self.chord = false;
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
                self.mods = mods_depressed | mods_latched | mods_locked;
                self.ctrl = mods_depressed & self.ctrl_mask != 0;
                let (logo, alt) = self.chord_mask;
                self.chord = mods_depressed & logo != 0 && mods_depressed & alt != 0;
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
                if let Some(out) = output {
                    self.note(key, out, state != KeyState::Released);
                }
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
    pub fn on_repeat(
        &mut self,
        entry: &mut (impl KeyTarget + ?Sized),
        accepts_typing: bool,
    ) -> KeyAction {
        let action = match self.seat.tick(&mut self.text) {
            Some((evdev, out)) => {
                self.note(evdev, out, true);
                self.apply(out, entry, accepts_typing)
            }
            None => KeyAction::Ignored,
        };
        wipe(&mut self.text);
        action
    }

    /// Re-read Caps Lock and Num Lock: [`KeyAction::Indicators`] when either
    /// changed.
    fn refresh_indicators(&mut self) -> KeyAction {
        let locks = (self.seat.caps_lock(), self.seat.num_lock());
        if locks == (self.caps, self.num) {
            return KeyAction::Ignored;
        }
        (self.caps, self.num) = locks;
        KeyAction::Indicators
    }

    fn apply(
        &mut self,
        out: KeyOutput,
        entry: &mut (impl KeyTarget + ?Sized),
        accepts_typing: bool,
    ) -> KeyAction {
        let text = self
            .text
            .get(..out.text_len)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("");
        if self.chord && is_screen_reader_key(out.keysym) {
            // Held, it toggles once.
            return if out.repeat {
                KeyAction::Ignored
            } else {
                KeyAction::ScreenReader
            };
        }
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

/// S, with Super and Alt held: the screen reader's key, as GNOME has it.
/// Shift or Caps Lock make it a capital, still the same key.
pub fn is_screen_reader_key(keysym: u32) -> bool {
    keysym == u32::from(b's') || keysym == u32::from(b'S')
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
pub fn apply_key(
    keysym: u32,
    repeat: bool,
    ctrl: bool,
    text: &str,
    entry: &mut (impl KeyTarget + ?Sized),
    accepts_typing: bool,
) -> KeyAction {
    match keysym {
        // A held Enter or Escape does not repeat its action.
        KEY_RETURN | KEY_KP_ENTER if !repeat => return KeyAction::Submit,
        KEY_ESCAPE if !repeat => {
            if accepts_typing {
                entry.clear();
            }
            return KeyAction::Cancel;
        }
        KEY_TAB if !repeat => return KeyAction::Next,
        KEY_LEFT_TAB if !repeat => return KeyAction::Previous,
        KEY_RETURN | KEY_KP_ENTER | KEY_ESCAPE | KEY_TAB | KEY_LEFT_TAB => {
            return KeyAction::Ignored;
        }
        _ => {}
    }
    if !accepts_typing {
        return KeyAction::Ignored;
    }
    if ctrl && (keysym == u32::from(b'u') || keysym == u32::from(b'U') || keysym == 0x15) {
        entry.clear();
        return KeyAction::Cleared;
    }
    if entry.apply_key(keysym, ctrl, if ctrl { "" } else { text }) {
        KeyAction::Edited
    } else {
        KeyAction::Ignored
    }
}
