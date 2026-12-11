//! The authentication thread: one dedicated thread that runs the
//! [`Authenticator`] so the Wayland loop never blocks on PAM (which may
//! sleep for seconds in `pam_faildelay`, or wait on the network).
//!
//! ## Handing the secret over
//!
//! The UI thread copies the entry's bytes into the worker's own
//! [`SecretBuf`] (locked pages, [`crate::secret`]; behind a mutex the two
//! threads share). The entry keeps its bytes, disabled, while the check
//! runs, so the field draws its dots from them, and wipes them when the
//! answer comes. The worker checks its copy and wipes it as soon as the
//! check returns, whatever the verdict. Only one check is in flight at a time: the UI
//! submits again only after it has read the previous `Done`.
//!
//! ## Waking the loop
//!
//! Results go over a channel, and every send is followed by a write to an
//! eventfd the poll loop watches, so the loop sleeps without a timeout and
//! wakes exactly when there is something to read. A guard on the thread's
//! stack writes the eventfd once more when the thread ends for any
//! reason, unwinding included, and only after everything else the thread
//! holds has dropped (the event sender with it), so a worker that dies is
//! noticed (the channel then reads as disconnected) instead of leaving the
//! loop waiting forever.
//!
//! ## Failure is never success
//!
//! A disconnected channel, a poisoned mutex or a missing `Done` all mean
//! "no token": [`Worker::poll`] reports [`Gone`] and the caller exits
//! non-zero, leaving the session locked (the compositor paints it red and
//! accepts a new locker). With `panic = "abort"` in release a worker panic
//! takes the whole process down, with the same outcome.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use rustix::event::EventfdFlags;

use scootui::entry::{SecretBuf, SecretProtection};

use super::{Authenticated, Authenticator, Note, Rejection, Verdict};
pub use crate::secret::MAX_SECRET_BYTES;
use crate::secret::{self, NoRegion};

/// What the worker says.
#[derive(Debug)]
pub enum Event {
    /// A message for the screen, while a check runs.
    Note(Note),
    /// The check finished. `Ok` carries the only proof the lock accepts.
    Done(Result<Authenticated, Rejection>),
}

/// The worker is gone (its thread ended or its state is poisoned): no
/// check can ever succeed again in this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gone;

/// Why a submit did not start a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitError {
    /// A check is already running.
    Busy,
    /// Longer than [`MAX_SECRET_BYTES`] (the entry never lets it get there).
    TooLong,
    /// The worker is gone.
    Gone,
}

/// The UI thread's handle on the worker.
pub struct Worker {
    requests: Option<Sender<usize>>,
    events: Receiver<Event>,
    wake: Arc<OwnedFd>,
    secret: Arc<Mutex<SecretBuf>>,
    in_flight: bool,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worker")
            .field("in_flight", &self.in_flight)
            .finish_non_exhaustive()
    }
}

/// Writes the eventfd: one wakeup for the poll loop.
fn wake(fd: &OwnedFd) {
    // A full counter (2^64 - 2 pending wakeups) cannot happen; any error
    // here leaves the next real wakeup to carry the news.
    let _ = rustix::io::write(fd, &1u64.to_ne_bytes());
}

/// Wakes the loop when the thread ends, however it ends.
struct WakeOnExit(Arc<OwnedFd>);

impl Drop for WakeOnExit {
    fn drop(&mut self) {
        wake(&self.0);
    }
}

impl Worker {
    /// Start the thread with `auth`. The secret pages are allocated here,
    /// once; with no locked region for them the worker is not started
    /// ([`crate::secret::locked`]).
    pub fn spawn<A: Authenticator>(auth: A) -> io::Result<Self> {
        let wake_fd = Arc::new(rustix::event::eventfd(
            0,
            EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK,
        )?);
        let secret = secret::locked(MAX_SECRET_BYTES)
            .map_err(|NoRegion| io::Error::other(NoRegion.to_string()))?;
        let secret = Arc::new(Mutex::new(secret));
        let (request_tx, request_rx) = mpsc::channel::<usize>();
        let (event_tx, event_rx) = mpsc::channel::<Event>();
        let thread_wake = Arc::clone(&wake_fd);
        let thread_secret = Arc::clone(&secret);
        let thread = std::thread::Builder::new()
            .name(String::from("scootlock-auth"))
            .spawn(move || {
                // The guard first, so it drops (and wakes the loop) last.
                // Everything else the thread holds is moved into locals
                // declared after it, which drop before it, unwinding
                // included: by the wakeup the event sender is gone, so the
                // loop reads the channel as disconnected (`Gone`) even
                // though the thread has not finished yet. Left as closure
                // captures they would drop *after* the guard, and a poll
                // in between would see an empty, connected channel and a
                // running thread, then sleep forever with no wakeup left.
                let _guard = WakeOnExit(Arc::clone(&thread_wake));
                let mut auth = auth;
                let request_rx = request_rx;
                let event_tx = event_tx;
                let thread_secret = thread_secret;
                run(
                    &mut auth,
                    &request_rx,
                    &event_tx,
                    &thread_secret,
                    &thread_wake,
                );
            })?;
        Ok(Self {
            requests: Some(request_tx),
            events: event_rx,
            wake: wake_fd,
            secret,
            in_flight: false,
            thread: Some(thread),
        })
    }

    /// What protects the worker's copy (the caller warns when it is not
    /// everything). Not a secret.
    pub fn secret_protection(&self) -> Option<SecretProtection> {
        self.secret.lock().ok().map(|s| s.protection())
    }

    /// The fd to poll for [`Worker::poll`].
    pub fn wake_fd(&self) -> BorrowedFd<'_> {
        self.wake.as_fd()
    }

    /// Whether a check is running.
    pub fn in_flight(&self) -> bool {
        self.in_flight
    }

    /// Start a check of `secret`: copied into the worker's locked buffer
    /// here, so the caller wipes its own copy right after this returns,
    /// whatever it returns.
    pub fn submit(&mut self, secret: &[u8]) -> Result<(), SubmitError> {
        if self.in_flight {
            return Err(SubmitError::Busy);
        }
        if secret.len() > MAX_SECRET_BYTES {
            return Err(SubmitError::TooLong);
        }
        let Some(requests) = self.requests.as_ref() else {
            return Err(SubmitError::Gone);
        };
        {
            let Ok(mut buf) = self.secret.lock() else {
                return Err(SubmitError::Gone);
            };
            buf.clear();
            let Some(slot) = buf.as_mut_bytes().get_mut(..secret.len()) else {
                return Err(SubmitError::TooLong);
            };
            slot.copy_from_slice(secret);
        }
        if requests.send(secret.len()).is_err() {
            if let Ok(mut buf) = self.secret.lock() {
                buf.clear();
            }
            return Err(SubmitError::Gone);
        }
        self.in_flight = true;
        Ok(())
    }

    /// Drain the eventfd and hand every pending event to `on_event`.
    /// `Err(Gone)` once the worker can no longer answer: the caller must
    /// stop accepting input and exit with the session still locked.
    pub fn poll(&mut self, mut on_event: impl FnMut(Event)) -> Result<(), Gone> {
        let mut counter = [0u8; 8];
        let _ = rustix::io::read(&*self.wake, &mut counter);
        loop {
            match self.events.try_recv() {
                Ok(event) => {
                    if matches!(event, Event::Done(_)) {
                        self.in_flight = false;
                    }
                    on_event(event);
                }
                Err(TryRecvError::Empty) => {
                    let finished = self.thread.as_ref().is_some_and(JoinHandle::is_finished);
                    return if finished { Err(self.died()) } else { Ok(()) };
                }
                Err(TryRecvError::Disconnected) => return Err(self.died()),
            }
        }
    }
}

impl Worker {
    /// The thread is gone: no check is in flight any more, and no new one
    /// can start.
    fn died(&mut self) -> Gone {
        self.requests = None;
        self.in_flight = false;
        Gone
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Closing the request channel ends the thread's `recv` loop.
        self.requests = None;
        // Never block here: a check in flight holds the lock for as long
        // as PAM takes (forever, for a hung module), and exit must not
        // wait on it with the connection open. The worker wipes its copy
        // as soon as its check returns; the pages die with the process.
        if let Ok(mut buf) = self.secret.try_lock() {
            buf.clear();
        }
    }
}

/// The thread's loop: one check per request, until the UI side hangs up.
fn run(
    auth: &mut dyn Authenticator,
    requests: &Receiver<usize>,
    events: &Sender<Event>,
    secret: &Mutex<SecretBuf>,
    wake_fd: &OwnedFd,
) {
    while let Ok(len) = requests.recv() {
        let Ok(mut buf) = secret.lock() else {
            // Poisoned: nothing can be checked. Ending the thread is the
            // `Gone` the UI reads; no `Done` is sent.
            return;
        };
        let verdict = {
            let secret = buf.as_bytes().get(..len).unwrap_or(&[]);
            let mut note = |note: Note| {
                if events.send(Event::Note(note)).is_ok() {
                    wake(wake_fd);
                }
            };
            auth.check(secret, &mut note)
        };
        buf.clear();
        drop(buf);
        let result = match verdict {
            Verdict::Accepted => Ok(Authenticated::new()),
            Verdict::Rejected(rejection) => Err(rejection),
        };
        if events.send(Event::Done(result)).is_err() {
            return;
        }
        wake(wake_fd);
    }
}

#[cfg(test)]
impl Worker {
    /// The worker's buffer as it is now (the zeroization tests).
    pub(crate) fn secret_snapshot(&self) -> Vec<u8> {
        self.secret
            .lock()
            .map(|s| s.as_bytes().to_vec())
            .unwrap_or_default()
    }
}
