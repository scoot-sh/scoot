use std::os::fd::OwnedFd;

use crate::entry::PasswordEntry;
use wayland_client::WEnum;
use wayland_client::protocol::wl_keyboard::{self, Event, KeyState as WireState, KeymapFormat};

use super::*;

const RETURN: u32 = 0xff0d;
const ESCAPE: u32 = 0xff1b;
const BACKSPACE: u32 = 0xff08;

/// The only Compose table these tests decode through: one sequence, so the
/// host's table for a locale, and the developer's own `$XCOMPOSEFILE` or
/// XCompose, never change what a test types.
const COMPOSE: &str = "<dead_acute> <e> : \"é\" U00E9\n";

#[test]
fn enter_submits_and_escape_clears() {
    let mut buf = [0u8; 32];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    entry.insert_text("abc");
    assert_eq!(
        apply_key(RETURN, false, false, "\r", &mut entry, true),
        KeyAction::Submit
    );
    assert_eq!(
        entry.secret_bytes(),
        b"abc",
        "Enter itself does not touch the field"
    );
    assert_eq!(
        apply_key(ESCAPE, false, false, "", &mut entry, true),
        KeyAction::Cancel
    );
    assert!(entry.is_empty());
    // Forgotten, not dropped: the entry's own drop would wipe the buffer
    // and hide whether clearing did.
    std::mem::forget(entry);
    assert!(buf.iter().all(|&b| b == 0));
}

#[test]
fn ctrl_u_clears_and_wipes() {
    let mut buf = [0u8; 32];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    entry.insert_text("secret");
    entry.move_left();
    assert_eq!(
        apply_key(u32::from(b'u'), false, true, "\x15", &mut entry, true),
        KeyAction::Cleared
    );
    assert!(entry.is_empty());
    // Forgotten, not dropped: the entry's own drop would wipe the buffer
    // and hide whether clearing did.
    std::mem::forget(entry);
    assert!(buf.iter().all(|&b| b == 0));
}

#[test]
fn typing_edits_and_control_keys_do_not_type() {
    let mut buf = [0u8; 32];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    assert_eq!(
        apply_key(u32::from(b'a'), false, false, "a", &mut entry, true),
        KeyAction::Edited
    );
    assert_eq!(
        apply_key(0x00e9, false, false, "é", &mut entry, true),
        KeyAction::Edited
    );
    assert_eq!(entry.secret_bytes(), "aé".as_bytes());
    assert_eq!(
        apply_key(BACKSPACE, true, false, "\x08", &mut entry, true),
        KeyAction::Edited
    );
    assert_eq!(entry.secret_bytes(), b"a");
    // Ctrl+letter is a shortcut, never text.
    assert_eq!(
        apply_key(u32::from(b'x'), false, true, "\x18", &mut entry, true),
        KeyAction::Ignored
    );
    // Function keys and unknown keysyms type nothing.
    assert_eq!(
        apply_key(0xffbe, false, false, "", &mut entry, true),
        KeyAction::Ignored
    );
    // Tab types nothing either: it moves, once however long it is held.
    for (key, action) in [(0xff09, KeyAction::Next), (0xfe20, KeyAction::Previous)] {
        assert_eq!(apply_key(key, false, false, "\t", &mut entry, true), action);
        assert_eq!(
            apply_key(key, true, false, "\t", &mut entry, true),
            KeyAction::Ignored
        );
    }
    assert_eq!(entry.secret_bytes(), b"a");
}

#[test]
fn nothing_types_while_typing_is_refused_but_enter_still_reports() {
    let mut buf = [0u8; 32];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    assert_eq!(
        apply_key(u32::from(b'a'), false, false, "a", &mut entry, false),
        KeyAction::Ignored
    );
    assert!(entry.is_empty());
    assert_eq!(
        apply_key(RETURN, false, false, "\r", &mut entry, false),
        KeyAction::Submit
    );
}

#[test]
fn a_held_enter_or_escape_does_not_repeat() {
    let mut buf = [0u8; 8];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    assert_eq!(
        apply_key(RETURN, true, false, "\r", &mut entry, true),
        KeyAction::Ignored
    );
    assert_eq!(
        apply_key(ESCAPE, true, false, "", &mut entry, true),
        KeyAction::Ignored
    );
}

/// A memfd holding `text`, as a compositor sends a keymap.
fn keymap_fd(text: &str) -> OwnedFd {
    let fd = rustix::fs::memfd_create("keymap", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
    rustix::io::write(&fd, text.as_bytes()).unwrap();
    fd
}

fn us_de() -> String {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = xkb::Keymap::new_from_names(
        &context,
        "evdev",
        "pc105",
        "us,de",
        "",
        None,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .expect("xkeyboard-config is installed");
    keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)
}

fn key(code: u32, pressed: bool) -> Event {
    Event::Key {
        serial: 0,
        time: 0,
        key: code,
        state: WEnum::Value(if pressed {
            WireState::Pressed
        } else {
            WireState::Released
        }),
    }
}

#[test]
fn a_real_keymap_types_shows_its_layouts_and_wipes_the_key_buffer() {
    let mut input = Input::with_compose_buffer("test", COMPOSE);
    let mut buf = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    let text = us_de();
    let size = text.len() as u32 + 1;
    input.on_event(
        Event::Keymap {
            format: WEnum::Value(KeymapFormat::XkbV1),
            fd: keymap_fd(&text),
            size,
        },
        &mut entry,
        true,
    );
    assert_eq!(input.layout_name(), Some("English (US)"));
    // Focus, then `a` (evdev 30).
    let surface_less_enter = |input: &mut Input, entry: &mut PasswordEntry<&mut [u8]>| {
        input.seat.enter();
        let _ = entry;
    };
    surface_less_enter(&mut input, &mut entry);
    assert_eq!(
        input.on_event(key(30, true), &mut entry, true),
        KeyAction::Edited
    );
    assert!(
        input.text.iter().all(|&b| b == 0),
        "the key buffer is wiped"
    );
    input.on_event(key(30, false), &mut entry, true);
    assert_eq!(entry.secret_bytes(), b"a");
    // Group 1 is German: `y` and `z` swap places.
    let action = input.on_event(
        Event::Modifiers {
            serial: 0,
            mods_depressed: 0,
            mods_latched: 0,
            mods_locked: 0,
            group: 1,
        },
        &mut entry,
        true,
    );
    assert_eq!(action, KeyAction::Indicators);
    assert_eq!(input.layout_name(), Some("German"));
    input.on_event(key(21, true), &mut entry, true); // the `y` key types `z`
    assert_eq!(entry.secret_bytes(), b"az");
    // Caps Lock locked (mod index of Lock is 1, mask 2).
    let action = input.on_event(
        Event::Modifiers {
            serial: 0,
            mods_depressed: 0,
            mods_latched: 0,
            mods_locked: 2,
            group: 1,
        },
        &mut entry,
        true,
    );
    assert_eq!(action, KeyAction::Indicators);
    assert!(input.caps_lock());
    // Ctrl (mask 4) + u clears.
    input.on_event(
        Event::Modifiers {
            serial: 0,
            mods_depressed: 4,
            mods_latched: 0,
            mods_locked: 0,
            group: 0,
        },
        &mut entry,
        true,
    );
    assert_eq!(
        input.on_event(key(22, true), &mut entry, true),
        KeyAction::Cleared
    );
    assert!(entry.is_empty());
    let _ = wl_keyboard::KeyState::Released;
}

#[test]
fn a_single_layout_shows_no_chip() {
    let mut input = Input::with_compose_buffer("test", COMPOSE);
    let mut buf = [0u8; 8];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap =
        xkb::Keymap::new_from_names(&context, "evdev", "pc105", "us", "", None, 0).unwrap();
    let text = keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
    input.on_event(
        Event::Keymap {
            format: WEnum::Value(KeymapFormat::XkbV1),
            fd: keymap_fd(&text),
            size: text.len() as u32 + 1,
        },
        &mut entry,
        true,
    );
    assert_eq!(input.layout_name(), None);
}

#[test]
fn layouts_without_a_name_type_and_show_no_chip() {
    // What wtype and some remote desktops send.
    let unnamed: String = us_de()
        .lines()
        .filter(|line| !line.trim_start().starts_with("name["))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(unnamed, us_de());
    let mut input = Input::with_compose_buffer("test", COMPOSE);
    let mut buf = [0u8; 8];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    input.on_event(
        Event::Keymap {
            format: WEnum::Value(KeymapFormat::XkbV1),
            fd: keymap_fd(&unnamed),
            size: unnamed.len() as u32 + 1,
        },
        &mut entry,
        true,
    );
    assert_eq!(input.layouts.len(), 2);
    assert_eq!(input.layout_name(), None);
    input.seat.enter();
    input.on_event(key(30, true), &mut entry, true);
    assert_eq!(entry.secret_bytes(), b"a");
}

#[test]
fn a_garbage_keymap_keeps_the_seat_usable() {
    let mut input = Input::with_compose_buffer("test", COMPOSE);
    let mut buf = [0u8; 8];
    let mut entry = PasswordEntry::new(&mut buf[..]);
    input.on_event(
        Event::Keymap {
            format: WEnum::Value(KeymapFormat::XkbV1),
            fd: keymap_fd("not a keymap"),
            size: 13,
        },
        &mut entry,
        true,
    );
    assert_eq!(input.layout_name(), None);
    input.seat.enter();
    assert_eq!(
        input.on_event(key(30, true), &mut entry, true),
        KeyAction::Ignored
    );
}
