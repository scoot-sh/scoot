//! A client that falls behind on events is buffered for, up to the cap,
//! instead of disconnected: pinned over a bare `Display` and a raw socket,
//! with the 4 KiB default shown to disconnect on the same flood (so the pin
//! means what it says).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};

use smithay::reexports::wayland_server::Display;
use smithay::reexports::wayland_server::backend::{ClientData, ClientId, DisconnectReason};

use super::{CLIENT_BUFFER_MAX, configure};

/// Records whether, and why, the backend ended the connection.
#[derive(Default)]
struct Watch(Mutex<Option<String>>);

impl ClientData for Watch {
    fn disconnected(&self, _: ClientId, reason: DisconnectReason) {
        *self.0.lock().expect("the watch lock") = Some(format!("{reason:?}"));
    }
}

/// `wl_display.sync` requests a client sends without reading a reply:
/// each costs the server 24 bytes back (`wl_callback.done` and
/// `wl_display.delete_id`), 480 KB in all, far past the kernel's socket
/// buffer and the 4 KiB default, well inside [`CLIENT_BUFFER_MAX`].
const SYNCS: u32 = 20_000;

/// Floods one raw client with `syncs` replies it does not read while the
/// server dispatches and flushes, then reads them all. Returns how the
/// connection ended (`None`: still connected) and how many `done` events
/// the client read.
fn flood(display: Display<()>, syncs: u32) -> (Option<String>, u32) {
    let mut display = display;
    let (server, mut client) = UnixStream::pair().expect("a socket pair");
    let watch = Arc::new(Watch::default());
    display
        .handle()
        .insert_client(server, watch.clone())
        .expect("an inserted client");
    // Requests in chunks the server reads between, so the client's own
    // writes never block on a server that has not run.
    let mut next_id = 2u32;
    while next_id < syncs + 2 {
        let mut chunk = Vec::with_capacity(12 * 500);
        for _ in 0..500 {
            if next_id >= syncs + 2 {
                break;
            }
            for word in [1u32, 12 << 16, next_id] {
                chunk.extend_from_slice(&word.to_ne_bytes());
            }
            next_id += 1;
        }
        if client.write_all(&chunk).is_err() {
            break;
        }
        let _ = display.dispatch_clients(&mut ());
        let _ = display.flush_clients();
        if watch.0.lock().expect("the watch lock").is_some() {
            break;
        }
    }
    let ended = watch.0.lock().expect("the watch lock").clone();
    // Now the client reads, while the server keeps flushing what it holds.
    client.set_nonblocking(true).expect("non-blocking");
    let mut bytes = Vec::new();
    let mut buf = [0u8; 65536];
    for _ in 0..10_000 {
        let _ = display.flush_clients();
        match client.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => bytes.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if bytes.len() >= 24 * syncs as usize {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let done = bytes
        .as_chunks::<12>()
        .0
        .iter()
        .filter(|message| {
            let id = u32::from_ne_bytes(message[0..4].try_into().unwrap());
            let opcode = u32::from_ne_bytes(message[4..8].try_into().unwrap()) & 0xffff;
            id >= 2 && opcode == 0
        })
        .count() as u32;
    (ended, done)
}

#[test]
fn a_client_behind_on_events_is_buffered_for_not_disconnected() {
    let display: Display<()> = Display::new().expect("a display");
    configure(&display);
    let (ended, done) = flood(display, SYNCS);
    assert_eq!(ended, None, "the client was disconnected");
    assert_eq!(done, SYNCS, "every reply reached the client");
}

/// The premise: without scoot's cap, the 4 KiB default disconnects the
/// same client on the same flood. If a backend ever changes that default,
/// this says so instead of the pin above passing for the wrong reason.
#[test]
fn the_default_buffer_disconnects_the_same_client() {
    let display: Display<()> = Display::new().expect("a display");
    let (ended, _) = flood(display, SYNCS);
    assert!(ended.is_some(), "the 4 KiB default kept the client");
}

/// The cap still bounds a client that never reads: a flood of replies
/// well past 1 MiB (plus whatever the kernel's socket buffer holds) ends
/// in the same disconnect, so one stalled client cannot make scoot queue
/// without limit.
#[test]
fn the_cap_bounds_what_one_client_can_make_scoot_hold() {
    assert_eq!(CLIENT_BUFFER_MAX, 1 << 20);
    assert!(24 * SYNCS as usize <= CLIENT_BUFFER_MAX);
    // 2.4 MB of replies: past the cap and any kernel buffer.
    let past = 100_000;
    assert!(24 * past as usize > 2 * CLIENT_BUFFER_MAX);
    let display: Display<()> = Display::new().expect("a display");
    configure(&display);
    let (ended, done) = flood(display, past);
    assert!(
        ended.is_some(),
        "a client that never read was kept past the cap"
    );
    assert!(done < past, "every reply reached a client that never read");
}
