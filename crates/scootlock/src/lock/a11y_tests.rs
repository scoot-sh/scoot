//! The lock screen as a screen reader is told it: the table from what is
//! drawn, and what is spoken once.

use std::time::Instant;

use scoot_dbus::atspi::{Politeness, Tree, role, state};
use scootui::bound_text::LOCK_MESSAGE;
use scootui::entry::{Account, FAILED, LOCKOUT_OVER, MessageKind, MessageLine};

use super::a11y::{
    APP, CAPS_LOCK, CLOCK, Drawn, FIELD, FRAME, LAYOUT, NAME, NODES, PASSWORD, STATUS, Spoken,
    build,
};
use crate::auth::policy::{Progress, UiState};
use crate::view::REST_HINT;

fn row(kind: MessageKind, text: &str) -> MessageLine {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    line.set(0, kind, text);
    line
}

fn drawn<'a>(state: UiState, line: &'a MessageLine) -> Drawn<'a> {
    Drawn {
        state,
        typing: true,
        name: "Alice Liddell",
        time: "10:42",
        date: "Monday 21 December",
        row: line,
        caps_lock: false,
        layout: None,
        chars: 0,
        caret: 0,
        selected_all: false,
    }
}

fn built(drawn: &Drawn<'_>) -> Tree {
    let mut tree = Tree::new(NODES);
    build(&mut tree, &mut String::new(), drawn);
    tree
}

fn name(tree: &Tree, id: u16) -> &str {
    tree.get(id).map_or("", |n| n.name.as_str())
}

#[test]
fn the_lock_screen_is_a_window_with_its_clock_its_owner_and_a_focused_password_field() {
    let hint = row(MessageKind::Hint, REST_HINT);
    let tree = built(&drawn(UiState::Idle, &hint));
    assert_eq!(tree.get(APP).unwrap().role, role::APPLICATION);
    assert_eq!(name(&tree, APP), "scootlock");
    assert_eq!(tree.get(FRAME).unwrap().role, role::FRAME);
    assert_eq!(name(&tree, FRAME), "Lock screen");
    assert_ne!(tree.states(FRAME) & state::ACTIVE, 0);
    assert_eq!(name(&tree, CLOCK), "10:42, Monday 21 December");
    assert_eq!(tree.get(NAME).unwrap().role, role::HEADING);
    assert_eq!(name(&tree, NAME), "Alice Liddell");
    let field = tree.get(FIELD).unwrap();
    assert_eq!(field.role, role::PASSWORD_TEXT);
    assert_eq!(field.name, PASSWORD);
    assert_eq!(field.description, REST_HINT, "the hint describes the field");
    assert_eq!(tree.focused(), Some(FIELD));
    let states = tree.states(FIELD);
    for want in [
        state::FOCUSABLE,
        state::EDITABLE,
        state::SENSITIVE,
        state::SINGLE_LINE,
    ] {
        assert_ne!(states & want, 0, "{want:#x}");
    }
    // A hint is the field's description, not a status line; the warnings
    // that are not on screen are not in the tree.
    for hidden in [STATUS, CAPS_LOCK, LAYOUT] {
        assert!(!tree.is_shown(hidden), "{hidden}");
    }
    assert!(
        (0..NODES as u16).all(|id| tree.get(id).is_none_or(|n| n.role != role::PUSH_BUTTON)),
        "the lock screen has no buttons"
    );
}

#[test]
fn the_field_is_busy_while_checking_never_invalid_after_a_failure_and_read_only_when_keys_cannot_reach_it()
 {
    let empty = MessageLine::new(LOCK_MESSAGE);
    let checking = built(&drawn(
        UiState::Checking {
            progress: Progress::Quiet,
        },
        &empty,
    ));
    assert_ne!(checking.states(FIELD) & state::BUSY, 0);
    assert_eq!(checking.states(FIELD) & state::INVALID_ENTRY, 0);
    let failed_row = row(MessageKind::Error, FAILED);
    let failed = built(&drawn(UiState::Failed { failures: 1 }, &failed_row));
    assert_eq!(failed.states(FIELD) & state::INVALID_ENTRY, 0);
    assert_eq!(failed.states(FIELD) & state::BUSY, 0);
    assert!(failed.is_shown(STATUS));
    assert_eq!(failed.get(STATUS).unwrap().role, role::STATUS_BAR);
    assert_eq!(name(&failed, STATUS), FAILED);
    assert_eq!(failed.get(FIELD).unwrap().description, "");
    let mut no_keys = drawn(UiState::Disabled, &empty);
    no_keys.typing = false;
    let tree = built(&no_keys);
    assert_eq!(tree.states(FIELD) & state::EDITABLE, 0);
    assert_eq!(tree.focused(), Some(FIELD), "focus stays on the field");
}

#[test]
fn caps_lock_and_a_second_layout_are_labels_while_shown() {
    let empty = MessageLine::new(LOCK_MESSAGE);
    let mut shown = drawn(UiState::Typing, &empty);
    shown.caps_lock = true;
    shown.layout = Some("German");
    let tree = built(&shown);
    assert!(tree.is_shown(CAPS_LOCK));
    assert_eq!(name(&tree, CAPS_LOCK), "Caps Lock is on");
    assert!(tree.is_shown(LAYOUT));
    assert_eq!(name(&tree, LAYOUT), "Keyboard layout German");
}

#[test]
fn no_typed_character_can_reach_the_table() {
    // The table is built from what is drawn, and nothing drawn carries the
    // field's bytes: the field's name and description are fixed text or
    // the row's hint, whatever was typed.
    let hint = row(MessageKind::Hint, REST_HINT);
    let tree = built(&drawn(UiState::Typing, &hint));
    assert_eq!(name(&tree, FIELD), PASSWORD);
    assert!(
        (0..NODES as u16)
            .filter_map(|id| tree.get(id))
            .all(|n| !n.name.contains('•') && !n.name.contains('*'))
    );
}

/// What `Spoken::update` said for each step.
fn spoken(steps: &[(&MessageLine, bool)]) -> Vec<(u16, String, Politeness)> {
    let mut spoken = Spoken::default();
    let mut said = Vec::new();
    for (line, caps) in steps {
        spoken.update(line, *caps, &mut |from, text, politeness| {
            said.push((from, text.to_owned(), politeness));
        });
    }
    said
}

#[test]
fn a_new_line_is_spoken_once_from_the_row_urgent_lines_first() {
    let failed = row(MessageKind::Error, FAILED);
    let info = row(MessageKind::Info, "Touch your security key");
    let said = spoken(&[(&failed, false), (&failed, false), (&info, false)]);
    assert_eq!(
        said,
        [
            (STATUS, FAILED.to_owned(), Politeness::Assertive),
            (
                STATUS,
                "Touch your security key".to_owned(),
                Politeness::Polite
            ),
        ]
    );
}

#[test]
fn a_hint_is_never_spoken_and_the_same_line_after_a_gap_is_spoken_again() {
    let hint = row(MessageKind::Hint, REST_HINT);
    let failed = row(MessageKind::Error, FAILED);
    let empty = MessageLine::new(LOCK_MESSAGE);
    let said = spoken(&[
        (&hint, false),
        (&failed, false),
        (&empty, false),
        (&failed, false),
    ]);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.iter().all(|(_, text, _)| text == FAILED));
}

#[test]
fn a_lockout_is_spoken_once_as_it_starts_and_its_end_is_spoken() {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    let mut spoken_ = Spoken::default();
    let mut said = Vec::new();
    // A countdown's text changes each second: said only as it starts.
    for (at, left) in [(0, 4000), (1000, 3000), (2000, 2000), (3000, 1000)] {
        line.set_lockout(at, left, Account::Known, None);
        spoken_.update(&line, false, &mut |from, text, politeness| {
            said.push((from, text.to_owned(), politeness));
        });
    }
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].2, Politeness::Assertive);
    line.set(5000, MessageKind::Info, LOCKOUT_OVER);
    spoken_.update(&line, false, &mut |from, text, politeness| {
        said.push((from, text.to_owned(), politeness));
    });
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[1].1, LOCKOUT_OVER);
}

#[test]
fn caps_lock_is_spoken_as_it_turns_on_only() {
    let empty = MessageLine::new(LOCK_MESSAGE);
    let said = spoken(&[
        (&empty, false),
        (&empty, true),
        (&empty, true),
        (&empty, false),
        (&empty, true),
    ]);
    assert_eq!(
        said,
        [
            (CAPS_LOCK, "Caps Lock is on".to_owned(), Politeness::Polite),
            (CAPS_LOCK, "Caps Lock is on".to_owned(), Politeness::Polite),
        ]
    );
}

#[test]
fn a_turn_with_no_screen_reader_costs_no_allocation_and_builds_nothing() {
    let hint = row(MessageKind::Hint, REST_HINT);
    let mut a11y = super::a11y::A11y::new(scoot_dbus::atspi::Bridge::new(
        "screen reader",
        NODES,
        None,
        "scootlock",
        "0",
        "C",
    ));
    let shown = drawn(UiState::Idle, &hint);
    let ((), count) = scootbg_mem::count_allocations(|| {
        for _ in 0..100 {
            a11y.turn(&shown);
        }
    });
    assert_eq!(count, 0);
    assert!(
        a11y.bridge
            .tree_mut()
            .get(FIELD)
            .is_none_or(|n| n.name.is_empty())
    );
}

#[test]
fn a_built_table_rebuilt_from_the_same_screen_allocates_nothing() {
    let hint = row(MessageKind::Hint, REST_HINT);
    let mut shown = drawn(UiState::Typing, &hint);
    shown.caps_lock = true;
    shown.layout = Some("English (US)");
    let mut tree = Tree::new(NODES);
    let mut scratch = String::new();
    build(&mut tree, &mut scratch, &shown);
    let started = Instant::now();
    let ((), count) = scootbg_mem::count_allocations(|| {
        for _ in 0..1000 {
            build(&mut tree, &mut scratch, &shown);
        }
    });
    assert_eq!(count, 0);
    // Not a benchmark gate: printed for the PR's numbers.
    eprintln!("1000 builds: {:?}", started.elapsed());
}
