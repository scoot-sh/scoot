//! The keys a screen reader is handed, and what a password field's keys
//! become first. Pure: no bus.
//!
//! A screen reader learns what a key did from the key itself: Orca speaks
//! an insertion it can tie to a key it saw, and nothing else. Under
//! Wayland it sees keys through the compositor's key monitor, or failing
//! one, through the registry's device controller, which apps hand their
//! keys to as they get them (as GTK 3's bridge did). That second way is
//! this one.
//!
//! In a password field no key that types goes as itself: it goes as the
//! mask character's key ([`MASK_KEYSYM`]), with no hardware code and
//! no Shift or Caps Lock, and its release goes with its press, so how
//! long it was held is not handed on. Shift, Caps Lock, AltGr, Compose,
//! the dead keys, the input-method keys, `Mode_switch` and Shift+Tab
//! (`ISO_Left_Tab`) are not handed on at all: each says how the keys
//! after it type. Every other key that types nothing (BackSpace, Delete,
//! the arrows, Tab, Return, Escape, the function keys, Ctrl, Alt, ...)
//! goes as it is. What a listener on the accessibility bus still learns
//! is what GTK 3's bridge told it: how many characters, when each was
//! typed, and the keys that type nothing.

use super::tree::MASK;
use crate::proto::Writer;

/// AT-SPI's modifier bits (`AtspiModifierType`).
pub mod modifier {
    pub const SHIFT: u32 = 1 << 0;
    pub const SHIFT_LOCK: u32 = 1 << 1;
    pub const CONTROL: u32 = 1 << 2;
    pub const ALT: u32 = 1 << 3;
    pub const META: u32 = 1 << 4;
    pub const META2: u32 = 1 << 5;
    /// Super.
    pub const META3: u32 = 1 << 6;
    pub const NUMLOCK: u32 = 1 << 14;
}

/// The keysym a masked key goes as: Unicode's, for [`MASK`].
pub const MASK_KEYSYM: u32 = 0x0100_0000 | MASK as u32;

/// One key as the app got it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// Pressed (a repeat is a press), or released.
    pub pressed: bool,
    pub keysym: u32,
    /// The X keycode (evdev's plus 8).
    pub keycode: u32,
    /// [`modifier`] bits.
    pub modifiers: u32,
}

/// The modifiers in effect for a key (held, latched or locked), as a
/// Wayland client's keymap knows them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub caps_lock: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Super.
    pub logo: bool,
    pub num_lock: bool,
}

impl Held {
    /// As AT-SPI's [`modifier`] bits.
    pub fn bits(self) -> u32 {
        [
            (self.shift, modifier::SHIFT),
            (self.caps_lock, modifier::SHIFT_LOCK),
            (self.ctrl, modifier::CONTROL),
            (self.alt, modifier::ALT),
            (self.logo, modifier::META3),
            (self.num_lock, modifier::NUMLOCK),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .fold(0, |all, (_, bit)| all | bit)
    }
}

impl Key {
    /// A key as `wl_keyboard` gave it: its kernel keycode (X's is 8
    /// more) and the modifiers in effect.
    pub fn from_evdev(pressed: bool, keysym: u32, evdev: u32, held: Held) -> Self {
        Self {
            pressed,
            keysym,
            keycode: evdev.saturating_add(8),
            modifiers: held.bits(),
        }
    }
}

/// Shift_L, Shift_R, Caps_Lock and Shift_Lock: in a password field they
/// would say which characters are capitals.
fn is_shift(keysym: u32) -> bool {
    matches!(keysym, 0xffe1 | 0xffe2 | 0xffe5 | 0xffe6)
}

/// Whether a key may type text: everything but the function, editing
/// and modifier keys (the 0xff00 block, the keypad's digits and operators
/// excepted), the ISO and dead keys (0xfe00) and the vendor keys.
fn may_type(keysym: u32) -> bool {
    match keysym {
        0xff80 | 0xffaa..=0xffb9 | 0xffbd => true,
        0xfe00..=0xffff => false,
        0x1008_0000..=0x1008_ffff => false,
        _ => true,
    }
}

/// Whether a key is one whose press types nothing and changes nothing
/// on its own: the ISO and dead keys (AltGr, the group switches, a dead
/// accent), which in a password field are not handed on either.
fn is_iso(keysym: u32) -> bool {
    (0xfe00..=0xfeff).contains(&keysym)
}

/// Whether a key only says how the keys after it type: Compose
/// (`Multi_key`), the input-method keys (0xff21 to 0xff3f: the kana and
/// Hangul modes, code input, conversion and candidates) and
/// `Mode_switch` (the script and group switch, AltGr on some layouts).
/// In a password field one would say the dots after it make one
/// character, or which script they are in, so it is not handed on.
fn selects_typing(keysym: u32) -> bool {
    matches!(keysym, 0xff20..=0xff3f | 0xff7e)
}

/// The keycodes a keyboard can have: evdev's last (`KEY_MAX`, 0x2ff) plus 8.
const KEYCODES: usize = 0x2ff + 8 + 1;

/// The keys held down, by keycode, and how each one's press was handed
/// on: as a password's key (masked, or not at all) or as itself. A key's
/// release goes as its press did, wherever focus has gone since: a
/// password's key let go after Tab is still not itself, and a name's key
/// let go in the password field still is.
#[derive(Debug, Default, Clone)]
pub struct Down {
    secret: [u64; KEYCODES.div_ceil(64)],
    plain: [u64; KEYCODES.div_ceil(64)],
}

impl Down {
    /// Whether `key` goes as a password's key: a press as `secret` says
    /// (remembered until its release), a release as its press went, and a
    /// release whose press was not seen (or a keycode past any keyboard's)
    /// as `secret` says.
    pub fn secret(&mut self, key: Key, secret: bool) -> bool {
        let code = key.keycode as usize;
        if code >= KEYCODES {
            return secret;
        }
        let (word, bit) = (code / 64, 1u64 << (code % 64));
        if key.pressed {
            if secret {
                self.secret[word] |= bit;
                self.plain[word] &= !bit;
            } else {
                self.plain[word] |= bit;
                self.secret[word] &= !bit;
            }
            return secret;
        }
        let (was_secret, was_plain) = (self.secret[word] & bit != 0, self.plain[word] & bit != 0);
        self.secret[word] &= !bit;
        self.plain[word] &= !bit;
        if was_secret {
            true
        } else if was_plain {
            false
        } else {
            secret
        }
    }
}

/// What is handed on for `key`, when the field the screen types into is
/// a password one (`secret`): none, the key as it is, or its mask (a
/// press only: the bridge sends its release with it).
pub fn handed_on(key: Key, secret: bool) -> Option<Key> {
    if !secret {
        return Some(key);
    }
    if is_shift(key.keysym) || is_iso(key.keysym) || selects_typing(key.keysym) {
        return None;
    }
    let modifiers = key.modifiers & !(modifier::SHIFT | modifier::SHIFT_LOCK);
    if may_type(key.keysym) {
        // Its release goes with its press (`Bridge::key`): how long a key
        // was held would tell keys apart.
        if !key.pressed {
            return None;
        }
        Some(Key {
            pressed: key.pressed,
            keysym: MASK_KEYSYM,
            keycode: 0,
            modifiers,
        })
    } else {
        Some(Key { modifiers, ..key })
    }
}

/// `DeviceEventController.NotifyListenersSync`'s argument, a
/// `DeviceEvent` `(uiiiisb)` ([`EVENT_SIGNATURE`]), into `w` (emptied first): its type
/// (press 0, release 1), keysym, keycode, modifiers, a time of 0, no
/// string (a screen reader names a key from its keysym) and not text.
pub fn event_into(w: &mut Writer, key: Key) {
    w.reset();
    w.open_struct();
    w.u32(u32::from(!key.pressed));
    w.i32(key.keysym as i32);
    w.i32(key.keycode as i32);
    w.i32(key.modifiers as i32);
    w.i32(0);
    w.str("");
    w.boolean(false);
    w.close_struct();
}

/// The signature of [`event_into`]'s body.
/// at-spi2-core's registry reads the keycode and modifiers signed
/// (`spi_dbus_demarshal_deviceEvent`), whatever its introspection's
/// `(uiuuisb)` says, and refuses a key sent that way as invalid
/// arguments.
pub const EVENT_SIGNATURE: &str = "(uiiiisb)";
