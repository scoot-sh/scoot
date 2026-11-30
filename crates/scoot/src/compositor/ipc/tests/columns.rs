//! Strip events: a bar's column minimap without polling `windows`.
//!
//! The pins, on a live headless `State` with windows filed straight into
//! the core (every change still reaches the snapshot through
//! `State::apply`):
//!
//! 1. subscribing queues every output's current snapshot for the next tick,
//!    and nothing goes out before it;
//! 2. opening a window, focusing another column, stacking two windows into
//!    one column and switching workspace each send one snapshot that agrees
//!    with the core and with a `windows` query taken beside it;
//! 3. a bare `apply()` that changes nothing marks nothing;
//! 4. churn coalesces to one event per output per tick, and a change
//!    reverted before the tick sends nothing;
//! 5. a removed output is forgotten;
//! 6. a second subscriber gets its own baseline, and the first one a
//!    repeat of what it holds;
//! 7. a subscriber to another kind never sees a strip event, and the last
//!    strip subscriber leaving drops the marks.

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use scoot_core::{
    Action, Config, Event as CoreEvent, Horizontal, OutputId, Vertical, WindowId, WindowInfo,
};
use scoot_ipc::{ColumnInfo, ColumnsSnapshot, EventKind, Request, Response, decode};
use smithay::reexports::calloop::EventLoop;
use smithay::reexports::wayland_server::Display;

use crate::compositor::State;
use crate::compositor::decorations::Appearance;
use crate::compositor::headless;
use crate::compositor::keybindings::Keybindings;

const CANVAS: i32 = 400;

struct Fixture {
    _event_loop: EventLoop<'static, State>,
    state: State,
}

impl Fixture {
    fn new() -> Self {
        let mut event_loop: EventLoop<'static, State> =
            EventLoop::try_new().expect("an event loop");
        let display: Display<State> = Display::new().expect("a wayland display");
        let mut state = State::new(
            &mut event_loop,
            display,
            Config::default(),
            Keybindings::default(),
            Appearance::default(),
            1.0,
            crate::compositor::test_support::test_renderer(),
        )
        .expect("a compositor state with a wayland socket");
        headless::init(&mut state, CANVAS, CANVAS).expect("a headless backend");
        Self {
            _event_loop: event_loop,
            state,
        }
    }

    fn open(&mut self, id: u64, output: Option<OutputId>) {
        self.state.world.handle_event(CoreEvent::WindowOpened {
            id: WindowId(id),
            info: WindowInfo::default(),
            output,
            focus: true,
        });
        self.state.apply();
    }

    fn close(&mut self, id: u64) {
        self.state
            .world
            .handle_event(CoreEvent::WindowClosed { id: WindowId(id) });
        self.state.apply();
    }

    fn tick(&mut self) {
        self.state.flush_column_events();
    }

    /// The snapshot the core says `output` should have now: what every
    /// event below is checked against.
    fn expected(&self, output: u64, name: &str) -> ColumnsSnapshot {
        let mut columns = Vec::new();
        let strip = self
            .state
            .world
            .active_strip(OutputId(output), &mut columns)
            .expect("a known output");
        ColumnsSnapshot {
            output,
            name: name.into(),
            workspace: strip.workspace,
            focused: strip.focused,
            view_x: strip.view_x,
            view_width: strip.view_width,
            columns: columns
                .iter()
                .map(|c| ColumnInfo {
                    x: c.x,
                    width: c.width,
                    windows: c.windows,
                    window: c.window.0,
                    app_id: self
                        .state
                        .world
                        .window_info(c.window)
                        .map_or_else(String::new, |info| info.app_id.clone()),
                })
                .collect(),
        }
    }

    /// The `windows` query's tiled windows on `output`'s active workspace:
    /// (width, focused) per window, left to right, for the agreement check.
    fn queried(&mut self, output: u64, workspace: usize) -> Vec<(i32, i32, bool)> {
        let Response::Windows { windows } = self.state.handle_request(Request::Windows) else {
            panic!("the windows query answers its listing");
        };
        let mut rows: Vec<_> = windows
            .into_iter()
            .filter(|w| w.output == output && w.workspace == workspace && !w.floating)
            .map(|w| (w.rect.x, w.rect.width, w.focused))
            .collect();
        rows.sort_unstable();
        rows
    }
}

fn subscribed_as(state: &mut State, conn: u64, kinds: Vec<EventKind>) -> BufReader<UnixStream> {
    let (server, client) = UnixStream::pair().expect("a socket pair");
    let response = state.subscribe(conn, server, kinds);
    assert!(
        matches!(response, Response::Subscribed { .. }),
        "subscribing answers subscribed, got {response:?}"
    );
    client
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    BufReader::new(client)
}

fn subscribed(state: &mut State) -> BufReader<UnixStream> {
    subscribed_as(state, 7, vec![EventKind::Columns])
}

fn drain(reader: &mut BufReader<UnixStream>) -> Vec<ColumnsSnapshot> {
    reader
        .get_mut()
        .set_nonblocking(true)
        .expect("non-blocking");
    let mut events = Vec::new();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => match decode::<Response>(&line).expect("a decodable event") {
                Response::Columns(snapshot) => events.push(snapshot),
                other => panic!("only strip events arrive here, got {other:?}"),
            },
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(error) => panic!("could not drain the subscriber: {error}"),
        }
    }
    reader.get_mut().set_nonblocking(false).expect("blocking");
    events.sort_by_key(|snapshot| snapshot.output);
    events
}

/// Pin 1: the baseline, every output, on the tick and not before.
#[test]
fn subscribing_sends_every_outputs_snapshot_on_the_next_tick() {
    let mut fixture = Fixture::new();
    headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second output");
    fixture.open(1, None);
    fixture.open(2, None);
    let mut reader = subscribed(&mut fixture.state);
    assert!(drain(&mut reader).is_empty(), "nothing before the tick");
    assert!(fixture.state.column_events_pending());

    fixture.tick();
    let events = drain(&mut reader);
    assert_eq!(
        events,
        vec![
            fixture.expected(1, "headless"),
            fixture.expected(2, "headless-2")
        ]
    );
    assert_eq!(events[0].columns.len(), 2);
    assert_eq!(events[0].focused, Some(1));
    assert!(events[1].columns.is_empty());
    assert_eq!(events[1].focused, None);

    fixture.tick();
    assert!(drain(&mut reader).is_empty(), "a quiet tick sends nothing");
}

/// Pin 2: each kind of strip change sends one snapshot that agrees with
/// the core and with the `windows` query.
#[test]
fn opens_focus_stacking_and_switches_each_send_one_snapshot() {
    let mut fixture = Fixture::new();
    fixture.open(1, None);
    let mut reader = subscribed(&mut fixture.state);
    fixture.tick();
    assert_eq!(drain(&mut reader).len(), 1);

    let mut check = |fixture: &mut Fixture, what: &str| {
        fixture.tick();
        let events = drain(&mut reader);
        assert_eq!(events.len(), 1, "{what}: one event, got {events:?}");
        let snapshot = &events[0];
        assert_eq!(*snapshot, fixture.expected(1, "headless"), "{what}");
        // The query's tiled windows, one per column here unless stacked:
        // the widths and the focused column agree.
        let rows = fixture.queried(1, snapshot.workspace);
        let focused_width = rows.iter().find(|row| row.2).map(|row| row.1);
        if let Some(focused) = snapshot.focused {
            assert_eq!(
                Some(snapshot.columns[focused].width),
                focused_width,
                "{what}"
            );
        }
        let windows: usize = snapshot.columns.iter().map(|c| c.windows).sum();
        assert_eq!(windows, rows.len(), "{what}");
    };

    fixture.open(2, None);
    check(&mut fixture, "an open");
    fixture.state.act(Action::FocusColumn(Horizontal::Left));
    check(&mut fixture, "a focus move");
    fixture.state.act(Action::CycleColumnWidth);
    check(&mut fixture, "a width change");
    fixture.state.act(Action::ConsumeOrExpel(Horizontal::Right));
    check(&mut fixture, "stacking");
    let stacked = fixture.expected(1, "headless");
    assert_eq!(stacked.columns.len(), 1);
    assert_eq!(stacked.columns[0].windows, 2);
    fixture.open(3, None);
    check(&mut fixture, "another open");
    fixture.close(3);
    check(&mut fixture, "a close");
    fixture.state.act(Action::FocusWorkspace(Vertical::Down));
    check(&mut fixture, "a workspace switch");
    let switched = fixture.expected(1, "headless");
    assert_eq!(switched.workspace, 1);
    assert!(switched.columns.is_empty());
}

/// Pin 3: an `apply()` that changes nothing marks nothing.
#[test]
fn a_bare_apply_marks_nothing() {
    let mut fixture = Fixture::new();
    fixture.open(1, None);
    let mut reader = subscribed(&mut fixture.state);
    fixture.tick();
    drain(&mut reader);
    fixture.state.apply();
    assert!(!fixture.state.column_events_pending());
    fixture.tick();
    assert!(drain(&mut reader).is_empty());
}

/// Pin 4: churn is one event with the final state, and a revert is none.
#[test]
fn churn_coalesces_and_a_revert_sends_nothing() {
    let mut fixture = Fixture::new();
    fixture.open(1, None);
    let mut reader = subscribed(&mut fixture.state);
    fixture.tick();
    drain(&mut reader);

    for id in 2..12 {
        fixture.open(id, None);
    }
    fixture.tick();
    let events = drain(&mut reader);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].columns.len(), 11);
    assert_eq!(events[0], fixture.expected(1, "headless"));

    fixture.tick();
    assert!(drain(&mut reader).is_empty());
}

/// Pin 4, second half: focus that leaves and comes back before the tick
/// unmarks, and the tick sends nothing.
#[test]
fn a_change_reverted_before_the_tick_sends_nothing() {
    let mut fixture = Fixture::new();
    fixture.open(1, None);
    fixture.open(2, None);
    let mut reader = subscribed(&mut fixture.state);
    fixture.tick();
    let held = drain(&mut reader);
    // Two half columns fit the view: moving focus scrolls nothing.
    assert_eq!(held[0].view_x, 0);

    fixture.state.act(Action::FocusColumn(Horizontal::Left));
    assert!(fixture.state.column_events_pending(), "marked");
    fixture.state.act(Action::FocusColumn(Horizontal::Right));
    assert!(!fixture.state.column_events_pending(), "unmarked");
    fixture.tick();
    assert!(drain(&mut reader).is_empty());
}

/// Pin 5: a removed output is forgotten and never named again.
#[test]
fn a_removed_output_is_forgotten() {
    let mut fixture = Fixture::new();
    headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second output");
    fixture.open(1, Some(OutputId(2)));
    let mut reader = subscribed(&mut fixture.state);
    fixture.tick();
    drain(&mut reader);

    assert!(fixture.state.remove_output(OutputId(2)));
    fixture.tick();
    let events = drain(&mut reader);
    assert!(events.iter().all(|snapshot| snapshot.output != 2));
    assert!(
        fixture
            .state
            .columns_published
            .iter()
            .all(|entry| entry.output != 2)
    );
    assert!(
        fixture
            .state
            .column_names
            .iter()
            .all(|(output, _)| *output != 2),
        "the gone output's cached name is pruned"
    );
}

/// Pin 6: a second subscriber's baseline reaches both; the first reads a
/// snapshot equal to the one it holds.
#[test]
fn a_second_subscriber_gets_its_own_baseline() {
    let mut fixture = Fixture::new();
    fixture.open(1, None);
    let mut first = subscribed(&mut fixture.state);
    fixture.tick();
    let held = drain(&mut first);
    assert_eq!(held.len(), 1);

    let mut second = subscribed_as(&mut fixture.state, 8, vec![EventKind::Columns]);
    fixture.tick();
    assert_eq!(drain(&mut second), held);
    assert_eq!(drain(&mut first), held, "a repeat of what it holds");
}

/// Pin 7: another kind's subscriber sees none of this, and the last strip
/// subscriber leaving drops the marks.
#[test]
fn other_kinds_see_nothing_and_the_last_subscriber_leaving_drops_the_marks() {
    let mut fixture = Fixture::new();
    let mut lock = subscribed_as(&mut fixture.state, 9, vec![EventKind::Lock]);
    fixture.open(1, None);
    assert!(
        !fixture.state.column_events_pending(),
        "no strip subscriber"
    );

    let _reader = subscribed(&mut fixture.state);
    assert!(fixture.state.column_events_pending());
    fixture.state.drop_subscriber(7);
    assert!(!fixture.state.column_events_pending());
    fixture.tick();
    lock.get_mut().set_nonblocking(true).expect("non-blocking");
    let mut line = String::new();
    assert!(lock.read_line(&mut line).is_err(), "got {line:?}");
}

/// Protocol 15: each column carries its focused window's `app_id`, and a
/// window that changes its `app_id` sends a new snapshot (a bar recolors
/// the column).
#[test]
fn a_column_carries_its_windows_app_id_and_a_change_sends_a_snapshot() {
    let mut fixture = Fixture::new();
    fixture.state.world.handle_event(CoreEvent::WindowOpened {
        id: WindowId(1),
        info: WindowInfo {
            app_id: "foot".into(),
            ..WindowInfo::default()
        },
        output: None,
        focus: true,
    });
    fixture.state.apply();
    let mut reader = subscribed(&mut fixture.state);
    fixture.tick();
    let events = drain(&mut reader);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].columns[0].app_id, "foot");
    fixture.state.world.handle_event(CoreEvent::WindowChanged {
        id: WindowId(1),
        info: WindowInfo {
            app_id: "org.mozilla.firefox".into(),
            ..WindowInfo::default()
        },
    });
    fixture.state.apply();
    fixture.tick();
    let events = drain(&mut reader);
    assert_eq!(events.len(), 1, "an app_id change is a strip change");
    assert_eq!(events[0].columns[0].app_id, "org.mozilla.firefox");
    assert_eq!(events[0], fixture.expected(1, "headless"));
    // The same app_id again: nothing to send.
    fixture.state.world.handle_event(CoreEvent::WindowChanged {
        id: WindowId(1),
        info: WindowInfo {
            app_id: "org.mozilla.firefox".into(),
            ..WindowInfo::default()
        },
    });
    fixture.state.apply();
    fixture.tick();
    assert!(drain(&mut reader).is_empty());
}
