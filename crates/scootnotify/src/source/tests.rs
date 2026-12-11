//! The resolver's contract: the loop's request never waits, the worker
//! answers off it, and a wedged scoot cannot hold the caller.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::{Data, Found, Request, Resolver};
use std::sync::Arc;

fn request(seq: u64, socket: std::path::PathBuf) -> Request {
    Request {
        seq,
        data: Arc::new(Data {
            socket: Some(socket),
            chain: vec![42],
            names: [String::new(), String::from("foot")],
            hue: Some(280),
        }),
    }
}

fn wait(resolver: &mut Resolver, timeout: Duration) -> Option<Found> {
    let start = Instant::now();
    loop {
        if let Some(found) = resolver.take() {
            return Some(found);
        }
        let left = timeout.checked_sub(start.elapsed())?;
        let fd = resolver.poll_fd().expect("a request started the worker");
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        let spec = Timespec {
            tv_sec: left.as_secs() as i64,
            tv_nsec: i64::from(left.subsec_nanos()),
        };
        let _ = poll(&mut fds, Some(&spec));
    }
}

#[test]
fn a_new_resolver_starts_no_worker_and_holds_no_fd() {
    let resolver = Resolver::new();
    assert!(!resolver.started());
    assert!(
        resolver.poll_fd().is_none(),
        "nothing to poll before a hover"
    );
}

#[test]
fn the_first_request_starts_the_worker() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-source").unwrap();
    let mut resolver = Resolver::new();
    assert!(resolver.request(request(1, dir.path().join("none.sock"))));
    assert!(resolver.started());
    assert!(resolver.poll_fd().is_some());
    assert_eq!(
        wait(&mut resolver, Duration::from_secs(2)),
        Some(Found {
            seq: 1,
            window: None,
            map: None,
        }),
        "no scoot is an answer too"
    );
}

#[test]
fn the_worker_answers_off_the_calling_thread() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-source").unwrap();
    let socket = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert_eq!(line.trim_end(), r#"{"type":"windows"}"#);
        (&stream)
            .write_all(
                br#"{"type":"windows","windows":[{"id":7,"app_id":"foot","pid":42,"output":0,"workspace":0,"floating":false,"rect":{"x":0}}]}
"#,
            )
            .unwrap();
    });
    let mut resolver = Resolver::new();
    resolver.request(request(1, socket));
    assert_eq!(
        wait(&mut resolver, Duration::from_secs(2)),
        Some(Found {
            seq: 1,
            window: Some(7),
            map: Some(crate::origin::ColumnMap {
                column: 1,
                columns: 1
            }),
        })
    );
    server.join().unwrap();
}

#[test]
fn one_windows_query_answers_the_mark_and_the_tether() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-source-map").unwrap();
    let socket = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert_eq!(line.trim_end(), r#"{"type":"windows"}"#);
        (&stream)
            .write_all(
                br#"{"type":"windows","windows":[{"id":6,"app_id":"foot","pid":42,"output":0,"workspace":1,"floating":false,"rect":{"x":0}},{"id":7,"app_id":"foot","pid":43,"output":0,"workspace":1,"floating":false,"rect":{"x":900}},{"id":8,"app_id":"foot","pid":44,"output":0,"workspace":1,"floating":false,"rect":{"x":1800}}]}
"#,
            )
            .unwrap();
    });
    let mut resolver = Resolver::new();
    resolver.request(request(2, socket));
    assert_eq!(
        wait(&mut resolver, Duration::from_secs(2)),
        Some(Found {
            seq: 2,
            window: Some(6),
            map: Some(crate::origin::ColumnMap {
                column: 1,
                columns: 3,
            }),
        })
    );
    server.join().unwrap();
}

#[test]
fn a_floating_source_marks_its_window_without_a_tether() {
    let dir = tempfile::TempDir::with_prefix("scootnotify-source-float").unwrap();
    let socket = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert_eq!(line.trim_end(), r#"{"type":"windows"}"#);
        (&stream)
            .write_all(
                br#"{"type":"windows","windows":[{"id":7,"app_id":"foot","pid":42,"output":0,"workspace":0,"floating":true,"rect":{"x":600}}]}
"#,
            )
            .unwrap();
    });
    let mut resolver = Resolver::new();
    resolver.request(request(3, socket));
    assert_eq!(
        wait(&mut resolver, Duration::from_secs(2)),
        Some(Found {
            seq: 3,
            window: Some(7),
            map: None,
        })
    );
    server.join().unwrap();
}

#[test]
fn a_warm_hover_request_is_allocation_free_and_microseconds() {
    // A listener that accepts and then holds: the worker waits out its
    // read timeout off the loop; the loop's own request must not.
    let dir = tempfile::TempDir::with_prefix("scootnotify-source-measure").unwrap();
    let socket = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        std::thread::sleep(Duration::from_secs(2));
        drop(stream);
    });
    let mut resolver = Resolver::new();
    // The first hover starts the worker (a thread and a socketpair): the
    // warm path is every request after it.
    assert!(resolver.request(request(0, socket.clone())));
    let requests: Vec<Request> = (1..1001).map(|seq| request(seq, socket.clone())).collect();
    let start = Instant::now();
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for request in requests {
            resolver.request(request);
        }
    });
    let elapsed = start.elapsed();
    eprintln!(
        "BENCH hover_request_us={} allocations={allocations} requests=1000",
        elapsed.as_micros()
    );
    assert_eq!(allocations, 0, "the queued request allocates nothing");
    assert!(elapsed < Duration::from_millis(100), "{elapsed:?}");
    let _ = server.join();
}

#[test]
fn a_request_never_waits_even_when_the_worker_is_wedged() {
    // A listener that accepts and then never replies: the worker waits
    // out its read timeout, but the caller must not wait at all.
    let dir = tempfile::TempDir::with_prefix("scootnotify-source-wedged").unwrap();
    let socket = dir.path().join("scoot.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        std::thread::sleep(Duration::from_secs(2));
        drop(stream);
    });
    let mut resolver = Resolver::new();
    let start = Instant::now();
    for seq in 0..100 {
        resolver.request(request(seq, socket.clone()));
    }
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_secs(1), "{elapsed:?}");
    let _ = server.join();
}
