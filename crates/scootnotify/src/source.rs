//! Off-loop source resolution for the bar minimap's mark.
//!
//! The daemon's poll loop must never wait on scoot: a hovered card or a
//! focused notification-center row can change as fast as the pointer or a
//! key repeats, and a slow or wedged scoot would otherwise hold up card
//! animation, expiries, signals and input. So a request is only a slot and
//! a wake byte here; one worker thread runs the bounded `windows` query
//! and wakes the loop through a pipe with the answer.
//!
//! **The newest request wins.** A request that arrives while the worker
//! is busy replaces the queued one; a result whose sequence the daemon no
//! longer wants is dropped. The worker is single, so two hovers cannot
//! pile up threads or queries.
//!
//! The worker's query uses [`origin::locate_at`], whose connect, read and
//! write are all bounded by [`origin::LOCATE_TIMEOUT`]: a scoot with a
//! full accept backlog makes the worker wait that long, never the loop.
//! Its one `windows` reply answers both the bar's mark and the hovered
//! card's tether (the source column and its workspace's column count).

use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::origin;

/// The parts of a source that do not change between hovers: scoot's socket
/// (`None` uses the environment's), the sender's ancestry and names, and
/// the card's app hue. Shared by every request for the same source, so a
/// repeated hover or a return through another card allocates nothing.
#[derive(Debug, PartialEq, Eq)]
pub struct Data {
    pub socket: Option<PathBuf>,
    pub chain: Vec<u32>,
    pub names: [String; 2],
    pub hue: Option<u32>,
}

/// One resolution: the shared source data and the sequence that says which
/// answer the daemon still wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub seq: u64,
    pub data: Arc<Data>,
}

/// The worker's answer: the sequence it answers, the source window
/// (`None` for no match, no scoot, or origins off), and its column map
/// (`None` for no match or a floating source).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub seq: u64,
    pub window: Option<u64>,
    pub map: Option<origin::ColumnMap>,
}

#[derive(Default)]
struct Shared {
    /// The latest request not yet taken by the worker.
    request: Option<Request>,
    /// The latest answer not yet taken by the daemon.
    result: Option<Found>,
}

/// The daemon's end of the resolver: queue a request, poll its result,
/// take the answer. Dropping it closes the worker's wake pipe, which ends
/// the thread.
pub struct Resolver {
    shared: Arc<Mutex<Shared>>,
    /// The loop writes one byte here to wake the worker.
    wake: UnixStream,
    /// The worker writes one byte here when a result is ready.
    results: UnixStream,
    worker: Option<JoinHandle<()>>,
}

impl Resolver {
    /// Starts the worker. A failure is only a missing feature (the caller
    /// marks nothing); it is never a daemon failure.
    pub fn new() -> std::io::Result<Self> {
        let (wake, wake_worker) = UnixStream::pair()?;
        let (results_worker, results) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        results.set_nonblocking(true)?;
        let shared = Arc::new(Mutex::new(Shared::default()));
        let worker_shared = Arc::clone(&shared);
        let worker = std::thread::Builder::new()
            .name(String::from("scootnotify-source"))
            .spawn(move || worker(&worker_shared, &wake_worker, &results_worker))?;
        Ok(Self {
            shared,
            wake,
            results,
            worker: Some(worker),
        })
    }

    /// The fd the daemon's poll watches for a finished answer.
    pub fn poll_fd(&self) -> BorrowedFd<'_> {
        self.results.as_fd()
    }

    /// Queues `request`, replacing one the worker has not taken, and
    /// wakes it. Never waits: a full wake pipe already has a wake coming.
    pub fn request(&mut self, request: Request) {
        let mut shared = lock(&self.shared);
        shared.request = Some(request);
        drop(shared);
        let _ = rustix::io::write(self.wake.as_fd(), &[1]);
    }

    /// Takes the latest answer, if one is ready: drains the wake pipe and
    /// leaves only the newest result.
    pub fn take(&mut self) -> Option<Found> {
        let mut buf = [0u8; 64];
        loop {
            match rustix::io::read(self.results.as_fd(), &mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => {}
                Err(_) => break,
            }
        }
        lock(&self.shared).result.take()
    }
}

impl Drop for Resolver {
    fn drop(&mut self) {
        // Closing the wake end ends the worker's blocking read. Joining
        // could wait for a query's bounded timeout, so the thread is left
        // to finish on its own; it owns nothing the daemon needs.
        let _ = self.worker.take();
    }
}

/// One worker's loop: wait for a wake, take the newest request, resolve
/// it, publish the answer, wake the daemon.
fn worker(shared: &Arc<Mutex<Shared>>, wake: &UnixStream, results: &UnixStream) {
    let mut one = [0u8; 1];
    loop {
        match rustix::io::read(wake.as_fd(), &mut one) {
            Ok(0) => break,
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => break,
        }
        let request = lock(shared).request.take();
        let Some(request) = request else {
            continue;
        };
        let names = [
            request.data.names[0].as_str(),
            request.data.names[1].as_str(),
        ];
        let located = match &request.data.socket {
            Some(socket) => {
                origin::locate_at(socket, &request.data.chain, &names, origin::LOCATE_TIMEOUT)
            }
            None => origin::locate(&request.data.chain, &names),
        };
        let (window, map) = match located {
            Some(located) => (Some(located.window), located.map),
            None => (None, None),
        };
        lock(shared).result = Some(Found {
            seq: request.seq,
            window,
            map,
        });
        let _ = rustix::io::write(results.as_fd(), &[1]);
    }
}

/// A poisoned lock is recovered, not propagated: the worker only swaps
/// two `Option`s, so there is no half-updated state to protect.
fn lock(shared: &Arc<Mutex<Shared>>) -> std::sync::MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests;
