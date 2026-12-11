//! The store's contract: ids, replace, close, expiry, caps and rate
//! limits — every conformance row the server half owns.

use std::time::{Duration, Instant};

use crate::bus::hints::{Hints, Urgency};
use crate::bus::notify::Incoming;
use crate::config::Config;

use super::{Arrival, CloseReason, Icon, IdFile, Store, classify_icon};

fn now() -> Instant {
    Instant::now()
}

fn incoming(sender: &str, app: &str) -> Incoming {
    Incoming {
        app_name: app.to_owned(),
        replaces_id: 0,
        app_icon: String::new(),
        summary: "s".to_owned(),
        body: "b".to_owned(),
        actions: Vec::new(),
        hints: Hints::default(),
        expire_timeout: -1,
        sender: sender.to_owned(),
    }
}

fn urgent(sender: &str, app: &str, urgency: Urgency) -> Incoming {
    let mut in_ = incoming(sender, app);
    in_.hints.urgency = urgency;
    in_
}

fn store() -> Store {
    Store::new(Config::default(), IdFile::open(None))
}

fn shown(store: &mut Store, sender: &str, app: &str) -> u32 {
    let start = now();
    let (arrival, _) = store.notify(incoming(sender, app), start, 0);
    let Arrival::Shown { id, replaced } = arrival else {
        panic!("a fresh card shows");
    };
    assert!(!replaced);
    store.presented(id, start, 0);
    id
}

#[test]
fn ids_start_at_one_and_never_reuse_zero_or_live() {
    let mut store = store();
    let first = shown(&mut store, ":1.1", "a");
    assert_eq!(first, 1);
    let second = shown(&mut store, ":1.1", "a");
    assert_eq!(second, 2);
    // Closing frees the number, but the counter never goes back: the
    // next id is fresh, never the freed one.
    store.close(second, ":1.1", "a").unwrap();
    let third = shown(&mut store, ":1.1", "a");
    assert_eq!(third, 3);
}

#[test]
fn replace_swaps_in_place_for_the_same_sender() {
    let mut store = store();
    let id = shown(&mut store, ":1.1", "Mail");
    let mut update = incoming(":1.1", "Mail");
    update.replaces_id = id;
    update.summary = "new".to_owned();
    let (arrival, evicted) = store.notify(update, now(), 0);
    assert_eq!(arrival, Arrival::Shown { id, replaced: true });
    assert_eq!(evicted, None);
    assert_eq!(store.get(id).unwrap().summary, "new");
    assert_eq!(store.live_ids(), vec![id]);
}

#[test]
fn replace_works_for_the_same_app_from_a_new_connection() {
    let mut store = store();
    // `notify-send -r` reconnects every time: a new unique name, the
    // same app name.
    let id = shown(&mut store, ":1.1", "Volume");
    let mut update = incoming(":1.9", "Volume");
    update.replaces_id = id;
    let (arrival, _) = store.notify(update, now(), 0);
    assert_eq!(arrival, Arrival::Shown { id, replaced: true });
}

#[test]
fn a_strangers_replaces_id_is_a_fresh_card() {
    let mut store = store();
    let id = shown(&mut store, ":1.1", "Mail");
    let mut stranger = incoming(":1.2", "Evil");
    stranger.replaces_id = id;
    let (arrival, _) = store.notify(stranger, now(), 0);
    let Arrival::Shown {
        id: fresh,
        replaced,
    } = arrival
    else {
        panic!("a stranger gets a card");
    };
    assert!(!replaced && fresh != id);
}

#[test]
fn an_unknown_replaces_id_is_a_fresh_card() {
    let mut store = store();
    let mut in_ = incoming(":1.1", "a");
    in_.replaces_id = 999;
    let (arrival, _) = store.notify(in_, now(), 0);
    assert!(matches!(
        arrival,
        Arrival::Shown {
            replaced: false,
            ..
        }
    ));
}

#[test]
fn close_needs_the_sender_or_the_app() {
    let mut store = store();
    let id = shown(&mut store, ":1.1", "Mail");
    assert!(store.close(id, ":1.2", "Evil").is_none());
    assert!(store.get(id).is_some());
    // The same app from a new connection closes.
    let closure = store.close(id, ":1.9", "Mail").unwrap();
    assert_eq!(closure.reason, CloseReason::Closed);
    assert_eq!(closure.reason.code(), 3);
    assert!(store.get(id).is_none());
    assert!(store.close(id, ":1.1", "Mail").is_none());
}

#[test]
fn close_of_an_unknown_id_is_unknown() {
    let mut store = store();
    assert!(store.close(4242, ":1.1", "a").is_none());
}

#[test]
fn expiry_fires_from_presentation_with_reason_1() {
    let mut store = store();
    let start = now();
    // Presented at once: due 10 s on (normal default).
    let (arrival, _) = store.notify(incoming(":1.1", "a"), start, 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    // Not presented: the clock never starts, however long passes.
    assert!(store.expired(start + Duration::from_secs(3600)).is_empty());
    store.presented(id, start, 0);
    assert!(
        store
            .expired(start + Duration::from_millis(9999))
            .is_empty()
    );
    let fired = store.expired(start + Duration::from_millis(10_000));
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].reason, CloseReason::Expired);
    assert_eq!(fired[0].reason.code(), 1);
    assert!(store.get(id).is_none());
}

/// An expired card is put away in the center, not read: it stays counted
/// until the center shows it, so the bell's badge does not drop while the
/// card is on its way to it. A dismissal or an app's close is the seen
/// rule as before.
#[test]
fn an_expired_card_stays_unread_until_the_center_shows_it() {
    let mut store = store();
    let start = now();
    let id = shown(&mut store, ":1.1", "a");
    assert_eq!(store.feed_count(), 1);
    assert_eq!(
        store.expired(start + Duration::from_millis(20_000)).len(),
        1
    );
    assert_eq!(store.unread(), 1, "put away, not read");
    assert_eq!(
        store.feed_count(),
        1,
        "the badge holds it across the flight"
    );
    let entry = store
        .history()
        .iter()
        .find(|entry| entry.id == id)
        .expect("history keeps it");
    assert!(!entry.seen);
    assert!(store.mark_all_seen(), "opening the center marks it");
    assert_eq!(store.feed_count(), 0);
}

#[test]
fn a_landing_receipt_names_the_expired_cards_app_hue() {
    let mut store = store();
    let start = now();
    let mut from_firefox = incoming(":1.1", "Firefox");
    from_firefox.hints.desktop_entry = "org.mozilla.firefox".to_owned();
    let (arrival, _) = store.notify(from_firefox, start, 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("a fresh card shows");
    };
    store.presented(id, start, 0);
    assert_eq!(store.receipt(id), None, "a live card has not landed");
    store.expired(start + Duration::from_millis(20_000));
    // Keyed as every surface keys an app: the desktop entry, else the name.
    assert_eq!(
        store.receipt(id),
        Some(scoot_look::app_color::app_hue("org.mozilla.firefox"))
    );
    assert_eq!(store.receipt(id.wrapping_add(1)), None, "no such entry");
    // Seen by the open center before the flight ends: there is no receipt
    // left to flash.
    store.mark_all_seen();
    assert_eq!(store.receipt(id), None);
}

#[test]
fn a_dismissal_or_an_apps_close_is_seen_and_earns_no_receipt() {
    let mut store = store();
    let start = now();
    let dismissed = shown(&mut store, ":1.1", "a");
    store.dismiss(dismissed).unwrap();
    let closed = shown(&mut store, ":1.2", "b");
    store.close(closed, ":1.2", "b").unwrap();
    for id in [dismissed, closed] {
        let entry = store
            .history()
            .iter()
            .find(|entry| entry.id == id)
            .expect("history keeps it");
        assert!(entry.seen, "shown and closed, not put away");
        assert_eq!(store.receipt(id), None);
    }
    // An eviction keeps the same seen rule (the card was on screen).
    let mut capped = Store::new(
        Config {
            max_live: 1,
            ..Config::default()
        },
        IdFile::open(None),
    );
    let old = shown(&mut capped, ":1.1", "c");
    let mut next = incoming(":1.2", "d");
    next.expire_timeout = 0;
    capped.notify(next, start, 0);
    let entry = capped
        .history()
        .iter()
        .find(|entry| entry.id == old)
        .expect("the evicted card is kept");
    assert!(entry.seen);
    assert_eq!(capped.receipt(old), None);
}

#[test]
fn critical_never_expires_unless_asked() {
    let mut store = store();
    let start = now();
    let (arrival, _) = store.notify(urgent(":1.1", "a", Urgency::Critical), start, 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    store.presented(id, start, 0);
    assert!(
        store
            .expired(start + Duration::from_secs(86_400))
            .is_empty()
    );
    // Asked with a positive timeout, it is honored.
    let mut asked = urgent(":1.1", "b", Urgency::Critical);
    asked.expire_timeout = 100;
    let (arrival, _) = store.notify(asked, start, 0);
    let Arrival::Shown { id: second, .. } = arrival else {
        panic!("shows");
    };
    store.presented(second, start, 0);
    assert_eq!(store.expired(start + Duration::from_millis(100)).len(), 1);
}

#[test]
fn the_live_cap_evicts_oldest_non_critical_first() {
    let mut store = Store::new(
        Config {
            max_live: 3,
            ..Config::default()
        },
        IdFile::open(None),
    );
    let start = now();
    let a = shown(&mut store, ":1.1", "a");
    let _ = shown(&mut store, ":1.1", "b");
    // A critical among them: the cap takes the oldest non-critical.
    let (arrival, _) = store.notify(urgent(":1.1", "c", Urgency::Critical), start, 0);
    let Arrival::Shown { id: critical, .. } = arrival else {
        panic!("shows");
    };
    store.presented(critical, start, 0);
    let (arrival, evicted) = store.notify(incoming(":1.1", "d"), start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
    let evicted = evicted.unwrap();
    assert_eq!(evicted.id, a);
    assert_eq!(evicted.reason, CloseReason::Evicted);
    assert_eq!(evicted.reason.code(), 4);
    assert!(store.get(critical).is_some());
}

#[test]
fn an_all_critical_store_still_evicts_the_oldest() {
    let mut store = Store::new(
        Config {
            max_live: 2,
            ..Config::default()
        },
        IdFile::open(None),
    );
    let start = now();
    let (arrival, _) = store.notify(urgent(":1.1", "a", Urgency::Critical), start, 0);
    let Arrival::Shown { id: first, .. } = arrival else {
        panic!("shows");
    };
    store.presented(first, start, 0);
    let (arrival, _) = store.notify(urgent(":1.1", "b", Urgency::Critical), start, 0);
    let Arrival::Shown { id: second, .. } = arrival else {
        panic!("shows");
    };
    store.presented(second, start, 0);
    let (_, evicted) = store.notify(urgent(":1.1", "c", Urgency::Critical), start, 0);
    assert_eq!(evicted.unwrap().id, first);
}

#[test]
fn the_bucket_answers_but_does_not_show() {
    let mut store = Store::new(
        Config {
            rate_per_sec: 2,
            rate_burst: 2,
            ..Config::default()
        },
        IdFile::open(None),
    );
    let start = now();
    for _ in 0..2 {
        let (arrival, _) = store.notify(incoming(":1.7", "Flood"), start, 0);
        assert!(matches!(arrival, Arrival::Shown { .. }));
    }
    let (arrival, _) = store.notify(incoming(":1.7", "Flood"), start, 0);
    let Arrival::Suppressed { id } = arrival else {
        panic!("the third call in the same instant suppresses");
    };
    assert!(store.get(id).is_none());
    assert_eq!(store.suppressed(":1.7"), 1);
    let (arrival, _) = store.notify(incoming(":1.8", "Calm"), start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
    let (arrival, _) = store.notify(incoming(":1.7", "Flood"), start + Duration::from_secs(2), 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
}

/// Draining the bucket then refilling it pins both halves: reverting
/// `take` to always true leaves the suppress arm failing, reverting the
/// refill to zero leaves the recovery arm failing.
#[test]
fn invoke_closes_unless_resident() {
    use crate::bus::notify::Action;
    let mut store = store();
    let mut in_ = incoming(":1.1", "a");
    in_.actions = vec![
        Action {
            key: "default".to_owned(),
            label: "Open".to_owned(),
        },
        Action {
            key: "x".to_owned(),
            label: "X".to_owned(),
        },
    ];
    let (arrival, _) = store.notify(in_, now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    let invocation = store.invoke(id, "default").unwrap();
    assert_eq!(invocation.action, "default");
    assert_eq!(invocation.closed.unwrap().reason, CloseReason::Dismissed);
    assert!(store.get(id).is_none());
    assert!(store.invoke(999, "default").is_none());
    let id = shown(&mut store, ":1.1", "b");
    assert!(store.invoke(id, "nope").is_none());
    assert!(store.dismiss(4242).is_none());
    let closure = store.dismiss(id).unwrap();
    assert_eq!(closure.reason.code(), 2);
}

#[test]
fn a_resident_card_survives_its_invoke() {
    use crate::bus::notify::Action;
    let mut store = store();
    let mut in_ = incoming(":1.1", "a");
    in_.hints.resident = true;
    in_.actions = vec![Action {
        key: "default".to_owned(),
        label: "Open".to_owned(),
    }];
    let (arrival, _) = store.notify(in_, now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    let invocation = store.invoke(id, "default").unwrap();
    assert!(invocation.closed.is_none());
    assert!(store.get(id).is_some());
}

#[test]
fn icon_shapes_classify() {
    assert_eq!(classify_icon(""), Icon::None);
    assert_eq!(classify_icon("/a/b.png"), Icon::Path("/a/b.png".to_owned()));
    assert_eq!(
        classify_icon("file:///a/b%20c.png"),
        Icon::Path("/a/b c.png".to_owned())
    );
    assert_eq!(classify_icon("file:///x"), Icon::Path("/x".to_owned()));
    assert_eq!(classify_icon("http://x/y.png"), Icon::None);
    assert_eq!(classify_icon("file://host/a.png"), Icon::None);
    assert_eq!(
        classify_icon("mail-unread"),
        Icon::Name("mail-unread".to_owned())
    );
    assert_eq!(classify_icon(".hidden"), Icon::None);
    assert_eq!(classify_icon("a/b"), Icon::None);
    assert_eq!(classify_icon(&"n".repeat(129)), Icon::None);
}

#[test]
fn icon_precedence_is_data_over_path_over_name() {
    use crate::bus::image::Image;
    let mut store = store();
    let mut in_ = incoming(":1.1", "a");
    in_.app_icon = "themename".to_owned();
    in_.hints.image_path = "/p.png".to_owned();
    in_.hints.image_data = Some(Image {
        width: 1,
        height: 1,
        pixels: vec![1, 2, 3, 4].into(),
    });
    let (arrival, _) = store.notify(in_, now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    // The image takes data over path; the tile keeps the app's own icon.
    let note = store.get(id).unwrap();
    assert!(matches!(note.image, Icon::Data(_)));
    assert_eq!(note.icon, Icon::Name("themename".to_owned()));
    // The JSON view and the history keep the image.
    assert!(matches!(note.shown_icon(), Icon::Data(_)));
}

#[test]
fn an_image_path_that_is_the_app_icon_is_no_image() {
    let mut store = store();
    let mut in_ = incoming(":1.1", "a");
    in_.app_icon = "/same.png".to_owned();
    in_.hints.image_path = "/same.png".to_owned();
    let (arrival, _) = store.notify(in_, now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    let note = store.get(id).unwrap();
    assert_eq!(note.image, Icon::None);
    assert_eq!(note.icon, Icon::Path("/same.png".to_owned()));
    let mut other = incoming(":1.1", "a");
    other.hints.image_path = "/photo.png".to_owned();
    let (arrival, _) = store.notify(other, now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    let note = store.get(id).unwrap();
    assert_eq!(note.image, Icon::Path("/photo.png".to_owned()));
    assert_eq!(note.icon, Icon::None);
}

/// What libnotify (`notify-send -i firefox`) and GLib send for a named icon:
/// no `app_icon`, the name in `image-path`. It is the tile's.
#[test]
fn a_theme_name_in_image_path_with_no_app_icon_is_the_tile() {
    use crate::bus::image::Image;
    let mut store = store();
    let named = Icon::Name("firefox".to_owned());
    let mut in_ = incoming(":1.1", "notify-send");
    in_.hints.image_path = "firefox".to_owned();
    let (arrival, _) = store.notify(in_.clone(), now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    let note = store.get(id).unwrap();
    assert_eq!((&note.icon, &note.image), (&named, &Icon::None));
    assert_eq!(note.shown_icon(), &named);
    // A replace of the same shape reads the same way.
    in_.replaces_id = id;
    in_.hints.image_data = Some(Image {
        width: 1,
        height: 1,
        pixels: vec![1, 2, 3, 4].into(),
    });
    store.notify(in_, now(), 0);
    let note = store.get(id).unwrap();
    assert_eq!(note.icon, named);
    assert!(matches!(note.image, Icon::Data(_)));
}

#[test]
fn id_blocks_persist_across_an_open() {
    let dir = std::env::temp_dir().join(format!("scootnotify-ids-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scootnotify-test.ids");
    let mut first = IdFile::open(Some(path.clone()));
    assert!(first.persistent());
    assert_eq!(first.allocate(), 1);
    assert_eq!(first.allocate(), 2);
    // A second open (the restart) continues past the block, never at 1.
    let mut second = IdFile::open(Some(path.clone()));
    assert_eq!(second.allocate(), 1025);
    // A corrupt file degrades to 1, never a panic or a refusal.
    std::fs::write(&path, "garbage\n").unwrap();
    assert_eq!(IdFile::open(Some(path)).allocate(), 1);
    let mut ephemeral = IdFile::open(None);
    assert!(!ephemeral.persistent());
    assert_eq!(ephemeral.allocate(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_id_file_is_owner_only_and_leaves_no_temp_behind() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("scootnotify-ids-own-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scootnotify-test.ids");
    let _ = IdFile::open(Some(path.clone()));
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "the reservation is owner-only");
    // Atomic write: the temp file is renamed, never left behind, and the
    // target always parses.
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .is_ok_and(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        })
        .collect();
    assert!(leftovers.is_empty(), "no temp reservation files linger");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.trim().parse::<u64>().is_ok(), "the file always parses");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Reverting the open mode to the default (umask) leaves the owner-only
/// pin failing: the 0600 is load-bearing, not incidental.
#[test]
fn dnd_holds_normal_cards_unseen_while_criticals_show() {
    use super::super::dnd::Dnd;
    let mut store = store();
    store.set_dnd(Dnd::On);
    let start = now();
    let (arrival, _) = store.notify(incoming(":1.1", "a"), start, 0);
    assert!(matches!(arrival, Arrival::Held { .. }));
    assert!(store.live_ids().is_empty());
    assert_eq!(store.history().len(), 1);
    assert_eq!(store.unread(), 1);
    // A critical still shows while DND holds.
    let (arrival, _) = store.notify(urgent(":1.1", "b", Urgency::Critical), start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
    // Turning DND off shows nothing retroactively: the held card stays
    // in history, and only new cards show.
    store.set_dnd(Dnd::Off);
    assert!(store.live_ids().len() == 1);
    assert_eq!(store.unread(), 1);
    // A transient card held by DND still answers its id, but never
    // enters history.
    store.set_dnd(Dnd::On);
    let mut transient_in = incoming(":1.1", "c");
    transient_in.hints.transient = true;
    let before = store.history().len();
    let (arrival, _) = store.notify(transient_in, now(), 0);
    assert!(matches!(arrival, Arrival::Held { .. }));
    assert_eq!(store.history().len(), before);
}

#[test]
fn a_rule_hide_holds_and_history_false_skips() {
    use crate::config::Rule;
    let mut store = Store::new(
        Config {
            rule: vec![Rule {
                app_name: Some("Quiet".to_owned()),
                hide: true,
                ..Rule::default()
            }],
            ..Config::default()
        },
        IdFile::open(None),
    );
    let start = now();
    let (arrival, _) = store.notify(incoming(":1.1", "Quiet"), start, 0);
    assert!(matches!(arrival, Arrival::Held { .. }));
    assert_eq!(store.history().len(), 1);
    // Another rule keeps its matches out of history entirely.
    let mut store = Store::new(
        Config {
            rule: vec![Rule {
                app_name: Some("Quiet".to_owned()),
                hide: true,
                history: false,
                ..Rule::default()
            }],
            ..Config::default()
        },
        IdFile::open(None),
    );
    let (arrival, _) = store.notify(incoming(":1.1", "Quiet"), start, 0);
    assert!(matches!(arrival, Arrival::Held { .. }));
    assert!(store.history().is_empty());
    // `history = false` without `hide`: the card shows, but its close
    // leaves nothing behind.
    let mut store = Store::new(
        Config {
            rule: vec![Rule {
                app_name: Some("Loud".to_owned()),
                history: false,
                ..Rule::default()
            }],
            ..Config::default()
        },
        IdFile::open(None),
    );
    let (arrival, _) = store.notify(incoming(":1.1", "Loud"), start, 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    store.presented(id, start, 0);
    store.dismiss(id);
    assert!(store.history().is_empty());
}

#[test]
fn rule_execs_queue_for_fresh_and_held_never_for_replace_or_bucket() {
    use crate::config::Rule;
    let rule = Rule {
        exec: Some(vec!["/bin/true".to_owned()]),
        ..Rule::default()
    };
    let mut store = Store::new(
        Config {
            rule: vec![rule.clone()],
            ..Config::default()
        },
        IdFile::open(None),
    );
    let start = now();
    let (arrival, _) = store.notify(incoming(":1.1", "a"), start, 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    assert_eq!(store.take_execs().len(), 1);
    // A replace never rings the hook.
    let mut update = incoming(":1.1", "a");
    update.replaces_id = id;
    let (arrival, _) = store.notify(update, start, 0);
    assert!(matches!(arrival, Arrival::Shown { replaced: true, .. }));
    assert!(store.take_execs().is_empty());
    // A hidden card still fires its hook (sound instead of a card).
    let mut held = Store::new(
        Config {
            rule: vec![
                Rule {
                    app_name: Some("Quiet".to_owned()),
                    hide: true,
                    ..Rule::default()
                },
                rule,
            ],
            ..Config::default()
        },
        IdFile::open(None),
    );
    let (arrival, _) = held.notify(incoming(":1.1", "Quiet"), start, 0);
    assert!(matches!(arrival, Arrival::Held { .. }));
    assert_eq!(held.take_execs().len(), 1);
    // Past the bucket: counted, kept, never an exec.
    let mut flooded = Store::new(
        Config {
            rate_per_sec: 1,
            rate_burst: 1,
            rule: vec![Rule {
                exec: Some(vec!["/bin/true".to_owned()]),
                ..Rule::default()
            }],
            ..Config::default()
        },
        IdFile::open(None),
    );
    let (arrival, _) = flooded.notify(incoming(":1.7", "Flood"), start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
    assert_eq!(flooded.take_execs().len(), 1);
    let (arrival, _) = flooded.notify(incoming(":1.7", "Flood"), start, 0);
    assert!(matches!(arrival, Arrival::Suppressed { .. }));
    assert!(flooded.take_execs().is_empty());
}

#[test]
fn a_replace_applies_the_rule_overrides_without_hiding() {
    use crate::config::{Rule, RuleUrgency};
    let mut store = Store::new(
        Config {
            rule: vec![Rule {
                app_name: Some("Mail".to_owned()),
                set_urgency: Some(RuleUrgency::Critical),
                timeout_ms: Some(1000),
                hide: true,
                ..Rule::default()
            }],
            ..Config::default()
        },
        IdFile::open(None),
    );
    let start = now();
    let (arrival, _) = store.notify(incoming(":1.1", "Other"), start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
    // A replace on the live card swaps in place — never held — with the
    // rule's urgency and timeout steering the swapped content.
    let id = match arrival {
        Arrival::Shown { id, .. } => id,
        _ => unreachable!(),
    };
    let mut update = incoming(":1.1", "Mail");
    update.replaces_id = id;
    let (arrival, evicted) = store.notify(update, start, 0);
    assert_eq!(arrival, Arrival::Shown { id, replaced: true });
    assert_eq!(evicted, None);
    let note = store.get(id).unwrap();
    assert_eq!(note.urgency, Urgency::Critical);
    assert_eq!(note.timeout_ms, Some(1000));
}

#[test]
fn restore_re_shows_the_newest_with_a_new_id() {
    let mut store = store();
    let start = now();
    let a = shown(&mut store, ":1.1", "a");
    let b = shown(&mut store, ":1.1", "b");
    assert!(store.history().is_empty());
    assert!(store.restore(None, start, 0).is_none());
    store.dismiss(a);
    store.dismiss(b);
    assert_eq!(store.history().len(), 2);
    let (id, evicted) = store.restore(None, start, 0).expect("history is kept");
    assert_eq!(evicted, None);
    assert_ne!(id, b);
    assert_eq!(store.get(id).unwrap().app_name, "b");
    store.presented(id, start, 0);
    assert_eq!(
        store.expired(start + Duration::from_millis(10_000)).len(),
        1
    );
}

#[test]
fn set_config_truncates_history_and_keeps_dnd() {
    use super::super::dnd::Dnd;
    let mut store = store();
    for _ in 0..3 {
        let id = shown(&mut store, ":1.1", "a");
        store.dismiss(id);
    }
    assert_eq!(store.history().len(), 3);
    store.set_dnd(Dnd::On);
    store.set_config(Config {
        history_max: 2,
        ..Config::default()
    });
    assert_eq!(store.history().len(), 2);
    assert_eq!(store.dnd(), Dnd::On);
    store.set_config(Config {
        history_max: 0,
        ..Config::default()
    });
    assert!(store.history().is_empty());
}

/// Low urgency never interrupts: it goes straight to the center (held open,
/// unread) by default, shows with `low_urgency = "popup"`, and shows anyway
/// when the center would not keep it (transient, no history) rather than
/// vanish. Critical persists: no expiry unless the client set one.
#[test]
fn urgency_tiers_low_goes_to_the_center_and_critical_persists() {
    let start = now();
    let mut store = store();
    let (arrival, _) = store.notify(urgent(":1.1", "a", Urgency::Low), start, 0);
    assert!(matches!(arrival, Arrival::Held { .. }), "{arrival:?}");
    assert!(store.live_ids().is_empty());
    assert_eq!((store.history().len(), store.unread()), (1, 1));
    // A transient low card would leave no entry: it shows.
    let mut transient = urgent(":1.1", "b", Urgency::Low);
    transient.hints.transient = true;
    let (arrival, _) = store.notify(transient, start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }), "{arrival:?}");
    // No history at all: it shows too.
    let mut bare = Store::new(
        Config {
            history_max: 0,
            ..Config::default()
        },
        IdFile::open(None),
    );
    let (arrival, _) = bare.notify(urgent(":1.1", "a", Urgency::Low), start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
    // "popup": low shows like any card.
    let mut popup = Store::new(
        Config {
            low_urgency: crate::config::LowUrgency::Popup,
            ..Config::default()
        },
        IdFile::open(None),
    );
    let (arrival, _) = popup.notify(urgent(":1.1", "a", Urgency::Low), start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
    let (arrival, _) = store.notify(urgent(":1.1", "n", Urgency::Normal), start, 0);
    let Arrival::Shown { id: normal, .. } = arrival else {
        panic!("normal shows");
    };
    let (arrival, _) = store.notify(urgent(":1.1", "c", Urgency::Critical), start, 0);
    let Arrival::Shown { id: critical, .. } = arrival else {
        panic!("critical shows");
    };
    assert!(store.get(normal).unwrap().timeout_ms.is_some());
    assert_eq!(store.get(critical).unwrap().timeout_ms, None);
}

/// A replace from another process keeps the first sender's ancestry behind
/// its own, deduplicated and bounded.
#[test]
fn an_update_from_elsewhere_keeps_the_first_senders_origin() {
    let mut store = store();
    let id = shown(&mut store, ":1.1", "foot");
    store.add_origin(id, vec![900, 100, 50]);
    store.add_origin(id, vec![700, 50]);
    assert_eq!(store.get(id).unwrap().origin, [700, 50, 900, 100]);
    store.add_origin(id, (1000..1100).collect());
    assert_eq!(store.get(id).unwrap().origin.len(), super::MAX_ORIGIN);
    // A card that is gone: nothing to record, no panic.
    store.add_origin(9999, vec![1]);
}

#[test]
fn live_ids_come_in_arrival_order_whatever_the_map_holds() {
    let mut store = store();
    let mut ids = Vec::new();
    for at in 0..6u64 {
        // Wall-clock times out of order: arrival order is what counts.
        let incoming = incoming(&format!(":1.{at}"), &format!("app{at}"));
        let (Arrival::Shown { id, .. }, _) = store.notify(incoming, now(), 1_000 - at % 3) else {
            panic!("a fresh card shows");
        };
        ids.push(id);
    }
    assert_eq!(store.live_ids(), ids);
}

/// A card that carried a picture beside its app icon leaves both in
/// history: `icon` is what `msg history` shows (the picture), `tile` the
/// app's own, which is what a group's tile in the center draws.
#[test]
fn history_keeps_the_apps_icon_beside_the_picture_a_card_carried() {
    use super::super::history::IconName;
    let mut store = store();
    let mut in_ = incoming(":1.1", "a");
    in_.app_icon = "themename".to_owned();
    in_.hints.image_path = "/photo.png".to_owned();
    let (arrival, _) = store.notify(in_, now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    store.dismiss(id);
    let entry = store.history().newest().expect("kept");
    assert_eq!(entry.icon, Some(IconName::Path("/photo.png".to_owned())));
    assert_eq!(entry.tile, Some(IconName::Name("themename".to_owned())));
    // A card with only a picture has no app icon.
    let mut photo = incoming(":1.1", "b");
    photo.hints.image_path = "/photo.png".to_owned();
    let (arrival, _) = store.notify(photo, now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    store.dismiss(id);
    assert_eq!(store.history().newest().expect("kept").tile, None);
}

/// A card held by do-not-disturb never showed: its entry still keeps the
/// app's icon apart from its picture.
#[test]
fn a_held_entry_keeps_the_apps_icon_too() {
    use super::super::dnd::Dnd;
    use super::super::history::IconName;
    let mut store = store();
    store.set_dnd(Dnd::On);
    let mut in_ = incoming(":1.1", "a");
    in_.app_icon = "themename".to_owned();
    in_.hints.image_path = "/photo.png".to_owned();
    store.notify(in_, now(), 0);
    let entry = store.history().newest().expect("held");
    assert_eq!(entry.tile, Some(IconName::Name("themename".to_owned())));
    assert_eq!(entry.icon, Some(IconName::Path("/photo.png".to_owned())));
}

/// Restoring a card puts the app's icon back on the tile and the picture
/// back in the image's place, so closing it again keeps the app's icon as
/// the app's (a restore round trip never turns a photo into an app icon).
#[test]
fn a_restored_card_keeps_the_apps_icon_and_its_picture_apart() {
    use super::super::history::IconName;
    let mut store = store();
    let start = now();
    let mut in_ = incoming(":1.1", "a");
    in_.app_icon = "themename".to_owned();
    in_.hints.image_path = "/photo.png".to_owned();
    let (arrival, _) = store.notify(in_, start, 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    store.dismiss(id);
    let (restored, _) = store.restore(None, start, 0).expect("kept");
    let note = store.get(restored).unwrap();
    assert_eq!(note.icon, Icon::Name("themename".to_owned()));
    assert_eq!(note.image, Icon::Path("/photo.png".to_owned()));
    store.dismiss(restored);
    let entry = store.history().newest().expect("kept again");
    assert_eq!(entry.tile, Some(IconName::Name("themename".to_owned())));
    assert_eq!(entry.icon, Some(IconName::Path("/photo.png".to_owned())));
    // An entry from before the tile was kept (no tile) restores as it did:
    // its one icon is the tile.
    let mut older = incoming(":1.1", "b");
    older.hints.image_path = "/only.png".to_owned();
    let (arrival, _) = store.notify(older, start, 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("shows");
    };
    store.dismiss(id);
    let (restored, _) = store.restore(None, start, 0).expect("kept");
    let note = store.get(restored).unwrap();
    assert_eq!(
        (&note.icon, &note.image),
        (&Icon::Path("/only.png".to_owned()), &Icon::None)
    );
}

/// A store whose bucket holds `burst` calls and refills at one a second.
fn tight_bucket(burst: u32) -> Store {
    Store::new(
        Config {
            rate_per_sec: 1,
            rate_burst: burst,
            ..Config::default()
        },
        IdFile::open(None),
    )
}

#[test]
fn a_notify_past_the_rate_limit_leaves_the_live_revision_alone() {
    let mut store = tight_bucket(1);
    let start = now();
    let (arrival, _) = store.notify(incoming(":1.7", "Flood"), start, 0);
    assert!(matches!(arrival, Arrival::Shown { .. }));
    let seen = store.live_revision();
    for _ in 0..100 {
        let (arrival, _) = store.notify(incoming(":1.7", "Flood"), start, 0);
        assert!(matches!(arrival, Arrival::Suppressed { .. }));
    }
    assert_eq!(
        store.live_revision(),
        seen,
        "a refused call changes nothing the popup lays out"
    );
}

#[test]
fn every_change_to_the_live_set_moves_the_live_revision() {
    let mut store = store();
    let start = now();
    let mut seen = store.live_revision();
    let mut moved = |store: &Store, what: &str| {
        let now = store.live_revision();
        assert_ne!(now, seen, "{what} must move the live revision");
        seen = now;
    };

    let (arrival, _) = store.notify(incoming(":1.1", "a"), start, 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("a fresh card shows");
    };
    moved(&store, "a shown arrival");
    store.presented(id, start, 0);
    moved(&store, "a presentation");
    let mut update = incoming(":1.1", "a");
    update.replaces_id = id;
    update.summary = "updated".to_owned();
    store.notify(update, start, 0);
    moved(&store, "a replace");
    store.pause(id, start);
    moved(&store, "a pause");
    store.resume(id, start);
    moved(&store, "a resume");
    store.pause_all(start);
    moved(&store, "a pause of every card");
    store.resume_all(start);
    moved(&store, "a resume of every card");
    store.add_origin(id, vec![42]);
    moved(&store, "an origin");
    store.close(id, ":1.1", "a").unwrap();
    moved(&store, "a close");

    let second = shown(&mut store, ":1.2", "b");
    moved(&store, "another arrival");
    store.dismiss(second).unwrap();
    moved(&store, "a dismiss");

    let third = shown(&mut store, ":1.3", "c");
    moved(&store, "a third arrival");
    let fired = store.expired(start + Duration::from_secs(3600));
    assert!(fired.iter().any(|closure| closure.id == third));
    moved(&store, "an expiry");

    store
        .restore(None, start, 0)
        .expect("the newest entry restores");
    moved(&store, "a restore");

    store.set_config(Config::default());
    moved(&store, "a reload");
}

#[test]
fn an_eviction_by_the_live_cap_moves_the_live_revision() {
    let mut store = Store::new(
        Config {
            max_live: 1,
            ..Config::default()
        },
        IdFile::open(None),
    );
    let start = now();
    shown(&mut store, ":1.1", "a");
    let seen = store.live_revision();
    let (_, evicted) = store.notify(incoming(":1.2", "b"), start, 0);
    assert!(evicted.is_some(), "the cap gives the oldest");
    assert_ne!(store.live_revision(), seen);
}

#[test]
fn reads_and_drains_leave_the_live_revision_alone() {
    let mut store = store();
    shown(&mut store, ":1.1", "a");
    let seen = store.live_revision();
    // What the daemon calls on every turn, change or not.
    let _ = store.take_execs();
    let _ = store.take_history_closures();
    let _ = store.ordered();
    let _ = store.earliest_deadline();
    let _ = store.expired(now());
    store.pause(999, now());
    store.resume(999, now());
    store.add_origin(999, vec![1]);
    assert_eq!(store.live_revision(), seen);
}
