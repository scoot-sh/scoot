//! The switcher's two ways to scoot's control socket: the `switcher`
//! subscription it draws from, and the one-shot `commit` a click sends.
//!
//! The subscription is read non-blocking from the loop's poll: whatever
//! complete lines have arrived are folded in, and a partial one waits in
//! the line buffer for the rest. The buffer holds bytes, decoded only once
//! the line is whole: a read can stop inside a multi-byte character (a
//! long title split across two socket reads), and `read_line` would drop
//! that read's bytes rather than keep half a character. A clean end of stream is scoot going away,
//! which ends the UI.

use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use scoot_ipc::{
    Action, EventKind, Request, Response, SwitcherState, SwitcherStep, decode, encode,
};

/// How long a click's commit waits on scoot: a reply takes microseconds,
/// and a UI frozen on a wedged socket would be worse than a lost click.
const COMMIT_TIMEOUT: Duration = Duration::from_millis(500);

/// One line's worth of what the feed read.
#[derive(Debug, PartialEq)]
pub enum Read {
    /// No complete line yet.
    Pending,
    /// A switcher state.
    State(Box<SwitcherState>),
    /// Something else (another reply, or a line that did not decode):
    /// skipped.
    Other,
    /// scoot closed the stream.
    Closed,
}

/// The subscribed connection.
pub struct Feed {
    reader: BufReader<UnixStream>,
    line: Vec<u8>,
}

impl Feed {
    /// Connects to `path`, subscribes to `switcher` and waits for the
    /// `subscribed` reply.
    pub fn subscribe(path: &Path) -> io::Result<Self> {
        let mut stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let request = encode(&Request::Subscribe {
            events: vec![EventKind::Switcher],
        })
        .map_err(io::Error::other)?;
        stream.write_all(request.as_bytes())?;
        stream.write_all(b"\n")?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        match decode::<Response>(&line) {
            Ok(Response::Subscribed { .. }) => {}
            Ok(Response::Error { message }) => {
                return Err(io::Error::other(format!(
                    "scoot refused the switcher subscription: {message}"
                )));
            }
            _ => {
                return Err(io::Error::other(
                    "scoot answered the switcher subscription with something else",
                ));
            }
        }
        reader.get_ref().set_read_timeout(None)?;
        Self::from_reader(reader)
    }

    /// The feed over an already subscribed connection, switched to
    /// non-blocking. Whatever `reader` has buffered past the reply stays
    /// in it and is read first.
    fn from_reader(reader: BufReader<UnixStream>) -> io::Result<Self> {
        reader.get_ref().set_nonblocking(true)?;
        Ok(Self {
            reader,
            line: Vec::new(),
        })
    }

    /// The feed over `stream`, as if subscribed: for the tests, which play
    /// scoot's half of the socket themselves.
    #[cfg(test)]
    pub(super) fn over(stream: UnixStream) -> io::Result<Self> {
        Self::from_reader(BufReader::new(stream))
    }

    /// The socket, for the poll set.
    pub fn stream(&self) -> &UnixStream {
        self.reader.get_ref()
    }

    /// Reads the next complete line, if one is in.
    pub fn next(&mut self) -> io::Result<Read> {
        match self.reader.read_until(b'\n', &mut self.line) {
            Ok(0) => Ok(Read::Closed),
            Ok(_) if self.line.last() != Some(&b'\n') => Ok(Read::Pending),
            Ok(_) => {
                // A line that is not UTF-8 decodes as nothing: skipped,
                // like any other line that does not parse.
                let read = std::str::from_utf8(&self.line).map_or(Read::Other, parse);
                self.line.clear();
                Ok(read)
            }
            // A partial line stays in `line` for the rest: `read_until`
            // keeps every byte it took before the error, whole characters
            // or not.
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(Read::Pending),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(Read::Pending),
            Err(error) => Err(error),
        }
    }
}

/// One line of the feed.
pub fn parse(line: &str) -> Read {
    match decode::<Response>(line) {
        Ok(Response::Switcher(state)) => Read::State(Box::new(state)),
        _ => Read::Other,
    }
}

/// Asks scoot to focus window `id` and close the switcher: what a click on
/// its card does. On a connection of its own (a subscribed one serves no
/// requests), bounded by [`COMMIT_TIMEOUT`] both ways.
pub fn commit(path: &Path, id: u64) -> io::Result<()> {
    let stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(COMMIT_TIMEOUT))?;
    stream.set_write_timeout(Some(COMMIT_TIMEOUT))?;
    let request = encode(&Request::Action(Action::Switcher {
        step: SwitcherStep::Commit,
        window: Some(id),
    }))
    .map_err(io::Error::other)?;
    let mut writer = &stream;
    writer.write_all(request.as_bytes())?;
    writer.write_all(b"\n")?;
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    match decode::<Response>(&line) {
        Ok(Response::Error { message }) => Err(io::Error::other(message)),
        _ => Ok(()),
    }
}
