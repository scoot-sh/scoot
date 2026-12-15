//! `scootgreet login`: the conversation driven headless against
//! `$GREETD_SOCK`, every prompt answered with the next line of input.
//!
//! The order of a run: take the answer source (an inherited descriptor is
//! adopted before this process opens any of its own), refuse a core dump
//! (non-dumpable and a core size limit of 0) and `ptrace` (the process
//! holds answers), find the session, connect,
//! then drive the conversation until greetd has the session or the login
//! has failed. A failure that leaves greetd's state unknown (the connection
//! broke, a frame was refused) reconnects once and cancels, so this never
//! leaves a configuring session behind for the next greeter.

use std::ffi::OsString;
use std::fmt::{self, Write as _};
use std::fs::File;
use std::io::{self, IsTerminal as _, Read, Write};
use std::os::fd::AsFd as _;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::answers::{self, Answers, Prefetch, Source};
use crate::cli::LoginArgs;
use crate::fd;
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

/// Exit status: greetd accepted the session.
pub const STARTED: i32 = 0;
/// Exit status: the login failed; nothing was started.
pub const FAILED: i32 = 1;
/// Exit status: a usage or setup error, or unusable answers.
pub const SETUP: i32 = 2;
/// Exit status: the connection broke after `start_session` was sent, so
/// greetd may or may not start the session.
pub const UNKNOWN: i32 = 3;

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

/// One line per write: each message is built in a reused buffer and
/// written with one `write_all`, so this process's lines do not interleave
/// with greetd's on a shared stderr.
pub struct Say<'w, W: Write> {
    out: &'w mut W,
    line: String,
}

impl<'w, W: Write> Say<'w, W> {
    pub fn new(out: &'w mut W) -> Self {
        Self {
            out,
            line: String::with_capacity(MAX_MESSAGE + 64),
        }
    }

    pub fn line(&mut self, message: fmt::Arguments<'_>) {
        self.line.clear();
        let _ = writeln!(self.line, "scootgreet: {message}");
        let _ = self.out.write_all(self.line.as_bytes());
    }
}

/// Runs `scootgreet login`; the process exit status.
pub fn run(args: &LoginArgs, env: &Env, err: &mut impl Write) -> i32 {
    // First: an inherited descriptor is adopted before this process opens
    // any descriptor of its own (`fd::adopt`'s safety argument).
    let source = open_answers(args.answers_fd);
    let mut say = Say::new(err);
    let source = match source {
        Ok(source) => source,
        Err(why) => {
            say.line(format_args!("{why}"));
            return SETUP;
        }
    };
    // No copy of an answer outside this process, even after a panic
    // (`panic = "abort"` skips zeroing). Non-dumpable: no `ptrace` or
    // `/proc/PID/mem` from other processes of the greeter's uid. Core size
    // limit 0, soft and hard: no core file either, which non-dumpable
    // alone does not give where `fs.suid_dumpable` is 2 (systemd sets it,
    // and systemd-coredump then stores root-only cores; it honors
    // `RLIMIT_CORE`, as the kernel does for a file `core_pattern`). If
    // either cannot be set, no answer is read.
    if let Err(error) =
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        say.line(format_args!(
            "could not mark the process non-dumpable ({error}); refusing to read answers"
        ));
        return SETUP;
    }
    if let Err(error) = rustix::process::setrlimit(
        rustix::process::Resource::Core,
        rustix::process::Rlimit {
            current: Some(0),
            maximum: Some(0),
        },
    ) {
        say.line(format_args!(
            "could not set the core size limit to 0 ({error}); refusing to read answers"
        ));
        return SETUP;
    }
    let name = args.session.as_deref().unwrap_or(session::DEFAULT);
    let session = match session::find(name, env.xdg_data_dirs.as_deref()) {
        Ok(session) => session,
        Err(error) => {
            say.line(format_args!("session `{name}`: {error}"));
            return SETUP;
        }
    };
    let sock = match env.greetd_sock.as_deref() {
        Some(sock) if !sock.is_empty() => Path::new(sock),
        _ => {
            say.line(format_args!(
                "GREETD_SOCK is not set; run this as greetd's greeter (its \
                 default_session command)"
            ));
            return SETUP;
        }
    };
    let mut client = match Client::connect(sock) {
        Ok(client) => client,
        Err(error) => {
            say.line(format_args!("connecting to {}: {error}", sock.display()));
            return SETUP;
        }
    };
    let mut conversation = Conversation::new(
        Login {
            username: args.user.clone(),
            cmd: session.cmd,
            env: session.env,
        },
        args.max_attempts,
    );
    let mut answers = Answers::new(source);
    let outcome = drive(
        &mut conversation,
        &mut client,
        &mut answers,
        &mut RealClock,
        &mut say,
    );
    match outcome {
        Ok(()) => {
            say.line(format_args!(
                "session accepted; greetd starts it when this greeter exits"
            ));
            STARTED
        }
        Err(failed) => {
            if !failed.cancelled {
                drop(client);
                cleanup(sock);
            }
            failed.status
        }
    }
}

/// The answer source, read unbuffered: a duplicate of stdin, or the
/// inherited descriptor `--answers-fd` names, adopted as is (`fd.rs` says
/// why it is not reopened). A terminal is refused: nothing would turn its
/// echo off, so a secret would show.
fn open_answers(fd: Option<u32>) -> Result<File, String> {
    let file = match fd {
        None => io::stdin()
            .as_fd()
            .try_clone_to_owned()
            .map(File::from)
            .map_err(|error| format!("reading stdin: {error}"))?,
        Some(n) => fd::adopt(n).map_err(|error| match error {
            fd::Error::Stdio => format!(
                "--answers-fd {n}: 0, 1 and 2 are the standard streams; give answers on \
                 stdin without --answers-fd"
            ),
            fd::Error::Range => format!("--answers-fd {n}: not a file descriptor"),
            fd::Error::Again => format!("--answers-fd {n}: already taken"),
            fd::Error::NotOpen(error) => format!("--answers-fd {n}: {error}"),
        })?,
    };
    // Something that can hold answers at all: not an `O_PATH` handle, not
    // write-only, not a directory. Each would only fail at the first
    // prompt, after an attempt PAM counts was opened.
    let unusable = match rustix::fs::fcntl_getfl(&file) {
        Ok(flags) if flags.contains(rustix::fs::OFlags::PATH) => Some("an O_PATH descriptor"),
        Ok(flags) if flags & rustix::fs::OFlags::RWMODE == rustix::fs::OFlags::WRONLY => {
            Some("open for writing only")
        }
        Ok(_) => None,
        Err(_) => Some("not a readable descriptor"),
    }
    .or_else(|| {
        file.metadata()
            .is_ok_and(|m| m.is_dir())
            .then_some("a directory")
    });
    if let Some(why) = unusable {
        let name = fd.map_or_else(|| "stdin".to_owned(), |n| format!("--answers-fd {n}"));
        return Err(format!(
            "{name} is {why}; answers come from a pipe, a socket or a file"
        ));
    }
    if file.is_terminal() {
        return Err(
            "answers come from a pipe, a socket or a file, never a terminal \
                    (nothing would hide a secret as it is typed); use agreety to log in by hand"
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
    /// Whether greetd's state is known to be clean (a cancel confirmed
    /// since the last `create_session`). When false, the caller reconnects
    /// and cancels.
    pub cancelled: bool,
    /// The exit status: [`FAILED`], [`SETUP`] (unusable answers) or
    /// [`UNKNOWN`].
    pub status: i32,
}

/// Why no answer was sent.
enum NoAnswer {
    /// The input ran out.
    Exhausted,
    /// The input holds an unusable answer (too long, not UTF-8, a NUL, a
    /// read error).
    Unusable(String),
    /// The write to greetd failed.
    Broken(client::Error),
}

/// Drives `conversation` to `Started` or a failure, printing every message
/// and refusal through `say` (prompts by their text only; never an
/// answer).
pub fn drive<S: Read + Write, R: Source, W: Write>(
    conversation: &mut Conversation,
    client: &mut Client<S>,
    answers: &mut Answers<R>,
    clock: &mut impl Clock,
    say: &mut Say<'_, W>,
) -> Result<(), Failed> {
    let mut response;
    // One frame buffer for the run, wiped after every answer.
    let mut frame = AnswerBuf::new();
    // Set when an answer could not be used: the failure that follows exits
    // with SETUP rather than FAILED.
    let mut unusable = false;
    // Before the first attempt: an input with no answer, or an unusable
    // first answer, ends the run before greetd opens a PAM attempt (one
    // abandoned at its prompt counts as a failure).
    match answers.prefetch() {
        Ok(Prefetch::Exhausted) => {
            say.line(format_args!(
                "no answers on input; nothing was sent to greetd"
            ));
            return Err(Failed {
                cancelled: true,
                status: SETUP,
            });
        }
        Ok(Prefetch::Ready | Prefetch::Unknown) => {}
        Err(error) => {
            say.line(format_args!(
                "{}; nothing was sent to greetd",
                unusable_text(&error)
            ));
            return Err(Failed {
                cancelled: true,
                status: SETUP,
            });
        }
    }
    let mut next = conversation.begin(clock.now());
    loop {
        match next {
            Next::Send(request) => {
                if let Err(error) = client.send(request) {
                    return Err(broken(say, conversation, &error));
                }
                response = match client.recv() {
                    Ok(response) => response,
                    Err(error) => return Err(broken(say, conversation, &error)),
                };
                next = conversation.on_response(&response, clock.now());
            }
            Next::Await => {
                response = match client.recv() {
                    Ok(response) => response,
                    Err(error) => return Err(broken(say, conversation, &error)),
                };
                next = conversation.on_response(&response, clock.now());
            }
            Next::Ask { echo, prompt } => {
                let kind = if echo { "visible" } else { "secret" };
                say.line(format_args!("{kind} prompt: {}", clean(prompt)));
                match answer(client, answers, &mut frame) {
                    Ok(()) => next = conversation.answer_sent(),
                    Err(NoAnswer::Exhausted) => {
                        say.line(format_args!("no answer left for the prompt"));
                        next = conversation.abort();
                    }
                    Err(NoAnswer::Unusable(why)) => {
                        say.line(format_args!("{why}"));
                        unusable = true;
                        next = conversation.abort();
                    }
                    Err(NoAnswer::Broken(error)) => {
                        return Err(broken(say, conversation, &error));
                    }
                }
            }
            Next::Notice { error, text } => {
                let kind = if error { "error" } else { "info" };
                say.line(format_args!("{kind}: {}", clean(text)));
                next = conversation.acknowledged();
            }
            Next::Rejected { retry, .. } => {
                // No new attempt once the answers are gone or the next one
                // is unusable: PAM would count the abandoned attempt as one
                // more failure.
                if retry {
                    match answers.prefetch() {
                        Ok(Prefetch::Exhausted) => conversation.out_of_answers(),
                        Ok(Prefetch::Ready | Prefetch::Unknown) => {}
                        Err(error) => {
                            say.line(format_args!("{}", unusable_text(&error)));
                            unusable = true;
                            conversation.out_of_answers();
                        }
                    }
                }
                // The same line and the same wait for every refusal, the
                // last one included: nothing here says whether the account
                // exists or why PAM said no.
                let now = clock.now();
                let wait = conversation
                    .locked_until(now)
                    .map_or(Duration::ZERO, |at| at - now);
                say.line(format_args!(
                    "login incorrect; waiting {} s",
                    // Rounded up: "0 s" would read as no wait at all.
                    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
                ));
                next = conversation.begin(now);
            }
            Next::Wait(at) => {
                clock.sleep_until(at);
                next = conversation.begin(clock.now());
            }
            Next::Started => return Ok(()),
            Next::Failed(failure) => {
                report(say, failure);
                let status =
                    if unusable && matches!(failure.reason, Reason::Aborted | Reason::Refused) {
                        SETUP
                    } else {
                        FAILED
                    };
                return Err(Failed {
                    cancelled: failure.cancelled,
                    status,
                });
            }
        }
    }
}

/// Reads the next answer and writes it as one frame, wiping both buffers
/// the moment it is written.
fn answer<S: Read + Write, R: Source>(
    client: &mut Client<S>,
    answers: &mut Answers<R>,
    frame: &mut AnswerBuf,
) -> Result<(), NoAnswer> {
    let encoded = match answers.next_answer() {
        Ok(Some(answer)) => frame
            .encode(answer.as_bytes())
            .map(|bytes| client.send_raw(bytes)),
        Ok(None) => return Err(NoAnswer::Exhausted),
        Err(error) => return Err(NoAnswer::Unusable(unusable_text(&error))),
    };
    answers.wipe();
    frame.wipe();
    match encoded {
        Ok(sent) => sent.map_err(NoAnswer::Broken),
        Err(FrameError::TooLong | FrameError::NoRoom) => {
            Err(NoAnswer::Unusable("an answer is too long".to_owned()))
        }
        Err(FrameError::NotUtf8) => Err(NoAnswer::Unusable(
            "an answer is not valid UTF-8".to_owned(),
        )),
    }
}

fn unusable_text(error: &answers::Error) -> String {
    match error {
        answers::Error::Io(error) => format!("reading answers: {error}"),
        other => other.to_string(),
    }
}

fn broken<W: Write>(
    say: &mut Say<'_, W>,
    conversation: &Conversation,
    error: &client::Error,
) -> Failed {
    say.line(format_args!("{error}"));
    if conversation.start_pending() {
        // greetd may have scheduled the session before the connection
        // broke: neither "started" nor "nothing started" is true.
        say.line(format_args!(
            "the connection broke after start_session was sent; greetd may or may not \
             start the session"
        ));
        return Failed {
            cancelled: false,
            status: UNKNOWN,
        };
    }
    Failed {
        cancelled: false,
        status: FAILED,
    }
}

fn report<W: Write>(say: &mut Say<'_, W>, failure: Failure<'_>) {
    match failure.reason {
        Reason::Greetd(text) => say.line(format_args!("greetd: {}", clean(text))),
        Reason::StartFailed(text) => say.line(format_args!(
            "greetd could not start the session: {}",
            clean(text)
        )),
        Reason::Protocol(why) => say.line(format_args!("greetd protocol error: {why}")),
        Reason::Aborted => say.line(format_args!("login abandoned")),
        Reason::Refused => say.line(format_args!("login failed; no further attempt")),
        Reason::Misuse(why) => say.line(format_args!("internal error: {why}")),
    }
}

/// Reconnects once and cancels, so a broken run leaves nothing configured.
/// Best effort, bounded by [`CLEANUP_TIMEOUT`]: the login has failed either
/// way. A cancel cannot undo a scheduled session; it only clears one being
/// configured.
fn cleanup(sock: &Path) {
    let Ok(mut client) = Client::connect(sock) else {
        return;
    };
    let _ = client.set_timeout(Some(CLEANUP_TIMEOUT));
    if client.send(Request::CancelSession).is_ok() {
        let _ = client.recv();
    }
}

/// greetd and PAM text for a terminal: control characters (C0, DEL, C1),
/// the bidirectional controls (U+202A–U+202E, U+2066–U+2069, LRM, RLM,
/// ALM), the line and paragraph separators (U+2028, U+2029), the
/// zero-width characters (U+200B–U+200D, U+2060, U+FEFF) and the other
/// invisible ones (soft hyphen, U+034F, U+180B–U+180F, U+2061–U+2064,
/// U+206A–U+206F, variation selectors, tag characters, Hangul fillers,
/// U+FFF9–U+FFFB, U+1D173–U+1D17A) dropped, so no escape sequence reaches
/// the terminal, no text reorders or hides what follows it, nothing
/// invisible rides along, and nothing breaks the one-line output; trimmed
/// of whitespace past dropped characters; cut at [`MAX_MESSAGE`] bytes on
/// a character boundary.
pub fn clean(text: &str) -> Clean<'_> {
    Clean(text)
}

pub struct Clean<'a>(&'a str);

/// The characters [`clean`] drops.
fn dropped(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            // Embedding, override and isolate controls.
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
            // Directional marks: LRM, RLM, ALM.
            | '\u{200e}' | '\u{200f}' | '\u{061c}'
            // Line and paragraph separators.
            | '\u{2028}' | '\u{2029}'
            // Zero-width space, non-joiner, joiner; word joiner and the
            // invisible math operators; BOM.
            | '\u{200b}'..='\u{200d}' | '\u{2060}'..='\u{2064}' | '\u{feff}'
            // Soft hyphen, combining grapheme joiner, Mongolian free
            // variation selectors and vowel separator.
            | '\u{ad}' | '\u{34f}' | '\u{180b}'..='\u{180f}'
            // Variation selectors and tag characters.
            | '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}' | '\u{e0000}'..='\u{e007f}'
            // Hangul fillers.
            | '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}'
            // Deprecated format characters, interlinear annotation marks,
            // musical beam, tie, slur and phrase marks.
            | '\u{206a}'..='\u{206f}' | '\u{fff9}'..='\u{fffb}' | '\u{1d173}'..='\u{1d17a}'
        )
}

impl fmt::Display for Clean<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut used = 0;
        // Trimmed past dropped characters too, so one cannot keep a space.
        let text = self
            .0
            .trim_matches(|c: char| c.is_whitespace() || dropped(c));
        for c in text.chars().filter(|&c| !dropped(c)) {
            used += c.len_utf8();
            if used > MAX_MESSAGE {
                return f.write_str("…");
            }
            f.write_char(c)?;
        }
        Ok(())
    }
}
