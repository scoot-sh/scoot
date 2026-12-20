//! `finish`: exit 0 ("unlocked") only once the compositor has answered
//! for the unlock.
//!
//! The compositor here is the other end of a socket pair: one that hangs up
//! after reading what the locker sent (killed, crashed), and one that
//! answers (a real `wayland-server` display, which handles
//! `wl_display.sync` itself).

use std::io::Read;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use wayland_client::Connection;
use wayland_server::Display;
use wayland_server::backend::{ClientData, ClientId, DisconnectReason};

use super::exit;
use super::finish;

/// A compositor that reads the first thing the locker sends and hangs up
/// without answering.
fn hangs_up_after_reading() -> (Connection, JoinHandle<()>) {
    let (client, mut server) = UnixStream::pair().unwrap();
    let handle = std::thread::spawn(move || {
        let mut request = [0u8; 64];
        let _ = server.read(&mut request);
    });
    (Connection::from_socket(client).unwrap(), handle)
}

struct Connected;

impl ClientData for Connected {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

/// A compositor that answers, served until `stop` is set.
fn answers(stop: Arc<AtomicBool>) -> (Connection, JoinHandle<()>) {
    let (client, server) = UnixStream::pair().unwrap();
    let handle = std::thread::spawn(move || {
        let mut display: Display<()> = Display::new().unwrap();
        display
            .handle()
            .insert_client(server, Arc::new(Connected))
            .unwrap();
        while !stop.load(Ordering::Relaxed) {
            display.dispatch_clients(&mut ()).unwrap();
            display.flush_clients().unwrap();
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    (Connection::from_socket(client).unwrap(), handle)
}

#[test]
fn an_unlock_the_compositor_never_answers_for_is_left_locked() {
    let (conn, server) = hangs_up_after_reading();
    let mut queue = conn.new_event_queue::<()>();
    let code = finish(&conn, &mut queue, &mut (), exit::UNLOCKED);
    // Hung up from this side too, so a `finish` that never asked still
    // ends the stand-in's read rather than leaving the test waiting on it.
    drop(queue);
    drop(conn);
    server.join().unwrap();
    assert_eq!(
        code,
        exit::LEFT_LOCKED,
        "an unlock nothing confirmed must not exit as unlocked"
    );
}

#[test]
fn an_unlock_the_compositor_answers_for_is_unlocked() {
    let stop = Arc::new(AtomicBool::new(false));
    let (conn, server) = answers(stop.clone());
    let mut queue = conn.new_event_queue::<()>();
    let code = finish(&conn, &mut queue, &mut (), exit::UNLOCKED);
    stop.store(true, Ordering::Relaxed);
    server.join().unwrap();
    assert_eq!(code, exit::UNLOCKED);
}

#[test]
fn a_refusal_keeps_its_own_status_on_a_dead_compositor() {
    let (client, server) = UnixStream::pair().unwrap();
    drop(server);
    let conn = Connection::from_socket(client).unwrap();
    let mut queue = conn.new_event_queue::<()>();
    assert_eq!(
        finish(&conn, &mut queue, &mut (), exit::REFUSED),
        exit::REFUSED,
        "only an unlock waits for the compositor; a refusal is already final"
    );
}
