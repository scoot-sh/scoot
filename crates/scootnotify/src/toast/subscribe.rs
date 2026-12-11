//! The `toast` event subscription: one blocking thread on scoot's control
//! socket, and a wake pipe into the daemon's poll.
//!
//! A blocking thread rather than a non-blocking connection in the daemon:
//! a toast is a rare, tiny message, read a line at a time. The lines are
//! decoded by [`super::wire`], not `scoot_ipc::Client`, whose reply type
//! would link a decoder for everything scoot can send. The thread sleeps in `read(2)` (no wakeups), pushes each
//! `toast` event into a channel and writes one byte to a socketpair the
//! daemon already polls. Reconnects wait a second in the thread, never in
//! the daemon.
//!
//! A missed toast across a reconnect is accepted: it is a transient
//! confirmation, not state. Anything durable is a notification, which
//! takes the bus, not this channel.
//!
//! On a compositor that is not scoot the socket never appears and the
//! thread retries once a second for the session's life: there are no scoot
//! toasts there, and that one sleeping wake is the whole cost. The daemon
//! itself still polls no timer at idle.

use std::io::{BufReader, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use scoot_ipc::Toast;

use super::wire::{self, Message};

/// How long the thread waits before reconnecting after scoot is gone.
const RETRY: Duration = Duration::from_secs(1);

/// The subscription: the wake pipe's read end and the queued toasts.
pub struct Feed {
    wake: UnixStream,
    rx: Receiver<Toast>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Feed {
    /// Starts the subscription to the default scoot socket
    /// (`SCOOT_SOCKET`, else `$XDG_RUNTIME_DIR/scoot.sock`). A session with
    /// no compositor simply reconnects once a second in the thread; the
    /// daemon never waits on it.
    pub fn start() -> Option<Self> {
        Self::spawn(None)
    }

    /// [`Feed::start`] on an explicit socket path, for tests.
    pub fn start_at(path: &std::path::Path) -> Option<Self> {
        Self::spawn(Some(path.to_path_buf()))
    }

    fn spawn(path: Option<std::path::PathBuf>) -> Option<Self> {
        // A descriptor shortage is a reason to serve no toasts (the
        // compositor's reply then says "no subscriber" and a script's OSD
        // fallback runs), never to panic the notification daemon.
        let (wake, writer) = UnixStream::pair().ok()?;
        let _ = wake.set_nonblocking(true);
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name(String::from("scootnotify-toasts"))
            .spawn(move || run(path.as_deref(), &tx, writer, &stop_thread))
            .ok()?;
        Some(Self {
            wake,
            rx,
            stop,
            thread: Some(thread),
        })
    }

    /// The wake pipe's read end: what the daemon polls.
    pub fn fd(&self) -> BorrowedFd<'_> {
        self.wake.as_fd()
    }

    /// Takes every toast queued since the last call. Also drains the wake
    /// pipe, so a later write wakes the poll again.
    pub fn drain(&mut self) -> Vec<Toast> {
        let mut buf = [0u8; 64];
        while let Ok(count) = self.wake.read(&mut buf)
            && count > 0
        {}
        let mut toasts = Vec::new();
        while let Ok(toast) = self.rx.try_recv() {
            toasts.push(toast);
        }
        toasts
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // A blocking read holds the thread until the next toast or the
        // process exit; the thread is detached, never joined, so a daemon
        // shutdown is not delayed by a compositor that is still running.
        self.thread.take();
    }
}

/// The thread: connect, subscribe, forward every toast, reconnect on loss.
fn run(
    path: Option<&std::path::Path>,
    tx: &mpsc::Sender<Toast>,
    writer: UnixStream,
    stop: &AtomicBool,
) {
    while !stop.load(Ordering::Relaxed) {
        let stream = match path
            .map(std::path::Path::to_path_buf)
            .or_else(scoot_ipc::socket_path)
        {
            Some(path) => UnixStream::connect(path),
            None => Err(std::io::ErrorKind::NotFound.into()),
        };
        let Ok(stream) = stream else {
            thread::sleep(RETRY);
            continue;
        };
        if (&stream).write_all(wire::SUBSCRIBE).is_err() {
            thread::sleep(RETRY);
            continue;
        }
        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        match wire::read(&mut reader, &mut line) {
            Ok(Some(Message::Subscribed {})) => {}
            _ => {
                thread::sleep(RETRY);
                continue;
            }
        }
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            match wire::read(&mut reader, &mut line) {
                Ok(Some(Message::Toast(toast))) => {
                    if tx.send(toast).is_err() {
                        return;
                    }
                    let _ = (&writer).write(&[1]);
                }
                // An event kind this build does not know, or a reply to
                // nothing: skip it, never kill the subscription.
                Ok(Some(Message::Subscribed {} | Message::Other)) => {}
                Ok(None) | Err(_) => break,
            }
        }
        thread::sleep(RETRY);
    }
}
