//! The one timer's deadline: armed only while a visible card owes an
//! expiry or a relabel, disarmed otherwise.

use std::path::Path;
use std::time::{Duration, Instant};

use super::{Marked, Marks, SourceKey, next_wake, request_for, wanted_source};
use crate::bus::notify::Incoming;
use crate::bus::server::Server;
use crate::config::{Config, TimeStyle};
use crate::model::store::{Arrival, IdFile, Notification, Store};
use crate::popup::relabel_wait;
use crate::view::layout;

fn text() -> scootui::text::Text {
    crate::view::render::tests::make_text()
}

fn card(id: u32, created_ms: u64) -> Notification {
    let mut note = crate::view::render::tests::note(id, "Build finished", "ok");
    note.created_ms = created_ms;
    note
}

#[test]
fn a_center_focus_wins_over_a_hovered_card() {
    assert_eq!(wanted_source(None, None), None);
    assert_eq!(wanted_source(Some(3), None), Some(SourceKey::Entry(3)));
    assert_eq!(wanted_source(None, Some(9)), Some(SourceKey::Card(9)));
    assert_eq!(
        wanted_source(Some(3), Some(9)),
        Some(SourceKey::Entry(3)),
        "the keyboard's row is the one being read"
    );
}

fn incoming(sender: &str, app: &str) -> Incoming {
    Incoming {
        app_name: app.to_owned(),
        replaces_id: 0,
        app_icon: String::new(),
        summary: "s".to_owned(),
        body: "b".to_owned(),
        actions: Vec::new(),
        hints: Default::default(),
        expire_timeout: -1,
        sender: sender.to_owned(),
    }
}

#[test]
fn a_mark_clears_once_when_its_card_goes() {
    let mut store = Store::new(Config::default(), IdFile::open(None));
    let (arrival, _) = store.notify(incoming(":1.1", "foot"), Instant::now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("a fresh card shows");
    };
    let mut marks = Marks {
        marked: Some(Marked {
            source: SourceKey::Card(id),
            window: Some(7),
            hue: Some(280),
        }),
        ..Marks::default()
    };
    assert!(!marks.clear_gone(&store), "a live card keeps its mark");
    store.dismiss(id);
    assert!(marks.clear_gone(&store), "a gone card clears once");
    assert_eq!(marks.marked.as_ref().and_then(|marked| marked.window), None);
    assert!(!marks.clear_gone(&store), "a cleared mark stays quiet");
}

#[test]
fn a_request_copies_the_source_before_the_worker_runs() {
    let mut server = Server::new(Config::default(), IdFile::open(None));
    server.set_scoot_socket(std::path::PathBuf::from("/nonexistent-scoot.sock"));
    let (arrival, _) = server
        .store_mut()
        .notify(incoming(":1.1", "Firefox"), Instant::now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("a fresh card shows");
    };
    let request = request_for(&server, SourceKey::Card(id), 7).expect("a request");
    assert_eq!(request.seq, 7);
    assert_eq!(request.names, [String::new(), String::from("Firefox")]);
    assert_eq!(request.hue, Some(scootui::app_color::app_hue("Firefox")));
    assert_eq!(
        request.socket.as_deref(),
        Some(Path::new("/nonexistent-scoot.sock"))
    );
    assert!(
        request_for(&server, SourceKey::Card(id + 1), 8).is_none(),
        "a card that is gone needs no request"
    );
}

/// The relabel a stack owes, as the daemon reads it: none without a live
/// surface, none for a stack with nothing on it or only absolute times,
/// one at the label's boundary while a relative card shows.
#[test]
fn the_timer_is_armed_only_while_a_visible_card_owes_a_relabel_or_an_expiry() {
    let text = text();
    let now_ms = 30_000;
    let shown = card(1, 10_000);
    let relative = layout::layout(&[&shown], &Config::default(), &text, 13.0, now_ms);
    // A card showing "now" owes its turn to "1m" at 70 s: 40 s from now,
    // plus the slack.
    let wait = relabel_wait(true, relative.relabel_ms, now_ms).expect("a relabel is owed");
    assert!(
        wait > Duration::from_secs(39) && wait <= Duration::from_millis(40_100),
        "{wait:?}"
    );
    // No surface (the last card left, the compositor hid it): nothing.
    assert_eq!(relabel_wait(false, relative.relabel_ms, now_ms), None);
    let empty = layout::layout(&[], &Config::default(), &text, 13.0, now_ms);
    assert_eq!(relabel_wait(true, empty.relabel_ms, now_ms), None);
    // Absolute times never change on their own.
    let absolute = Config {
        time_style: TimeStyle::Absolute,
        ..Config::default()
    };
    let fixed = layout::layout(&[&shown], &absolute, &text, 13.0, now_ms);
    assert_eq!(relabel_wait(true, fixed.relabel_ms, now_ms), None);
    // A card older than an hour shows the clock time: nothing owed.
    let old = card(2, 0);
    let late = layout::layout(&[&old], &Config::default(), &text, 13.0, 3_700_000);
    assert_eq!(relabel_wait(true, late.relabel_ms, 3_700_000), None);
    // A boundary already past waits the floor, never zero (no spin).
    let past = relabel_wait(true, Some(1_000), now_ms).unwrap();
    assert_eq!(past, Duration::from_millis(250));
    let soon = Instant::now() + Duration::from_secs(1);
    let later = soon + Duration::from_secs(5);
    assert_eq!(next_wake(None, None), None);
    assert_eq!(next_wake(Some(later), None), Some(later));
    assert_eq!(next_wake(None, Some(soon)), Some(soon));
    assert_eq!(next_wake(Some(later), Some(soon)), Some(soon));
}
