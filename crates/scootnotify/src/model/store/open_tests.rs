//! Open history entries: a card DND or a rule held keeps its id, sender
//! and actions until it closes (invoked, cleared, evicted, closed by the
//! client), and every one of those ends in exactly one close.

use std::time::Instant;

use crate::bus::hints::Hints;
use crate::bus::notify::{Action, Incoming};
use crate::config::Config;
use crate::model::dnd::Dnd;

use super::{Arrival, CloseReason, EntryError, IdFile, Store};

fn incoming(sender: &str, app: &str, summary: &str, actions: &[(&str, &str)]) -> Incoming {
    Incoming {
        app_name: app.to_owned(),
        replaces_id: 0,
        app_icon: String::new(),
        summary: summary.to_owned(),
        body: "b".to_owned(),
        actions: actions
            .iter()
            .map(|(key, label)| Action {
                key: (*key).to_owned(),
                label: (*label).to_owned(),
            })
            .collect(),
        hints: Hints::default(),
        expire_timeout: -1,
        sender: sender.to_owned(),
    }
}

fn quiet_store(history_max: u32) -> Store {
    let mut store = Store::new(
        Config {
            history_max,
            ..Config::default()
        },
        IdFile::open(None),
    );
    store.set_dnd(Dnd::On);
    store
}

/// A held card: its id, and its entry's key.
fn held(store: &mut Store, sender: &str, app: &str, actions: &[(&str, &str)]) -> (u32, u64) {
    let (arrival, _) = store.notify(incoming(sender, app, "s", actions), Instant::now(), 1_000);
    let Arrival::Held { id } = arrival else {
        panic!("DND holds a normal card: {arrival:?}");
    };
    let key = store.history().open(id).expect("an open entry").key;
    (id, key)
}

#[test]
fn a_held_card_is_open_with_its_id_sender_and_actions() {
    let mut store = quiet_store(64);
    let (id, key) = held(
        &mut store,
        ":1.1",
        "Chat",
        &[("reply", "Reply"), ("default", "Open")],
    );
    let entry = store.history().get(key).expect("kept");
    assert!(entry.open);
    assert_eq!(entry.id, id);
    assert_eq!(entry.sender, ":1.1");
    assert_eq!(entry.actions.len(), 2);
    assert!(!entry.seen);
}

#[test]
fn invoking_an_open_entry_closes_it_with_reason_2_unless_resident() {
    let mut store = quiet_store(64);
    let (id, key) = held(&mut store, ":1.1", "Chat", &[("reply", "Reply")]);
    let invocation = store.invoke_entry(key, "reply").expect("invokes");
    assert_eq!(invocation.id, id);
    assert_eq!(invocation.action, "reply");
    assert_eq!(
        invocation
            .closed
            .map(|closure| (closure.id, closure.reason)),
        Some((id, CloseReason::Dismissed))
    );
    let entry = store.history().get(key).expect("the entry stays");
    assert!(!entry.open && entry.actions.is_empty() && entry.seen);
    // A second invoke finds it closed: nothing more reaches the app.
    assert_eq!(store.invoke_entry(key, "reply"), Err(EntryError::Closed));

    let mut resident = incoming(":1.1", "Chat", "s", &[("reply", "Reply")]);
    resident.hints.resident = true;
    let (Arrival::Held { id }, _) = store.notify(resident, Instant::now(), 0) else {
        panic!("held");
    };
    let key = store.history().open(id).unwrap().key;
    assert_eq!(store.invoke_entry(key, "reply").unwrap().closed, None);
    assert!(
        store.history().get(key).unwrap().open,
        "a resident entry stays open"
    );
}

#[test]
fn unknown_keys_and_actions_invoke_nothing() {
    let mut store = quiet_store(64);
    let (_, key) = held(&mut store, ":1.1", "Chat", &[("reply", "Reply")]);
    assert_eq!(
        store.invoke_entry(key + 99, "reply"),
        Err(EntryError::Unknown)
    );
    assert_eq!(store.invoke_entry(key, "bogus"), Err(EntryError::NoAction));
    assert!(
        store.history().get(key).unwrap().open,
        "a refusal changes nothing"
    );
}

#[test]
fn clearing_closes_open_entries_and_drops_closed_ones_quietly() {
    let mut store = quiet_store(64);
    let (a, a_key) = held(&mut store, ":1.1", "Chat", &[]);
    let (b, _) = held(&mut store, ":1.1", "Chat", &[]);
    let (c, _) = held(&mut store, ":1.2", "Mail", &[]);
    assert_eq!(
        store.clear_entry(a_key).flatten().map(|closure| closure.id),
        Some(a)
    );
    assert_eq!(store.clear_entry(a_key), None, "already gone");
    let mut closed = Vec::new();
    assert_eq!(store.clear_app("Chat", &mut closed), 1);
    assert_eq!(
        closed.iter().map(|closure| closure.id).collect::<Vec<_>>(),
        vec![b]
    );
    assert!(
        closed
            .iter()
            .all(|closure| closure.reason == CloseReason::Dismissed)
    );
    closed.clear();
    assert_eq!(store.clear_history(&mut closed), 1);
    assert_eq!(
        closed.iter().map(|closure| closure.id).collect::<Vec<_>>(),
        vec![c]
    );
    assert!(store.history().is_empty());
    // A closed card's entry goes without a signal.
    store.set_dnd(Dnd::Off);
    let (Arrival::Shown { id, .. }, _) =
        store.notify(incoming(":1.1", "a", "s", &[]), Instant::now(), 0)
    else {
        panic!("shows");
    };
    store.dismiss(id);
    let key = store.history().newest().unwrap().key;
    assert_eq!(store.clear_entry(key), Some(None));
}

#[test]
fn an_open_entry_evicted_from_a_full_ring_owes_reason_4() {
    let mut store = quiet_store(2);
    let (first, _) = held(&mut store, ":1.1", "a", &[]);
    held(&mut store, ":1.1", "a", &[]);
    assert!(store.take_history_closures().is_empty());
    held(&mut store, ":1.1", "a", &[]);
    let owed = store.take_history_closures();
    assert_eq!(
        owed.iter()
            .map(|closure| (closure.id, closure.reason))
            .collect::<Vec<_>>(),
        vec![(first, CloseReason::Evicted)]
    );
    assert!(store.take_history_closures().is_empty(), "drained once");
    // A reload's smaller cap evicts the same way.
    store.set_config(Config {
        history_max: 1,
        ..Config::default()
    });
    assert_eq!(store.take_history_closures().len(), 1);
    assert_eq!(store.history().len(), 1);
}

#[test]
fn the_client_may_close_its_own_held_card_and_a_stranger_may_not() {
    let mut store = quiet_store(64);
    let (id, key) = held(&mut store, ":1.1", "Chat", &[("reply", "Reply")]);
    assert_eq!(
        store.close(id, ":9.9", "Other"),
        None,
        "a stranger's close is unknown"
    );
    let closure = store.close(id, ":1.1", "Chat").expect("its own");
    assert_eq!((closure.id, closure.reason), (id, CloseReason::Closed));
    assert!(!store.history().get(key).unwrap().open, "kept, closed");
    assert_eq!(store.close(id, ":1.1", "Chat"), None, "closed once");
    // The same app from a new connection may close it too, as for live cards.
    let (id, _) = held(&mut store, ":1.1", "Chat", &[]);
    assert!(store.close(id, ":1.7", "Chat").is_some());
}

#[test]
fn a_replace_of_a_held_card_keeps_its_id_in_place_or_shows_it() {
    let mut store = quiet_store(64);
    let (id, key) = held(&mut store, ":1.1", "Vol", &[]);
    let mut update = incoming(":1.1", "Vol", "louder", &[("mute", "Mute")]);
    update.replaces_id = id;
    let (arrival, _) = store.notify(update, Instant::now(), 2_000);
    assert_eq!(arrival, Arrival::Held { id });
    assert_eq!(store.history().len(), 1, "replaced in place, not added");
    let entry = store.history().get(key).expect("the same entry");
    assert_eq!((entry.summary.as_str(), entry.actions.len()), ("louder", 1));
    // DND off: the next replace shows it, under the same id, live.
    store.set_dnd(Dnd::Off);
    let mut update = incoming(":1.1", "Vol", "loudest", &[]);
    update.replaces_id = id;
    let (arrival, _) = store.notify(update, Instant::now(), 3_000);
    assert_eq!(
        arrival,
        Arrival::Shown {
            id,
            replaced: false
        }
    );
    assert!(store.history().is_empty(), "it left history to be live");
    assert_eq!(store.get(id).unwrap().summary, "loudest");
}

#[test]
fn restoring_an_open_entry_shows_it_as_itself() {
    let mut store = quiet_store(64);
    let (id, key) = held(&mut store, ":1.1", "Chat", &[("reply", "Reply")]);
    let (restored, evicted) = store
        .restore(Some(key), Instant::now(), 5_000)
        .expect("restores");
    assert_eq!((restored, evicted), (id, None));
    let live = store.get(id).expect("live again");
    assert_eq!(live.sender, ":1.1");
    assert_eq!(live.actions.len(), 1, "its buttons reach the app");
    assert!(store.history().get(key).is_none());
    // A closed entry comes back under a new id and stays.
    store.dismiss(id);
    let key = store.history().newest().unwrap().key;
    let (fresh, _) = store.restore(Some(key), Instant::now(), 6_000).unwrap();
    assert_ne!(fresh, id);
    assert!(store.get(fresh).unwrap().actions.is_empty());
    assert!(store.history().get(key).unwrap().seen);
    assert!(store.restore(Some(key + 99), Instant::now(), 0).is_none());
}

#[test]
fn a_card_past_the_rate_limit_is_kept_closed() {
    let mut store = Store::new(
        Config {
            rate_burst: 1,
            rate_per_sec: 1,
            ..Config::default()
        },
        IdFile::open(None),
    );
    let now = Instant::now();
    store.notify(incoming(":1.1", "Flood", "s", &[("a", "A")]), now, 0);
    let (arrival, _) = store.notify(incoming(":1.1", "Flood", "s", &[("a", "A")]), now, 0);
    let Arrival::Suppressed { id } = arrival else {
        panic!("past the bucket: {arrival:?}");
    };
    let entry = store.history().newest().expect("kept");
    assert_eq!(entry.id, id);
    assert!(!entry.open && entry.actions.is_empty());
}

#[test]
fn an_open_entrys_id_is_never_issued_again() {
    let mut store = quiet_store(64);
    let (id, _) = held(&mut store, ":1.1", "Chat", &[]);
    assert!(store.history().holds_open(id));
    store.set_dnd(Dnd::Off);
    for _ in 0..8 {
        let (arrival, _) = store.notify(incoming(":1.1", "a", "s", &[]), Instant::now(), 0);
        let Arrival::Shown { id: fresh, .. } = arrival else {
            panic!("shows");
        };
        assert_ne!(fresh, id);
    }
}

#[test]
fn showing_the_center_marks_everything_seen() {
    let mut store = quiet_store(64);
    held(&mut store, ":1.1", "a", &[]);
    held(&mut store, ":1.1", "b", &[]);
    assert_eq!(store.unread(), 2);
    let before = store.history().revision();
    assert!(store.mark_all_seen());
    assert_eq!(store.unread(), 0);
    assert_ne!(store.history().revision(), before);
    let after = store.history().revision();
    assert!(!store.mark_all_seen(), "nothing left to mark");
    assert_eq!(store.history().revision(), after, "no change, no revision");
}
