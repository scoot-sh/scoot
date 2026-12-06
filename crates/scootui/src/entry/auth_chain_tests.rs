//! Keyboard-only navigation across an auth screen's stops: the outcomes
//! the lab's `useFocusChain` gives, key by key.

use scootbg_mem::count_allocations;

use super::auth_chain::{
    AuthChain, ChainOutcome, KEY_ISO_LEFT_TAB, KEY_KP_SPACE, KEY_SPACE, KeyMods, MAX_STOPS, Stop,
    StopKind,
};
use super::line::{
    KEY_BACKSPACE, KEY_DOWN, KEY_ESCAPE, KEY_KP_ENTER, KEY_LEFT, KEY_RETURN, KEY_TAB, KEY_UP,
};

use ChainOutcome::*;

/// The greeter's chain: user list, field, session chip, Suspend, Restart,
/// Shut down.
const PICKER: usize = 0;
const FIELD: usize = 1;
const SESSION: usize = 2;
const SUSPEND: usize = 3;
const RESTART: usize = 4;
const SHUT_DOWN: usize = 5;

fn greeter() -> AuthChain {
    AuthChain::new(&[
        Stop::new(StopKind::UserPicker),
        Stop::new(StopKind::Field),
        Stop::new(StopKind::SessionChip),
        Stop::new(StopKind::Button),
        Stop::new(StopKind::Button),
        Stop::new(StopKind::Button),
    ])
}

const NONE: KeyMods = KeyMods {
    shift: false,
    ctrl: false,
    alt: false,
    logo: false,
};
const SHIFT: KeyMods = KeyMods {
    shift: true,
    ..NONE
};
const CTRL: KeyMods = KeyMods { ctrl: true, ..NONE };

fn tab(chain: &mut AuthChain) -> ChainOutcome {
    chain.key(KEY_TAB, NONE, "")
}

fn shift_tab(chain: &mut AuthChain) -> ChainOutcome {
    chain.key(KEY_TAB, SHIFT, "")
}

#[test]
fn a_new_screen_focuses_the_field_with_no_ring() {
    let chain = greeter();
    assert_eq!(chain.focused(), Some(FIELD));
    assert!(!chain.focus_visible());
    assert!(!chain.ring_on(FIELD));
}

#[test]
fn tab_and_shift_tab_walk_the_stops_and_wrap_both_ways() {
    let mut chain = greeter();
    let forward: Vec<_> = (0..6).map(|_| tab(&mut chain)).collect();
    assert_eq!(
        forward,
        [
            Moved(SESSION),
            Moved(SUSPEND),
            Moved(RESTART),
            Moved(SHUT_DOWN),
            Moved(PICKER),
            Moved(FIELD)
        ]
    );
    assert_eq!(shift_tab(&mut chain), Moved(PICKER));
    assert_eq!(shift_tab(&mut chain), Moved(SHUT_DOWN));
    // XKB sends Shift+Tab as ISO_Left_Tab, with Shift held or not.
    assert_eq!(chain.key(KEY_ISO_LEFT_TAB, SHIFT, ""), Moved(RESTART));
    assert_eq!(chain.key(KEY_ISO_LEFT_TAB, NONE, ""), Moved(SUSPEND));
}

#[test]
fn a_key_driven_move_shows_the_ring_on_the_focused_stop_only() {
    let mut chain = greeter();
    tab(&mut chain);
    assert!(chain.focus_visible());
    assert!(chain.ring_on(SESSION));
    for other in [PICKER, FIELD, SUSPEND, RESTART, SHUT_DOWN, 99] {
        assert!(!chain.ring_on(other), "stop {other}");
    }
}

#[test]
fn tab_skips_stops_that_are_off() {
    let mut chain = greeter();
    let mut off = Stop::new(StopKind::Button);
    off.enabled = false;
    assert!(chain.set_stop(RESTART, off));
    let mut lockout = Stop::new(StopKind::Field);
    lockout.enabled = false;
    // Locking the focused field parks focus there; Tab walks on from it.
    assert!(chain.set_stop(FIELD, lockout));
    assert_eq!(chain.focused(), None);
    let walk: Vec<_> = (0..5).map(|_| tab(&mut chain)).collect();
    assert_eq!(
        walk,
        [
            Moved(SESSION),
            Moved(SUSPEND),
            Moved(SHUT_DOWN),
            Moved(PICKER),
            Moved(SESSION)
        ]
    );
    assert!(
        !chain.pointer_focus(RESTART),
        "a click on a stop that is off"
    );
    assert_eq!(chain.focused(), Some(SESSION));
}

#[test]
fn a_chain_with_no_stop_on_focuses_nothing_and_ignores_every_key() {
    let mut off = Stop::new(StopKind::Field);
    off.enabled = false;
    for stops in [&[][..], &[off, off][..]] {
        let mut chain = AuthChain::new(stops);
        assert_eq!(chain.focused(), None);
        for (key, text) in [
            (KEY_TAB, ""),
            (KEY_ISO_LEFT_TAB, ""),
            (KEY_RETURN, ""),
            (KEY_ESCAPE, ""),
            (u32::from('a'), "a"),
        ] {
            assert_eq!(chain.key(key, NONE, text), Ignored);
        }
        assert!(!chain.ring_on(0));
    }
    // A stop coming back does not take focus by itself; Tab reaches it.
    let mut chain = AuthChain::new(&[off, off]);
    assert!(chain.set_stop(1, Stop::new(StopKind::Button)));
    assert_eq!(chain.focused(), None);
    assert_eq!(chain.key(KEY_RETURN, NONE, "\r"), Ignored);
    assert_eq!(tab(&mut chain), Moved(1));
    assert!(
        !chain.set_stop(2, Stop::new(StopKind::Button)),
        "past the end"
    );
}

#[test]
fn a_single_stop_keeps_focus_on_tab() {
    let mut chain = AuthChain::new(&[Stop::new(StopKind::Field)]);
    assert_eq!(tab(&mut chain), Moved(0));
    assert_eq!(shift_tab(&mut chain), Moved(0));
}

#[test]
fn enter_and_space_activate_a_focused_button() {
    let mut chain = greeter();
    tab(&mut chain);
    tab(&mut chain);
    assert_eq!(chain.key(KEY_RETURN, NONE, "\r"), Activate(SUSPEND));
    assert_eq!(chain.key(KEY_KP_ENTER, NONE, "\r"), Activate(SUSPEND));
    assert_eq!(chain.key(KEY_SPACE, NONE, " "), Activate(SUSPEND));
    // A shortcut is not an activation, and arrows do nothing on a button.
    assert_eq!(chain.key(KEY_RETURN, CTRL, "\r"), Ignored);
    assert_eq!(chain.key(KEY_UP, NONE, ""), Ignored);
    assert_eq!(chain.focused(), Some(SUSPEND));
}

#[test]
fn up_down_enter_and_space_go_to_a_focused_picker_or_session_chip() {
    let mut chain = greeter();
    tab(&mut chain);
    for key in [KEY_UP, KEY_DOWN, KEY_RETURN, KEY_SPACE] {
        assert_eq!(chain.key(key, NONE, ""), Control(SESSION), "{key:#x}");
    }
    assert!(chain.pointer_focus(PICKER));
    for key in [KEY_UP, KEY_DOWN, KEY_RETURN, KEY_SPACE] {
        assert_eq!(chain.key(key, NONE, ""), Control(PICKER), "{key:#x}");
    }
    assert_eq!(chain.key(KEY_LEFT, NONE, ""), Ignored);
}

#[test]
fn on_the_field_every_key_but_tab_is_the_fields() {
    let mut chain = greeter();
    for (key, mods, text) in [
        (KEY_RETURN, NONE, "\r"),
        (KEY_ESCAPE, NONE, ""),
        (KEY_SPACE, NONE, " "),
        (u32::from('a'), NONE, "a"),
        (KEY_BACKSPACE, NONE, ""),
        (KEY_LEFT, NONE, ""),
        (u32::from('u'), CTRL, "\u{15}"),
    ] {
        assert_eq!(chain.key(key, mods, text), Control(FIELD), "{key:#x}");
    }
    assert_eq!(chain.focused(), Some(FIELD));
    // A visible text entry (a typed username) owns its keys the same way.
    let mut chain = AuthChain::new(&[Stop::new(StopKind::Entry), Stop::new(StopKind::Field)]);
    assert!(chain.pointer_focus(0));
    assert_eq!(chain.key(u32::from('a'), NONE, "a"), Control(0));
    assert_eq!(chain.key(KEY_RETURN, NONE, "\r"), Control(0));
    // Escape leaves the entry for the field, as in the lab.
    assert_eq!(chain.key(KEY_ESCAPE, NONE, ""), Moved(1));
    // With no field, the entry keeps Escape.
    let mut chain = AuthChain::new(&[Stop::new(StopKind::Entry)]);
    assert!(chain.pointer_focus(0));
    assert_eq!(chain.key(KEY_ESCAPE, NONE, ""), Control(0));
}

#[test]
fn escape_off_the_field_returns_to_the_field() {
    let mut chain = greeter();
    for _ in 0..3 {
        tab(&mut chain);
    }
    assert_eq!(chain.focused(), Some(RESTART));
    assert_eq!(chain.key(KEY_ESCAPE, NONE, ""), Moved(FIELD));
    assert_eq!(chain.focused(), Some(FIELD));
    // With no field to go back to, Escape does nothing.
    let mut chain = AuthChain::new(&[Stop::new(StopKind::Button), Stop::new(StopKind::Button)]);
    assert_eq!(chain.key(KEY_ESCAPE, NONE, ""), Ignored);
    // Nor with the field locked out.
    let mut chain = greeter();
    let mut lockout = Stop::new(StopKind::Field);
    lockout.enabled = false;
    chain.set_stop(FIELD, lockout);
    assert_eq!(chain.key(KEY_ESCAPE, NONE, ""), Ignored);
}

#[test]
fn an_open_popup_or_confirm_takes_escape_first() {
    let mut chain = greeter();
    tab(&mut chain);
    let mut open = Stop::new(StopKind::SessionChip);
    open.open = true;
    chain.set_stop(SESSION, open);
    assert_eq!(chain.key(KEY_ESCAPE, NONE, ""), Control(SESSION));
    assert_eq!(chain.key(u32::from('x'), NONE, "x"), Control(SESSION));
    assert_eq!(chain.focused(), Some(SESSION));
    // Tab still leaves it, and closes it on the way out.
    assert_eq!(
        tab(&mut chain),
        LeftOpen {
            closed: SESSION,
            to: SUSPEND
        }
    );
    assert!(!chain.stop(SESSION).unwrap().open);
    // Closed, Shift+Tab comes back to the chip and Escape backs out.
    assert_eq!(shift_tab(&mut chain), Moved(SESSION));
    assert_eq!(chain.key(KEY_ESCAPE, NONE, ""), Moved(FIELD));
}

#[test]
fn typing_off_the_field_moves_to_the_field_and_types_there() {
    let mut chain = greeter();
    chain.pointer_focus(SHUT_DOWN);
    assert_eq!(chain.key(u32::from('h'), NONE, "h"), TypeIntoField(FIELD));
    assert_eq!(chain.focused(), Some(FIELD));
    // Shifted letters and non-ASCII type too.
    chain.pointer_focus(SESSION);
    assert_eq!(chain.key(u32::from('H'), SHIFT, "H"), TypeIntoField(FIELD));
    chain.pointer_focus(SESSION);
    assert_eq!(chain.key(0x6e9, NONE, "é"), TypeIntoField(FIELD));
}

#[test]
fn typing_off_the_field_does_not_retarget_when_it_cannot_type() {
    let mut chain = greeter();
    // The greeter with no user chosen.
    chain.set_can_type(false);
    chain.pointer_focus(SUSPEND);
    assert_eq!(chain.key(u32::from('h'), NONE, "h"), Ignored);
    assert_eq!(chain.focused(), Some(SUSPEND));
    // A field locked out takes no typing either.
    let mut chain = greeter();
    chain.pointer_focus(SUSPEND);
    let mut lockout = Stop::new(StopKind::Field);
    lockout.enabled = false;
    chain.set_stop(FIELD, lockout);
    assert_eq!(chain.key(u32::from('h'), NONE, "h"), Ignored);
}

#[test]
fn space_shortcuts_and_control_keys_never_retarget_to_the_field() {
    let mut chain = greeter();
    chain.pointer_focus(SESSION);
    for (key, mods, text) in [
        (u32::from('a'), CTRL, "\u{1}"),
        (u32::from('a'), KeyMods { alt: true, ..NONE }, "a"),
        (u32::from('a'), KeyMods { logo: true, ..NONE }, "a"),
        (KEY_BACKSPACE, NONE, "\u{8}"),
        (0xffbe, NONE, ""),
    ] {
        assert_eq!(chain.key(key, mods, text), Ignored, "{key:#x}");
    }
    // Space on a session chip is the chip's; on the field it is a
    // character. It never moves focus by itself.
    assert_eq!(chain.key(KEY_SPACE, NONE, " "), Control(SESSION));
    assert_eq!(chain.focused(), Some(SESSION));
}

#[test]
fn letters_on_the_user_picker_are_its_type_ahead() {
    let mut chain = greeter();
    chain.pointer_focus(PICKER);
    assert_eq!(chain.key(u32::from('g'), NONE, "g"), Control(PICKER));
    assert_eq!(chain.focused(), Some(PICKER));
}

#[test]
fn pointer_focus_moves_without_a_ring_until_the_next_key_move() {
    let mut chain = greeter();
    tab(&mut chain);
    assert!(chain.ring_on(SESSION));
    assert!(chain.pointer_focus(RESTART));
    assert_eq!(chain.focused(), Some(RESTART));
    assert!(!chain.ring_on(RESTART));
    assert!(!chain.focus_visible());
    assert!(!chain.pointer_focus(99));
    assert_eq!(tab(&mut chain), Moved(SHUT_DOWN));
    assert!(chain.ring_on(SHUT_DOWN));
}

#[test]
fn a_chain_holds_at_most_max_stops() {
    let stops = [Stop::new(StopKind::Button); MAX_STOPS + 5];
    let mut chain = AuthChain::new(&stops);
    assert_eq!(chain.len(), MAX_STOPS);
    assert_eq!(chain.stop(MAX_STOPS), None);
    for _ in 0..MAX_STOPS - 1 {
        tab(&mut chain);
    }
    assert_eq!(tab(&mut chain), Moved(0));
}

#[test]
fn a_routed_key_leaves_no_trace_of_its_text() {
    let mut chain = greeter();
    let mut outcomes = Vec::new();
    for at in [FIELD, SUSPEND, PICKER] {
        chain.pointer_focus(at);
        outcomes.push(chain.key(u32::from('Ω'), NONE, "Ω"));
        outcomes.push(chain.key(u32::from('7'), NONE, "7"));
    }
    let debug = format!("{chain:?} {outcomes:?}");
    assert!(!debug.contains('Ω'), "{debug}");
    // The chain is `Copy` and holds no string: its size cannot grow with
    // what was typed.
    assert_eq!(
        format!("{:?}", greeter()),
        format!("{:?}", {
            let mut c = greeter();
            c.key(u32::from('Ω'), NONE, "Ω");
            c
        })
    );
}

#[test]
fn routing_keys_allocates_nothing() {
    let mut chain = greeter();
    let keys = [
        (KEY_TAB, NONE, ""),
        (KEY_TAB, SHIFT, ""),
        (KEY_RETURN, NONE, "\r"),
        (KEY_ESCAPE, NONE, ""),
        (KEY_DOWN, NONE, ""),
        (u32::from('x'), NONE, "x"),
        (KEY_SPACE, NONE, " "),
    ];
    let (_, allocs) = count_allocations(|| {
        for i in 0..200usize {
            let (key, mods, text) = keys[i % keys.len()];
            let _ = chain.key(key, mods, text);
            chain.pointer_focus(i % 6);
        }
    });
    assert_eq!(allocs, 0);
}

#[test]
fn a_field_lockout_never_activates_anything() {
    // Mid-password the field locks out; the rest of what the user types
    // (spaces, Enter) must not reach the session chip or a power button.
    for by_pointer in [false, true] {
        let mut chain = greeter();
        if by_pointer {
            assert!(chain.pointer_focus(FIELD));
        }
        assert_eq!(chain.key(KEY_SPACE, NONE, " "), Control(FIELD));
        let mut lockout = Stop::new(StopKind::Field);
        lockout.enabled = false;
        assert!(chain.set_stop(FIELD, lockout));
        for (key, text) in [
            (KEY_SPACE, " "),
            (KEY_KP_SPACE, " "),
            (KEY_RETURN, "\r"),
            (KEY_KP_ENTER, "\r"),
            (u32::from('p'), "p"),
            (KEY_ESCAPE, ""),
            (KEY_UP, ""),
            (KEY_DOWN, ""),
            (KEY_BACKSPACE, ""),
        ] {
            assert_eq!(chain.key(key, NONE, text), Ignored, "{key:#x}");
        }
        assert!(!chain.ring_on(SESSION));
        // The field comes back: focus is on it again, with nothing moved.
        assert!(chain.set_stop(FIELD, Stop::new(StopKind::Field)));
        assert_eq!(chain.focused(), Some(FIELD));
        assert_eq!(chain.key(KEY_RETURN, NONE, "\r"), Control(FIELD));
    }
}

#[test]
fn a_busy_button_ignores_enter_and_space() {
    let mut chain = greeter();
    assert!(chain.pointer_focus(SUSPEND));
    let mut busy = Stop::new(StopKind::Button);
    busy.busy = true;
    assert!(chain.set_stop(SUSPEND, busy));
    for key in [KEY_RETURN, KEY_KP_ENTER, KEY_SPACE, KEY_KP_SPACE] {
        assert_eq!(chain.key(key, NONE, ""), Ignored, "{key:#x}");
    }
    // Still a stop: focus stays, Escape and Tab still work.
    assert_eq!(chain.focused(), Some(SUSPEND));
    assert_eq!(tab(&mut chain), Moved(RESTART));
    assert_eq!(shift_tab(&mut chain), Moved(SUSPEND));
    assert_eq!(chain.key(KEY_ESCAPE, NONE, ""), Moved(FIELD));
    // Done, it activates again.
    assert!(chain.set_stop(SUSPEND, Stop::new(StopKind::Button)));
    assert!(chain.pointer_focus(SUSPEND));
    assert_eq!(chain.key(KEY_RETURN, NONE, "\r"), Activate(SUSPEND));
}

#[test]
fn the_keypad_space_is_a_space() {
    let mut chain = greeter();
    assert!(chain.pointer_focus(SUSPEND));
    assert_eq!(chain.key(KEY_KP_SPACE, NONE, " "), Activate(SUSPEND));
    assert_eq!(chain.focused(), Some(SUSPEND));
    assert!(chain.pointer_focus(SESSION));
    assert_eq!(chain.key(KEY_KP_SPACE, NONE, " "), Control(SESSION));
    // Off the field it is not typing: it does not retarget to the field.
    assert!(chain.pointer_focus(PICKER));
    assert_eq!(chain.key(KEY_KP_SPACE, NONE, " "), Control(PICKER));
}

#[test]
fn a_chain_built_during_a_lockout_starts_parked_on_the_field() {
    // The lock or greeter (re)started while the lockout holds: the user
    // types their password as usual and none of it may reach a button or
    // the user list's type-ahead.
    let mut lockout = Stop::new(StopKind::Field);
    lockout.enabled = false;
    let mut greeter = [
        Stop::new(StopKind::UserPicker),
        lockout,
        Stop::new(StopKind::SessionChip),
        Stop::new(StopKind::Button),
        Stop::new(StopKind::Button),
        Stop::new(StopKind::Button),
    ];
    for stops in [&[lockout, Stop::new(StopKind::Button)][..], &greeter[..]] {
        let mut chain = AuthChain::new(stops);
        assert_eq!(chain.focused(), None);
        for (key, text) in [
            (KEY_SPACE, " "),
            (KEY_KP_SPACE, " "),
            (KEY_RETURN, "\r"),
            (KEY_KP_ENTER, "\r"),
            (u32::from('p'), "p"),
            (KEY_ESCAPE, ""),
            (KEY_UP, ""),
            (KEY_DOWN, ""),
        ] {
            assert_eq!(chain.key(key, NONE, text), Ignored, "{key:#x}");
        }
        assert!(!chain.ring_on(0));
    }
    // Tab walks on from the field; the field coming back takes its keys.
    let mut chain = AuthChain::new(&greeter);
    assert_eq!(tab(&mut chain), Moved(SESSION));
    let mut chain = AuthChain::new(&greeter);
    greeter[FIELD] = Stop::new(StopKind::Field);
    assert!(chain.set_stop(FIELD, greeter[FIELD]));
    assert_eq!(chain.focused(), Some(FIELD));
    assert_eq!(chain.key(KEY_SPACE, NONE, " "), Control(FIELD));
}

#[test]
fn tab_closes_a_popup_whose_stop_went_off_while_open() {
    let mut chain = greeter();
    assert!(chain.pointer_focus(SESSION));
    let mut open = Stop::new(StopKind::SessionChip);
    open.open = true;
    assert!(chain.set_stop(SESSION, open));
    open.enabled = false;
    assert!(chain.set_stop(SESSION, open));
    assert_eq!(
        tab(&mut chain),
        LeftOpen {
            closed: SESSION,
            to: SUSPEND
        }
    );
    assert!(!chain.stop(SESSION).unwrap().open);
}
