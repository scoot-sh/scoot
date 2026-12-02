//! What a key does in the picker. Pure: a keysym, the modifiers and the
//! key's text in, an [`Action`] out.
//!
//! Arrows always move. `h`, `j`, `k`, `l` move with Ctrl held. Not with
//! Super: scoot's default binds take Super+h/j/k/l (focus column, focus
//! window) before any client sees them, so they would move the desktop
//! behind the picker instead. Without a modifier the letters type into the
//! filter like every other letter; with Super or Alt alone, nothing. Tab moves down the focused look's
//! wallpapers (Shift+Tab up). Enter keeps, Escape clears a filter first and
//! reverts when there is none, Backspace deletes.

#[cfg(test)]
mod tests;

/// `wl_keyboard.modifiers` depressed-mask bits (the XKB core modifiers).
pub const MOD_SHIFT: u32 = 0x1;
pub const MOD_CTRL: u32 = 0x4;
pub const MOD_ALT: u32 = 0x8;
pub const MOD_SUPER: u32 = 0x40;

const XK_BACKSPACE: u32 = 0xff08;
const XK_TAB: u32 = 0xff09;
const XK_ISO_LEFT_TAB: u32 = 0xfe20;
const XK_RETURN: u32 = 0xff0d;
const XK_KP_ENTER: u32 = 0xff8d;
const XK_ESCAPE: u32 = 0xff1b;
const XK_LEFT: u32 = 0xff51;
const XK_UP: u32 = 0xff52;
const XK_RIGHT: u32 = 0xff53;
const XK_DOWN: u32 = 0xff54;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action<'a> {
    None,
    Move(i32, i32),
    Type(&'a str),
    Backspace,
    Keep,
    Escape,
}

pub fn action(keysym: u32, mods: u32, text: &str) -> Action<'_> {
    let held = mods & MOD_CTRL != 0;
    match keysym {
        XK_LEFT => return Action::Move(-1, 0),
        XK_RIGHT => return Action::Move(1, 0),
        XK_UP => return Action::Move(0, -1),
        XK_DOWN => return Action::Move(0, 1),
        XK_TAB if mods & MOD_SHIFT != 0 => return Action::Move(0, -1),
        XK_TAB => return Action::Move(0, 1),
        XK_ISO_LEFT_TAB => return Action::Move(0, -1),
        XK_RETURN | XK_KP_ENTER => return Action::Keep,
        XK_ESCAPE => return Action::Escape,
        XK_BACKSPACE => return Action::Backspace,
        _ => {}
    }
    if held {
        // Ctrl+h/j/k/l, whatever the layout writes for them: the keysym
        // of the unshifted letter.
        return match keysym {
            0x68 | 0x48 => Action::Move(-1, 0),
            0x6c | 0x4c => Action::Move(1, 0),
            0x6a | 0x4a => Action::Move(0, 1),
            0x6b | 0x4b => Action::Move(0, -1),
            _ => Action::None,
        };
    }
    if mods & (MOD_ALT | MOD_SUPER) != 0 || text.is_empty() || text.chars().any(char::is_control) {
        return Action::None;
    }
    Action::Type(text)
}
