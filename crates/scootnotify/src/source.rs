//! Off-loop source resolution for the bar minimap's mark.
//!
//! The daemon's poll loop must never wait on scoot: a hovered card or a
//! focused notification-center row can change as fast as the pointer or a
//! key repeats, and a slow or wedged scoot would otherwise hold up card
//! animation, expiries, signals and input. So a request is only a slot and
//! a wake byte here; one worker thread, started by the first request,
//! runs the bounded `windows` query and wakes the loop with the answer
//! over the same socketpair the wake came on.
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
/// take the answer. The worker starts with the first request, never at
/// idle (an idle daemon that was never hovered holds no thread and no
/// fd). Dropping it closes the daemon's end of the socketpair, which ends
/// the thread.
pub struct Resolver {
    worker: Option<Worker>,
    /// The worker could not be started once: no retry every hover.
    no_worker: bool,
}

/// A started worker: the shared slots and the daemon's end of one duplex
/// socketpair (the loop writes a wake byte into it, the worker writes an
/// answer byte back), two fds in all where a pipe each way would be four.
struct Worker {
    shared: Arc<Mutex<Shared>>,
    end: UnixStream,
    _thread: JoinHandle<()>,
}

impl Default for Resolver {
    fn default() -> Self {
        Self::new()
    }
}

impl Resolver {
    /// A resolver with no worker yet.
    pub fn new() -> Self {
        Self {
            worker: None,
            no_worker: false,
        }
    }

    /// Whether the worker is running (a request has started it).
    #[cfg(test)]
    pub fn started(&self) -> bool {
        self.worker.is_some()
    }

    /// The fd the daemon's poll watches for a finished answer, once the
    /// worker runs.
    pub fn poll_fd(&self) -> Option<BorrowedFd<'_>> {
        self.worker.as_ref().map(|worker| worker.end.as_fd())
    }

    /// Queues `request`, replacing one the worker has not taken, and
    /// wakes it, starting it first if this is the first request. Never
    /// waits: a full socket buffer already has a wake coming. `false`
    /// when there is no worker and none can be started (said once): a
    /// missing feature, never a daemon failure, and the caller marks
    /// nothing.
    pub fn request(&mut self, request: Request) -> bool {
        if self.worker.is_none() && !self.no_worker {
            match Worker::start() {
                Ok(worker) => self.worker = Some(worker),
                Err(error) => {
                    scoot_rt::print::warn(format_args!(
                        "scootnotify: no source resolver ({error}); the minimap mark is off"
                    ));
                    self.no_worker = true;
                }
            }
        }
        let Some(worker) = self.worker.as_ref() else {
            return false;
        };
        let mut shared = lock(&worker.shared);
        shared.request = Some(request);
        drop(shared);
        let _ = rustix::io::write(worker.end.as_fd(), &[1]);
        true
    }

    /// Takes the latest answer, if one is ready: drains the answer bytes
    /// and leaves only the newest result.
    pub fn take(&mut self) -> Option<Found> {
        let worker = self.worker.as_ref()?;
        let mut buf = [0u8; 64];
        loop {
            match rustix::io::read(worker.end.as_fd(), &mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => {}
                Err(_) => break,
            }
        }
        lock(&worker.shared).result.take()
    }
}

impl Worker {
    /// Spawns the thread on one end of a fresh socketpair. Joining it on
    /// drop could wait for a query's bounded timeout, so the thread is
    /// left to finish on its own once the daemon's end closes; it owns
    /// nothing the daemon needs.
    fn start() -> std::io::Result<Self> {
        let (end, worker_end) = UnixStream::pair()?;
        // Only the daemon's end: the worker blocks on its own.
        end.set_nonblocking(true)?;
        let shared = Arc::new(Mutex::new(Shared::default()));
        let worker_shared = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name(String::from("scootnotify-source"))
            .spawn(move || worker(&worker_shared, &worker_end))?;
        Ok(Self {
            shared,
            end,
            _thread: thread,
        })
    }
}

/// One worker's loop: wait for a wake, take the newest request, resolve
/// it, publish the answer, wake the daemon.
fn worker(shared: &Arc<Mutex<Shared>>, end: &UnixStream) {
    let mut one = [0u8; 1];
    loop {
        match rustix::io::read(end.as_fd(), &mut one) {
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
        let _ = rustix::io::write(end.as_fd(), &[1]);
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
