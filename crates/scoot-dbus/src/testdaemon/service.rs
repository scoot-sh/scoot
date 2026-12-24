//! A stand-in service on a private bus, for the apps' tests: a thread that
//! owns a well-known name, answers each method call as the test says, and
//! records every call it was made. Nothing it is asked is ever carried out.
//! scootgreet's power tests stand it in for logind.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::net::{Shutdown, shutdown};

use crate::conn::{self, Conn, Event};
use crate::proto::{self, Writer};

/// One call the service was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The caller's unique name.
    pub sender: String,
    pub path: String,
    pub interface: String,
    pub member: String,
    pub signature: String,
    pub body: Vec<u8>,
}

/// How the service answers one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// A method return with this signature and body.
    Return(String, Vec<u8>),
    /// An error of this name.
    Error(String),
    /// No answer at all.
    Silent,
}

impl Answer {
    /// A return of one string.
    pub fn string(value: &str) -> Self {
        let mut body = Writer::new();
        body.str(value);
        Self::Return("s".to_owned(), body.take_body().unwrap_or_default())
    }

    /// A return with no body.
    pub fn empty() -> Self {
        Self::Return(String::new(), Vec::new())
    }
}

/// A signal for the service to send: path, interface, member, signature
/// and body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub path: String,
    pub interface: String,
    pub member: String,
    pub signature: String,
    pub body: Vec<u8>,
}

/// Signals waiting for the service's thread to send them: an answer can
/// queue one (a registry says a registration aloud), and so can a test.
pub type Outbox = Arc<Mutex<Vec<Outgoing>>>;

/// The service's thread, stopped and joined on drop.
pub struct Service {
    calls: Arc<Mutex<Vec<Call>>>,
    outbox: Outbox,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Service {
    /// Owns `name` on the bus at `bus` and answers with `answer`; panics
    /// (failing the test) when the bus refuses it the name.
    pub fn start(
        bus: &std::path::Path,
        name: &str,
        answer: impl Fn(&Call) -> Answer + Send + 'static,
    ) -> Self {
        Self::start_with(bus, name, Outbox::default(), answer)
    }

    /// As [`Service::start`], sending what is put in `outbox` as it comes.
    pub fn start_with(
        bus: &std::path::Path,
        name: &str,
        outbox: Outbox,
        answer: impl Fn(&Call) -> Answer + Send + 'static,
    ) -> Self {
        Self::start_asking(bus, name, proto::request::DO_NOT_QUEUE, outbox, answer)
    }

    /// As [`Service::start_with`], queued for `name` when another owns
    /// it: the bus hands it the name the moment that one lets go, in one
    /// `NameOwnerChanged` from the old owner to this one.
    pub fn start_queued(
        bus: &std::path::Path,
        name: &str,
        outbox: Outbox,
        answer: impl Fn(&Call) -> Answer + Send + 'static,
    ) -> Self {
        Self::start_asking(bus, name, 0, outbox, answer)
    }

    fn start_asking(
        bus: &std::path::Path,
        name: &str,
        flags: u32,
        outbox: Outbox,
        answer: impl Fn(&Call) -> Answer + Send + 'static,
    ) -> Self {
        let mut conn = conn::connect(bus).expect("the stand-in reaches its bus");
        own(&mut conn, name, flags);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let calls = Arc::clone(&calls);
            let stop = Arc::clone(&stop);
            let outbox = Arc::clone(&outbox);
            std::thread::spawn(move || serve(conn, &answer, &calls, &outbox, &stop))
        };
        Self {
            calls,
            outbox,
            stop,
            thread: Some(thread),
        }
    }

    /// Sends a signal from the service.
    pub fn emit(&self, signal: Outgoing) {
        if let Ok(mut outbox) = self.outbox.lock() {
            outbox.push(signal);
        }
    }

    /// Every call so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        self.calls
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn own(conn: &mut Conn, name: &str, flags: u32) {
    let mut body = Writer::new();
    body.str(name);
    body.u32(flags);
    conn.call(
        conn::BUS_NAME,
        conn::BUS_PATH,
        conn::BUS_INTERFACE,
        "RequestName",
        "su",
        &body.take_body().expect("a small body"),
        0,
        1,
    )
    .expect("RequestName goes out");
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut early = Vec::new();
    loop {
        assert!(
            Instant::now() < deadline,
            "the bus never gave the stand-in {name}"
        );
        let (events, _) = conn.pump();
        let mut owned = false;
        for event in events {
            match event {
                Event::Reply { token: 1, .. } => owned = true,
                other => early.push(other),
            }
        }
        if owned {
            conn.restash(early);
            return;
        }
        wait(conn, Duration::from_millis(50));
    }
}

fn serve(
    mut conn: Conn,
    answer: &dyn Fn(&Call) -> Answer,
    calls: &Mutex<Vec<Call>>,
    outbox: &Mutex<Vec<Outgoing>>,
    stop: &AtomicBool,
) {
    while !stop.load(Ordering::Relaxed) && !conn.dead() {
        send(&mut conn, outbox);
        let (events, _) = conn.pump();
        for event in events {
            let Event::MethodCall {
                sender,
                path,
                interface,
                member,
                serial,
                signature,
                body,
            } = event
            else {
                continue;
            };
            let call = Call {
                sender: sender.clone(),
                path,
                interface,
                member,
                signature,
                body,
            };
            let reply = answer(&call);
            if let Ok(mut calls) = calls.lock() {
                calls.push(call);
            }
            match reply {
                Answer::Return(sig, body) => conn.reply_return(&sender, serial, &sig, &body),
                Answer::Error(name) => conn.reply_error(&sender, serial, &name),
                Answer::Silent => {}
            }
            // What the answer queued goes out after the reply, as a
            // registry's does, and both now: an answer that takes its
            // time (the registry's slow keys) does not hold up the ones
            // before it.
            send(&mut conn, outbox);
            conn.flush();
        }
        wait(&conn, Duration::from_millis(20));
    }
    // Closed for the bus too, so the name is free by the time `Service`'s
    // drop returns. Dropping `conn` alone is not enough under `cargo test`: a
    // child another test is spawning holds a copy of the fd until it execs.
    let _ = shutdown(conn.as_fd(), Shutdown::Both);
}

fn send(conn: &mut Conn, outbox: &Mutex<Vec<Outgoing>>) {
    let Ok(mut outbox) = outbox.lock() else {
        return;
    };
    for signal in outbox.drain(..) {
        conn.signal(
            &signal.path,
            &signal.interface,
            &signal.member,
            &signal.signature,
            &signal.body,
        );
    }
}

/// Waits for the connection to have something, or `at_most`; flushes what
/// it owes first.
fn wait(conn: &Conn, at_most: Duration) {
    let fd = conn.as_fd();
    let mut flags = PollFlags::IN;
    if conn.want_write() {
        flags |= PollFlags::OUT;
    }
    let mut fds = [PollFd::new(&fd, flags)];
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: i64::try_from(at_most.as_nanos()).unwrap_or(50_000_000),
    };
    let _ = poll(&mut fds, Some(&timeout));
}
