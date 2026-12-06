//! `lock --wait` against a scripted stand-in for the compositor: a Unix
//! listener that answers the subscription, the `lock` action and the
//! `locked` probe the way a scoot would, then sends (or withholds) the
//! `lock_changed` event. What is pinned is the client's half: it succeeds
//! on the event or on an already-locked probe, fails at once on a refused
//! action, and fails within its bound when no lock ever arrives or the
//! stand-in stops answering at any step.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use scoot_ipc::{Action, EventKind, Request, Response, decode, encode};

use super::lock_and_wait_at;

/// What the stand-in does after the client's `locked` probe.
#[derive(Clone, Copy)]
enum Script {
    /// The probe says unlocked; the event arrives shortly after.
    LocksLater,
    /// The probe already says locked; no event is sent.
    AlreadyLocked,
    /// The action is refused with an error (a command that did not start).
    Refused,
    /// The probe says unlocked and no event ever arrives (a locker that
    /// exited without locking).
    NeverLocks,
    /// The subscription is read and never answered (a wedged compositor).
    StallsSubscription,
    /// The `lock` action is read and never answered.
    StallsAction,
}

/// A socket path in a fresh temporary directory, kept alive by the guard.
fn socket() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let path = dir.path().join("scoot.sock");
    (dir, path)
}

fn read_request(reader: &mut BufReader<UnixStream>) -> Request {
    let mut line = String::new();
    reader.read_line(&mut line).expect("a request line");
    decode(line.trim_end()).expect("a request")
}

/// One reply line (`encode` ends it with the newline).
fn reply(stream: &mut UnixStream, response: &Response) {
    let line = encode(response).expect("an encoded reply");
    stream.write_all(line.as_bytes()).expect("a reply write");
}

/// Serves one `lock --wait` client by `script`, asserting the requests
/// arrive in the order that makes the wait race-free: subscribe first, then
/// the action, then the probe.
fn serve(listener: UnixListener, script: Script) -> JoinHandle<()> {
    thread::spawn(move || {
        let (mut events, _) = listener.accept().expect("the subscription connection");
        let mut events_reader = BufReader::new(events.try_clone().expect("a clone"));
        assert_eq!(
            read_request(&mut events_reader),
            Request::Subscribe {
                events: vec![EventKind::Lock]
            }
        );
        if let Script::StallsSubscription = script {
            hold_until_closed(&mut events_reader);
            return;
        }
        reply(
            &mut events,
            &Response::Subscribed {
                events: vec![EventKind::Lock],
            },
        );

        let (mut requests, _) = listener.accept().expect("the request connection");
        let mut reader = BufReader::new(requests.try_clone().expect("a clone"));
        assert_eq!(read_request(&mut reader), Request::Action(Action::Lock));
        if let Script::StallsAction = script {
            hold_until_closed(&mut reader);
            return;
        }
        if let Script::Refused = script {
            reply(
                &mut requests,
                &Response::error("the lock command did not start"),
            );
            return;
        }
        reply(&mut requests, &Response::Ok { locked: false });
        assert_eq!(read_request(&mut reader), Request::Locked);
        let locked = matches!(script, Script::AlreadyLocked);
        reply(&mut requests, &Response::Locked { locked });
        match script {
            Script::LocksLater => {
                thread::sleep(Duration::from_millis(50));
                reply(&mut events, &Response::LockChanged { locked: true });
            }
            // Hold the connections open until the client gives up, so the
            // failure is the bound, not a closed socket.
            Script::NeverLocks => hold_until_closed(&mut events_reader),
            Script::AlreadyLocked
            | Script::Refused
            | Script::StallsSubscription
            | Script::StallsAction => {}
        }
    })
}

/// Holds a connection open, answering nothing, until the client closes it:
/// a failure must then come from the client's own bound.
fn hold_until_closed(reader: &mut BufReader<UnixStream>) {
    let mut rest = String::new();
    let _ = reader.read_line(&mut rest);
}

fn run(script: Script, wait: Duration) -> Result<(), String> {
    let (_dir, path) = socket();
    let listener = UnixListener::bind(&path).expect("a listener");
    let server = serve(listener, script);
    let result = lock_and_wait_at(&path, wait).map_err(|error| error.to_string());
    server.join().expect("the stand-in ran cleanly");
    result
}

#[test]
fn the_wait_ends_when_the_lock_event_arrives() {
    assert_eq!(run(Script::LocksLater, Duration::from_secs(5)), Ok(()));
}

#[test]
fn an_already_locked_session_answers_without_an_event() {
    assert_eq!(run(Script::AlreadyLocked, Duration::from_secs(5)), Ok(()));
}

#[test]
fn a_refused_lock_fails_at_once_with_the_compositors_reason() {
    let started = Instant::now();
    let error = run(Script::Refused, Duration::from_secs(5)).expect_err("a refusal fails");
    assert!(error.contains("did not start"), "{error}");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "a refusal must not wait"
    );
}

#[test]
fn a_session_that_never_locks_fails_within_the_bound() {
    let started = Instant::now();
    let error =
        run(Script::NeverLocks, Duration::from_millis(200)).expect_err("no lock, no success");
    assert!(error.contains("did not lock within 200 ms"), "{error}");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "the wait must end near its bound"
    );
}

/// The whole call is bounded, not only the wait for the event: a
/// compositor that stops answering at any step fails it in time. Run on a
/// thread so a missing bound fails the test instead of hanging it.
fn fails_within_the_bound(script: Script) {
    let (done, finished) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let _ = done.send(run(script, Duration::from_millis(200)));
    });
    let result = finished
        .recv_timeout(Duration::from_secs(3))
        .expect("the wait must end near its bound, whatever step stalls");
    let error = result.expect_err("a stalled compositor is no lock");
    assert!(error.contains("did not lock within 200 ms"), "{error}");
}

#[test]
fn a_stalled_subscription_fails_within_the_bound() {
    fails_within_the_bound(Script::StallsSubscription);
}

#[test]
fn a_stalled_lock_action_fails_within_the_bound() {
    fails_within_the_bound(Script::StallsAction);
}
