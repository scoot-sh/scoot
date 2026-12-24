//! Each holds a second handle where a spawning child would, so none of them
//! depends on the timing of a fork.

use std::io::{ErrorKind, Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use super::*;

fn refused(path: &Path) -> bool {
    UnixStream::connect(path).is_err_and(|error| error.kind() == ErrorKind::ConnectionRefused)
}

/// A peer that has hung up reads as end of file without waiting.
fn at_end(peer: &mut UnixStream) -> bool {
    peer.set_nonblocking(true).expect("non-blocking");
    matches!(peer.read(&mut [0]), Ok(0))
}

#[test]
fn a_hung_up_listener_refuses_while_a_copy_of_it_is_open() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("s");
    let listener = UnixListener::bind(&path).expect("binds");
    let _copy = listener.try_clone().expect("a second handle");
    hang_up(listener);
    assert!(refused(&path));
}

#[test]
fn a_stale_socket_is_a_file_that_refuses() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("s");
    stale_socket(&path);
    assert!(path.exists());
    assert!(refused(&path));
}

#[test]
fn a_hung_up_stream_ends_its_peer_while_a_copy_of_it_is_open() {
    let (ours, mut peer) = UnixStream::pair().expect("a pair");
    let _copy = ours.try_clone().expect("a second handle");
    hang_up(ours);
    assert!(at_end(&mut peer));
}

#[test]
fn dropping_the_guard_ends_the_peer_while_copies_are_open() {
    let (ours, mut peer) = UnixStream::pair().expect("a pair");
    let guard = HangUpOnDrop::new(&ours);
    let _copy = ours.try_clone().expect("a second handle");
    drop(ours);
    assert!(!at_end(&mut peer), "not hung up while the guard is held");
    drop(guard);
    assert!(at_end(&mut peer));
}

/// Drops `held` a little later, raising the flag first.
fn release_later<T: Send + 'static>(held: T) -> (Arc<AtomicBool>, thread::JoinHandle<()>) {
    let released = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&released);
    let holder = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        flag.store(true, Ordering::SeqCst);
        drop(held);
    });
    (released, holder)
}

#[test]
fn waiting_for_a_pipes_writer_outlasts_a_copy_of_it() {
    let (mut reader, writer) = std::io::pipe().expect("a pipe");
    let copy = writer.try_clone().expect("a second handle");
    drop(writer);
    let (released, holder) = release_later(copy);
    wait_for_hang_up(&reader);
    assert!(
        released.load(Ordering::SeqCst),
        "returned with a writer open"
    );
    assert_eq!(reader.read(&mut [0]).expect("reads"), 0);
    holder.join().expect("the holder");
}

#[test]
fn waiting_for_a_pipes_reader_outlasts_a_copy_of_it() {
    let (reader, mut writer) = std::io::pipe().expect("a pipe");
    let copy = reader.try_clone().expect("a second handle");
    drop(reader);
    let (released, holder) = release_later(copy);
    wait_for_hang_up(&writer);
    assert!(
        released.load(Ordering::SeqCst),
        "returned with a reader open"
    );
    let error = writer.write_all(b"x").expect_err("nobody reads");
    assert_eq!(error.kind(), ErrorKind::BrokenPipe);
    holder.join().expect("the holder");
}

#[test]
fn waiting_for_a_socket_peer_outlasts_a_copy_of_it() {
    let (ours, peer) = UnixStream::pair().expect("a pair");
    let copy = peer.try_clone().expect("a second handle");
    drop(peer);
    let (released, holder) = release_later(copy);
    wait_for_hang_up(&ours);
    assert!(
        released.load(Ordering::SeqCst),
        "returned with the peer open"
    );
    holder.join().expect("the holder");
}
