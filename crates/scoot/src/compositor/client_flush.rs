//! Sending a slow client the events scoot holds for it as soon as its socket
//! can take them.
//!
//! wayland-backend queues each client's events in a userspace buffer and
//! writes them out when scoot flushes. A client that stops reading fills
//! its socket, the write fails with `WouldBlock`, and the rest stays in that
//! buffer (up to [`CLIENT_BUFFER_MAX`], see `client_buffer.rs`). Nothing in
//! the backend waits for the socket to drain: `flush(None)` drops each
//! client's error (`rs/server_impl/handle.rs:63-76` at the pinned
//! wayland-rs rev) and clients are watched for reading only
//! (`handle.rs:371`, `epoll::EventFlags::IN`). So a client that caught up
//! got the rest only when something else woke scoot: a key typed into a
//! terminal that had fallen behind arrived with the next pointer move.
//!
//! The backend does report the error when asked about one client
//! (`Handle::flush(Some(id))`), and lists its clients
//! (`Handle::with_all_clients`), so this needs no fork. [`State::flush_clients`]
//! flushes each client on its own and, for one whose socket is full, watches
//! that socket for writability through an epoll instance of its own (never
//! a duplicate fd: see [`ClientFlush::writable_watch`]); the watch flushes
//! that client when the socket drains and goes away once everything is sent.
//!
//! - **A client that keeps up** costs nothing new: no watch, no extra fd and
//!   no wakeup. A flush pass is one backend lock to list the clients, then
//!   one per client, into a list reused from pass to pass.
//! - **A client that never reads again** keeps one watch and one fd until
//!   the backend disconnects it when its queue passes [`CLIENT_BUFFER_MAX`]
//!   (unchanged). The watch is level-triggered on a socket that is not
//!   writable, so it never fires meanwhile: no spinning.
//! - **A client that is gone** (disconnected, or killed by the backend) is
//!   dropped from the table at the next pass, and its watch with it. The
//!   watch never holds the socket open, so the backend's close releases it
//!   at once, whatever killed the client.
//! - **A client scoot has no fd for** (XWayland: Smithay makes its socket
//!   and never hands it out) is retried on a timer instead, from
//!   [`RETRY_FIRST`] doubling to [`RETRY_MAX`], only while it is behind.
//! - **Any other error** (a broken pipe) is logged once per client, not per
//!   pass; the backend still disconnects that client when it reads the
//!   hang-up, as before.
//!
//! [`CLIENT_BUFFER_MAX`]: super::client_buffer::CLIENT_BUFFER_MAX

use std::cell::Cell;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::rc::Rc;
use std::time::Duration;

use rustix::event::epoll;
use smithay::reexports::calloop::generic::Generic;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken};
use smithay::reexports::wayland_server::backend::{ClientId, Handle};

use super::state::{ClientState, State};

#[cfg(test)]
mod tests;

/// The first retry for a client that is behind and has no fd to watch.
pub(crate) const RETRY_FIRST: Duration = Duration::from_millis(4);

/// The longest wait between retries for such a client: four wakeups a
/// second while it stays behind, none once it has caught up.
pub(crate) const RETRY_MAX: Duration = Duration::from_millis(250);

/// How scoot is waiting on one client that is behind, as tests see it.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Waiting {
    /// For its socket to become writable.
    Writable,
    /// On a backing-off timer (no fd to watch).
    Retry,
    /// Not at all: its last flush failed with something other than a full
    /// socket. Logged once; each pass still tries it, as before.
    Failed,
}

enum Wait {
    Writable(RegistrationToken),
    Retry(RegistrationToken),
    Failed,
}

impl Wait {
    #[cfg(test)]
    fn kind(&self) -> Waiting {
        match self {
            Wait::Writable(_) => Waiting::Writable,
            Wait::Retry(_) => Waiting::Retry,
            Wait::Failed => Waiting::Failed,
        }
    }

    /// Removes the source, if any. Never called from that source's own
    /// callback: those end themselves by what they return.
    fn cancel(self, loop_handle: &LoopHandle<'static, State>) {
        match self {
            Wait::Writable(token) | Wait::Retry(token) => loop_handle.remove(token),
            Wait::Failed => {}
        }
    }
}

struct Behind {
    id: ClientId,
    wait: Wait,
}

/// A writability watch's epoll fd, counted while it lives: one that
/// outlives its client is an fd and a calloop source leaked for the session.
struct Watched {
    fd: OwnedFd,
    live: Rc<Cell<usize>>,
}

impl Watched {
    fn new(fd: OwnedFd, live: &Rc<Cell<usize>>) -> Self {
        live.set(live.get() + 1);
        Self {
            fd,
            live: live.clone(),
        }
    }
}

impl AsFd for Watched {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.live.set(self.live.get() - 1);
    }
}

/// What the flush path has done, for tests and for a reviewer's eye.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// Watch or retry callbacks that ran.
    pub(crate) wakes: u64,
    /// Failures logged.
    pub(crate) failures_logged: u64,
}

/// The clients scoot is holding events for, and how it waits on each.
pub(crate) struct ClientFlush {
    handle: Handle,
    /// Every client, refilled each pass; kept so a pass allocates nothing
    /// once it has seen the most clients the session has had.
    ids: Vec<ClientId>,
    /// The clients that are behind: empty while every client keeps up.
    behind: Vec<Behind>,
    counts: Counts,
    /// Writability watches alive (see [`Watched`]).
    watches: Rc<Cell<usize>>,
}

impl ClientFlush {
    pub(crate) fn new(handle: Handle) -> Self {
        Self {
            handle,
            ids: Vec::new(),
            behind: Vec::new(),
            counts: Counts::default(),
            watches: Rc::new(Cell::new(0)),
        }
    }

    /// How many writability watches are alive.
    #[cfg(test)]
    pub(crate) fn watches(&self) -> usize {
        self.watches.get()
    }

    /// How scoot waits on `id`, or `None` when it is not behind.
    #[cfg(test)]
    pub(crate) fn waiting(&self, id: &ClientId) -> Option<Waiting> {
        self.position(id).map(|at| self.behind[at].wait.kind())
    }

    /// How many clients are behind.
    #[cfg(test)]
    pub(crate) fn behind(&self) -> usize {
        self.behind.len()
    }

    #[cfg(test)]
    pub(crate) fn counts(&self) -> Counts {
        self.counts
    }

    fn position(&self, id: &ClientId) -> Option<usize> {
        self.behind.iter().position(|behind| behind.id == *id)
    }

    /// Flushes every client, and starts or ends the wait on each by how its
    /// flush went.
    fn flush_all(&mut self, loop_handle: &LoopHandle<'static, State>) {
        self.ids.clear();
        let ids = &mut self.ids;
        self.handle.with_all_clients(|id| ids.push(id));
        for index in 0..self.ids.len() {
            let id = self.ids[index].clone();
            let flushed = self.handle.flush(Some(id.clone()));
            self.settle(id, flushed, loop_handle);
        }
        if !self.behind.is_empty() {
            self.forget_gone(loop_handle);
        }
    }

    fn settle(
        &mut self,
        id: ClientId,
        flushed: io::Result<()>,
        loop_handle: &LoopHandle<'static, State>,
    ) {
        let at = self.position(&id);
        match flushed {
            Ok(()) => {
                if let Some(at) = at {
                    self.behind.swap_remove(at).wait.cancel(loop_handle);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => match at {
                Some(at) if !matches!(self.behind[at].wait, Wait::Failed) => {}
                Some(at) => self.behind[at].wait = self.watch(&id, loop_handle),
                None => {
                    let wait = self.watch(&id, loop_handle);
                    self.behind.push(Behind { id, wait });
                }
            },
            Err(error) => match at {
                Some(at) if matches!(self.behind[at].wait, Wait::Failed) => {}
                Some(at) => {
                    std::mem::replace(&mut self.behind[at].wait, Wait::Failed).cancel(loop_handle);
                    self.log_failure(&id, &error);
                }
                None => {
                    self.log_failure(&id, &error);
                    self.behind.push(Behind {
                        id,
                        wait: Wait::Failed,
                    });
                }
            },
        }
    }

    /// Drops every entry whose client the backend no longer lists: it
    /// disconnected, or the backend killed it.
    fn forget_gone(&mut self, loop_handle: &LoopHandle<'static, State>) {
        let mut at = 0;
        while at < self.behind.len() {
            if self.ids.contains(&self.behind[at].id) {
                at += 1;
            } else {
                self.behind.swap_remove(at).wait.cancel(loop_handle);
            }
        }
    }

    /// Starts waiting on `id`: on its socket when scoot knows it, else on a
    /// timer.
    fn watch(&mut self, id: &ClientId, loop_handle: &LoopHandle<'static, State>) -> Wait {
        if let Some(watch) = self.writable_watch(id) {
            let client = id.clone();
            // The epoll instance is readable while the socket is writable
            // (or hung up).
            let source = Generic::new(
                Watched::new(watch, &self.watches),
                Interest::READ,
                Mode::Level,
            );
            match loop_handle.insert_source(source, move |_, _, state: &mut State| {
                Ok(if state.client_flush.retry(&client) {
                    PostAction::Continue
                } else {
                    PostAction::Remove
                })
            }) {
                Ok(token) => return Wait::Writable(token),
                Err(error) => tracing::debug!(
                    ?id,
                    error = %error.error,
                    "could not watch a wayland client's socket; retrying it on a timer"
                ),
            }
        }
        let client = id.clone();
        let mut delay = RETRY_FIRST;
        match loop_handle.insert_source(Timer::from_duration(delay), move |_, _, state| {
            if state.client_flush.retry(&client) {
                delay = (delay * 2).min(RETRY_MAX);
                TimeoutAction::ToDuration(delay)
            } else {
                TimeoutAction::Drop
            }
        }) {
            Ok(token) => Wait::Retry(token),
            Err(error) => {
                self.log_failure(id, &io::Error::other(error.error));
                Wait::Failed
            }
        }
    }

    /// An epoll instance watching `id`'s socket for writability, when it was
    /// admitted with its fd recorded ([`ClientState::with_socket`]).
    ///
    /// An epoll instance, not a duplicate of the socket: an epoll interest
    /// holds no reference to the socket, so when the backend closes its fd
    /// the socket is released and leaves every interest list, the backend's
    /// own included. A duplicate kept it open, and the backend, which takes
    /// a killed client out of its epoll only when that client's own read
    /// fails, then kept reporting the closed client ready and never returned
    /// from `dispatch_clients`.
    fn writable_watch(&self, id: &ClientId) -> Option<OwnedFd> {
        let data = self.handle.get_client_data(id.clone()).ok()?;
        let raw = data.downcast_ref::<ClientState>()?.socket?;
        // SAFETY: only called right after `Handle::flush(Some(id))` reported
        // `WouldBlock`, which it can only do for a client still in the
        // backend's store, whose `BufferedSocket` owns this fd (it was moved in
        // at `insert_client` and is closed only when the client is dropped).
        // Nothing runs between that flush and this `epoll_ctl` on this
        // thread, so the number still names that socket. The borrow ends with
        // the call: the interest list keeps no fd number to go stale.
        let socket = unsafe { BorrowedFd::borrow_raw(raw) };
        match watch_writable(socket) {
            Ok(watch) => Some(watch),
            Err(error) => {
                tracing::debug!(
                    ?id,
                    %error,
                    "could not watch a wayland client's socket; retrying it on a timer"
                );
                None
            }
        }
    }

    /// A watch or timer fired for `id`: flushes it. True while it is still
    /// behind (keep the source); false ends the source.
    fn retry(&mut self, id: &ClientId) -> bool {
        self.counts.wakes += 1;
        let Some(at) = self.position(id) else {
            return false;
        };
        match self.handle.flush(Some(id.clone())) {
            // Also a client the backend no longer has: nothing left to send.
            Ok(()) => {
                self.behind.swap_remove(at);
                false
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => true,
            Err(error) => {
                self.behind[at].wait = Wait::Failed;
                self.log_failure(id, &error);
                false
            }
        }
    }

    fn log_failure(&mut self, id: &ClientId, error: &io::Error) {
        self.counts.failures_logged += 1;
        match error.kind() {
            io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset => tracing::debug!(
                ?id,
                %error,
                "a wayland client's connection broke with events queued for it"
            ),
            _ => tracing::warn!(
                ?id,
                %error,
                "could not send a wayland client its queued events; retrying on each wakeup"
            ),
        }
    }
}

/// A new epoll instance that is readable while `socket` is writable (or
/// hung up), and that holds no reference to `socket`: see
/// [`ClientFlush::writable_watch`].
fn watch_writable(socket: BorrowedFd<'_>) -> rustix::io::Result<OwnedFd> {
    let watch = epoll::create(epoll::CreateFlags::CLOEXEC)?;
    epoll::add(
        &watch,
        socket,
        epoll::EventData::new_u64(0),
        epoll::EventFlags::OUT,
    )?;
    Ok(watch)
}

impl State {
    /// Sends every client what is queued for it, and makes sure a client
    /// whose socket is full gets the rest as soon as it can take it. See the
    /// module doc. Called wherever scoot used to call
    /// `DisplayHandle::flush_clients`.
    pub(crate) fn flush_clients(&mut self) {
        self.client_flush.flush_all(&self.loop_handle);
    }
}
