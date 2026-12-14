//! The one timer's deadline: armed only while a visible card owes an
//! expiry or a relabel, disarmed otherwise.

use std::path::Path;
use std::time::{Duration, Instant};

use super::{
    LayoutGate, LayoutInputs, Marked, Marks, Move, Pending, SourceKey, Sources, arm_timer,
    current_tether, expiry_fallback, next_wake, poll_timeout, spoke_alone, stack_layout_due,
    tether_after, tether_for, wanted_source,
};
use crate::bus::notify::Incoming;
use crate::bus::server::Server;
use crate::config::{Config, TimeStyle};
use crate::model::store::{Arrival, IdFile, Notification, Store};
use crate::popup::{LayoutAsks, StackState, relabel_due, relabel_wait};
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

#[test]
fn only_a_card_with_a_real_column_gets_a_tether() {
    let map = crate::origin::ColumnMap {
        column: 2,
        columns: 3,
    };
    assert_eq!(
        tether_for(SourceKey::Card(7), Some(map)),
        Some(layout::Tether {
            card: 7,
            column: 2,
            columns: 3
        })
    );
    assert_eq!(
        tether_for(SourceKey::Entry(7), Some(map)),
        None,
        "a center row has no card to draw under"
    );
    assert_eq!(tether_for(SourceKey::Card(7), None), None, "a float");
    assert_eq!(
        tether_for(
            SourceKey::Card(7),
            Some(crate::origin::ColumnMap {
                column: 0,
                columns: 0
            })
        ),
        None,
        "no column"
    );
}

fn shown(store: &mut Store, app: &str) -> u32 {
    let (arrival, _) = store.notify(incoming(":1.1", app), Instant::now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("a fresh card shows");
    };
    id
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
fn a_gone_marked_source_clears_once() {
    let mut store = Store::new(Config::default(), IdFile::open(None));
    let (arrival, _) = store.notify(incoming(":1.1", "foot"), Instant::now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("a fresh card shows");
    };
    let mut marks = Marks {
        marked: Some(Marked {
            source: SourceKey::Card(id),
            window: Some(7),
            map: None,
        }),
        ..Marks::default()
    };
    assert!(matches!(
        marks.step(Some(SourceKey::Card(id)), &store),
        Move::None
    ));
    store.dismiss(id);
    assert!(matches!(
        marks.step(Some(SourceKey::Card(id)), &store),
        Move::Clear
    ));
    assert_eq!(marks.marked.as_ref().and_then(|marked| marked.window), None);
    assert!(matches!(
        marks.step(Some(SourceKey::Card(id)), &store),
        Move::None
    ));
}

#[test]
fn a_live_mark_survives_a_pending_source_that_goes() {
    let mut store = Store::new(Config::default(), IdFile::open(None));
    let a = shown(&mut store, "a");
    let b = shown(&mut store, "b");
    let mut marks = Marks {
        marked: Some(Marked {
            source: SourceKey::Card(a),
            window: Some(7),
            map: None,
        }),
        pending: Some(Pending {
            source: SourceKey::Card(b),
            seq: 2,
            hue: None,
        }),
        seq: 2,
    };
    store.dismiss(b);
    assert!(
        matches!(marks.step(Some(SourceKey::Card(a)), &store), Move::None),
        "a dead pending source must not clear the live mark"
    );
    assert_eq!(
        marks.marked.as_ref().and_then(|marked| marked.window),
        Some(7)
    );
    assert!(marks.pending.is_none());
}

#[test]
fn a_wanted_source_that_is_gone_clears_another_visible_mark() {
    let mut store = Store::new(Config::default(), IdFile::open(None));
    let a = shown(&mut store, "a");
    let b = shown(&mut store, "b");
    let mut marks = Marks {
        marked: Some(Marked {
            source: SourceKey::Card(a),
            window: Some(7),
            map: None,
        }),
        ..Marks::default()
    };
    store.dismiss(b);
    assert!(matches!(
        marks.step(Some(SourceKey::Card(b)), &store),
        Move::Clear
    ));
    assert_eq!(marks.marked.as_ref().and_then(|marked| marked.window), None);
}

#[test]
fn returning_to_the_marked_source_restores_its_tether() {
    let mut store = Store::new(Config::default(), IdFile::open(None));
    let a = shown(&mut store, "a");
    let b = shown(&mut store, "b");
    let map = crate::origin::ColumnMap {
        column: 2,
        columns: 3,
    };
    let mut marks = Marks {
        marked: Some(Marked {
            source: SourceKey::Card(a),
            window: Some(7),
            map: Some(map),
        }),
        pending: Some(Pending {
            source: SourceKey::Card(b),
            seq: 2,
            hue: None,
        }),
        seq: 2,
    };
    // While B is in flight the old card's row must not linger, even though
    // A's mark (and its saved map) is still there.
    assert_eq!(current_tether(&marks), None, "B's request hides A's row");
    // A -> B -> A before the worker answers B: the B answer must be
    // invalidated, A's mark must stay, and A's tether must come back
    // without another query.
    let movement = marks.step(Some(SourceKey::Card(a)), &store);
    assert!(matches!(movement, Move::None));
    assert!(marks.pending.is_none(), "B's request is cancelled");
    assert_eq!(
        marks.marked.as_ref().and_then(|marked| marked.window),
        Some(7)
    );
    assert_eq!(marks.seq, 3, "the stale answer's sequence is retired");
    assert!(
        !marks.accepts(2),
        "the in-flight B answer cannot apply after A comes back"
    );
    assert_eq!(
        tether_after(&marks, &movement),
        Some(layout::Tether {
            card: a,
            column: 2,
            columns: 3,
        }),
        "A's saved map is re-applied on the return"
    );
}

#[test]
fn a_new_request_hides_the_old_tether_at_once() {
    let mut store = Store::new(Config::default(), IdFile::open(None));
    let a = shown(&mut store, "a");
    let b = shown(&mut store, "b");
    let map = crate::origin::ColumnMap {
        column: 2,
        columns: 3,
    };
    let mut marks = Marks {
        marked: Some(Marked {
            source: SourceKey::Card(a),
            window: Some(7),
            map: Some(map),
        }),
        ..Marks::default()
    };
    let movement = marks.step(Some(SourceKey::Card(b)), &store);
    assert!(matches!(movement, Move::Request(SourceKey::Card(id)) if id == b));
    assert_eq!(
        tether_after(&marks, &movement),
        None,
        "the old card's row clears while B resolves"
    );
    assert_eq!(
        current_tether(&marks),
        Some(layout::Tether {
            card: a,
            column: 2,
            columns: 3,
        }),
        "the mark keeps A's map for a return"
    );
}

#[test]
fn returning_to_a_source_without_a_mark_requests_it_again() {
    let mut store = Store::new(Config::default(), IdFile::open(None));
    let a = shown(&mut store, "a");
    let b = shown(&mut store, "b");
    let mut marks = Marks {
        pending: Some(Pending {
            source: SourceKey::Card(b),
            seq: 2,
            hue: None,
        }),
        seq: 2,
        ..Marks::default()
    };
    // A was never marked: coming back to it must ask for A, not leave B's
    // answer pending.
    assert!(matches!(
        marks.step(Some(SourceKey::Card(a)), &store),
        Move::Request(SourceKey::Card(id)) if id == a
    ));
    assert!(marks.pending.is_none());
    assert!(!marks.accepts(2));
}

#[test]
fn a_repeated_source_request_reuses_its_data_without_allocating() {
    let mut server = Server::new(Config::default(), IdFile::open(None));
    server.set_scoot_socket(std::path::PathBuf::from("/nonexistent-scoot.sock"));
    let (arrival, _) = server
        .store_mut()
        .notify(incoming(":1.1", "Firefox"), Instant::now(), 0);
    let Arrival::Shown { id, .. } = arrival else {
        panic!("a fresh card shows");
    };
    let mut sources = Sources::default();
    let first = sources
        .request(&server, SourceKey::Card(id), 7)
        .expect("a request");
    assert_eq!(first.seq, 7);
    assert_eq!(first.data.names, [String::new(), String::from("Firefox")]);
    assert_eq!(first.data.hue, Some(scootui::app_color::app_hue("Firefox")));
    assert_eq!(
        first.data.socket.as_deref(),
        Some(Path::new("/nonexistent-scoot.sock"))
    );
    let (second, allocs) = scootbg_mem::count_allocations(|| {
        sources
            .request(&server, SourceKey::Card(id), 8)
            .expect("a request")
    });
    assert_eq!(
        allocs, 0,
        "the warm source request is one Arc clone, no allocation"
    );
    assert_eq!(second.seq, 8);
    assert!(std::sync::Arc::ptr_eq(&first.data, &second.data));
    assert!(
        sources
            .request(&server, SourceKey::Card(id + 1), 9)
            .is_none(),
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

#[test]
fn the_expiry_timer_exists_only_while_a_deadline_is_owed() {
    let mut timer = None;
    arm_timer(&mut timer, None);
    assert!(timer.is_none(), "nothing owed opens nothing");
    let at = Instant::now() + Duration::from_secs(5);
    arm_timer(&mut timer, Some(at));
    assert!(timer.is_some(), "a deadline opens the timer");
    arm_timer(&mut timer, Some(at + Duration::from_secs(1)));
    assert!(timer.is_some(), "a new deadline re-arms the same timer");
    arm_timer(&mut timer, None);
    assert!(timer.is_none(), "the last deadline gone closes it");
}

#[test]
fn without_a_timer_the_poll_waits_no_longer_than_the_deadline() {
    let now = Instant::now();
    let at = now + Duration::from_millis(250);
    assert_eq!(
        expiry_fallback(false, Some(at), now),
        Some(Duration::from_millis(250)),
        "a timer that could not be made leaves the poll to keep the deadline"
    );
    assert_eq!(
        expiry_fallback(false, Some(now - Duration::from_secs(1)), now),
        Some(Duration::ZERO),
        "a deadline already past polls at once"
    );
    assert_eq!(
        expiry_fallback(true, Some(at), now),
        None,
        "the timer keeps it"
    );
    assert_eq!(
        expiry_fallback(false, None, now),
        None,
        "nothing owed, no timeout"
    );
}

/// Every cell of the layout decision: of the 32, a turn skips the layout
/// only when the bus alone or a frame tick started it and nothing asked
/// (no live change, no `refresh_due`, no label at its boundary).
#[test]
fn the_stack_is_laid_out_unless_a_bus_or_frame_turn_changed_nothing() {
    let mut skipped = Vec::new();
    for bits in 0u8..32 {
        let inputs = LayoutInputs {
            bus_only: bits & 1 != 0,
            frame_tick: bits & 2 != 0,
            live_moved: bits & 4 != 0,
            refresh_due: bits & 8 != 0,
            relabel_due: bits & 16 != 0,
        };
        if !stack_layout_due(inputs) {
            skipped.push(bits);
        }
    }
    assert_eq!(
        skipped,
        [0b01, 0b10, 0b11],
        "only an idle bus turn, an idle frame tick, or both skip"
    );
}

fn inputs(bus_only: bool, live_moved: bool, relabel_due: bool) -> LayoutInputs {
    LayoutInputs {
        bus_only,
        frame_tick: false,
        live_moved,
        refresh_due: false,
        relabel_due,
    }
}

#[test]
fn a_bus_turn_that_refused_a_call_skips_the_layout() {
    assert!(!stack_layout_due(inputs(true, false, false)));
}

#[test]
fn a_bus_turn_that_showed_a_card_lays_out() {
    assert!(stack_layout_due(inputs(true, true, false)));
}

#[test]
fn a_wake_on_any_other_source_lays_out() {
    assert!(stack_layout_due(inputs(false, false, false)));
}

/// A steady stream of bus calls that change nothing keeps re-arming the
/// relabel timer past its floor; a label at its boundary still lays out.
#[test]
fn a_bus_turn_with_a_label_at_its_boundary_lays_out() {
    assert!(stack_layout_due(inputs(true, false, true)));
}

/// What the popup asks of a turn: a frame tick, a refresh, a relabel.
fn asks(frame_tick: bool, refresh_due: bool, relabel_due: bool) -> LayoutAsks {
    LayoutAsks {
        frame_tick,
        refresh_due,
        relabel_due,
    }
}

/// A gate whose stack was laid out from `revision`, on a turn the bus
/// alone started: the turn a stream of no-op bus calls keeps serving.
fn idle_bus_turn(revision: u64) -> LayoutGate {
    let mut gate = LayoutGate::default();
    gate.begin_turn();
    gate.laid_out(revision);
    gate.polled(true);
    gate.begin_turn();
    gate
}

/// A shown stack with one label that turns at `relabel_ms`, still, and
/// asking for nothing else.
fn labelled_stack(relabel_ms: u64) -> StackState {
    StackState {
        live: true,
        animating: false,
        refresh_due: false,
        relabel_ms: Some(relabel_ms),
    }
}

/// The loop hands the gate what the popup asks: a label at its minute
/// lays out a bus turn that changed nothing, and one short of it does not.
#[test]
fn an_idle_bus_turn_lays_out_once_a_label_reaches_its_minute() {
    let gate = idle_bus_turn(3);
    let stack = labelled_stack(60_000);
    assert!(
        !gate.due(3, stack.asks(false, 59_999)),
        "a minute not yet up: the bus turn skips"
    );
    assert!(
        gate.due(3, stack.asks(false, 60_000)),
        "the label turns now: the bus turn lays out"
    );
    assert!(
        gate.due(3, stack.asks(true, 90_000)),
        "past it, a frame turn lays out too"
    );
}

#[test]
fn a_label_past_its_minute_asks_nothing_without_a_surface() {
    let gate = idle_bus_turn(3);
    let headless = StackState {
        live: false,
        ..labelled_stack(60_000)
    };
    assert_eq!(headless.asks(false, 90_000), LayoutAsks::default());
    assert!(!gate.due(3, headless.asks(false, 90_000)));
}

/// Every cell of what the popup asks, from its state and the turn: a frame
/// tick only while cards move on a turn nothing else woke, a refresh
/// whenever the popup owes one, a relabel only for a shown stack whose
/// label is due.
#[test]
fn the_popup_asks_for_a_frame_a_refresh_or_a_relabel_from_its_state() {
    for bits in 0u8..64 {
        let bit = |n: u8| bits & (1 << n) != 0;
        let (live, animating, refresh_due, labelled, due, quiet) =
            (bit(0), bit(1), bit(2), bit(3), bit(4), bit(5));
        let stack = StackState {
            live,
            animating,
            refresh_due,
            relabel_ms: labelled.then_some(60_000),
        };
        let now_ms = if due { 60_000 } else { 59_999 };
        assert_eq!(
            stack.asks(quiet, now_ms),
            asks(quiet && animating, refresh_due, live && labelled && due),
            "cell {bits:06b}"
        );
    }
}

/// The gate across turns, as the loop drives it.
#[test]
fn the_first_turn_lays_out_even_when_only_the_bus_spoke() {
    let mut gate = LayoutGate::default();
    gate.polled(true);
    gate.begin_turn();
    assert!(gate.due(0, asks(false, false, false)), "never laid out yet");
}

#[test]
fn after_a_layout_a_bus_only_poll_skips_and_any_other_wake_lays_out() {
    let mut gate = LayoutGate::default();
    gate.begin_turn();
    assert!(gate.due(7, asks(false, false, false)));
    gate.laid_out(7);
    // Only the bus spoke: nothing to lay out.
    gate.polled(true);
    gate.begin_turn();
    assert!(!gate.due(7, asks(false, false, false)));
    // The poll skipped for the bus's staged work: still the bus's turn.
    gate.skipped_poll();
    gate.begin_turn();
    assert!(!gate.due(7, asks(false, false, false)));
    // The timer, Wayland, the control socket, a timeout: lays out.
    gate.polled(false);
    gate.begin_turn();
    assert!(gate.due(7, asks(false, false, false)));
    // And the turn after it is the bus's again only if its poll says so.
    gate.laid_out(7);
    gate.polled(true);
    gate.begin_turn();
    assert!(!gate.due(7, asks(false, false, false)));
}

#[test]
fn a_bus_turn_where_another_source_did_work_lays_out() {
    let mut gate = LayoutGate::default();
    gate.begin_turn();
    gate.laid_out(3);
    gate.polled(true);
    gate.begin_turn();
    gate.stir();
    assert!(gate.due(3, asks(false, false, false)));
    // The stir lasts one turn.
    gate.laid_out(3);
    gate.polled(true);
    gate.begin_turn();
    assert!(!gate.due(3, asks(false, false, false)));
}

#[test]
fn a_moved_revision_or_a_due_label_lays_out_a_bus_turn() {
    let mut gate = LayoutGate::default();
    gate.begin_turn();
    gate.laid_out(3);
    gate.polled(true);
    gate.begin_turn();
    assert!(gate.due(4, asks(false, false, false)), "the live set moved");
    assert!(gate.due(3, asks(false, true, false)), "the popup asked");
    assert!(
        gate.due(3, asks(false, false, true)),
        "a label reached its boundary"
    );
    assert!(
        !gate.due(3, asks(true, false, false)),
        "a frame tick that changed nothing"
    );
}

#[test]
fn an_expiry_the_timer_could_not_hold_bounds_the_poll() {
    let now = Instant::now();
    let soon = Duration::from_millis(40);
    let later = Duration::from_secs(5);
    let none = [None; 4];
    assert_eq!(
        poll_timeout(none, false, Some(now + soon), now),
        Some(soon),
        "without a timer the deadline alone sets the timeout"
    );
    assert_eq!(
        poll_timeout(none, true, Some(now + soon), now),
        None,
        "a held timer wakes the poll itself"
    );
    assert_eq!(
        poll_timeout(
            [Some(later), None, None, Some(later)],
            false,
            Some(now + soon),
            now
        ),
        Some(soon),
        "the deadline wins when it is soonest"
    );
    assert_eq!(
        poll_timeout(
            [None, Some(soon), None, None],
            false,
            Some(now + later),
            now
        ),
        Some(soon),
        "a sooner wait wins over the deadline"
    );
    assert_eq!(
        poll_timeout(none, false, Some(now - soon), now),
        Some(Duration::ZERO),
        "a deadline already past polls at once"
    );
    assert_eq!(
        poll_timeout(none, false, None, now),
        None,
        "idle sleeps until an fd speaks"
    );
}

#[test]
fn a_poll_where_only_the_bus_spoke_is_a_bus_only_wake() {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    let (bus, mut bus_peer) = UnixStream::pair().unwrap();
    let (other, mut other_peer) = UnixStream::pair().unwrap();
    let zero = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let mut fds = [
        PollFd::new(&bus, PollFlags::IN),
        PollFd::new(&other, PollFlags::IN),
    ];
    poll(&mut fds, Some(&zero)).unwrap();
    assert!(!spoke_alone(&fds, 0), "nothing spoke");
    bus_peer.write_all(b"x").unwrap();
    poll(&mut fds, Some(&zero)).unwrap();
    assert!(spoke_alone(&fds, 0), "the bus alone");
    assert!(!spoke_alone(&fds, 1));
    other_peer.write_all(b"y").unwrap();
    poll(&mut fds, Some(&zero)).unwrap();
    assert!(!spoke_alone(&fds, 0), "the bus and another source");
    assert!(!spoke_alone(&fds, 9), "an index past the set never spoke");
}

#[test]
fn a_label_is_due_from_its_boundary_on_and_only_with_a_surface() {
    assert!(!relabel_due(true, None, 1_000), "no label that changes");
    assert!(
        !relabel_due(true, Some(60_000), 59_999),
        "before the boundary"
    );
    assert!(relabel_due(true, Some(60_000), 60_000), "at it");
    assert!(relabel_due(true, Some(60_000), 90_000), "past it");
    assert!(
        !relabel_due(false, Some(60_000), 90_000),
        "no surface, nothing shows"
    );
}
