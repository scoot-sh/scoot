//! A field's text: what one turn's edit says, what the `Text` interface
//! answers, what a password field's keys become, and on a real
//! `dbus-daemon`, that typing a password says each key as a mask and puts
//! nothing of the password on the bus.

use std::time::{Duration, Instant};

use super::bridge::{KEY_GONE, KEY_WAIT, MAX_KEYS_OUT};
use super::key::{self, Key, MASK_KEYSYM, modifier};
use super::tests::{Running, bridge_on, small, told_whole};
use super::tree::{Change, Edit, MASK, Text, TextKind, Tree, changes, edit};
use super::wire::{self, Answer, Context};
use super::{role, state};
use crate::proto::{Reader, Writer};
use crate::testdaemon::Daemon;
use crate::testdaemon::a11y::{Client, Heard, Stack};

fn masked(chars: u32, caret: u32, all_selected: bool) -> Text {
    Text {
        kind: TextKind::Masked,
        plain: String::new(),
        chars,
        caret,
        all_selected,
    }
}

fn plain(text: &str, caret: u32) -> Text {
    Text {
        kind: TextKind::Plain,
        plain: text.to_owned(),
        chars: text.chars().count() as u32,
        caret,
        all_selected: false,
    }
}

fn inserted(start: u32, len: u32) -> Edit {
    Edit {
        deleted: None,
        inserted: Some((start, len)),
    }
}

fn deleted(start: u32, len: u32) -> Edit {
    Edit {
        deleted: Some((start, len)),
        inserted: None,
    }
}

#[test]
fn a_key_typed_into_a_password_is_one_mask_character_before_the_caret() {
    assert_eq!(
        edit(&masked(0, 0, false), &masked(1, 1, false)),
        inserted(0, 1)
    );
    // Typed in the middle, after the caret was moved left.
    assert_eq!(
        edit(&masked(3, 1, false), &masked(4, 2, false)),
        inserted(1, 1)
    );
    // A paste of three.
    assert_eq!(
        edit(&masked(2, 2, false), &masked(5, 5, false)),
        inserted(2, 3)
    );
}

#[test]
fn backspace_and_delete_in_a_password_take_from_the_caret() {
    // BackSpace at the end: the caret goes back over what went.
    assert_eq!(
        edit(&masked(4, 4, false), &masked(3, 3, false)),
        deleted(3, 1)
    );
    // Delete in the middle: the caret stays.
    assert_eq!(
        edit(&masked(4, 1, false), &masked(3, 1, false)),
        deleted(1, 1)
    );
    // Ctrl+W, all before the caret.
    assert_eq!(
        edit(&masked(5, 3, false), &masked(2, 0, false)),
        deleted(0, 3)
    );
}

#[test]
fn a_cleared_password_says_every_mask_went_and_a_moved_caret_says_no_edit() {
    assert_eq!(
        edit(&masked(6, 6, false), &masked(0, 0, false)),
        deleted(0, 6)
    );
    assert_eq!(
        edit(&masked(6, 6, false), &masked(6, 2, false)),
        Edit::default()
    );
}

#[test]
fn a_selected_password_replaced_by_a_key_says_all_went_then_one_came() {
    assert_eq!(
        edit(&masked(5, 5, true), &masked(1, 1, false)),
        Edit {
            deleted: Some((0, 5)),
            inserted: Some((0, 1)),
        }
    );
    // Deleted whole.
    assert_eq!(
        edit(&masked(5, 5, true), &masked(0, 0, false)),
        deleted(0, 5)
    );
}

#[test]
fn a_plain_field_says_what_changed_between_what_both_ends_share() {
    assert_eq!(edit(&plain("al", 2), &plain("ali", 3)), inserted(2, 1));
    assert_eq!(edit(&plain("abc", 2), &plain("abXc", 3)), inserted(2, 1));
    assert_eq!(edit(&plain("abcd", 1), &plain("ad", 1)), deleted(1, 2));
    assert_eq!(
        edit(&plain("bob", 3), &plain("ann", 3)),
        Edit {
            deleted: Some((0, 3)),
            inserted: Some((0, 3)),
        }
    );
    // A repeated letter: one more, at the end of the run.
    assert_eq!(edit(&plain("aa", 2), &plain("aaa", 3)), inserted(2, 1));
    assert_eq!(edit(&plain("é", 1), &plain("éü", 2)), inserted(1, 1));
}

#[test]
fn a_field_that_gets_text_or_changes_kind_says_all_of_both() {
    let none = Text::default();
    assert_eq!(edit(&none, &plain("ann", 3)), inserted(0, 3));
    assert_eq!(
        edit(&plain("ann", 3), &masked(2, 2, false)),
        Edit {
            deleted: Some((0, 3)),
            inserted: Some((0, 2)),
        }
    );
    assert_eq!(edit(&none, &none), Edit::default());
}

#[test]
fn a_text_edit_comes_before_its_caret_and_both_after_other_states() {
    let old = small();
    let mut new = small();
    new.set_masked(2, 1, 1, false);
    new.put(
        3,
        role::PUSH_BUTTON,
        1,
        true,
        state::FOCUSABLE | state::BUSY,
    );
    let mut said = Vec::new();
    changes(&old, &new, &mut |change| said.push(change));
    assert_eq!(
        said,
        [
            Change::State {
                id: 3,
                state: state::BUSY,
                name: "busy",
                on: true
            },
            Change::Text(2),
            Change::Caret(2),
        ]
    );
}

#[test]
fn a_masked_node_keeps_only_a_count_capped_and_a_caret_within_it() {
    let mut tree = Tree::new(2);
    tree.set_masked(1, 9_999_999, 9_999_999, true);
    let text = &tree.get(1).unwrap().text;
    assert_eq!(text.chars, super::tree::MAX_MASKED);
    assert_eq!(text.caret, super::tree::MAX_MASKED);
    assert!(text.plain.is_empty());
    tree.set_masked(1, 0, 4, true);
    let text = &tree.get(1).unwrap().text;
    assert_eq!((text.caret, text.all_selected), (0, false));
}

fn ctx() -> Context {
    Context {
        unique: ":1.7".to_owned(),
        ..Context::default()
    }
}

fn field(text: impl FnOnce(&mut Tree)) -> Tree {
    let mut tree = small();
    text(&mut tree);
    tree
}

fn ask(tree: &Tree, member: &str, sig: &str, args: impl FnOnce(&mut Writer)) -> Answer {
    let mut w = Writer::new();
    args(&mut w);
    let body = w.take_body().unwrap_or_default();
    wire::answer(
        tree,
        &ctx(),
        "/org/a11y/atspi/accessible/2",
        wire::TEXT,
        member,
        sig,
        &body,
    )
}

fn sii(answer: Answer) -> (String, i32, i32) {
    let Answer::Return(sig, body) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(sig, "sii");
    let mut r = Reader::le(&body);
    (
        r.str().unwrap().to_owned(),
        r.i32().unwrap(),
        r.i32().unwrap(),
    )
}

fn string(answer: Answer) -> String {
    let Answer::Return("s", body) = answer else {
        panic!("{answer:?}");
    };
    Reader::le(&body).str().unwrap().to_owned()
}

fn int(answer: Answer) -> i32 {
    let Answer::Return("i", body) = answer else {
        panic!("{answer:?}");
    };
    Reader::le(&body).i32().unwrap()
}

#[test]
fn a_password_field_answers_its_text_as_mask_characters_only() {
    let tree = field(|t| t.set_masked(2, 3, 2, false));
    let bullets: String = [MASK; 3].iter().collect();
    assert_eq!(
        string(ask(&tree, "GetText", "ii", |w| {
            w.i32(0);
            w.i32(-1);
        })),
        bullets
    );
    assert_eq!(
        string(ask(&tree, "GetText", "ii", |w| {
            w.i32(1);
            w.i32(2);
        })),
        MASK.to_string()
    );
    // Clamped as GTK clamps: past the end is the end, a backwards range nothing.
    assert_eq!(
        string(ask(&tree, "GetText", "ii", |w| {
            w.i32(2);
            w.i32(99);
        })),
        MASK.to_string()
    );
    assert_eq!(
        string(ask(&tree, "GetText", "ii", |w| {
            w.i32(9);
            w.i32(1);
        })),
        ""
    );
    assert_eq!(
        int(ask(&tree, "GetCharacterAtOffset", "i", |w| w.i32(0))),
        MASK as i32
    );
    assert_eq!(
        int(ask(&tree, "GetCharacterAtOffset", "i", |w| w.i32(3))),
        0
    );
    assert_eq!(
        sii(ask(&tree, "GetStringAtOffset", "iu", |w| {
            w.i32(1);
            w.u32(0);
        })),
        (MASK.to_string(), 1, 2)
    );
    assert_eq!(
        sii(ask(&tree, "GetStringAtOffset", "iu", |w| {
            w.i32(1);
            w.u32(1);
        })),
        (bullets.clone(), 0, 3),
        "a masked text is one word, as GTK's"
    );
    assert_eq!(
        sii(ask(&tree, "GetTextBeforeOffset", "iu", |w| {
            w.i32(2);
            w.u32(0);
        })),
        (MASK.to_string(), 1, 2)
    );
    assert_eq!(int(ask(&tree, "GetNSelections", "", |_| {})), 0);
    let property = |name: &str| {
        let mut w = Writer::new();
        w.str(wire::TEXT);
        w.str(name);
        let body = w.take_body().unwrap_or_default();
        let Answer::Return("v", body) = wire::answer(
            &tree,
            &ctx(),
            "/org/a11y/atspi/accessible/2",
            wire::PROPERTIES,
            "Get",
            "ss",
            &body,
        ) else {
            panic!("{name}");
        };
        let mut r = Reader::le(&body);
        let v = r.variant_raw().unwrap();
        v.read().i32().unwrap()
    };
    assert_eq!(property("CharacterCount"), 3);
    assert_eq!(property("CaretOffset"), 2);
    // Nothing edits it from outside.
    let Answer::Return("b", body) = ask(&tree, "SetCaretOffset", "i", |w| w.i32(0)) else {
        panic!();
    };
    assert!(!Reader::le(&body).boolean().unwrap());
}

#[test]
fn a_plain_field_answers_its_text_and_a_node_without_text_has_no_text_interface() {
    let tree = field(|t| {
        t.put(2, role::ENTRY, 1, true, state::FOCUSABLE | state::FOCUSED);
        t.set_text(2, "ann lee", 3, false);
    });
    assert_eq!(
        string(ask(&tree, "GetText", "ii", |w| {
            w.i32(0);
            w.i32(-1);
        })),
        "ann lee"
    );
    assert_eq!(
        sii(ask(&tree, "GetStringAtOffset", "iu", |w| {
            w.i32(5);
            w.u32(1);
        })),
        ("lee".to_owned(), 4, 7)
    );
    assert_eq!(
        sii(ask(&tree, "GetTextAtOffset", "iu", |w| {
            w.i32(1);
            w.u32(1);
        })),
        ("ann".to_owned(), 0, 3)
    );
    let plain_tree = small();
    assert_eq!(
        ask(&plain_tree, "GetText", "ii", |w| {
            w.i32(0);
            w.i32(-1);
        }),
        Answer::Error(wire::UNKNOWN_METHOD)
    );
    let interfaces = |tree: &Tree| {
        let Answer::Return("as", body) = wire::answer(
            tree,
            &ctx(),
            "/org/a11y/atspi/accessible/2",
            wire::ACCESSIBLE,
            "GetInterfaces",
            "",
            &[],
        ) else {
            panic!();
        };
        let mut r = Reader::le(&body);
        let mut names = Vec::new();
        let mut items = r.elements(4).unwrap();
        while !items.exhausted() {
            names.push(items.str().unwrap().to_owned());
        }
        names
    };
    assert!(interfaces(&tree).iter().any(|i| i == wire::TEXT));
    assert!(!interfaces(&plain_tree).iter().any(|i| i == wire::TEXT));
}

fn press(keysym: u32) -> Key {
    Key {
        pressed: true,
        keysym,
        keycode: 38,
        modifiers: modifier::SHIFT | modifier::CONTROL | modifier::NUMLOCK,
    }
}

#[test]
fn a_key_that_types_into_a_password_field_goes_as_the_mask() {
    for keysym in [
        u32::from(b'q'),
        u32::from(b'Q'),
        0x0100_00e9,
        0x06c1,
        0xffb7,
        0xff80,
    ] {
        assert_eq!(
            key::handed_on(press(keysym), true),
            Some(Key {
                pressed: true,
                keysym: MASK_KEYSYM,
                keycode: 0,
                modifiers: modifier::CONTROL | modifier::NUMLOCK,
            }),
            "{keysym:#x}"
        );
    }
}

#[test]
fn editing_keys_go_as_they_are_and_shift_and_dead_keys_not_at_all_in_a_password_field() {
    // BackSpace, Delete, Left, Tab, Return, Escape, KP_End, Insert.
    for keysym in [
        0xff08, 0xffff, 0xff51, 0xff09, 0xff0d, 0xff1b, 0xff9c, 0xff63,
    ] {
        let handed = key::handed_on(press(keysym), true).expect("handed on");
        assert_eq!(handed.keysym, keysym);
        assert_eq!(handed.keycode, 38);
        assert_eq!(
            handed.modifiers & (modifier::SHIFT | modifier::SHIFT_LOCK),
            0
        );
    }
    // Shift_L, Shift_R, Caps_Lock, Shift_Lock, ISO_Level3_Shift, dead_acute.
    for keysym in [0xffe1, 0xffe2, 0xffe5, 0xffe6, 0xfe03, 0xfe51] {
        assert_eq!(key::handed_on(press(keysym), true), None, "{keysym:#x}");
    }
    // Anywhere else, every key as it is.
    for keysym in [u32::from(b'q'), 0xffe1, 0xfe51] {
        assert_eq!(key::handed_on(press(keysym), false), Some(press(keysym)));
    }
}

#[test]
fn in_a_password_field_no_key_that_says_how_the_next_keys_type_is_handed_on() {
    // Multi_key (Compose), Kanji, Hiragana_Katakana, Kana_Lock,
    // Eisu_toggle, Hangul, Codeinput, PreviousCandidate, Hangul_Special,
    // Mode_switch, ISO_Left_Tab (Shift+Tab), ISO_Next_Group.
    for keysym in [
        0xff20, 0xff21, 0xff27, 0xff2d, 0xff30, 0xff31, 0xff37, 0xff3e, 0xff3f, 0xff7e, 0xfe20,
        0xfe08,
    ] {
        assert_eq!(key::handed_on(press(keysym), true), None, "{keysym:#x}");
        let up = Key {
            pressed: false,
            ..press(keysym)
        };
        assert_eq!(key::handed_on(up, true), None, "{keysym:#x} let go");
        assert_eq!(key::handed_on(press(keysym), false), Some(press(keysym)));
    }
    // Their neighbours that type nothing still go as they are: Escape,
    // Home, Num_Lock, and Pause, Print, Scroll_Lock, Meta_L, Hyper_L.
    for keysym in [
        0xff1b, 0xff50, 0xff7f, 0xff13, 0xff61, 0xff14, 0xffe7, 0xffed,
    ] {
        assert_eq!(
            key::handed_on(press(keysym), true).map(|k| k.keysym),
            Some(keysym),
            "{keysym:#x}"
        );
    }
}

#[test]
fn a_password_key_s_own_release_is_not_handed_on() {
    let released = Key {
        pressed: false,
        ..press(u32::from(b'q'))
    };
    assert_eq!(key::handed_on(released, true), None);
    // An editing key's release goes as it is, as does any key's elsewhere.
    let backspace = Key {
        pressed: false,
        ..press(0xff08)
    };
    assert_eq!(
        key::handed_on(backspace, true).map(|k| k.pressed),
        Some(false)
    );
    assert_eq!(key::handed_on(released, false), Some(released));
}

#[test]
fn a_key_is_handed_on_as_a_device_event() {
    let mut w = Writer::new();
    key::event_into(
        &mut w,
        Key {
            pressed: false,
            keysym: 0xff08,
            keycode: 22,
            modifiers: modifier::CONTROL,
        },
    );
    let body = w.take_body().unwrap();
    let mut r = Reader::le(&body);
    r.enter_struct().unwrap();
    assert_eq!(r.u32().unwrap(), 1, "a release");
    assert_eq!(r.i32().unwrap(), 0xff08);
    assert_eq!(r.i32().unwrap(), 22);
    assert_eq!(r.i32().unwrap(), modifier::CONTROL as i32);
    assert_eq!(r.i32().unwrap(), 0);
    assert_eq!(r.str().unwrap(), "");
    assert!(!r.boolean().unwrap());
}

/// What no byte heard, answered or handed on may be: the password the
/// tests type, in letters nothing else the bus carries here has.
const PASSWORD: &str = "qzjKVX";

/// Whether any byte of the password is in `bytes`.
fn leaks(bytes: &[u8]) -> bool {
    PASSWORD.bytes().any(|b| bytes.contains(&b))
}

/// Types `PASSWORD` into the small table's password field, a key and the
/// field's new count each turn, as an app does, at a person's pace: each
/// key once the last has been said.
fn type_password(running: &Running, client: &mut Client) {
    for (n, c) in PASSWORD.chars().enumerate() {
        running.with_shown(|bridge, shown| {
            for pressed in [true, false] {
                bridge.key(
                    Key {
                        pressed,
                        keysym: u32::from(c),
                        keycode: 30,
                        modifiers: if c.is_ascii_uppercase() {
                            modifier::SHIFT
                        } else {
                            0
                        },
                    },
                    true,
                );
            }
            shown.set_masked(2, n + 1, n + 1, false);
        });
        client.wait_for("the key said", |heard| inserts(heard).len() > n);
    }
}

fn inserts(heard: &[Heard]) -> Vec<(i32, i32, String)> {
    heard
        .iter()
        .filter(|h| h.member == "TextChanged" && h.detail == "insert")
        .map(|h| (h.detail1, h.detail2, h.text.clone().unwrap_or_default()))
        .collect()
}

#[test]
fn typing_a_password_says_each_key_as_a_mask_and_puts_none_of_it_on_the_bus() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    let app = stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    type_password(&running, &mut client);
    let each: Vec<_> = (0..PASSWORD.len() as i32)
        .map(|n| (n, 1, MASK.to_string()))
        .collect();
    assert_eq!(inserts(client.heard()), each);
    assert!(
        client
            .heard()
            .iter()
            .any(|h| h.member == "TextCaretMoved" && h.detail1 == PASSWORD.len() as i32),
        "the caret moves with each key"
    );
    // Each key, pressed and released, went to the registry as the mask.
    let keys = stack.keys();
    assert_eq!(keys.len(), 2 * PASSWORD.len());
    for (key, _) in &keys {
        assert_eq!(
            (key.keysym, key.keycode, key.modifiers),
            (MASK_KEYSYM, 0, 0)
        );
    }
    // A screen reader reading the field gets the mask.
    let mut w = Writer::new();
    w.i32(0);
    w.i32(-1);
    let (_, body) = client
        .call(
            &app,
            "/org/a11y/atspi/accessible/2",
            wire::TEXT,
            "GetText",
            "ii",
            &w.take_body().unwrap(),
        )
        .unwrap();
    let all: String = std::iter::repeat_n(MASK, PASSWORD.len()).collect();
    assert_eq!(Reader::le(&body).str().unwrap(), all);
    // Cleared after a refusal: every mask goes, at once.
    running.with_shown(|_, shown| shown.set_masked(2, 0, 0, false));
    client.wait_for("the field cleared", |heard| {
        heard.iter().any(|h| {
            h.member == "TextChanged"
                && h.detail == "delete"
                && (h.detail1, h.detail2) == (0, PASSWORD.len() as i32)
        })
    });
    for heard in client.heard() {
        assert!(!leaks(&heard.body), "{heard:?}");
    }
    assert!(!leaks(client.replies()));
    for (key, body) in stack.keys() {
        assert!(!leaks(&body), "{key:?}");
    }
}

#[test]
fn what_a_key_did_waits_for_the_registry_to_have_the_key_at_most_a_while() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    stack.answer_keys(false);
    let sent = Instant::now();
    running.with_shown(|bridge, shown| {
        bridge.key(press(u32::from(b'q')), true);
        assert!(bridge.due().is_some(), "a key waits for its answer");
        shown.set_masked(2, 1, 1, false);
    });
    client.listen(KEY_WAIT / 2);
    assert!(
        inserts(client.heard()).is_empty(),
        "said before the registry had the key: {:?}",
        client.heard()
    );
    client.wait_for("the insertion, the wait over", |heard| {
        !inserts(heard).is_empty()
    });
    assert!(sent.elapsed() >= KEY_WAIT, "{:?}", sent.elapsed());
}

/// Focus moved from the password field to the Suspend button, and told:
/// keys go as the app says they do, none masked for where focus is.
fn focus_off_the_password(running: &Running) {
    running.with_shown(|_, shown| {
        shown.put(2, role::PASSWORD_TEXT, 1, true, state::FOCUSABLE);
        shown.put(
            3,
            role::PUSH_BUTTON,
            1,
            true,
            state::FOCUSABLE | state::FOCUSED,
        );
    });
    running.wait("focus on the button", |b| b.said().focused() == Some(3));
}

#[test]
fn a_key_is_let_go_as_its_press_went_wherever_focus_has_gone() {
    let up = |k: Key| Key {
        pressed: false,
        ..k
    };
    let mut down = key::Down::default();
    let x = press(u32::from(b'x'));
    assert!(down.secret(x, true));
    assert!(down.secret(up(x), false), "pressed in a password field");
    assert!(!down.secret(x, false));
    assert!(!down.secret(up(x), true), "pressed in the name field");
    // Let go, it is forgotten: a release whose press was not seen goes as
    // `secret` says.
    assert!(down.secret(up(x), true));
    assert!(!down.secret(up(x), false));
    // Each key on its own.
    let y = Key {
        keycode: 39,
        ..press(u32::from(b'y'))
    };
    down.secret(x, true);
    down.secret(y, false);
    assert!(!down.secret(up(y), true));
    assert!(down.secret(up(x), false));
    // The last keycode a keyboard has is kept; past it, `secret` says.
    let last = Key {
        keycode: 0x2ff + 8,
        ..x
    };
    down.secret(last, true);
    assert!(down.secret(up(last), false));
    let past = Key {
        keycode: 0x2ff + 9,
        ..x
    };
    down.secret(past, true);
    assert!(!down.secret(up(past), false));
}

#[test]
fn a_password_key_let_go_after_focus_left_goes_as_the_mask_and_a_name_key_as_itself() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    focus_off_the_password(&running);
    let x = press(u32::from(b'x'));
    let q = Key {
        keycode: 24,
        ..press(u32::from(b'q'))
    };
    // Pressed in the password field, let go after Shift+Tab to the name.
    running.with(|bridge| bridge.key(x, true));
    running.with(|bridge| {
        bridge.key(
            Key {
                pressed: false,
                ..x
            },
            false,
        )
    });
    // Pressed in the name, let go in the password field.
    running.with(|bridge| bridge.key(q, false));
    running.with(|bridge| {
        bridge.key(
            Key {
                pressed: false,
                ..q
            },
            true,
        )
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while stack.keys().len() < 4 {
        assert!(Instant::now() < deadline, "the keys never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(200));
    let keys: Vec<_> = stack
        .keys()
        .into_iter()
        .map(|(key, _)| (key.released, key.keysym, key.keycode))
        .collect();
    assert_eq!(
        keys,
        [
            (false, MASK_KEYSYM, 0),
            (true, MASK_KEYSYM, 0),
            (false, u32::from(b'q'), 24),
            (true, u32::from(b'q'), 24),
        ],
        "{keys:x?}"
    );
}

#[test]
fn a_password_key_held_as_a_screen_reader_starts_listening_is_let_go_as_the_mask() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    running.wait("the registry's list read", |b| {
        !b.is_off() && b.due().is_none()
    });
    std::thread::sleep(Duration::from_millis(200));
    // Pressed in a password field while no one listens.
    let x = press(u32::from(b'x'));
    running.with(|bridge| bridge.key(x, true));
    // A screen reader starts, and focus has left the field by the time
    // the key is let go.
    let mut client = Client::connect(&daemon.path());
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    focus_off_the_password(&running);
    running.with(|bridge| {
        bridge.key(
            Key {
                pressed: false,
                ..x
            },
            false,
        )
    });
    // A key after, as a mark: once it is in, so would x's release be.
    let z = Key {
        keycode: 52,
        ..press(u32::from(b'z'))
    };
    running.with(|bridge| bridge.key(z, false));
    let deadline = Instant::now() + Duration::from_secs(5);
    while stack.keys().is_empty() {
        assert!(Instant::now() < deadline, "the mark never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(200));
    let keys: Vec<_> = stack
        .keys()
        .into_iter()
        .map(|(key, _)| (key.released, key.keysym, key.keycode))
        .collect();
    assert_eq!(keys, [(false, u32::from(b'z'), 52)], "{keys:x?}");
}

#[test]
fn a_password_key_is_released_as_it_is_pressed_so_no_hold_time_goes_out() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    let q = u32::from(b'q');
    running.with(|bridge| bridge.key(press(q), true));
    let deadline = Instant::now() + Duration::from_secs(5);
    while stack.keys().len() < 2 {
        assert!(Instant::now() < deadline, "the keys never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    // Held a while, then let go: the release went with the press.
    std::thread::sleep(Duration::from_millis(300));
    running.with(|bridge| {
        bridge.key(
            Key {
                pressed: false,
                ..press(q)
            },
            true,
        );
    });
    std::thread::sleep(Duration::from_millis(200));
    let keys: Vec<_> = stack
        .keys()
        .into_iter()
        .map(|(key, _)| (key.released, key.keysym))
        .collect();
    assert_eq!(keys, [(false, MASK_KEYSYM), (true, MASK_KEYSYM)]);
}

#[test]
fn what_a_key_did_waits_for_the_newest_key_not_the_oldest() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    stack.answer_keys(false);
    running.with(|bridge| bridge.key(press(0xff51), false));
    // A second key, well into the first one's wait, and what it typed.
    std::thread::sleep(KEY_WAIT * 3 / 5);
    let sent = Instant::now();
    running.with_shown(|bridge, shown| {
        bridge.key(press(u32::from(b'q')), true);
        shown.set_masked(2, 1, 1, false);
    });
    client.wait_for("the insertion, the wait over", |heard| {
        !inserts(heard).is_empty()
    });
    // It waited its own while, not what was left of the first key's.
    assert!(
        sent.elapsed() >= KEY_WAIT * 9 / 10,
        "said {:?} after its key",
        sent.elapsed()
    );
}

#[test]
fn a_registry_that_stopped_answering_holds_what_keys_did_at_most_twice_the_wait() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    stack.answer_keys(false);
    // Typing on, a key every tenth of a second, for well past twice the
    // time a key is given up on: past it, a key that asks again is not
    // waited for either.
    let typing = Instant::now();
    while typing.elapsed() < KEY_WAIT * 41 / 10 {
        running.with(|bridge| bridge.key(press(0xff51), false));
        std::thread::sleep(Duration::from_millis(100));
    }
    // What a key does now is not held for an answer that is not coming.
    let sent = Instant::now();
    running.with_shown(|bridge, shown| {
        bridge.key(press(u32::from(b'q')), true);
        shown.set_masked(2, 1, 1, false);
    });
    client.wait_for("the insertion", |heard| !inserts(heard).is_empty());
    assert!(
        sent.elapsed() < KEY_WAIT / 2,
        "held {:?} by a registry that stopped answering",
        sent.elapsed()
    );
}

#[test]
fn a_registry_slow_to_answer_has_what_the_newest_key_did_wait_for_its_answer() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    focus_off_the_password(&running);
    // Each key answered 0.6 of the wait after the one before: a key at 0
    // is answered at 0.6, and a key at 0.5 at 1.2.
    stack.answer_keys_after(KEY_WAIT * 6 / 10);
    running.with(|bridge| bridge.key(press(0xff51), false));
    std::thread::sleep(KEY_WAIT / 2);
    let sent = Instant::now();
    running.with_shown(|bridge, shown| {
        bridge.key(press(u32::from(b'q')), false);
        shown.set_masked(2, 1, 1, false);
    });
    client.wait_for("the insertion", |heard| !inserts(heard).is_empty());
    let waited = sent.elapsed();
    // Not let go by the first key's answer, nor by the first key's wait
    // running out (at 0.5 after this one), but by its own answer (0.7).
    assert!(
        waited >= KEY_WAIT * 65 / 100,
        "said {waited:?} after its key"
    );
    assert!(
        waited < KEY_WAIT * 95 / 100,
        "said {waited:?} after its key"
    );
}

#[test]
fn one_lost_answer_does_not_stop_what_keys_did_waiting_for_good() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    focus_off_the_password(&running);
    // A key whose answer is lost, given up on.
    stack.skip_key_answers(1);
    running.with(|bridge| bridge.key(press(0xff51), false));
    std::thread::sleep(KEY_GONE + Duration::from_millis(200));
    // The next key is answered, as the registry answers again.
    running.with(|bridge| bridge.key(press(0xff53), false));
    let deadline = Instant::now() + Duration::from_secs(5);
    while stack.keys().len() < 2 {
        assert!(Instant::now() < deadline, "the keys never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(200));
    // From then on what a key does waits for its answer again.
    stack.answer_keys_after(KEY_WAIT / 2);
    let sent = Instant::now();
    running.with_shown(|bridge, shown| {
        bridge.key(press(u32::from(b'q')), false);
        shown.set_masked(2, 1, 1, false);
    });
    client.wait_for("the insertion", |heard| !inserts(heard).is_empty());
    let waited = sent.elapsed();
    assert!(waited >= KEY_WAIT * 4 / 10, "said {waited:?} after its key");
}

#[test]
fn keys_given_up_on_and_answered_late_free_their_slots_and_waits_come_back() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    // Each key answered only after it has been given up on, one after
    // another: the first at KEY_GONE and a half second.
    stack.answer_keys_after(KEY_GONE + Duration::from_millis(500));
    let typed = Instant::now();
    for _ in 0..=MAX_KEYS_OUT {
        running.with(|bridge| bridge.key(press(0xff51), false));
    }
    // Every slot taken, then every key in them given up on.
    std::thread::sleep(KEY_GONE + Duration::from_millis(200));
    running.with(|bridge| bridge.key(press(0xff51), false));
    // Once the first late answer is in (the stand-in records a call as
    // it answers it), its slot is free and the registry answers again:
    // what a key does waits for its answer.
    let deadline = typed + KEY_GONE * 3;
    while stack.keys().is_empty() {
        assert!(Instant::now() < deadline, "no late answer came");
        std::thread::sleep(Duration::from_millis(10));
    }
    // The answer goes out just after it is recorded; let it reach the app.
    std::thread::sleep(Duration::from_millis(200));
    let sent = Instant::now();
    running.with_shown(|bridge, shown| {
        bridge.key(press(u32::from(b'q')), true);
        shown.set_masked(2, 1, 1, false);
    });
    client.wait_for("the insertion", |heard| !inserts(heard).is_empty());
    let waited = sent.elapsed();
    // The rest answered at once, so the stand-in stops in time.
    stack.answer_keys(true);
    assert!(waited >= KEY_WAIT * 8 / 10, "said {waited:?} after its key");
}

#[test]
fn what_a_key_did_is_said_as_soon_as_the_registry_has_the_key() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    let sent = Instant::now();
    running.with_shown(|bridge, shown| {
        bridge.key(press(u32::from(b'q')), true);
        shown.set_masked(2, 1, 1, false);
    });
    client.wait_for("the insertion", |heard| !inserts(heard).is_empty());
    assert!(sent.elapsed() < KEY_WAIT / 2, "{:?}", sent.elapsed());
    // Its press and, with it, its release.
    assert_eq!(stack.keys().len(), 2);
    running.wait("nothing waits", |b| b.due().is_none());
}

#[test]
fn a_registry_that_never_answers_keys_gets_every_key_and_leaves_room_to_join_again() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let mut stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    stack.answer_keys(false);
    // More keys than the connection has room for answers.
    let keys = 3 * MAX_KEYS_OUT as usize;
    for _ in 0..keys {
        running.with(|bridge| bridge.key(press(0xff51), false));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while stack.keys().len() < keys {
        assert!(
            Instant::now() < deadline,
            "{} of {keys} keys came",
            stack.keys().len()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    // Still serving: a change is said once the wait is over.
    running.with_shown(|_, shown| shown.set_masked(2, 2, 2, false));
    client.wait_for("the change said anyway", |heard| !inserts(heard).is_empty());
    // And a registry that comes after it is joined: the calls that takes
    // had room.
    stack.restart_registry();
    stack.wait_embedded();
    client.clear();
    client.register();
    client.wait_for("the table told whole again", told_whole);
}

#[test]
fn keys_typed_on_and_off_at_a_registry_that_never_answers_all_reach_it_and_leave_room_to_join_again()
 {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let mut stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    stack.answer_keys(false);
    // Bursts with pauses past the time a key is given up on: the keys
    // given up on still hold their calls on the connection.
    let (rounds, each) = (5, 20);
    for round in 0..rounds {
        if round > 0 {
            std::thread::sleep(KEY_GONE + Duration::from_millis(200));
        }
        for _ in 0..each {
            running.with(|bridge| bridge.key(press(0xff51), false));
        }
    }
    let keys = rounds * each;
    let deadline = Instant::now() + Duration::from_secs(5);
    while stack.keys().len() < keys {
        assert!(
            Instant::now() < deadline,
            "{} of {keys} keys came",
            stack.keys().len()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    // A registry that comes after it is joined and asked who listens.
    stack.restart_registry();
    stack.wait_embedded();
    client.clear();
    client.register();
    client.wait_for("the table told whole again", told_whole);
}

#[test]
fn a_key_typed_while_a_password_field_has_focus_goes_masked_whatever_the_app_says() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    // Focus is on the password field (`small`); the app says no secret.
    running.wait("told", |b| b.said() == &small());
    running.with(|bridge| bridge.key(press(u32::from(b'q')), false));
    let deadline = Instant::now() + Duration::from_secs(5);
    while stack.keys().len() < 2 {
        assert!(Instant::now() < deadline, "the keys never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    let keys: Vec<_> = stack
        .keys()
        .into_iter()
        .map(|(key, _)| (key.released, key.keysym, key.keycode))
        .collect();
    assert_eq!(
        keys,
        [(false, MASK_KEYSYM, 0), (true, MASK_KEYSYM, 0)],
        "{keys:x?}"
    );
}

#[test]
fn a_key_and_what_it_typed_are_said_with_no_allocation_once_warm() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    running.wait("told", |b| b.said() == &small());
    // Warm: the buffers grow to a key's and an edit's size once.
    for n in 1..=3 {
        running.with_shown(|bridge, shown| {
            bridge.key(press(u32::from(b'q')), true);
            shown.set_masked(2, n, n, false);
        });
        client.wait_for("the key said", |heard| inserts(heard).len() >= n);
        running.wait("answered", |b| b.due().is_none());
    }
    let (_, handing) = running
        .with(|bridge| scootbg_mem::count_allocations(|| bridge.key(press(u32::from(b'q')), true)));
    assert_eq!(handing, 0, "handing a key on allocated");
    running.wait("answered", |b| b.due().is_none());
    let (_, saying) = running.with_shown(|bridge, shown| {
        shown.set_masked(2, 4, 4, false);
        bridge.tree_mut().set_masked(2, 4, 4, false);
        scootbg_mem::count_allocations(|| bridge.commit())
    });
    assert_eq!(saying, 0, "saying what a key typed allocated");
    client.wait_for("the fourth said", |heard| inserts(heard).len() == 4);
}

#[test]
fn with_no_screen_reader_listening_no_key_is_handed_on() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    running.wait("the registry's list read", |b| {
        !b.is_off() && b.due().is_none()
    });
    std::thread::sleep(Duration::from_millis(200));
    for _ in 0..4 {
        running.with(|bridge| bridge.key(press(u32::from(b'q')), false));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(stack.keys().is_empty(), "{:?}", stack.keys());
    assert!(running.with(|b| b.due().is_none()));
}
