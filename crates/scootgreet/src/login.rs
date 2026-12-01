//! `scootgreet login`: the conversation driven headless against
//! `$GREETD_SOCK`, every prompt answered with the next line of input.
//!
//! The order of a run: refuse a core dump and `ptrace` (the process holds
//! answers), find the session, open the answers, connect, then drive the
//! conversation until greetd has the session or the login has failed. A
//! failure that leaves greetd's state unknown (the connection broke, a
//! frame was refused) reconnects once and cancels, so this never leaves a
//! configuring session behind for the next greeter.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, IsTerminal as _, Read, Write};
use std::os::fd::AsFd as _;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::answers::Answers;
use crate::cli::LoginArgs;
use crate::greetd::client::{self, Client};
use crate::greetd::conversation::{Conversation, Failure, Login, Next, Reason};
use crate::greetd::frame::Request;
use crate::greetd::secret::{AnswerBuf, FrameError};
use crate::session;

#[cfg(test)]
mod tests;

/// How long the clean-up cancel waits for greetd before giving up.
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);

/// The longest message from greetd or PAM printed, in bytes.
const MAX_MESSAGE: usize = 512;

/// Where the parts of a run come from, so tests can supply their own.
pub struct Env {
    pub greetd_sock: Option<OsString>,
    pub xdg_data_dirs: Option<OsString>,
}

impl Env {
    pub fn from_process() -> Self {
        Self {
            greetd_sock: std::env::var_os("GREETD_SOCK"),
            xdg_data_dirs: std::env::var_os("XDG_DATA_DIRS"),
        }
    }
}

/// Runs `scootgreet login`; the process exit status.
pub fn run(args: &LoginArgs, env: &Env, err: &mut impl Write) -> i32 {
    // No core file with an answer in it, and no `ptrace` or
    // `/proc/PID/mem` from other processes of the greeter's uid.
    if let Err(error) =
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        let _ = writeln!(
            err,
            "scootgreet: could not mark the process non-dumpable: {error}"
        );
    }
    let name = args.session.as_deref().unwrap_or(session::DEFAULT);
    let session = match session::find(name, env.xdg_data_dirs.as_deref()) {
        Ok(session) => session,
        Err(error) => {
            let _ = writeln!(err, "scootgreet: session `{name}`: {error}");
            return 2;
        }
    };
    let sock = match env.greetd_sock.as_deref() {
        Some(sock) if !sock.is_empty() => Path::new(sock),
        _ => {
            let _ = writeln!(
                err,
                "scootgreet: GREETD_SOCK is not set; run this as greetd's greeter \
                 (its default_session command)"
            );
            return 2;
        }
    };
    let source = match open_answers(args.answers_fd) {
        Ok(source) => source,
        Err(why) => {
            let _ = writeln!(err, "scootgreet: {why}");
            return 2;
        }
    };
    let mut client = match Client::connect(sock) {
        Ok(client) => client,
        Err(error) => {
            let _ = writeln!(err, "scootgreet: connecting to {}: {error}", sock.display());
            return 2;
        }
    };
    let mut conversation = Conversation::new(Login {
        username: args.user.clone(),
        cmd: session.cmd,
        env: session.env,
    });
    let mut answers = Answers::new(source);
    match drive(
        &mut conversation,
        &mut client,
        &mut answers,
        &mut RealClock,
        err,
    ) {
        Ok(()) => {
            let _ = writeln!(
                err,
                "scootgreet: session scheduled; greetd starts it when this greeter exits"
            );
            0
        }
        Err(failed) => {
            if !failed.cancelled {
                drop(client);
                cleanup(sock);
            }
            1
        }
    }
}

/// The answer source: a duplicate of stdin, or `/proc/self/fd/N` reopened
/// (`std` has no safe way to adopt a numbered descriptor, and this crate
/// forbids `unsafe`). Either way it is read unbuffered. A terminal is
/// refused: nothing would turn its echo off, so a secret would show.
fn open_answers(fd: Option<u32>) -> Result<File, String> {
    let file = match fd {
        None => io::stdin()
            .as_fd()
            .try_clone_to_owned()
            .map(File::from)
            .map_err(|error| format!("reading stdin: {error}"))?,
        Some(fd) => File::open(format!("/proc/self/fd/{fd}"))
            .map_err(|error| format!("--answers-fd {fd}: {error}"))?,
    };
    if file.is_terminal() {
        return Err(
            "answers come from a pipe or a file, never a terminal (nothing would \
                    hide a secret as it is typed); use agreety to log in by hand"
                .to_owned(),
        );
    }
    Ok(file)
}

/// A clock the driver can be tested with.
pub trait Clock {
    fn now(&self) -> Instant;
    fn sleep_until(&mut self, at: Instant);
}

struct RealClock;

impl Clock for RealClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep_until(&mut self, at: Instant) {
        let now = Instant::now();
        if at > now {
            std::thread::sleep(at - now);
        }
    }
}

/// A failed drive. Its message has been printed.
#[derive(Debug, PartialEq, Eq)]
pub struct Failed {
    /// Whether greetd confirmed a cancel after the last `create_session`.
    pub cancelled: bool,
}

/// Drives `conversation` to `Started` or a failure, printing every message
/// and refusal to `err` (prompts by their text only; never an answer).
pub fn drive<S: Read + Write, R: Read>(
    conversation: &mut Conversation,
    client: &mut Client<S>,
    answers: &mut Answers<R>,
    clock: &mut impl Clock,
    err: &mut impl Write,
) -> Result<(), Failed> {
    let mut response;
    // One frame buffer for the run, wiped after every answer.
    let mut frame = AnswerBuf::new();
    let mut next = conversation.begin(clock.now());
    loop {
        match next {
            Next::Send(request) => {
                if let Err(error) = client.send(request) {
                    return Err(broken(err, &error));
                }
                response = match client.recv() {
                    Ok(response) => response,
                    Err(error) => return Err(broken(err, &error)),
                };
                next = conversation.on_response(&response, clock.now());
            }
            Next::Await => {
                response = match client.recv() {
                    Ok(response) => response,
                    Err(error) => return Err(broken(err, &error)),
                };
                next = conversation.on_response(&response, clock.now());
            }
            Next::Ask { echo, prompt } => {
                let kind = if echo { "visible" } else { "secret" };
                let _ = writeln!(err, "scootgreet: {kind} prompt: {}", clean(prompt));
                match answer(client, answers, &mut frame) {
                    Ok(()) => next = conversation.answer_sent(),
                    Err(why) => {
                        let _ = writeln!(err, "scootgreet: {why}");
                        next = conversation.abort();
                    }
                }
            }
            Next::Notice { error, text } => {
                let kind = if error { "error" } else { "info" };
                let _ = writeln!(err, "scootgreet: {kind}: {}", clean(text));
                next = conversation.acknowledged();
            }
            Next::Rejected { .. } => {
                // The same line for every refusal, whatever PAM's reason:
                // nothing here says whether the account exists.
                let now = clock.now();
                let wait = conversation
                    .locked_until(now)
                    .map_or(Duration::ZERO, |at| at - now);
                let _ = writeln!(
                    err,
                    "scootgreet: login incorrect; next attempt in {} s",
                    // Rounded up: "0 s" would read as no wait at all.
                    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
                );
                next = conversation.begin(now);
            }
            Next::Wait(at) => {
                clock.sleep_until(at);
                next = conversation.begin(clock.now());
            }
            Next::Started => return Ok(()),
            Next::Failed(failure) => {
                report(err, failure);
                return Err(Failed {
                    cancelled: failure.cancelled,
                });
            }
        }
    }
}

/// Reads the next answer and writes it as one frame, wiping both buffers
/// the moment it is written.
fn answer<S: Read + Write, R: Read>(
    client: &mut Client<S>,
    answers: &mut Answers<R>,
    frame: &mut AnswerBuf,
) -> Result<(), String> {
    let encoded = match answers.next_answer() {
        Ok(Some(answer)) => frame
            .encode(answer.as_bytes())
            .map(|bytes| client.send_raw(bytes)),
        Ok(None) => return Err("no answer left for the prompt".to_owned()),
        Err(error) => return Err(error.to_string()),
    };
    answers.wipe();
    frame.wipe();
    match encoded {
        Ok(sent) => sent.map_err(|error| error.to_string()),
        Err(FrameError::TooLong | FrameError::NoRoom) => Err("an answer is too long".to_owned()),
        Err(FrameError::NotUtf8) => Err("an answer is not valid UTF-8".to_owned()),
    }
}

fn broken(err: &mut impl Write, error: &client::Error) -> Failed {
    let _ = writeln!(err, "scootgreet: {error}");
    Failed { cancelled: false }
}

fn report(err: &mut impl Write, failure: Failure<'_>) {
    let _ = match failure.reason {
        Reason::Greetd(text) => writeln!(err, "scootgreet: greetd: {}", clean(text)),
        Reason::StartFailed(text) => {
            writeln!(
                err,
                "scootgreet: greetd could not start the session: {}",
                clean(text)
            )
        }
        Reason::Protocol(why) => writeln!(err, "scootgreet: greetd protocol error: {why}"),
        Reason::Aborted => writeln!(err, "scootgreet: login abandoned"),
        Reason::Misuse(why) => writeln!(err, "scootgreet: internal error: {why}"),
    };
}

/// Reconnects once and cancels, so a broken run leaves nothing configured.
/// Best effort, bounded by [`CLEANUP_TIMEOUT`]: the login has failed either
/// way.
fn cleanup(sock: &Path) {
    let Ok(mut client) = Client::connect(sock) else {
        return;
    };
    let _ = client.set_timeout(Some(CLEANUP_TIMEOUT));
    if client.send(Request::CancelSession).is_ok() {
        let _ = client.recv();
    }
}

/// greetd and PAM text for a terminal: control characters dropped (no
/// escape sequences reach the terminal) and cut at [`MAX_MESSAGE`] bytes on
/// a character boundary.
pub fn clean(text: &str) -> Clean<'_> {
    Clean(text)
}

pub struct Clean<'a>(&'a str);

impl std::fmt::Display for Clean<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use std::fmt::Write as _;
        let mut used = 0;
        for c in self.0.trim().chars() {
            if c.is_control() {
                continue;
            }
            used += c.len_utf8();
            if used > MAX_MESSAGE {
                return f.write_str("…");
            }
            f.write_char(c)?;
        }
        Ok(())
    }
}
