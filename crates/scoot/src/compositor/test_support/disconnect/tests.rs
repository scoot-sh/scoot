use std::io::Write;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use super::{DisplayError, parse_display_error, unread_display_error};

/// One event on the wire: sender, opcode, and its argument words.
fn event(sender: u32, opcode: u16, args: &[u8]) -> Vec<u8> {
    let size = (8 + args.len()) as u32;
    let mut out = sender.to_ne_bytes().to_vec();
    out.extend_from_slice(&((size << 16) | u32::from(opcode)).to_ne_bytes());
    out.extend_from_slice(args);
    out
}

fn display_error(object: u32, code: u32, message: &str) -> Vec<u8> {
    let mut args = object.to_ne_bytes().to_vec();
    args.extend_from_slice(&code.to_ne_bytes());
    let len = message.len() + 1;
    args.extend_from_slice(&(len as u32).to_ne_bytes());
    args.extend_from_slice(message.as_bytes());
    args.push(0);
    while !args.len().is_multiple_of(4) {
        args.push(0);
    }
    event(1, 0, &args)
}

#[test]
fn the_error_is_found_behind_other_events() {
    // A wl_callback.done (object 3, opcode 0) and a wl_display.delete_id
    // (opcode 1) ahead of it.
    let mut bytes = event(3, 0, &7u32.to_ne_bytes());
    bytes.extend(event(1, 1, &3u32.to_ne_bytes()));
    bytes.extend(display_error(9, 2, "too many file descriptors queued"));
    assert_eq!(
        parse_display_error(&bytes),
        Some(DisplayError {
            object: 9,
            code: 2,
            message: "too many file descriptors queued".into(),
        })
    );
}

#[test]
fn a_cut_or_absent_error_is_none() {
    let whole = display_error(1, 1, "gone");
    // Header, object, code, length, then the four bytes of "gone" (the NUL
    // and the padding after it are not needed).
    let needed = 8 + 12 + 4;
    for cut in 0..needed {
        assert_eq!(parse_display_error(&whole[..cut]), None, "cut at {cut}");
    }
    assert!(parse_display_error(&whole[..needed]).is_some());
    assert_eq!(parse_display_error(&event(3, 0, &7u32.to_ne_bytes())), None);
    // A size under the header's own is malformed, not a loop.
    assert_eq!(parse_display_error(&[1, 0, 0, 0, 0, 0, 0, 0]), None);
}

#[test]
fn the_error_is_read_from_a_closed_socket() {
    // Blocking, as a `try_clone` of wayland-backend's socket is.
    let (client, mut server) = UnixStream::pair().unwrap();
    server.write_all(&display_error(1, 3, "bye")).unwrap();
    drop(server);
    assert_eq!(
        unread_display_error(&client),
        Some(DisplayError {
            object: 1,
            code: 3,
            message: "bye".into(),
        })
    );
}

/// A peer still connected: a write can fail without the compositor having
/// gone (`ETOOMANYREFS`, `ENOBUFS`), and the read must take what has
/// arrived and return, on a socket as blocking as wayland-backend leaves it.
#[test]
fn a_live_peer_is_read_without_waiting() {
    let (client, mut server) = UnixStream::pair().unwrap();
    let (done, finished) = channel();
    let reader = thread::spawn(move || {
        let nothing = unread_display_error(&client);
        let _ = done.send(nothing);
        client
    });
    let nothing = finished
        .recv_timeout(Duration::from_secs(5))
        .expect("the read waited on a live peer with nothing to say");
    assert_eq!(nothing, None);
    let client = reader.join().unwrap();
    // And what has arrived is read, the peer still open.
    server
        .write_all(&display_error(1, 4, "still here"))
        .unwrap();
    let (done, finished) = channel();
    thread::spawn(move || {
        let _ = done.send(unread_display_error(&client));
    });
    let found = finished
        .recv_timeout(Duration::from_secs(5))
        .expect("the read waited on a live peer after its error");
    assert_eq!(
        found,
        Some(DisplayError {
            object: 1,
            code: 4,
            message: "still here".into(),
        })
    );
    drop(server);
}
