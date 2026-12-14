//! The one scoot subscription: what it asks for, what it hands the loop,
//! and how it degrades (an older scoot, scoot gone, no scoot at all).

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

use scoot_ipc::{EventKind, Request, Response, Toast, ToastPosition};

use super::Events;

fn toast(message: &str) -> Toast {
    Toast {
        source: String::from("clipboard"),
        message: message.to_owned(),
        value: None,
        max: None,
        muted: false,
        position: ToastPosition::TopRight,
        duration_ms: 1500,
    }
}

fn subscribe_line(kinds: Vec<EventKind>) -> String {
    scoot_ipc::encode(&Request::Subscribe { events: kinds }).unwrap()
}

/// Accepts the daemon's connection and reads its subscribe line, failing
/// within two seconds rather than hanging if none comes.
fn accept(listener: &UnixListener) -> (UnixStream, String) {
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    let stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    start.elapsed() < Duration::from_secs(2),
                    "the daemon never connected"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("accept: {error}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).unwrap();
    (stream, line)
}

/// Services `events` until `done` says so, or panics after two seconds.
fn service_until(
    events: &mut Events,
    out: &mut Vec<Toast>,
    mut done: impl FnMut(Option<bool>, &[Toast]) -> bool,
) {
    let start = Instant::now();
    loop {
        let reduce = events.service(out);
        if done(reduce, out) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(2), "nothing arrived");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn one_connection_subscribes_to_reduced_transparency_and_toasts() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let events = Events::connect_at(&path).expect("scoot listens");
    let (_scoot, line) = accept(&listener);
    assert_eq!(
        line,
        subscribe_line(vec![EventKind::Accessibility, EventKind::Toast])
    );
    assert!(events.fd().is_some());
    assert!(events.toasts_on());
}

#[test]
fn a_toast_and_the_setting_arrive_on_the_one_connection() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let mut events = Events::connect_at(&path).expect("scoot listens");
    let (mut scoot, _) = accept(&listener);
    let mut out = Vec::new();
    assert_eq!(events.service(&mut out), None, "nothing sent yet");
    assert!(out.is_empty());
    let toast_line = scoot_ipc::encode(&Response::Toast(toast("Copied"))).unwrap();
    let (head, tail) = toast_line.split_at(toast_line.len() / 2);
    scoot
        .write_all(
            format!(
                "{{\"type\":\"subscribed\",\"events\":[\"accessibility\",\"toast\"]}}\n\
                 {{\"type\":\"accessibility\",\"reduce_transparency\":true}}\n{head}"
            )
            .as_bytes(),
        )
        .unwrap();
    let mut reduce = None;
    service_until(&mut events, &mut out, |changed, _| {
        reduce = reduce.or(changed);
        reduce.is_some()
    });
    assert_eq!(reduce, Some(true));
    assert!(out.is_empty(), "half a toast is not a toast");
    scoot.write_all(tail.as_bytes()).unwrap();
    service_until(&mut events, &mut out, |_, toasts| !toasts.is_empty());
    assert_eq!(out, vec![toast("Copied")]);
    assert!(events.reduce_transparency());
    out.clear();
    scoot
        .write_all(b"{\"type\":\"accessibility\",\"reduce_transparency\":true}\n")
        .unwrap();
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        events.service(&mut out),
        None,
        "the same value is no change"
    );
}

#[test]
fn a_scoot_that_refuses_toasts_still_sends_reduced_transparency() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let mut events = Events::connect_at(&path).expect("scoot listens");
    let (mut old, _) = accept(&listener);
    old.write_all(b"{\"type\":\"error\",\"message\":\"unknown variant `toast`\"}\n")
        .unwrap();
    let mut out = Vec::new();
    let start = Instant::now();
    while events.toasts_on() {
        assert_eq!(events.service(&mut out), None);
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "never re-subscribed"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let (mut again, line) = accept(&listener);
    assert_eq!(line, subscribe_line(vec![EventKind::Accessibility]));
    again
        .write_all(b"{\"type\":\"accessibility\",\"reduce_transparency\":true}\n")
        .unwrap();
    service_until(&mut events, &mut out, |changed, _| changed == Some(true));
    assert!(out.is_empty());
    assert!(events.fd().is_some());
}

#[test]
fn a_scoot_that_refuses_the_setting_too_leaves_no_connection() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let mut events = Events::connect_at(&path).expect("scoot listens");
    let mut out = Vec::new();
    for _ in 0..2 {
        let (mut scoot, _) = accept(&listener);
        scoot
            .write_all(b"{\"type\":\"error\",\"message\":\"unknown variant\"}\n")
            .unwrap();
        let start = Instant::now();
        let before = events.toasts_on();
        while events.toasts_on() == before && events.fd().is_some() {
            events.service(&mut out);
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "the refusal was missed"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(events.fd().is_none(), "nothing left to poll");
    assert!(!events.toasts_on());
}

#[test]
fn scoot_going_away_turns_the_setting_off_and_closes_the_fd() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let mut events = Events::connect_at(&path).expect("scoot listens");
    let (mut scoot, _) = accept(&listener);
    scoot
        .write_all(b"{\"type\":\"accessibility\",\"reduce_transparency\":true}\n")
        .unwrap();
    let mut out = Vec::new();
    service_until(&mut events, &mut out, |changed, _| changed == Some(true));
    drop(scoot);
    service_until(&mut events, &mut out, |changed, _| changed == Some(false));
    assert!(events.fd().is_none());
    assert!(!events.reduce_transparency());
    assert_eq!(events.service(&mut out), None, "gone stays gone, quietly");
}

#[test]
fn no_scoot_socket_means_no_subscription() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    assert!(Events::connect_at(&dir.path().join("scoot.sock")).is_none());
}

#[test]
fn a_scoot_with_a_full_backlog_leaves_no_subscription() {
    use rustix::net::{AddressFamily, SocketAddrUnix, SocketType, bind, listen, socket};
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = socket(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
    bind(&listener, &SocketAddrUnix::new(&path).unwrap()).unwrap();
    // A backlog of 0 queues one connection and refuses the next with EAGAIN.
    listen(&listener, 0).unwrap();
    let _queued = std::os::unix::net::UnixStream::connect(&path).unwrap();
    assert!(
        Events::connect_at(&path).is_none(),
        "a full backlog is no subscription, and no hang"
    );
}

/// A full backlog is the one refused connect worth a line, since nothing
/// retries it: the kernel answers it with `EAGAIN`, which maps to the
/// busy-socket warning, while no scoot at all stays silent.
#[test]
fn a_busy_scoot_socket_is_the_one_refused_connect_worth_a_warning() {
    use rustix::io::Errno;
    use rustix::net::{
        AddressFamily, SocketAddrUnix, SocketFlags, SocketType, bind, connect, listen, socket,
        socket_with,
    };
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = socket(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
    bind(&listener, &SocketAddrUnix::new(&path).unwrap()).unwrap();
    listen(&listener, 0).unwrap();
    let _queued = std::os::unix::net::UnixStream::connect(&path).unwrap();
    let probe = socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )
    .unwrap();
    let busy = connect(&probe, &SocketAddrUnix::new(&path).unwrap())
        .expect_err("a full backlog refuses the connect");
    assert_eq!(busy, Errno::AGAIN);
    let warning = super::connect_warning(busy).expect("a busy socket is worth a line");
    assert!(warning.contains("socket is busy"), "{warning}");
    for silent in [Errno::NOENT, Errno::CONNREFUSED, Errno::ACCESS] {
        assert_eq!(super::connect_warning(silent), None, "{silent:?}");
    }
}

#[test]
fn a_line_longer_than_any_event_drops_the_connection() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let mut events = Events::connect_at(&path).expect("scoot listens");
    let (scoot, _) = accept(&listener);
    let writer = std::thread::spawn(move || {
        let junk = vec![b'x'; super::MAX_LINE + 1];
        let _ = (&scoot).write_all(&junk);
        scoot
    });
    let mut out = Vec::new();
    let start = Instant::now();
    while events.fd().is_some() {
        events.service(&mut out);
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "the flood was held"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(writer.join().unwrap());
    assert!(out.is_empty());
}

#[test]
fn an_unknown_message_is_skipped_and_the_next_toast_still_arrives() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-events").unwrap();
    let path = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let mut events = Events::connect_at(&path).expect("scoot listens");
    let (mut scoot, _) = accept(&listener);
    // A kind a newer scoot might send that this build does not know, then
    // a toast, in one write: the toast must be read past the unknown line.
    let toast_line = scoot_ipc::encode(&Response::Toast(toast("Copied"))).unwrap();
    scoot
        .write_all(
            format!("{{\"type\":\"a_kind_from_a_newer_scoot\",\"value\":1}}\n{toast_line}")
                .as_bytes(),
        )
        .unwrap();
    let mut out = Vec::new();
    service_until(&mut events, &mut out, |_, toasts| !toasts.is_empty());
    assert_eq!(out, vec![toast("Copied")]);
    assert!(events.fd().is_some(), "the subscription is kept");
    assert!(events.toasts_on());
}
