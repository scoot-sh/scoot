//! The keyboard: moving, tabbing, wrapping, activating, clearing, and the
//! focus surviving the rows changing under it.

use super::{Command, Key, Nav, Target};

fn rows() -> Vec<Vec<Target>> {
    vec![
        vec![Target::ClearAll, Target::Dnd],
        vec![Target::Group("a".into()), Target::GroupClear("a".into())],
        vec![Target::Entry(1), Target::Action(1, "reply".into())],
        vec![Target::Entry(2)],
        vec![Target::Group("b".into()), Target::GroupClear("b".into())],
        vec![Target::Entry(3)],
    ]
}

#[test]
fn nothing_is_focused_until_a_key_and_down_starts_under_the_title() {
    let rows = rows();
    let mut nav = Nav::default();
    assert_eq!(nav.focus(), None);
    assert_eq!(
        nav.key(Key::Activate, &rows),
        None,
        "nothing to activate yet"
    );
    assert_eq!(nav.key(Key::Down, &rows), Some(Command::Moved));
    assert_eq!(nav.focus(), Some(&Target::Group("a".into())));
    let mut up = Nav::default();
    up.key(Key::Up, &rows);
    assert_eq!(
        up.focus(),
        Some(&Target::Entry(3)),
        "Up starts at the bottom"
    );
}

#[test]
fn arrows_move_rows_and_within_them() {
    let rows = rows();
    let mut nav = Nav::default();
    nav.key(Key::Down, &rows);
    nav.key(Key::Down, &rows);
    assert_eq!(nav.focus(), Some(&Target::Entry(1)));
    assert_eq!(nav.key(Key::Right, &rows), Some(Command::Moved));
    assert_eq!(nav.focus(), Some(&Target::Action(1, "reply".into())));
    assert_eq!(nav.key(Key::Right, &rows), None, "the row's end");
    nav.key(Key::Left, &rows);
    assert_eq!(nav.focus(), Some(&Target::Entry(1)));
    nav.key(Key::Up, &rows);
    nav.key(Key::Up, &rows);
    assert_eq!(
        nav.focus(),
        Some(&Target::ClearAll),
        "the title row is reachable"
    );
    assert_eq!(nav.key(Key::Up, &rows), None, "the top");
    nav.key(Key::End, &rows);
    assert_eq!(nav.focus(), Some(&Target::Entry(3)));
    assert_eq!(nav.key(Key::Down, &rows), None, "the bottom");
    nav.key(Key::Home, &rows);
    assert_eq!(nav.focus(), Some(&Target::ClearAll));
    nav.key(Key::PageDown, &rows);
    assert_eq!(nav.focus(), Some(&Target::Entry(3)), "five rows down");
    nav.key(Key::PageUp, &rows);
    assert_eq!(nav.focus(), Some(&Target::ClearAll));
}

#[test]
fn tab_walks_every_target_and_wraps() {
    let rows = rows();
    let total: usize = rows.iter().map(Vec::len).sum();
    let mut nav = Nav::default();
    nav.key(Key::Home, &rows);
    let start = nav.focus().cloned();
    for _ in 0..total {
        assert_eq!(nav.key(Key::Tab, &rows), Some(Command::Moved));
    }
    assert_eq!(nav.focus().cloned(), start, "a full lap comes back");
    nav.key(Key::BackTab, &rows);
    assert_eq!(
        nav.focus(),
        Some(&Target::Entry(3)),
        "back from the first wraps to the last"
    );
}

#[test]
fn enter_activates_delete_clears_and_escape_closes() {
    let rows = rows();
    let mut nav = Nav::default();
    nav.set(&Target::Action(1, "reply".into()), &rows);
    assert_eq!(
        nav.key(Key::Activate, &rows),
        Some(Command::Activate(Target::Action(1, "reply".into())))
    );
    assert_eq!(
        nav.key(Key::Clear, &rows),
        Some(Command::Clear(Target::Entry(1)))
    );
    nav.set(&Target::GroupClear("b".into()), &rows);
    assert_eq!(
        nav.key(Key::Clear, &rows),
        Some(Command::Clear(Target::Group("b".into())))
    );
    nav.set(&Target::Dnd, &rows);
    assert_eq!(
        nav.key(Key::Clear, &rows),
        None,
        "the title row clears nothing"
    );
    assert_eq!(nav.key(Key::Escape, &rows), Some(Command::Close));
    assert_eq!(Nav::default().key(Key::Escape, &[]), Some(Command::Close));
}

#[test]
fn the_focus_follows_its_target_and_falls_back_when_it_goes() {
    let mut rows = rows();
    let mut nav = Nav::default();
    nav.set(&Target::Entry(2), &rows);
    // A row above it goes: the target moved, the focus follows.
    rows.remove(1);
    nav.retain(&rows);
    assert_eq!(nav.focus(), Some(&Target::Entry(2)));
    // The target itself goes: the row that took its place.
    let at = rows
        .iter()
        .position(|row| row.contains(&Target::Entry(2)))
        .unwrap();
    rows.remove(at);
    nav.retain(&rows);
    assert_eq!(nav.focus(), rows[at].first());
    nav.retain(&[]);
    assert_eq!(nav.focus(), None);
    assert_eq!(nav.key(Key::Down, &[]), None);
    assert_eq!(nav.key(Key::Tab, &[vec![]]), None);
}

#[test]
fn an_entry_target_names_its_history_key() {
    assert_eq!(Target::Entry(7).entry_key(), Some(7));
    assert_eq!(Target::Action(7, "reply".into()).entry_key(), Some(7));
    assert_eq!(Target::Dismiss(7).entry_key(), Some(7));
    assert_eq!(Target::ClearAll.entry_key(), None);
    assert_eq!(Target::Dnd.entry_key(), None);
    assert_eq!(Target::Group("a".into()).entry_key(), None);
    assert_eq!(Target::GroupClear("a".into()).entry_key(), None);
}

#[test]
fn evdev_codes_map_to_keys() {
    assert_eq!(Key::from_evdev(108, false), Some(Key::Down));
    assert_eq!(Key::from_evdev(103, false), Some(Key::Up));
    assert_eq!(Key::from_evdev(15, false), Some(Key::Tab));
    assert_eq!(Key::from_evdev(15, true), Some(Key::BackTab));
    assert_eq!(Key::from_evdev(28, false), Some(Key::Activate));
    assert_eq!(Key::from_evdev(96, false), Some(Key::Activate));
    assert_eq!(Key::from_evdev(57, false), Some(Key::Activate));
    assert_eq!(Key::from_evdev(111, false), Some(Key::Clear));
    assert_eq!(Key::from_evdev(14, false), Some(Key::Clear));
    assert_eq!(Key::from_evdev(1, false), Some(Key::Escape));
    assert_eq!(Key::from_evdev(30, false), None, "a letter is no key here");
    assert_eq!(Key::from_evdev(u32::MAX, true), None);
}
