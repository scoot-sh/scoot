use std::io::Read as _;
use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};

use super::{IDENTIFIER, connect, header, send, stream};

const HEADER: &str = "scootgreet\n\n4\n1\n0\n0\n0\n";

fn listener(dir: &std::path::Path) -> (std::path::PathBuf, UnixListener) {
    let path = scoot_rt::test_support::socket_path(dir, "journal");
    let listener = UnixListener::bind(&path).expect("bind");
    (path, listener)
}

/// What one connection sent until it closed.
fn received(listener: &UnixListener) -> String {
    let (mut conn, _) = listener.accept().expect("accept");
    let mut text = String::new();
    conn.read_to_string(&mut text).expect("read");
    text
}

#[test]
fn the_header_is_journalds_stream_protocol() {
    assert_eq!(header(), HEADER);
    assert_eq!(IDENTIFIER, "scootgreet");
}

#[test]
fn a_stream_carries_the_header_then_the_lines_and_blocks() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (path, listener) = listener(dir.path());
    let fd = stream(&path).expect("connects");
    let flags = rustix::fs::fcntl_getfl(&fd).expect("getfl");
    assert!(!flags.contains(rustix::fs::OFlags::NONBLOCK));
    rustix::io::write(&fd, b"scootgreet: no font\n").expect("write");
    drop(fd);
    assert_eq!(
        received(&listener),
        format!("{HEADER}scootgreet: no font\n")
    );
}

#[test]
fn a_sent_line_has_a_connection_of_its_own() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (path, listener) = listener(dir.path());
    send(&path, b"scootgreet: one\n");
    send(&path, b"scootgreet: two\n");
    assert_eq!(received(&listener), format!("{HEADER}scootgreet: one\n"));
    assert_eq!(received(&listener), format!("{HEADER}scootgreet: two\n"));
}

#[test]
fn no_socket_is_no_journal() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("missing");
    assert!(stream(&missing).is_none());
    send(&missing, b"lost\n");
    let file = dir.path().join("file");
    std::fs::write(&file, "").expect("write");
    assert!(stream(&file).is_none());
    // Too long for a socket address.
    let long = dir.path().join("x".repeat(200));
    assert!(stream(&long).is_none());
}

/// A journald whose queue is full (it is not accepting) costs no wait.
#[test]
fn a_journal_that_does_not_accept_is_no_journal_at_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = scoot_rt::test_support::socket_path(dir.path(), "full");
    let socket = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::STREAM,
        None,
    )
    .expect("socket");
    let address = rustix::net::SocketAddrUnix::new(&path).expect("address");
    rustix::net::bind(&socket, &address).expect("bind");
    rustix::net::listen(&socket, 0).expect("listen");
    let started = Instant::now();
    let mut held = Vec::new();
    let mut refused = false;
    for _ in 0..64 {
        match connect(&path) {
            Some(fd) => held.push(fd),
            None => {
                refused = true;
                break;
            }
        }
    }
    assert!(refused, "the queue never filled");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}
