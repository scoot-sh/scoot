//! The read of the installed icon themes, off the daemon's loop.
//!
//! Reading them probes every directory they list (the real `hicolor` has
//! 649): 3 ms on tmpfs and 175 to 350 ms on virtiofs, against the 3 ms the
//! design gives `Notify` to commit. So the loop only asks, through a slot
//! and a wake byte, and one worker thread reads and wakes the loop with
//! the answer over the same socketpair (the shape of [`crate::source`]'s
//! resolver).
//!
//! **The newest request wins.** One slot holds the request the worker has
//! not taken, one slot the answer the loop has not taken: a burst of cards
//! or a look that changes twice cannot queue reads, grow memory, or start
//! a second thread. The worker starts with the first request, never at
//! idle, and ends when the reader drops (the socketpair closes).

use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use scootui::icon::theme::Themes;

/// What the worker runs to read one theme from the bases.
pub(super) type ReadFn = Arc<dyn Fn(&str, &[PathBuf]) -> Themes + Send + Sync>;

/// The real read.
pub(super) fn read_themes() -> ReadFn {
    Arc::new(Themes::read)
}

#[derive(Default)]
struct Shared {
    /// The theme asked for and not yet taken by the worker.
    request: Option<String>,
    /// The latest read not yet taken by the loop.
    result: Option<Themes>,
}

/// The loop's end: ask, poll the fd, take the answer.
pub(super) struct Reader {
    shared: Arc<Mutex<Shared>>,
    /// The loop's end of one duplex socketpair: the loop writes a byte
    /// into it to wake the worker, and the worker writes one back when an
    /// answer is ready (two fds in all, where a pipe each way is four).
    end: UnixStream,
    worker: JoinHandle<()>,
}

impl Reader {
    /// Starts the worker, which reads under `bases` with `read`. A failure
    /// is the caller's to handle (it reads on the loop, as it used to).
    pub(super) fn new(bases: Vec<PathBuf>, read: ReadFn) -> std::io::Result<Self> {
        let (end, worker_end) = UnixStream::pair()?;
        // Only the loop's end: the worker blocks on its own.
        end.set_nonblocking(true)?;
        let shared = Arc::new(Mutex::new(Shared::default()));
        let worker_shared = Arc::clone(&shared);
        let worker = std::thread::Builder::new()
            .name(String::from("scootnotify-icons"))
            .spawn(move || worker(&worker_shared, &worker_end, &bases, &read))?;
        Ok(Self {
            shared,
            end,
            worker,
        })
    }

    /// Whether the worker is gone (a panic in a read): its pipe then reads
    /// as closed, so the loop must drop this reader, not poll it again.
    pub(super) fn is_dead(&self) -> bool {
        self.worker.is_finished()
    }

    /// The fd the daemon's poll watches for a finished read.
    pub(super) fn poll_fd(&self) -> BorrowedFd<'_> {
        self.end.as_fd()
    }

    /// Asks for `theme`, replacing a request the worker has not taken, and
    /// wakes it. Never waits: a full socket buffer already has a wake coming.
    pub(super) fn request(&self, theme: &str) {
        lock(&self.shared).request = Some(theme.to_owned());
        let _ = rustix::io::write(self.end.as_fd(), &[1]);
    }

    /// Takes the latest read, if one is ready; drains the answer pipe.
    pub(super) fn take(&self) -> Option<Themes> {
        let mut buf = [0u8; 64];
        loop {
            match rustix::io::read(self.end.as_fd(), &mut buf) {
                Ok(0) | Err(rustix::io::Errno::AGAIN) => break,
                Ok(_) | Err(rustix::io::Errno::INTR) => {}
                Err(_) => break,
            }
        }
        lock(&self.shared).result.take()
    }
}

/// One worker's loop: wait for a wake, take the newest request, read,
/// publish, wake the loop.
fn worker(shared: &Arc<Mutex<Shared>>, end: &UnixStream, bases: &[PathBuf], read: &ReadFn) {
    let mut one = [0u8; 1];
    loop {
        match rustix::io::read(end.as_fd(), &mut one) {
            Ok(0) => break,
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => break,
        }
        let Some(theme) = lock(shared).request.take() else {
            continue;
        };
        let themes = read(&theme, bases);
        lock(shared).result = Some(themes);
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
