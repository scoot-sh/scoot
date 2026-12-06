//! Tests for `[lock]`: the lock command, its triggers, and the idle timer.
//!
//! The command is `touch MARKER` (or `sleep`, where a test needs a locker
//! that stays up without locking), so "the lock command ran" is a file on
//! disk, not a flag in the compositor. Locks are real: a `test_support`
//! locker client takes `ext_session_lock_v1`, and inhibitors are real
//! `zwp_idle_inhibitor_v1` objects from a client, because `is_locked` and
//! `is_inhibited` are defined by live protocol objects.
//!
//! The idle timer runs for real where a test asserts it fires (100 ms
//! timeouts, polled with deadlines), and through the synthetic clock of
//! `restart_idle_lock` / `note_idle_lock_timeout` where a test asserts
//! *when* it fires.
//!
//! Like the other live-`State` suites, these need a writable
//! `$XDG_RUNTIME_DIR`.

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use scoot_ipc::{Action, Request, Response};
use smithay::backend::input::KeyState;
use smithay::input::keyboard::Keycode;
use smithay::reexports::calloop::timer::TimeoutAction;
use smithay::wayland::session_lock::SessionLockHandler;
use wayland_client::protocol::{wl_compositor, wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1, zwp_idle_inhibitor_v1,
};

use super::*;
use crate::compositor::decorations::Appearance;
use crate::compositor::test_support::{
    Harness, assert_marker_never_appears, locker, marker_path, wait_for_marker,
};

/// The idle timeout the timer-driven tests use: long enough that nothing
/// fires inside one dispatch, short enough to keep the suite fast.
const IDLE: Duration = Duration::from_millis(100);
/// How long "nothing fires" is watched: three full timeouts.
const HOLD: Duration = Duration::from_millis(300);
/// The bound on anything that must happen.
const PATIENCE: Duration = Duration::from_secs(10);
/// `KEY_LEFTMETA` and `KEY_ESC` as xkb keycodes (evdev + 8).
const SUPER_L: u32 = 125 + 8;
const ESCAPE: u32 = 1 + 8;

/// A `touch` of a fresh marker: what "the lock command ran" leaves behind.
fn touch_command(tag: &str) -> (PathBuf, Vec<String>) {
    let path = marker_path(tag);
    let command = vec!["touch".to_owned(), path.display().to_string()];
    (path, command)
}

fn configure<S, A>(harness: &mut Harness<S, A>, command: Vec<String>, idle_timeout: Duration) {
    harness.state.lock_command.settings = LockSettings {
        command,
        idle_timeout,
    };
}

/// Dispatches until `done` holds, failing the test past [`PATIENCE`].
fn dispatch_until<S, A>(harness: &mut Harness<S, A>, what: &str, done: impl Fn(&State) -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done(&harness.state) {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        harness
            .event_loop
            .dispatch(Some(Duration::from_millis(5)), &mut harness.state)
            .expect("a compositor dispatch");
    }
}

/// Dispatches for `duration`, so real timers get to fire.
fn dispatch_for<S, A>(harness: &mut Harness<S, A>, duration: Duration) {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        harness
            .event_loop
            .dispatch(Some(Duration::from_millis(5)), &mut harness.state)
            .expect("a compositor dispatch");
    }
}

/// Dispatches until `path` exists (the command ran), then removes it.
fn dispatch_until_marker<S, A>(harness: &mut Harness<S, A>, path: &Path) {
    dispatch_until(harness, "the lock command to run", |_| path.exists());
    let _ = std::fs::remove_file(path);
}

/// Takes the session lock with a real client and waits until it lands.
fn lock_session(harness: &mut Harness<(), ()>) -> usize {
    let client = harness.spawn(locker);
    harness.wait_for_ack(client);
    dispatch_until(harness, "the session lock", |state| {
        state.session_lock.is_locked()
    });
    client
}

/// Presses and releases Super+Escape, the default lock bind, reporting
/// whether a keybinding took the press.
fn press_super_escape(state: &mut State) -> bool {
    state.key(Keycode::new(SUPER_L), KeyState::Pressed);
    let intercepted = state
        .key(Keycode::new(ESCAPE), KeyState::Pressed)
        .intercepted;
    state.key(Keycode::new(ESCAPE), KeyState::Released);
    state.key(Keycode::new(SUPER_L), KeyState::Released);
    intercepted
}

/// Kills and reaps a child the test started through the lock command.
fn kill_child(state: &mut State, pid: u32) {
    // SAFETY: a plain signal to a pid this test spawned and has not reaped.
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGKILL);
    }
    let deadline = Instant::now() + PATIENCE;
    while state.spawned_children.contains(&pid) {
        assert!(
            Instant::now() < deadline,
            "the killed locker was never reaped"
        );
        state.reap_children();
        std::thread::sleep(Duration::from_millis(5));
    }
}

// --- The command --------------------------------------------------------

#[test]
fn the_lock_action_runs_the_command() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("lock-action");
    configure(&mut harness, command, Duration::ZERO);

    assert_eq!(
        harness.state.handle_request(Request::Action(Action::Lock)),
        Response::Ok { locked: false }
    );
    wait_for_marker(&marker);
}

#[test]
fn the_default_bind_runs_the_command_unlocked() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("lock-bind");
    configure(&mut harness, command, Duration::ZERO);

    assert!(
        press_super_escape(&mut harness.state),
        "Super+Escape is the default lock bind"
    );
    wait_for_marker(&marker);
}

/// A double press, or the idle timer racing a key: one locker, not two.
/// A locker that exits (here: is killed) without locking lets the next
/// lock start another.
#[test]
fn a_second_lock_while_the_locker_starts_runs_nothing() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    configure(
        &mut harness,
        vec!["sleep".to_owned(), "30".to_owned()],
        Duration::ZERO,
    );

    harness.state.run_lock_command().expect("the locker starts");
    let (first, _) = harness
        .state
        .lock_command
        .starting
        .expect("a locker starting");
    harness
        .state
        .run_lock_command()
        .expect("a no-op, not an error");
    assert_eq!(
        harness.state.spawned_children.len(),
        1,
        "a second lock while the first locker starts must not start another"
    );

    kill_child(&mut harness.state, first);
    harness
        .state
        .run_lock_command()
        .expect("a fresh locker starts");
    let (second, _) = harness
        .state
        .lock_command
        .starting
        .expect("a locker starting");
    assert_ne!(first, second, "the exited locker was replaced");
    kill_child(&mut harness.state, second);
}

/// A locker that hangs without locking must not disable locking for the
/// rest of the session: past the grace, the next lock starts another.
#[test]
fn a_locker_stuck_past_the_grace_is_not_waited_on() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    configure(
        &mut harness,
        vec!["sleep".to_owned(), "30".to_owned()],
        Duration::ZERO,
    );
    harness.state.run_lock_command().expect("the locker starts");
    let (stuck, _) = harness
        .state
        .lock_command
        .starting
        .expect("a locker starting");
    // Backdate the start past the grace instead of sleeping through it.
    let long_ago = Instant::now()
        .checked_sub(STARTING_GRACE + Duration::from_secs(1))
        .expect("a clock this far past its epoch");
    harness.state.lock_command.starting = Some((stuck, long_ago));

    harness
        .state
        .run_lock_command()
        .expect("a fresh locker starts");
    let (fresh, _) = harness
        .state
        .lock_command
        .starting
        .expect("a locker starting");
    assert_ne!(stuck, fresh);
    assert_eq!(harness.state.spawned_children.len(), 2);
    kill_child(&mut harness.state, stuck);
    kill_child(&mut harness.state, fresh);
}

/// Not installed, not on `PATH`: the IPC action says so at once, nothing is
/// left half-started, and the next lock tries again.
#[test]
fn a_command_that_cannot_start_is_an_error_and_the_next_lock_retries() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    configure(
        &mut harness,
        vec!["/nonexistent/scoot-test-no-such-locker".to_owned()],
        Duration::ZERO,
    );

    let Response::Error { message } = harness.state.handle_request(Request::Action(Action::Lock))
    else {
        panic!("a command that cannot start must answer an error");
    };
    assert!(
        message.contains("scoot-test-no-such-locker") && message.contains("did not start"),
        "{message}"
    );
    assert!(harness.state.lock_command.starting.is_none());
    assert!(harness.state.spawned_children.is_empty());

    let (marker, command) = touch_command("lock-retry");
    harness.state.lock_command.settings.command = command;
    harness
        .state
        .run_lock_command()
        .expect("the fixed command starts");
    wait_for_marker(&marker);
}

// --- While locked ---------------------------------------------------------

/// Locked by a live locker: the action is a no-op that answers `ok`, the
/// bind reaches the lock screen instead, and nothing runs.
#[test]
fn locking_a_locked_session_runs_nothing() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("lock-locked");
    configure(&mut harness, command, Duration::ZERO);
    lock_session(&mut harness);

    assert_eq!(
        harness.state.handle_request(Request::Action(Action::Lock)),
        Response::Ok { locked: true }
    );
    assert!(
        matches!(
            harness
                .state
                .handle_request(Request::Action(Action::CloseFocused)),
            Response::Error { .. }
        ),
        "every other action stays refused while locked"
    );
    assert!(
        !press_super_escape(&mut harness.state),
        "the lock bind must reach the lock screen, not fire"
    );
    assert_marker_never_appears(&marker);
}

/// The locker died with the session locked (the red screen): the bind and
/// the action both start the configured locker, which takes the lock over.
#[test]
fn an_abandoned_lock_runs_the_command_to_take_it_over() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("lock-abandoned");
    configure(&mut harness, command, Duration::ZERO);
    let client = lock_session(&mut harness);
    harness.disconnect(client);
    dispatch_until(&mut harness, "the lock to read abandoned", |state| {
        state.session_lock.abandoned()
    });
    assert!(
        harness.state.session_lock.is_locked(),
        "a dead locker never unlocks"
    );

    assert!(
        press_super_escape(&mut harness.state),
        "over an abandoned lock the lock bind fires"
    );
    wait_for_marker(&marker);

    // `touch` exits at once, so the guard does not hold the next one back
    // once it is reaped (directly: the harness installs no `SIGCHLD` handler).
    let deadline = Instant::now() + PATIENCE;
    while !harness.state.spawned_children.is_empty() {
        assert!(Instant::now() < deadline, "the touch was never reaped");
        harness.state.reap_children();
        std::thread::sleep(Duration::from_millis(5));
    }
    // A fresh marker, so this wait can only pass on the second run.
    let (second, command) = touch_command("lock-abandoned-ipc");
    harness.state.lock_command.settings.command = command;
    assert_eq!(
        harness.state.handle_request(Request::Action(Action::Lock)),
        Response::Ok { locked: true }
    );
    wait_for_marker(&second);
}

/// A takeover is an accepted lock too: the guard forgets the locker that
/// was starting, so a later abandon is not waited out on a stale pid.
#[test]
fn a_takeover_clears_the_starting_locker() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    configure(
        &mut harness,
        vec!["sleep".to_owned(), "30".to_owned()],
        Duration::ZERO,
    );
    let first = lock_session(&mut harness);
    harness.disconnect(first);
    dispatch_until(&mut harness, "the lock to read abandoned", |state| {
        state.session_lock.abandoned()
    });
    harness.state.run_lock_command().expect("the locker starts");
    let pid = harness
        .state
        .lock_command
        .starting
        .expect("a locker starting")
        .0;

    // The takeover comes from a test client standing in for that locker.
    let second = harness.spawn(locker);
    harness.wait_for_ack(second);
    dispatch_until(&mut harness, "the takeover", |state| {
        !state.session_lock.abandoned()
    });
    assert!(
        harness.state.lock_command.starting.is_none(),
        "an accepted takeover ends the starting guard"
    );
    kill_child(&mut harness.state, pid);
}

// --- The idle timer -------------------------------------------------------

#[test]
fn a_quiet_seat_runs_the_lock_command_after_the_idle_timeout() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-quiet");
    configure(&mut harness, command, IDLE);

    harness.state.announce_activity();
    dispatch_until_marker(&mut harness, &marker);
    assert!(
        harness.state.lock_command.timer.is_none(),
        "a firing that locked drops its timer"
    );
}

/// Input pushes the deadline: an early firing re-arms for the rest rather
/// than locking, and only a firing past the newest deadline locks.
#[test]
fn input_pushes_the_idle_lock_back() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-pushed");
    let timeout = Duration::from_secs(60);
    configure(&mut harness, command, timeout);

    let start = Instant::now();
    harness.state.restart_idle_lock(start);
    // Input half-way through.
    harness.state.restart_idle_lock(start + timeout / 2);
    match harness.state.note_idle_lock_timeout(start + timeout) {
        TimeoutAction::ToDuration(rest) => assert_eq!(rest, timeout / 2),
        _ => panic!("an early firing must re-arm for the rest of the period"),
    }
    assert!(!marker.exists());
    assert!(matches!(
        harness
            .state
            .note_idle_lock_timeout(start + timeout + timeout / 2),
        TimeoutAction::Drop
    ));
    wait_for_marker(&marker);
}

/// Per input event, a live timer costs a store and no new source: the
/// registration token survives any number of events.
#[test]
fn input_reuses_the_live_idle_timer() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    configure(
        &mut harness,
        vec!["true".to_owned()],
        Duration::from_secs(60),
    );

    harness.state.announce_activity();
    let token = harness.state.lock_command.timer.expect("a timer");
    for _ in 0..100 {
        harness.state.announce_activity();
    }
    assert_eq!(harness.state.lock_command.timer, Some(token));
}

#[test]
fn idle_locking_off_arms_nothing() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    harness.state.announce_activity();
    assert!(harness.state.lock_command.timer.is_none());
    assert!(harness.state.lock_command.deadline.is_none());
}

/// Locked: the lock stops the count, input arms nothing, and a firing --
/// even one whose deadline raced the lock -- locks nothing.
#[test]
fn the_idle_timer_does_nothing_while_locked() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-locked");
    // Long, so the real timer cannot fire while the lock lands; the firing
    // below is driven by hand.
    configure(&mut harness, command, Duration::from_secs(60));
    harness.state.announce_activity();
    lock_session(&mut harness);
    assert!(
        harness.state.lock_command.deadline.is_none(),
        "the lock stops the count"
    );

    harness.state.announce_activity();
    assert!(
        harness.state.lock_command.deadline.is_none(),
        "typing at the lock screen counts nothing"
    );
    let now = Instant::now();
    harness.state.lock_command.deadline = Some(now);
    assert!(matches!(
        harness
            .state
            .note_idle_lock_timeout(now + Duration::from_secs(1)),
        TimeoutAction::Drop
    ));
    assert_marker_never_appears(&marker);
}

/// An abandoned lock is still locked: the idle timer never starts a locker
/// to take it over (only the bind and IPC do), though `run_lock_command`
/// itself would.
#[test]
fn the_idle_timer_does_not_take_over_an_abandoned_lock() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-abandoned");
    configure(&mut harness, command, Duration::from_secs(60));
    let client = lock_session(&mut harness);
    harness.disconnect(client);
    dispatch_until(&mut harness, "the lock to read abandoned", |state| {
        state.session_lock.abandoned()
    });

    let now = Instant::now();
    harness.state.lock_command.deadline = Some(now);
    assert!(matches!(
        harness
            .state
            .note_idle_lock_timeout(now + Duration::from_secs(1)),
        TimeoutAction::Drop
    ));
    assert_marker_never_appears(&marker);
}

/// Unlock starts the quiet period over by itself: with no input after
/// it, the seat locks again once the timeout passes.
#[test]
fn unlocking_restarts_the_idle_count_without_input() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-unlock");
    configure(&mut harness, command, IDLE);
    lock_session(&mut harness);
    assert!(
        harness.state.lock_command.timer.is_none(),
        "nothing counted before the unlock"
    );

    SessionLockHandler::unlock(&mut harness.state);
    assert!(!harness.state.session_lock.is_locked());
    dispatch_until_marker(&mut harness, &marker);
}

/// A reload that shortens the timeout must not wait out the old one.
#[test]
fn a_shorter_timeout_replaces_the_live_timer() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-retime");
    configure(&mut harness, command, Duration::from_secs(3600));
    harness.state.announce_activity();
    assert!(harness.state.lock_command.timer.is_some());

    harness.state.lock_command.settings.idle_timeout = IDLE;
    harness.state.retime_idle_lock(Instant::now());
    dispatch_until_marker(&mut harness, &marker);
}

#[test]
fn a_zero_timeout_turns_the_idle_lock_off() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-off");
    configure(&mut harness, command, IDLE);
    harness.state.announce_activity();

    harness.state.lock_command.settings.idle_timeout = Duration::ZERO;
    harness.state.retime_idle_lock(Instant::now());
    assert!(harness.state.lock_command.timer.is_none());
    assert!(harness.state.lock_command.deadline.is_none());
    dispatch_for(&mut harness, HOLD);
    assert_marker_never_appears(&marker);
}

// --- Inhibitors -----------------------------------------------------------

/// What the inhibitor client is asked to do.
enum Step {
    /// A bare `wl_surface` with an idle inhibitor on it, held.
    Inhibit,
    /// Destroy that inhibitor.
    Release,
}

#[derive(Default)]
struct InhibitorClient {
    compositor: Option<wl_compositor::WlCompositor>,
    manager: Option<zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for InhibitorClient {
    fn event(
        client: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_compositor" => {
                client.compositor = Some(registry.bind(name, version.min(4), qh, ()));
            }
            "zwp_idle_inhibit_manager_v1" => {
                client.manager = Some(registry.bind(name, version.min(1), qh, ()));
            }
            _ => {}
        }
    }
}

wayland_client::delegate_noop!(InhibitorClient: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(InhibitorClient: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(InhibitorClient: ignore zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1);
wayland_client::delegate_noop!(InhibitorClient: ignore zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1);

fn run_inhibitor(
    stream: UnixStream,
    steps: Receiver<Step>,
    acks: Sender<()>,
) -> Result<(), String> {
    let conn = Connection::from_socket(stream).map_err(|e| e.to_string())?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let mut client = InhibitorClient::default();
    queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
    let compositor = client.compositor.clone().ok_or("no wl_compositor")?;
    let manager = client
        .manager
        .clone()
        .ok_or("no zwp_idle_inhibit_manager_v1")?;
    let mut held = None;
    let mut _surface = None;
    while let Ok(step) = steps.recv() {
        match step {
            Step::Inhibit => {
                let surface = compositor.create_surface(&qh, ());
                held = Some(manager.create_inhibitor(&surface, &qh, ()));
                _surface = Some(surface);
            }
            Step::Release => {
                if let Some(inhibitor) = held.take() {
                    inhibitor.destroy();
                }
            }
        }
        queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
        acks.send(()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// An inhibitor that arrives mid-count holds the lock off past the
/// deadline, and input while it is held counts nothing; releasing it starts
/// the quiet period over, and the seat then locks with no further input.
#[test]
fn an_inhibitor_holds_off_the_idle_lock_until_released() {
    let mut harness: Harness<Step, ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-inhibited");
    // Long while the inhibitor lands, so only the hand-driven firing below
    // can reach the deadline.
    let timeout = Duration::from_secs(60);
    configure(&mut harness, command, timeout);
    harness.spawn(run_inhibitor);

    let start = Instant::now();
    harness.state.restart_idle_lock(start);
    harness.run(Step::Inhibit);
    assert!(harness.state.idle_notifier.is_inhibited());
    assert!(matches!(
        harness.state.note_idle_lock_timeout(start + timeout * 2),
        TimeoutAction::Drop
    ));
    harness.state.announce_activity();
    assert!(
        harness.state.lock_command.deadline.is_none(),
        "input while inhibited counts nothing"
    );
    assert_marker_never_appears(&marker);

    // Released: the count starts over by itself, on a real timer.
    harness.state.lock_command.settings.idle_timeout = IDLE;
    harness.run(Step::Release);
    assert!(!harness.state.idle_notifier.is_inhibited());
    dispatch_until_marker(&mut harness, &marker);
}

/// Without an inhibitor the same seat locks: the control for the test
/// above, through the same client.
#[test]
fn without_an_inhibitor_the_idle_lock_fires() {
    let mut harness: Harness<Step, ()> = Harness::bare(Appearance::default());
    let (marker, command) = touch_command("idle-uninhibited");
    configure(&mut harness, command, IDLE);
    harness.spawn(run_inhibitor);
    harness.run(Step::Inhibit);
    harness.run(Step::Release);

    harness.state.announce_activity();
    dispatch_until_marker(&mut harness, &marker);
}

// --- Screens going dark: see `dark.rs` ---------------------------------

mod dark;

// --- Reload ---------------------------------------------------------------

/// `[lock]` applies live: both keys are reported, the next lock runs the
/// new command, and the new timeout restarts the count.
#[test]
fn a_reload_applies_the_lock_table_live() {
    let mut harness: Harness<(), ()> = Harness::bare(Appearance::default());
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "").expect("a config file");
    harness.state.config_path = Some(path.clone());
    let marker = marker_path("reload");
    std::fs::write(
        &path,
        format!(
            "[lock]\ncommand = \"touch {}\"\nidle_timeout = 1\n",
            marker.display()
        ),
    )
    .expect("the edited config");

    let Response::Reloaded { applied, .. } = harness.state.reload() else {
        panic!("the reload must apply");
    };
    assert!(
        applied.iter().any(|field| field == "lock.command"),
        "{applied:?}"
    );
    assert!(
        applied.iter().any(|field| field == "lock.idle_timeout"),
        "{applied:?}"
    );
    assert_eq!(
        harness.state.lock_command.settings.idle_timeout,
        Duration::from_secs(1)
    );
    assert!(
        harness.state.lock_command.timer.is_some(),
        "the new timeout counts from the reload"
    );
    // A second reload of the same file reports nothing.
    let Response::Reloaded { applied, .. } = harness.state.reload() else {
        panic!("the reload must apply");
    };
    assert!(
        !applied.iter().any(|field| field.starts_with("lock.")),
        "{applied:?}"
    );

    // The one-second count runs out on its own and runs the new command.
    dispatch_until_marker(&mut harness, &marker);
}
