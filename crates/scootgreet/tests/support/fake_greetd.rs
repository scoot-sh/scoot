//! A fake greetd for the tests: a Unix socket speaking greetd-ipc(7) with
//! scripted PAM conversations, modelling greetd 0.10.3's session state as
//! its source has it (`greetd/src/{server,context}.rs`,
//! `session/interface.rs`), not as the man page or `greetd_ipc`'s docs
//! describe it:
//!
//! - after an authentication failure the session worker has exited, so a
//!   `cancel_session` drops the session (`context.rs:224-230` takes it
//!   first) and then answers `error`, "unable to send message: Connection
//!   refused (os error 111)": measured on a real greetd 0.10.3;
//! - a session under configuration (`configuring`) survives an EOF on the
//!   connection that created it (`server.rs:73` returns without a cancel);
//! - after an error, the session's last message is cached and returned to
//!   every later `post_auth_message_response` (`interface.rs:159-165`);
//! - `create_session` fails with "a session is already being configured"
//!   until a `cancel_session` (`context.rs:185-186`); a cancel with nothing
//!   configured is a successful no-op (`context.rs:224-230`);
//! - `start_session` takes the configuring session whatever happens, and
//!   schedules it only when authentication is done (`context.rs:270-299`);
//! - a request that does not decode ends the connection with a cancel
//!   (`server.rs:288-290`).
//!
//! It has its own codec, written from the man page and greetd's types
//! independently of the client's, so a shared misreading cannot pass.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// One step of a scripted PAM conversation.
#[derive(Debug, Clone)]
pub enum Pam {
    /// A `secret` prompt and the answer that passes it.
    Secret(&'static str, &'static str),
    /// A `visible` prompt and the answer that passes it.
    Visible(&'static str, &'static str),
    /// An `info` message.
    Info(&'static str),
    /// An `error` message.
    Error(&'static str),
    /// A refusal with nothing asked (`auth requisite pam_deny.so`, a
    /// `pam_faillock preauth` lockout): the attempt fails at this step.
    Deny,
    /// PAM is busy this long (a fingerprint reader waited for, a slow
    /// check): no answer comes in the meantime.
    Pause(Duration),
    /// PAM says nothing more until [`FakeGreetd::release`].
    Hold,
    /// An `info` message, again and again.
    Chatter(&'static str),
    /// greetd drops the connection here, once.
    HangUp,
    /// greetd drops the connection here in every attempt.
    HangUpAlways,
}

/// What PAM says when an answer is wrong, as greetd words it
/// (`pam/mod.rs:21-33`, through `error.rs:36-40`).
pub const AUTH_ERR: &str = "pam_authenticate: AUTH_ERR";

/// What greetd answers a cancel whose session worker has exited.
pub const WORKER_GONE: &str = "unable to send message: Connection refused (os error 111)";

#[derive(Debug)]
struct Session {
    user: String,
    steps: VecDeque<Pam>,
    /// The question greetd last sent, waiting for an answer.
    asked: Option<Pam>,
    /// The cached failure every later question returns.
    failed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scheduled {
    pub user: String,
    pub cmd: Vec<String>,
    pub env: Vec<String>,
}

#[derive(Default)]
struct Context {
    scripts: HashMap<String, Vec<Pam>>,
    configuring: Option<Session>,
    scheduled: Option<Scheduled>,
    /// Every request decoded, in order, across connections.
    requests: Vec<Value>,
    /// Every response sent, in the same order.
    responses: Vec<Value>,
    connections: usize,
    /// Answer the next request of this type with a length header over any
    /// sane cap, then stop reading (a hostile or broken server).
    oversize_after: Option<&'static str>,
    /// How long the response being made takes.
    pause: Duration,
    /// The response being made waits for a release.
    hold: bool,
    released: bool,
    hang_up: bool,
    /// It has hung up once.
    hung_up: bool,
}

pub struct FakeGreetd {
    path: PathBuf,
    context: Arc<Mutex<Context>>,
    _dir: tempfile::TempDir,
}

impl FakeGreetd {
    /// Starts the fake on a socket in a fresh temporary directory.
    pub fn start(scripts: &[(&str, Vec<Pam>)]) -> Self {
        Self::start_with(scripts, None)
    }

    /// Starts a fake that answers the first request of type `after` with
    /// an oversized frame header.
    pub fn start_hostile(scripts: &[(&str, Vec<Pam>)], after: &'static str) -> Self {
        Self::start_with(scripts, Some(after))
    }

    fn start_with(scripts: &[(&str, Vec<Pam>)], oversize_after: Option<&'static str>) -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = scoot_rt::test_support::socket_path(dir.path(), "greetd.sock");
        let listener = UnixListener::bind(&path).expect("bind");
        let context = Arc::new(Mutex::new(Context {
            scripts: scripts
                .iter()
                .map(|(user, steps)| ((*user).to_owned(), steps.clone()))
                .collect(),
            oversize_after,
            ..Context::default()
        }));
        let shared = Arc::clone(&context);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let per_connection = Arc::clone(&shared);
                thread::spawn(move || serve(&per_connection, stream));
            }
        });
        Self {
            path,
            context,
            _dir: dir,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn lock(&self) -> MutexGuard<'_, Context> {
        self.context
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn scheduled(&self) -> Option<Scheduled> {
        self.lock().scheduled.clone()
    }

    pub fn configuring(&self) -> bool {
        self.lock().configuring.is_some()
    }

    pub fn requests(&self) -> Vec<Value> {
        self.lock().requests.clone()
    }

    pub fn responses(&self) -> Vec<Value> {
        self.lock().responses.clone()
    }

    /// How many `create_session`s greetd saw: PAM attempts started.
    pub fn creates(&self) -> usize {
        self.request_types()
            .iter()
            .filter(|t| *t == "create_session")
            .count()
    }

    pub fn request_types(&self) -> Vec<String> {
        self.requests()
            .iter()
            .map(|r| r["type"].as_str().unwrap_or("?").to_owned())
            .collect()
    }

    /// Lets PAM go on from a [`Pam::Hold`].
    pub fn release(&self) {
        self.lock().released = true;
    }

    pub fn connections(&self) -> usize {
        self.lock().connections
    }

    /// Waits until `done` holds, or fails the test after half a minute.
    pub fn wait_for(&self, what: &str, done: impl Fn(&FakeGreetd) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

fn serve(context: &Mutex<Context>, mut stream: UnixStream) {
    let lock = || {
        context
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    };
    lock().connections += 1;
    loop {
        let request = match read_frame(&mut stream) {
            Ok(Some(request)) => request,
            // EOF between frames, or inside the 4-byte header (greetd's
            // codec reads a short header as EOF too): greetd returns
            // without cancelling.
            Ok(None) => return,
            // Any other read error (a short body, bad JSON, a reset):
            // greetd cancels, then drops the connection.
            Err(_) => {
                lock().configuring = None;
                return;
            }
        };
        let (response, pause, hold, hang_up) = {
            let mut context = lock();
            context.requests.push(request.clone());
            let response = handle(&mut context, &request);
            (
                response,
                std::mem::take(&mut context.pause),
                std::mem::take(&mut context.hold),
                std::mem::take(&mut context.hang_up),
            )
        };
        thread::sleep(pause);
        while hold && !std::mem::take(&mut lock().released) {
            thread::sleep(Duration::from_millis(5));
        }
        if hang_up {
            // A fake-only state: the connection closes with `configuring`
            // still set, where greetd would only ever close it on an error
            // it cancels on. Harmless, since a client's next login always
            // sends cancel_session first, which clears it.
            return;
        }
        let hostile = {
            let mut context = lock();
            if let Some(response) = &response {
                context.responses.push(response.clone());
            }
            let hit = context.oversize_after.is_some()
                && request["type"].as_str() == context.oversize_after;
            if hit {
                context.oversize_after = None;
            }
            hit
        };
        if hostile {
            let _ = stream.write_all(&u32::MAX.to_ne_bytes());
            // Then behave as greetd does at EOF: keep the session.
            let mut rest = Vec::new();
            let _ = stream.read_to_end(&mut rest);
            return;
        }
        let Some(response) = response else {
            // Undecodable as a request: the same codec-error path.
            lock().configuring = None;
            return;
        };
        if write_frame(&mut stream, &response).is_err() {
            // A failed write is an error out of greetd's client handler
            // too, and its caller cancels on any error but EOF.
            lock().configuring = None;
            return;
        }
    }
}

fn handle(context: &mut Context, request: &Value) -> Option<Value> {
    Some(match request["type"].as_str()? {
        "create_session" => {
            let username = request.get("username")?.as_str()?.to_owned();
            if context.configuring.is_some() {
                return Some(error("error", "a session is already being configured"));
            }
            if context.scheduled.is_some() {
                return Some(error("error", "a session is already scheduled"));
            }
            // An unknown user still gets a password prompt that always
            // fails, as pam_unix does.
            let steps = context
                .scripts
                .get(&username)
                .cloned()
                .unwrap_or_else(|| vec![Pam::Secret("Password: ", "\u{0}never")]);
            context.configuring = Some(Session {
                user: username,
                steps: steps.into(),
                asked: None,
                failed: None,
            });
            question(context)
        }
        "post_auth_message_response" => {
            let response = match request.get("response") {
                None | Some(Value::Null) => None,
                Some(Value::String(text)) => Some(text.clone()),
                Some(_) => return None,
            };
            let Some(session) = context.configuring.as_mut() else {
                return Some(error("error", "no session under configuration"));
            };
            if let Some(failed) = &session.failed {
                return Some(error("auth_error", failed));
            }
            let Some(asked) = session.asked.take() else {
                return Some(error("error", "session has no pending questions"));
            };
            let passed = match asked {
                Pam::Secret(_, want) | Pam::Visible(_, want) => response.as_deref() == Some(want),
                Pam::Info(_) | Pam::Error(_) | Pam::Chatter(_) => true,
                Pam::Deny => false,
                Pam::Pause(_) | Pam::Hold | Pam::HangUp | Pam::HangUpAlways => {
                    unreachable!("never asked")
                }
            };
            if !passed {
                session.failed = Some(AUTH_ERR.to_owned());
                return Some(error("auth_error", AUTH_ERR));
            }
            question(context)
        }
        "start_session" => {
            let cmd = strings(request.get("cmd")?)?;
            let env = match request.get("env") {
                None => Vec::new(),
                Some(value) => strings(value)?,
            };
            let Some(session) = context.configuring.take() else {
                return Some(error("error", "no session active"));
            };
            if session.failed.is_some() {
                return Some(error("auth_error", AUTH_ERR));
            }
            if session.asked.is_some() || !session.steps.is_empty() {
                return Some(error("error", "session is not ready"));
            }
            context.scheduled = Some(Scheduled {
                user: session.user,
                cmd,
                env,
            });
            json!({"type": "success"})
        }
        "cancel_session" => match context.configuring.take() {
            // The worker exits after a failure; telling it fails, but the
            // session is already dropped.
            Some(session) if session.failed.is_some() => error("error", WORKER_GONE),
            _ => json!({"type": "success"}),
        },
        _ => return None,
    })
}

/// The configuring session's next message, or `success` once PAM is done.
fn question(context: &mut Context) -> Value {
    let Some(session) = context.configuring.as_mut() else {
        return error("error", "no session under configuration");
    };
    if let Some(failed) = &session.failed {
        return error("auth_error", failed);
    }
    while let Some(step) = session.steps.front() {
        match step {
            Pam::Pause(time) => context.pause += *time,
            Pam::Hold => context.hold = true,
            Pam::HangUpAlways => context.hang_up = true,
            Pam::HangUp => context.hang_up = !std::mem::replace(&mut context.hung_up, true),
            _ => break,
        }
        session.steps.pop_front();
    }
    match session.steps.pop_front() {
        None => json!({"type": "success"}),
        Some(Pam::Deny) => {
            session.failed = Some(AUTH_ERR.to_owned());
            error("auth_error", AUTH_ERR)
        }
        Some(step) => {
            let (kind, text) = match &step {
                Pam::Secret(text, _) => ("secret", *text),
                Pam::Visible(text, _) => ("visible", *text),
                Pam::Info(text) => ("info", *text),
                Pam::Error(text) => ("error", *text),
                Pam::Chatter(text) => {
                    session.steps.push_front(step.clone());
                    ("info", *text)
                }
                Pam::Deny | Pam::Pause(_) | Pam::Hold | Pam::HangUp | Pam::HangUpAlways => {
                    unreachable!("handled above")
                }
            };
            session.asked = Some(step);
            json!({"type": "auth_message", "auth_message_type": kind, "auth_message": text})
        }
    }
}

fn error(error_type: &str, description: &str) -> Value {
    json!({"type": "error", "error_type": error_type, "description": description})
}

fn strings(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// One frame: `Ok(None)` at a clean EOF, an error for anything else short.
pub fn read_frame(stream: &mut impl Read) -> io::Result<Option<Value>> {
    let mut header = [0u8; 4];
    let mut got = 0;
    while got < 4 {
        match stream.read(&mut header[got..])? {
            // EOF anywhere in the header is EOF, as greetd's codec reads it
            // (`greetd_ipc/src/codec/tokio.rs:44-49`); a short body is not.
            0 => return Ok(None),
            n => got += n,
        }
    }
    let len = u32::from_ne_bytes(header) as usize;
    if len > 1 << 20 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0; len];
    stream.read_exact(&mut body)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

pub fn write_frame(stream: &mut impl Write, value: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(value).map_err(io::Error::other)?;
    stream.write_all(&(body.len() as u32).to_ne_bytes())?;
    stream.write_all(&body)
}
