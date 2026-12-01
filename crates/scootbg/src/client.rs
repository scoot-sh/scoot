//! The client half: one request to the running daemon, one reply.

use std::fmt;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use crate::paths::{self, PathError};
use crate::protocol::Request;

/// How long to wait on a daemon that accepted the connection but does not
/// answer, before giving up rather than hanging a script. A `set` with a
/// transition waits its duration more ([`reply_wait`]).
const TIMEOUT: Duration = Duration::from_secs(30);

/// The longest reply read. Replies are small; this only bounds a daemon
/// gone wrong.
const MAX_REPLY: u64 = 16 << 20;

#[derive(Debug)]
pub enum Error {
    Paths(PathError),
    /// Nothing listens on the socket.
    NotRunning {
        display: String,
        socket: PathBuf,
    },
    Io {
        socket: PathBuf,
        error: io::Error,
    },
    /// The daemon accepted the request and did not answer within `wait`
    /// ([`reply_wait`]). What it was asked to do may still happen.
    TimedOut {
        socket: PathBuf,
        wait: Duration,
    },
    /// The daemon closed the connection without a reply.
    NoReply,
    BadReply(String),
    /// The daemon answered with an error.
    Daemon(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Paths(error) => write!(f, "{error}"),
            Self::NotRunning { display, socket } => write!(
                f,
                "no scootbg daemon is running for {display} (nothing listens on {}); \
                 start one with `scootbg daemon`",
                socket.display()
            ),
            Self::Io { socket, error } => write!(f, "{}: {error}", socket.display()),
            Self::TimedOut { socket, wait } => write!(
                f,
                "{}: the daemon did not answer within {} s (the change may still happen)",
                socket.display(),
                wait.as_secs()
            ),
            Self::NoReply => write!(f, "the daemon closed the connection without replying"),
            Self::BadReply(why) => write!(f, "unreadable reply from the daemon: {why}"),
            Self::Daemon(message) => write!(f, "daemon: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// Sends `request` and returns the reply line as the daemon sent it
/// (newline included). An error reply is an `Err`. For `kill`, returns only
/// once the daemon has closed the connection, which it does after removing
/// its socket and releasing its lock.
pub fn send(request: &Request<'_>) -> Result<String, Error> {
    let paths = paths::from_env().map_err(Error::Paths)?;
    let wait = reply_wait(request);
    let io_error = |error| io_failure(error, paths.socket.clone(), wait);
    let mut stream = match UnixStream::connect(&paths.socket) {
        Ok(stream) => stream,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Err(Error::NotRunning {
                display: paths.display,
                socket: paths.socket,
            });
        }
        Err(error) => return Err(io_error(error)),
    };
    match exchange(&mut stream, request) {
        // The daemon closed without answering, and its socket is gone: it
        // was already stopping (another `kill`) when this request
        // arrived. For `kill`, that is the outcome asked for.
        Err(Error::NoReply) if *request == Request::Kill && !paths.socket.exists() => {
            Ok(String::new())
        }
        Err(Error::Io { error, .. }) => Err(io_failure(error, paths.socket, wait)),
        other => other,
    }
}

/// How long `request`'s reply may take: [`TIMEOUT`], plus the duration of
/// a `set`'s transition, whose reply waits for its last frame (up to
/// `transition::MAX_DURATION_MS`, past the plain timeout).
fn reply_wait(request: &Request<'_>) -> Duration {
    let animating = match request {
        Request::Set { transition, .. } | Request::SetWorkspace { transition, .. }
            if !transition.is_instant() =>
        {
            u64::from(transition.duration_ms)
        }
        _ => 0,
    };
    TIMEOUT + Duration::from_millis(animating)
}

/// An I/O failure on the socket at `socket`. A read or write that outlasts
/// its timeout comes back from the kernel as `EAGAIN` and would print as
/// "Resource temporarily unavailable (os error 11)", which says nothing
/// about a daemon that took the request and never answered.
fn io_failure(error: io::Error, socket: PathBuf, wait: Duration) -> Error {
    if matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    ) {
        Error::TimedOut { socket, wait }
    } else {
        Error::Io { socket, error }
    }
}

/// One request and its reply over a connected stream. A connection the
/// daemon closes early (EOF, EPIPE, ECONNRESET) is [`Error::NoReply`].
fn exchange(stream: &mut UnixStream, request: &Request<'_>) -> Result<String, Error> {
    let io_error = |error: io::Error| {
        if matches!(
            error.kind(),
            io::ErrorKind::BrokenPipe
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::UnexpectedEof
        ) {
            Error::NoReply
        } else {
            Error::Io {
                socket: PathBuf::new(),
                error,
            }
        }
    };
    stream
        .set_read_timeout(Some(reply_wait(request)))
        .map_err(io_error)?;
    stream.set_write_timeout(Some(TIMEOUT)).map_err(io_error)?;
    stream
        .write_all(request.line().as_bytes())
        .map_err(io_error)?;

    let mut reader = BufReader::new((&*stream).take(MAX_REPLY));
    let mut line = String::new();
    if reader.read_line(&mut line).map_err(io_error)? == 0 {
        return Err(Error::NoReply);
    }
    let reply: serde_json::Value =
        serde_json::from_str(&line).map_err(|e| Error::BadReply(e.to_string()))?;
    if reply["type"] == "error" {
        let message = reply["message"].as_str().unwrap_or("(no message)");
        return Err(Error::Daemon(message.to_owned()));
    }
    if *request == Request::Kill {
        // Wait for the close: by then the socket file is gone and the
        // lock released, so a new daemon can start straight away. A reset
        // here is that same close.
        let mut rest = Vec::new();
        match reader.read_to_end(&mut rest) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
            Err(error) => return Err(io_error(error)),
        }
    }
    if !line.ends_with('\n') {
        line.push('\n');
    }
    Ok(line)
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;

    use super::*;

    #[test]
    fn a_silent_daemon_is_said_to_be_silent() {
        // The premise: an expired socket timeout is `WouldBlock`.
        let (client, _silent) = UnixStream::pair().unwrap();
        client
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let error = (&client).read(&mut [0u8; 1]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);

        let said =
            io_failure(error, PathBuf::from("/run/scootbg-wayland-0.sock"), TIMEOUT).to_string();
        assert_eq!(
            said,
            "/run/scootbg-wayland-0.sock: the daemon did not answer within 30 s \
             (the change may still happen)"
        );
        assert!(!said.contains("os error"));
    }

    #[test]
    fn other_io_failures_keep_the_system_message() {
        let error = io::Error::from_raw_os_error(13);
        let said = io_failure(error, PathBuf::from("/s"), TIMEOUT).to_string();
        assert!(said.starts_with("/s: Permission denied"), "{said}");
    }

    /// A `set` with a transition waits its duration past the plain
    /// timeout: its reply comes after the last frame, and a transition may
    /// run 60 s, past the 30 s a silent daemon gets.
    #[test]
    fn a_transition_extends_the_reply_wait() {
        use crate::color::Color;
        use crate::protocol::Show;
        use crate::transition::{Kind, MAX_DURATION_MS, Spec};
        let set = |transition: Spec| Request::Set {
            show: Show::Color(Color::parse("#101014").unwrap()),
            output: None,
            transition,
        };
        assert_eq!(reply_wait(&set(Spec::none())), TIMEOUT);
        let long = Spec {
            kind: Kind::Bloom,
            duration_ms: MAX_DURATION_MS,
            ..Spec::default()
        };
        assert_eq!(reply_wait(&set(long)), Duration::from_secs(90));
        // A zero duration lands at once: no extra wait.
        let instant = Spec {
            duration_ms: 0,
            ..long
        };
        assert_eq!(reply_wait(&set(instant)), TIMEOUT);
        assert_eq!(reply_wait(&Request::Query), TIMEOUT);
    }
}
