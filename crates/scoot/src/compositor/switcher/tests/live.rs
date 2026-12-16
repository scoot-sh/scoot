//! The switcher on a live headless `State`: windows filed straight into
//! the core (focus still reaches the history through `State::apply` and
//! `set_focus`, the path every real focus change takes), keys through the
//! real `State::key` path, actions through `handle_request`, timers driven
//! on an explicit clock.
//!
//! Like every live-`State` test module here, these need a writable
//! `$XDG_RUNTIME_DIR`: [`State::new`] binds a real listening socket.

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use scoot_core::{Action, Event as CoreEvent, Horizontal, OutputId, WindowId, WindowInfo};
use scoot_ipc::{
    EventKind, KeyCombo, Request, Response, ShellAction, SwitcherState, SwitcherStep, decode,
};
use smithay::backend::input::KeyState;
use smithay::input::keyboard::Keycode;

use super::super::{IPC_IDLE, Origin, SHOW_DELAY, Scope};
use crate::compositor::bind_repeat::{repeat_delay, repeat_interval};
use crate::compositor::decorations::Appearance;
use crate::compositor::headless;
use crate::compositor::input::keysym_named;
use crate::compositor::keybindings::{BindFlags, Bound, Modifiers};
use crate::compositor::test_support::{Harness, capture_logs, locker};

type Fixture = Harness<(), ()>;

fn fixture() -> Fixture {
    let mut fixture: Fixture = Harness::headless(Appearance::default(), 400);
    // No UI process in these tests unless one asks for it.
    fixture.state.switcher.settings.command.clear();
    fixture
}

/// Files window `id` into the core on the focused output, focused, the
/// way `open_window` does.
fn open(fixture: &mut Fixture, id: u64) -> WindowId {
    open_with(fixture, id, true)
}

fn open_with(fixture: &mut Fixture, id: u64, focus: bool) -> WindowId {
    let id = WindowId(id);
    fixture.state.switcher_window_opened(id);
    fixture.state.world.handle_event(CoreEvent::WindowOpened {
        id,
        info: WindowInfo {
            app_id: format!("app{}", id.0),
            title: format!("window {}", id.0),
            ..WindowInfo::default()
        },
        output: fixture.state.world.focused_output(),
        focus,
    });
    fixture.state.apply();
    id
}

/// Locks the session through a real lock client, the path every lock
/// takes (`lock_transition`), and waits until it holds.
fn lock(fixture: &mut Fixture) {
    let client = fixture.spawn(locker);
    fixture.wait_for_ack(client);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !fixture.state.session_lock.is_locked() {
        assert!(Instant::now() < deadline, "the lock never landed");
        fixture
            .event_loop
            .dispatch(Some(Duration::from_millis(5)), &mut fixture.state)
            .expect("a compositor dispatch");
    }
}

fn history(fixture: &Fixture) -> Vec<u64> {
    fixture.state.switcher.mru.iter().map(|id| id.0).collect()
}

fn code(fixture: &mut Fixture, key: &str) -> Keycode {
    fixture
        .state
        .keycode_for_combo(&KeyCombo {
            modifiers: vec![],
            key: key.into(),
        })
        .unwrap_or_else(|error| panic!("{key} resolves on the test keymap: {error}"))
}

fn press(fixture: &mut Fixture, key: &str) -> bool {
    let code = code(fixture, key);
    fixture.state.key(code, KeyState::Pressed).intercepted
}

fn release(fixture: &mut Fixture, key: &str) -> bool {
    let code = code(fixture, key);
    fixture.state.key(code, KeyState::Released).intercepted
}

fn tap(fixture: &mut Fixture, key: &str) {
    press(fixture, key);
    release(fixture, key);
}

fn focused(fixture: &Fixture) -> Option<u64> {
    fixture.state.focus.map(|id| id.0)
}

fn selected(fixture: &Fixture) -> Option<u64> {
    fixture.state.switcher.cycle.selected_id().map(|id| id.0)
}

fn act(fixture: &mut Fixture, action: scoot_ipc::Action) -> Response {
    fixture.state.handle_request(Request::Action(action))
}

fn switcher(fixture: &mut Fixture, step: SwitcherStep, window: Option<u64>) -> Response {
    act(fixture, scoot_ipc::Action::Switcher { step, window })
}

fn subscribe(fixture: &mut Fixture) -> BufReader<UnixStream> {
    let (server, client) = UnixStream::pair().expect("a socket pair");
    let response = fixture
        .state
        .subscribe(11, server, vec![EventKind::Switcher]);
    assert!(matches!(response, Response::Subscribed { .. }));
    client
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    BufReader::new(client)
}

fn drain(reader: &mut BufReader<UnixStream>) -> Vec<SwitcherState> {
    reader.get_mut().set_nonblocking(true).expect("nonblocking");
    let mut events = Vec::new();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => match decode::<Response>(&line).expect("a decodable event") {
                Response::Switcher(state) => events.push(state),
                other => panic!("only switcher events arrive here, got {other:?}"),
            },
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(error) => panic!("could not drain: {error}"),
        }
    }
    reader.get_mut().set_nonblocking(false).expect("blocking");
    events
}

/// Three windows opened in order: the history is newest first, and every
/// focus change -- a bind's action, IPC, a close refocusing -- moves the
/// window it lands on to the front.
#[test]
fn the_history_follows_every_focus_change() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    assert_eq!(history(&fixture), [3, 2, 1]);
    fixture.state.act(Action::FocusColumn(Horizontal::Left));
    assert_eq!(focused(&fixture), Some(2));
    assert_eq!(history(&fixture), [2, 3, 1]);
    act(&mut fixture, scoot_ipc::Action::FocusWindowId { id: 1 });
    assert_eq!(history(&fixture), [1, 2, 3]);
    // A window opened without focus joins at the back.
    open_with(&mut fixture, 4, false);
    assert_eq!(history(&fixture), [1, 2, 3, 4]);
    // Closing the focused window refocuses a neighbour, which moves up.
    fixture.state.remove_window(WindowId(1));
    let now = focused(&fixture).expect("a neighbour took focus");
    assert_eq!(history(&fixture)[0], now);
    assert!(!history(&fixture).contains(&1));
}

/// `windows` reports each window's rank, and `focus-recent N` focuses it.
#[test]
fn windows_report_their_rank_and_focus_recent_follows_it() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    let Response::Windows { windows } = fixture.state.handle_request(Request::Windows) else {
        panic!("windows answers a listing");
    };
    // Real windows only appear in the listing once the shell maps them;
    // these are core-only, so check the rank through the history instead
    // when the listing is empty.
    for window in &windows {
        assert_eq!(
            window.recent,
            fixture.state.switcher.mru.rank(WindowId(window.id))
        );
    }
    assert!(matches!(
        act(&mut fixture, scoot_ipc::Action::FocusRecent { n: 1 }),
        Response::Ok { .. }
    ));
    assert_eq!(focused(&fixture), Some(2));
    act(&mut fixture, scoot_ipc::Action::FocusRecent { n: 1 });
    assert_eq!(focused(&fixture), Some(3), "1 flips back");
    act(&mut fixture, scoot_ipc::Action::FocusRecent { n: 2 });
    assert_eq!(focused(&fixture), Some(1));
    // Past the end does nothing, and answers ok like an out-of-range index.
    assert!(matches!(
        act(&mut fixture, scoot_ipc::Action::FocusRecent { n: 99 }),
        Response::Ok { .. }
    ));
    assert_eq!(focused(&fixture), Some(1));
}

/// A quick Alt+Tab flips to the previous window, and never shows the UI:
/// the cycle closes before the show delay.
#[test]
fn an_alt_tab_tap_flips_to_the_previous_window_without_showing() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    let mut events = subscribe(&mut fixture);
    fixture.state.flush_switcher_baseline();
    let baseline = drain(&mut events);
    assert_eq!(baseline.len(), 1);
    assert!(!baseline[0].open);

    assert!(!press(&mut fixture, "Alt_L"), "the modifier is forwarded");
    assert!(press(&mut fixture, "Tab"), "the bind takes Tab");
    assert!(fixture.state.switcher.cycle.is_open());
    assert_eq!(selected(&fixture), Some(2));
    assert_eq!(focused(&fixture), Some(3), "focus waits for the release");
    assert!(release(&mut fixture, "Tab"), "and its release");
    release(&mut fixture, "Alt_L");
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(focused(&fixture), Some(2));
    assert_eq!(history(&fixture), [2, 3, 1]);

    let seen = drain(&mut events);
    assert_eq!(seen.len(), 2, "opened, closed: {seen:?}");
    assert!(seen[0].open && !seen[0].visible);
    let listed: Vec<u64> = seen[0]
        .windows
        .as_ref()
        .expect("an open carries the list")
        .iter()
        .map(|window| window.id)
        .collect();
    assert_eq!(listed, [3, 2, 1]);
    assert_eq!(seen[0].selected, Some(1));
    assert!(!seen[1].open && !seen[1].visible);
    assert_eq!(seen[1].committed, Some(2));
    assert!(seen.iter().all(|state| !state.visible), "never shown");

    // The next tap flips back.
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(3));
}

/// Held, Tab steps without moving focus; the UI shows once the cycle has
/// been open for the delay; releasing the modifier commits.
#[test]
fn a_held_cycle_steps_shows_after_the_delay_and_commits_on_release() {
    let mut fixture = fixture();
    for id in 1..=4 {
        open(&mut fixture, id);
    }
    let mut events = subscribe(&mut fixture);
    fixture.state.flush_switcher_baseline();
    drain(&mut events);
    // The cycle opens somewhere inside the key presses, so its show deadline
    // is at least `pressed + SHOW_DELAY` and at most `tapped + SHOW_DELAY`,
    // however long the presses took.
    let pressed = Instant::now();
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    tap(&mut fixture, "Tab");
    let tapped = Instant::now();
    assert_eq!(selected(&fixture), Some(2));
    assert_eq!(focused(&fixture), Some(4));
    // Before the deadline the timer shows nothing.
    fixture
        .state
        .note_switcher_timeout(pressed + SHOW_DELAY - Duration::from_millis(1));
    assert!(!fixture.state.switcher.cycle.is_visible());
    fixture.state.note_switcher_timeout(tapped + SHOW_DELAY);
    assert!(fixture.state.switcher.cycle.is_visible());
    let seen = drain(&mut events);
    // opened, step, visible
    assert_eq!(seen.len(), 3, "{seen:?}");
    assert!(seen[1].windows.is_none(), "a step carries no list");
    assert_eq!(seen[1].selected_id, Some(2));
    assert!(seen[2].visible);
    // Shift+Tab goes back, Shift alone does nothing.
    assert!(!press(&mut fixture, "Shift_L"));
    tap(&mut fixture, "Tab");
    release(&mut fixture, "Shift_L");
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "Shift is not the hold"
    );
    assert_eq!(selected(&fixture), Some(3));
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(3));
    assert!(fixture.state.switcher.timer.is_none(), "no timer is left");
}

#[test]
fn alt_shift_tab_opens_on_the_least_recent_window() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    press(&mut fixture, "Shift_L");
    tap(&mut fixture, "Tab");
    assert_eq!(selected(&fixture), Some(1));
    release(&mut fixture, "Shift_L");
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(1));
}

/// Super+Tab is the other default chord, and the arrows step too.
#[test]
fn super_tab_and_the_arrows() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Super_L");
    tap(&mut fixture, "Tab");
    assert!(press(&mut fixture, "Right"), "an arrow is the cycle's");
    release(&mut fixture, "Right");
    assert_eq!(selected(&fixture), Some(1));
    tap(&mut fixture, "Left");
    tap(&mut fixture, "Left");
    assert_eq!(selected(&fixture), Some(3));
    release(&mut fixture, "Super_L");
    assert_eq!(focused(&fixture), Some(3));
}

#[test]
fn escape_cancels_and_the_release_after_does_nothing() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    assert!(press(&mut fixture, "Escape"), "Escape is the cycle's");
    assert!(release(&mut fixture, "Escape"), "and so is its release");
    assert!(!fixture.state.switcher.cycle.is_open());
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(3));
    assert_eq!(history(&fixture), [3, 2, 1]);
}

/// `--nested`'s host keyboard leaving mid-cycle (the user Alt+Tabbed in
/// the host): the cycle is cancelled, not committed by the modifier release
/// the leave synthesizes, and every held key still comes up.
#[test]
fn losing_keyboard_focus_cancels_the_cycle_rather_than_committing_it() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    tap(&mut fixture, "Tab");
    assert_eq!(selected(&fixture), Some(1));
    fixture.state.keyboard_focus_lost();
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(focused(&fixture), Some(3), "the leave switched windows");
    assert_eq!(history(&fixture), [3, 2, 1]);
    assert!(fixture.state.held_keys.is_empty(), "Alt is still held");
    let modifiers = fixture
        .state
        .seat
        .get_keyboard()
        .expect("a keyboard")
        .modifier_state();
    assert!(!modifiers.alt, "the seat still believes Alt is down");
    // With no cycle open, a leave is only the releases.
    press(&mut fixture, "Alt_L");
    fixture.state.keyboard_focus_lost();
    assert!(fixture.state.held_keys.is_empty());
    assert_eq!(focused(&fixture), Some(3));
}

#[test]
fn return_commits_while_the_modifier_is_still_held() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    tap(&mut fixture, "Tab");
    assert!(press(&mut fixture, "Return"));
    assert_eq!(focused(&fixture), Some(1));
    release(&mut fixture, "Return");
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(1));
}

/// Any other key cancels the cycle and then goes where it would have: the
/// keyboard is never stuck behind a cycle.
#[test]
fn another_key_cancels_and_is_handled_as_usual() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    assert!(!press(&mut fixture, "q"), "Alt+q is forwarded");
    assert!(!fixture.state.switcher.cycle.is_open());
    release(&mut fixture, "q");
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(3));
}

/// Holding the modifier with no Tab does nothing at all.
#[test]
fn the_modifier_alone_opens_nothing() {
    let mut fixture = fixture();
    for id in 1..=2 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    assert!(!fixture.state.switcher.cycle.is_open());
    release(&mut fixture, "Alt_L");
    press(&mut fixture, "Super_L");
    release(&mut fixture, "Super_L");
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(focused(&fixture), Some(2));
}

/// No window: nothing opens, no event, no UI -- and the bind still takes
/// its Tab, as any bind does.
#[test]
fn zero_windows_open_nothing() {
    let mut fixture = fixture();
    fixture.state.switcher.settings.command = vec!["true".into()];
    let mut events = subscribe(&mut fixture);
    fixture.state.flush_switcher_baseline();
    drain(&mut events);
    press(&mut fixture, "Alt_L");
    assert!(press(&mut fixture, "Tab"));
    release(&mut fixture, "Tab");
    release(&mut fixture, "Alt_L");
    assert!(!fixture.state.switcher.cycle.is_open());
    assert!(drain(&mut events).is_empty());
    assert!(fixture.state.switcher.ui.pid().is_none(), "no UI started");
    assert!(matches!(
        switcher(&mut fixture, SwitcherStep::Next, None),
        Response::Ok { .. }
    ));
    assert!(!fixture.state.switcher.cycle.is_open());
}

/// One window: the cycle holds it, and committing focuses it again.
#[test]
fn one_window_cycles_onto_itself() {
    let mut fixture = fixture();
    open(&mut fixture, 1);
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    assert_eq!(selected(&fixture), Some(1));
    tap(&mut fixture, "Tab");
    assert_eq!(selected(&fixture), Some(1));
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(1));
}

/// A window closing mid-cycle leaves it: the selection stays on its window
/// or clamps, subscribers get the new list, and the last one closing
/// cancels the cycle.
#[test]
fn a_window_closing_mid_cycle_leaves_it() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    let mut events = subscribe(&mut fixture);
    fixture.state.flush_switcher_baseline();
    drain(&mut events);
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    tap(&mut fixture, "Tab"); // on 1
    drain(&mut events);
    fixture.state.remove_window(WindowId(1));
    assert_eq!(selected(&fixture), Some(2), "clamped onto the new last");
    let seen = drain(&mut events);
    assert_eq!(seen.len(), 1);
    let listed: Vec<u64> = seen[0]
        .windows
        .as_ref()
        .expect("a removal carries the new list")
        .iter()
        .map(|window| window.id)
        .collect();
    assert_eq!(listed, [3, 2]);
    // Focus moved (3 was focused and stays); the cycle holds.
    fixture.state.remove_window(WindowId(3));
    assert!(fixture.state.switcher.cycle.is_open());
    fixture.state.remove_window(WindowId(2));
    assert!(
        !fixture.state.switcher.cycle.is_open(),
        "emptied, so closed"
    );
    let closed = drain(&mut events);
    assert!(!closed.last().expect("a close event").open);
    assert_eq!(closed.last().unwrap().committed, None);
    // Releasing afterwards commits nothing.
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), None);
}

/// A lock arriving mid-cycle cancels it; while locked the binds forward
/// the key instead of opening one.
#[test]
fn a_lock_cancels_the_cycle_and_locked_binds_open_none() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    assert!(fixture.state.switcher.cycle.is_open());
    lock(&mut fixture);
    assert!(!fixture.state.switcher.cycle.is_open());
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(3), "nothing behind the lock moved");
    // Locked, the chord reaches the lock client instead.
    press(&mut fixture, "Alt_L");
    assert!(!press(&mut fixture, "Tab"), "forwarded to the lock screen");
    assert!(!fixture.state.switcher.cycle.is_open());
    release(&mut fixture, "Tab");
    release(&mut fixture, "Alt_L");
}

/// A switcher's output going away cancels it; another output's does not.
#[test]
fn removing_the_cycles_output_cancels_it() {
    let mut fixture = fixture();
    headless::add_output(&mut fixture.state, "headless-2", 400, 400).expect("a second output");
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    let on = fixture
        .state
        .world
        .focused_output()
        .expect("a focused output");
    let other = if on == OutputId(1) {
        OutputId(2)
    } else {
        OutputId(1)
    };
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    assert!(fixture.state.remove_output(other));
    assert!(fixture.state.switcher.cycle.is_open(), "another output");
    // Add it back so the cycle's own output is not the last one.
    headless::add_output(&mut fixture.state, "headless-3", 400, 400).expect("a third output");
    assert!(fixture.state.remove_output(on));
    assert!(!fixture.state.switcher.cycle.is_open());
    release(&mut fixture, "Alt_L");
}

/// An agent drives a cycle with no keyboard: it is visible at once, steps,
/// commits a named window, refuses a window outside it, and idles out.
#[test]
fn an_ipc_cycle_commits_only_when_told_and_idles_out() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    assert!(matches!(
        switcher(&mut fixture, SwitcherStep::Commit, None),
        Response::Error { .. }
    ));
    switcher(&mut fixture, SwitcherStep::Next, None);
    assert!(
        fixture.state.switcher.cycle.is_visible(),
        "IPC shows at once"
    );
    assert_eq!(fixture.state.switcher.cycle.origin(), Origin::Ipc);
    switcher(&mut fixture, SwitcherStep::Next, None);
    assert_eq!(selected(&fixture), Some(1));
    // No modifier to release: a key event changes nothing.
    tap(&mut fixture, "Shift_L");
    assert!(fixture.state.switcher.cycle.is_open());
    let Response::Switcher(state) = fixture.state.handle_request(Request::Switcher) else {
        panic!("the switcher query answers its state");
    };
    assert!(state.open && state.visible);
    assert_eq!(state.selected_id, Some(1));
    assert_eq!(state.windows.as_ref().map(Vec::len), Some(3));
    assert!(matches!(
        switcher(&mut fixture, SwitcherStep::Commit, Some(99)),
        Response::Error { .. }
    ));
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "a refusal changes nothing"
    );
    assert!(matches!(
        switcher(&mut fixture, SwitcherStep::Commit, Some(2)),
        Response::Ok { .. }
    ));
    assert_eq!(focused(&fixture), Some(2));

    // Idling out cancels, and only once the deadline passes.
    // The step stamps the deadline somewhere between `before` and `stepped`.
    let before = Instant::now();
    switcher(&mut fixture, SwitcherStep::Prev, None);
    let stepped = Instant::now();
    fixture
        .state
        .note_switcher_timeout(before + IPC_IDLE - Duration::from_millis(1));
    assert!(fixture.state.switcher.cycle.is_open());
    fixture.state.note_switcher_timeout(stepped + IPC_IDLE);
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(focused(&fixture), Some(2));
    assert!(fixture.state.switcher.timer.is_none());

    switcher(&mut fixture, SwitcherStep::Next, None);
    switcher(&mut fixture, SwitcherStep::Cancel, None);
    assert!(!fixture.state.switcher.cycle.is_open());
    assert!(matches!(
        switcher(&mut fixture, SwitcherStep::Cancel, None),
        Response::Ok { .. }
    ));
}

/// The query works while locked (read-only) and the actions are refused.
#[test]
fn locked_ipc_refuses_the_actions_and_answers_the_query() {
    let mut fixture = fixture();
    open(&mut fixture, 1);
    open(&mut fixture, 2);
    lock(&mut fixture);
    assert!(matches!(
        switcher(&mut fixture, SwitcherStep::Next, None),
        Response::Error { .. }
    ));
    assert!(matches!(
        act(&mut fixture, scoot_ipc::Action::FocusRecent { n: 1 }),
        Response::Error { .. }
    ));
    assert!(matches!(
        fixture.state.handle_request(Request::Switcher),
        Response::Switcher(SwitcherState { open: false, .. })
    ));
}

/// Holding Tab steps at the keyboard's repeat rate; the repeat dies with
/// the cycle, so a Tab still held after the modifier came up neither steps
/// nor opens a new cycle.
#[test]
fn a_held_tab_repeats_and_never_outlives_its_cycle() {
    let mut fixture = fixture();
    for id in 1..=5 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    press(&mut fixture, "Tab");
    // Read after the press, so the deadline the press armed has passed.
    let pressed_at = Instant::now();
    assert_eq!(selected(&fixture), Some(4));
    assert!(
        fixture
            .state
            .bind_repeat
            .as_ref()
            .is_some_and(|repeat| repeat.is_switcher_step()),
        "a switcher step repeats with no flag"
    );
    let first = pressed_at + repeat_delay();
    fixture.state.note_bind_repeat_timeout(first);
    assert_eq!(selected(&fixture), Some(3));
    fixture
        .state
        .note_bind_repeat_timeout(first + repeat_interval());
    assert_eq!(selected(&fixture), Some(2));
    // The modifier comes up with Tab still held: commit, and the repeat ends.
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(2));
    assert!(fixture.state.bind_repeat.is_none());
    fixture
        .state
        .note_bind_repeat_timeout(first + repeat_interval() * 2);
    assert!(!fixture.state.switcher.cycle.is_open(), "no new cycle");
    release(&mut fixture, "Tab");
}

/// A bind with no modifier has nothing to release: it flips at once.
#[test]
fn a_bare_key_bind_flips_at_once() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    fixture.state.keybindings.insert(
        Modifiers::default(),
        keysym_named("F12").expect("F12"),
        Bound::Shell(ShellAction::Switcher {
            step: SwitcherStep::Next,
            window: None,
        }),
        BindFlags::default(),
    );
    assert!(press(&mut fixture, "F12"));
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(focused(&fixture), Some(2));
    release(&mut fixture, "F12");
}

/// `scope = "workspace"` cycles the active workspace only; `"output"` the
/// focused output; `"all"` everything.
#[test]
fn the_scope_picks_the_windows() {
    let mut fixture = fixture();
    open(&mut fixture, 1);
    open(&mut fixture, 2);
    fixture
        .state
        .act(Action::MoveWindowToWorkspace(scoot_core::Vertical::Down));
    // Window 2 moved to workspace 1 and focus followed it there; open a
    // third on that workspace.
    open(&mut fixture, 3);
    let ids = |fixture: &Fixture| -> Vec<u64> {
        fixture
            .state
            .switcher
            .cycle
            .windows()
            .iter()
            .map(|id| id.0)
            .collect()
    };
    for (scope, expected) in [
        (Scope::All, vec![3, 2, 1]),
        (Scope::Output, vec![3, 2, 1]),
        (Scope::Workspace, vec![3, 2]),
    ] {
        fixture.state.switcher.settings.scope = scope;
        switcher(&mut fixture, SwitcherStep::Next, None);
        assert_eq!(ids(&fixture), expected, "{scope:?}");
        switcher(&mut fixture, SwitcherStep::Cancel, None);
    }
    // Committing a window on another workspace switches to it.
    fixture.state.switcher.settings.scope = Scope::All;
    switcher(&mut fixture, SwitcherStep::Prev, None);
    assert_eq!(selected(&fixture), Some(1));
    switcher(&mut fixture, SwitcherStep::Commit, None);
    assert_eq!(focused(&fixture), Some(1));
    let output = fixture.state.world.focused_output().unwrap();
    assert_eq!(fixture.state.world.workspaces(output).unwrap().active, 0);
}

/// The UI client starts once, on the first cycle, and not again while it
/// lives; with no command none starts; a missing program is one warning.
#[test]
fn the_ui_starts_once_and_a_missing_one_warns_once() {
    let mut fixture = fixture();
    open(&mut fixture, 1);
    open(&mut fixture, 2);
    fixture.state.switcher.settings.command = vec!["sleep".into(), "30".into()];
    switcher(&mut fixture, SwitcherStep::Next, None);
    let pid = fixture.state.switcher.ui.pid().expect("the UI started");
    assert!(fixture.state.spawned_children.contains(&pid));
    switcher(&mut fixture, SwitcherStep::Cancel, None);
    switcher(&mut fixture, SwitcherStep::Next, None);
    assert_eq!(fixture.state.switcher.ui.pid(), Some(pid), "not twice");
    switcher(&mut fixture, SwitcherStep::Cancel, None);
    let _ = std::process::Command::new("kill")
        .arg(pid.to_string())
        .status();

    let mut fixture = self::fixture();
    open(&mut fixture, 1);
    fixture.state.switcher.settings.command = vec!["/nonexistent/scoot-switcher-ui".into()];
    let ((), logs) = capture_logs(|| {
        switcher(&mut fixture, SwitcherStep::Next, None);
        switcher(&mut fixture, SwitcherStep::Cancel, None);
    });
    assert!(
        logs.contains("could not start the window switcher UI"),
        "{logs}"
    );
    assert!(
        fixture.state.switcher.cycle.serial() > 0,
        "the switcher worked without its UI"
    );
}

/// Stepping an open cycle with no subscriber, and a focus change into the
/// history, allocate nothing.
#[test]
fn steps_and_focus_bookkeeping_allocate_nothing() {
    let mut fixture = fixture();
    for id in 1..=8 {
        open(&mut fixture, id);
    }
    switcher(&mut fixture, SwitcherStep::Next, None);
    let state = &mut fixture.state;
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for round in 0..200u64 {
            state.switcher_step(super::super::Direction::Next, Origin::Ipc);
            state.switcher_step(super::super::Direction::Prev, Origin::Ipc);
            state.switcher_focused(WindowId(round % 8 + 1));
            let modifiers = smithay::input::keyboard::ModifiersState::default();
            state.switcher_check_release(&modifiers);
        }
    });
    assert_eq!(allocations, 0);
    // With no cycle open, the key path's switcher checks are a bool.
    switcher(&mut fixture, SwitcherStep::Cancel, None);
    let state = &mut fixture.state;
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for _ in 0..200 {
            let modifiers = smithay::input::keyboard::ModifiersState::default();
            state.switcher_check_release(&modifiers);
            state.switcher_cancel();
        }
    });
    assert_eq!(allocations, 0);
}

/// A subscriber started mid-cycle gets the whole state, list included.
#[test]
fn a_subscriber_started_mid_cycle_gets_the_whole_state() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    switcher(&mut fixture, SwitcherStep::Next, None);
    let mut events = subscribe(&mut fixture);
    assert!(drain(&mut events).is_empty(), "nothing before the tick");
    fixture.state.flush_switcher_baseline();
    let seen = drain(&mut events);
    assert_eq!(seen.len(), 1);
    assert!(seen[0].open && seen[0].visible);
    assert_eq!(seen[0].windows.as_ref().map(Vec::len), Some(3));
    assert_eq!(
        seen[0].output,
        fixture.state.world.focused_output().map(|o| o.0)
    );
    let first = &seen[0].windows.as_ref().unwrap()[0];
    assert_eq!(first.app_id, "app3");
    assert_eq!(first.title, "window 3");
    assert_eq!(first.columns, 3);
    assert_eq!(first.column, Some(2));
    // A second flush owes nothing.
    fixture.state.flush_switcher_baseline();
    assert!(drain(&mut events).is_empty());
}

/// An agent stepping a cycle the keyboard opened and already showed takes
/// it over. Showing it dropped the cycle's timer, so the step has to start
/// one: without it the cycle would never idle out.
#[test]
fn an_ipc_step_on_a_shown_keyboard_cycle_starts_its_idle_timer() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    // The cycle opened inside the tap, so it is due by now + SHOW_DELAY
    // however long the keys took.
    let tapped = Instant::now();
    fixture.state.note_switcher_timeout(tapped + SHOW_DELAY);
    assert!(fixture.state.switcher.cycle.is_visible());
    assert!(
        fixture.state.switcher.timer.is_none(),
        "shown: no timer left"
    );

    switcher(&mut fixture, SwitcherStep::Next, None);
    assert_eq!(fixture.state.switcher.cycle.origin(), Origin::Ipc);
    assert!(fixture.state.switcher.cycle.is_visible());
    assert!(
        fixture.state.switcher.timer.is_some(),
        "nothing will close the cycle"
    );
    release(&mut fixture, "Alt_L");
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "an IPC cycle does not commit on a release"
    );
    fixture
        .state
        .note_switcher_timeout(Instant::now() + IPC_IDLE + Duration::from_secs(1));
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(focused(&fixture), Some(3), "idling out moves nothing");
}

/// An agent stepping a cycle the keyboard opened but has not shown yet
/// takes it over: it shows at once, outlives the modifier's release and
/// idles out at the IPC deadline, not before.
#[test]
fn an_ipc_step_on_a_hidden_keyboard_cycle_shows_it_and_idles_out() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    assert!(!fixture.state.switcher.cycle.is_visible());
    let before = Instant::now();
    switcher(&mut fixture, SwitcherStep::Next, None);
    assert_eq!(fixture.state.switcher.cycle.origin(), Origin::Ipc);
    assert!(fixture.state.switcher.cycle.is_visible());
    release(&mut fixture, "Alt_L");
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "an IPC cycle does not commit on a release"
    );
    assert!(fixture.state.switcher.timer.is_some());
    // The step ran after `before`, so its deadline is no earlier than
    // before + IPC_IDLE however long the step took.
    fixture
        .state
        .note_switcher_timeout(before + IPC_IDLE - Duration::from_millis(1));
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "idled out before its deadline"
    );
    fixture
        .state
        .note_switcher_timeout(Instant::now() + IPC_IDLE + Duration::from_secs(1));
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(focused(&fixture), Some(3), "idling out moves nothing");
}

/// A switcher rebound to a key the cycle does not know by itself steps the
/// open cycle instead of reopening it: every window is reachable, the cycle
/// number stays, and Shift turns the bind around.
#[test]
fn a_rebound_switcher_key_steps_the_open_cycle() {
    let mut fixture = fixture();
    for id in 1..=4 {
        open(&mut fixture, id);
    }
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    fixture.state.keybindings.insert(
        alt,
        keysym_named("grave").expect("grave"),
        Bound::Shell(ShellAction::Switcher {
            step: SwitcherStep::Next,
            window: None,
        }),
        BindFlags::default(),
    );
    press(&mut fixture, "Alt_L");
    assert!(press(&mut fixture, "grave"));
    release(&mut fixture, "grave");
    let serial = fixture.state.switcher.cycle.serial();
    let mut seen = vec![selected(&fixture).unwrap()];
    for _ in 0..3 {
        tap(&mut fixture, "grave");
        seen.push(selected(&fixture).unwrap());
    }
    assert_eq!(fixture.state.switcher.cycle.serial(), serial, "one cycle");
    assert_eq!(seen, [3, 2, 1, 4], "every window reachable, wrapping");
    press(&mut fixture, "Shift_L");
    tap(&mut fixture, "grave");
    release(&mut fixture, "Shift_L");
    assert_eq!(selected(&fixture), Some(1), "Shift reverses the bind");
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "Shift is not the hold"
    );
    release(&mut fixture, "Alt_L");
    assert_eq!(focused(&fixture), Some(1));
}

/// A user pressing Alt+Tab while an agent's cycle is open takes it over: it
/// becomes a keyboard cycle and commits when Alt comes up. A bare Tab
/// steps it and leaves it the agent's.
#[test]
fn a_held_key_takes_an_ipc_cycle_over() {
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    switcher(&mut fixture, SwitcherStep::Next, None);
    tap(&mut fixture, "Tab");
    assert_eq!(fixture.state.switcher.cycle.origin(), Origin::Ipc);
    assert_eq!(selected(&fixture), Some(1));
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    assert!(matches!(
        fixture.state.switcher.cycle.origin(),
        Origin::Keyboard { .. }
    ));
    assert_eq!(selected(&fixture), Some(3));
    release(&mut fixture, "Alt_L");
    assert!(
        !fixture.state.switcher.cycle.is_open(),
        "the release commits"
    );
    assert_eq!(focused(&fixture), Some(3));
}

/// A UI that exits right after every start is started at most
/// `MAX_QUICK_EXITS` times, then not again until a reload resets it.
#[test]
fn a_ui_that_keeps_dying_young_stops_being_restarted() {
    use super::super::ui::{MAX_QUICK_EXITS, RESPAWN_INTERVAL};
    let mut fixture = fixture();
    fixture.state.switcher.settings.command = vec!["true".into()];
    let start = Instant::now();
    let mut starts = 0;
    for round in 0..(MAX_QUICK_EXITS + 3) {
        let now = start + (RESPAWN_INTERVAL + Duration::from_millis(100)) * round;
        let before = fixture.state.switcher.ui.pid();
        fixture.state.ensure_switcher_ui(now);
        if let Some(pid) = fixture.state.switcher.ui.pid()
            && Some(pid) != before
        {
            starts += 1;
            let deadline = Instant::now() + Duration::from_secs(10);
            while fixture.state.spawned_children.contains(&pid) {
                assert!(Instant::now() < deadline, "the child never exited");
                std::thread::sleep(Duration::from_millis(5));
                fixture.state.reap_children();
            }
        }
    }
    assert_eq!(starts, MAX_QUICK_EXITS, "started until it gave up");
    assert!(fixture.state.switcher.ui.gave_up());
    fixture.state.switcher.ui.reset();
    fixture
        .state
        .ensure_switcher_ui(start + Duration::from_secs(600));
    assert!(
        fixture.state.switcher.ui.pid().is_some(),
        "a reload retries"
    );
}

/// The event line serialized from live state says what the owned state
/// says, and a step carries only the selection.
#[test]
fn the_borrowed_event_matches_the_owned_state() {
    use super::super::Emit;
    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    switcher(&mut fixture, SwitcherStep::Next, None);
    let full = fixture.state.switcher_line(Emit::Full);
    assert_eq!(
        decode::<Response>(&full).expect("decodes"),
        Response::Switcher(fixture.state.switcher_state())
    );
    let Response::Switcher(step) =
        decode::<Response>(&fixture.state.switcher_line(Emit::Step)).expect("decodes")
    else {
        panic!("a switcher event");
    };
    assert!(step.windows.is_none() && step.output.is_none() && step.output_name.is_none());
    assert_eq!(step.selected_id, Some(2));
    switcher(&mut fixture, SwitcherStep::Cancel, None);
    let Response::Switcher(closed) =
        decode::<Response>(&fixture.state.switcher_line(Emit::Closed(Some(WindowId(2)))))
            .expect("decodes")
    else {
        panic!("a switcher event");
    };
    assert!(!closed.open);
    assert_eq!(closed.committed, Some(2));
}

/// With a subscriber -- every default session, where the UI subscribes --
/// a step, a show and an open allocate nothing once the event buffer is
/// warm, and a socket that takes the line copies nothing per subscriber.
#[test]
fn subscribed_steps_and_opens_allocate_nothing() {
    let mut fixture = fixture();
    for id in 1..=8 {
        open(&mut fixture, id);
    }
    let mut events = subscribe(&mut fixture);
    fixture.state.flush_switcher_baseline();
    // Warm: one open grows the event buffer to the list's size.
    switcher(&mut fixture, SwitcherStep::Next, None);
    switcher(&mut fixture, SwitcherStep::Cancel, None);
    drain(&mut events);
    // An open: the list goes out from the warm buffer; what allocates is
    // the one calloop timer source the open cycle holds (its boxed
    // dispatcher and slot), nothing per window.
    let state = &mut fixture.state;
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        state.switcher_step(super::super::Direction::Next, Origin::Ipc);
    });
    assert!(
        allocations <= 2,
        "an open allocates only its timer source, got {allocations}"
    );
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for _ in 0..50 {
            state.switcher_step(super::super::Direction::Next, Origin::Ipc);
        }
    });
    assert_eq!(allocations, 0, "subscribed IPC steps");
    let seen = drain(&mut events);
    assert_eq!(seen.len(), 51);
    assert!(seen[0].windows.as_ref().is_some_and(|w| w.len() == 8));
    let seen = &seen[1..];
    assert!(seen.iter().all(|state| state.windows.is_none()));
    fixture.state.switcher_cancel();
    drain(&mut events);
    // A keyboard cycle stepped and shown through the real key path. The
    // seat's own key processing allocates on every press, bound or not
    // (Smithay's `KeyboardHandle::input`, before scoot's filter runs): the
    // baseline is an unbound key's press, and a switcher step must cost no
    // more than it.
    let plain = code(&mut fixture, "a");
    fixture.state.key(plain, KeyState::Pressed);
    fixture.state.key(plain, KeyState::Released);
    let state = &mut fixture.state;
    let ((), baseline) = scootbg_mem::count_allocations(|| {
        for _ in 0..20 {
            state.key(plain, KeyState::Pressed);
            state.key(plain, KeyState::Released);
        }
    });
    press(&mut fixture, "Alt_L");
    tap(&mut fixture, "Tab");
    let opened_at = Instant::now();
    drain(&mut events);
    let tab = code(&mut fixture, "Tab");
    let state = &mut fixture.state;
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for _ in 0..20 {
            state.key(tab, KeyState::Pressed);
            state.key(tab, KeyState::Released);
        }
        state.note_switcher_timeout(opened_at + SHOW_DELAY + Duration::from_millis(5));
    });
    assert_eq!(
        allocations, baseline,
        "a subscribed switcher step and the show add nothing to a plain key press"
    );
    assert_eq!(drain(&mut events).len(), 21);
    release(&mut fixture, "Alt_L");
}

/// A look change mid-fade: the cards' `ring` is the look's ring, not the
/// fade frame `State::appearance` holds for drawing. scootlaunch keeps
/// what an open sends for the whole cycle and fade frames send nothing,
/// so a mixed color would stay on its cards after the rings land.
#[test]
fn the_switcher_reports_the_looks_ring_not_a_fade_frame() {
    use super::super::Emit;
    use crate::compositor::chrome_fade::Chrome;
    use crate::compositor::decorations::Color;

    let mut fixture = fixture();
    for id in 1..=3 {
        open(&mut fixture, id);
    }
    let from = Chrome {
        active: Color::new(0.0, 0.0, 1.0, 1.0),
        inactive: Color::new(0.2, 0.2, 0.2, 1.0),
        tint: 0.0,
        glow: 0.0,
    };
    let to = Chrome {
        active: Color::new(1.0, 0.0, 0.0, 1.0),
        inactive: Color::new(0.8, 0.8, 0.8, 1.0),
        tint: 0.6,
        glow: 0.0,
    };
    from.write(&mut fixture.state.appearance);
    let paper = [Color::new(0.1, 0.1, 0.1, 1.0); 2];
    let fade = scoot_rt::fade::Fade::new(10_000, scoot_rt::fade::Easing::Linear).expect("a fade");
    fixture
        .state
        .retarget_chrome(from, to, true, paper, Some(fade));
    // A frame partway in: the drawn ring is a mix of the two.
    fixture
        .state
        .advance_chrome_fade(Instant::now() + Duration::from_secs(3));
    assert!(fixture.state.chrome_fade.is_some(), "still fading");
    assert_ne!(Chrome::of(&fixture.state.appearance), to);
    assert_ne!(Chrome::of(&fixture.state.appearance), from);

    switcher(&mut fixture, SwitcherStep::Next, None);
    let rings = |state: &SwitcherState| -> Vec<(String, String)> {
        state
            .windows
            .as_ref()
            .expect("an open cycle lists its windows")
            .iter()
            .map(|window| (window.app_id.clone(), window.ring.clone()))
            .collect()
    };
    let queried = rings(&fixture.state.switcher_state());
    let Response::Switcher(event) =
        decode::<Response>(&fixture.state.switcher_line(Emit::Full)).expect("decodes")
    else {
        panic!("a switcher event");
    };
    let sent = rings(&event);

    // What the same cards say once the fade has landed on the look.
    fixture.state.land_chrome_fade();
    assert_eq!(Chrome::of(&fixture.state.appearance), to);
    let landed = rings(&fixture.state.switcher_state());
    assert_eq!(queried, landed, "the `switcher` request mid-fade");
    assert_eq!(sent, landed, "the switcher event mid-fade");
}
