//! A blocking connection to greetd's socket: frames out, responses in.
//!
//! One read buffer, kept for the connection's life and grown at most to
//! the frame cap; one write buffer for the non-secret requests. The answer
//! frame is written straight from its own zeroizing buffer.

use std::fmt;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use super::frame::{self, DecodeError, HEADER, Request, Response};

/// Why a request or a response did not go through.
#[derive(Debug)]
pub enum Error {
    /// greetd closed the connection between frames.
    Closed,
    /// The connection ended inside a frame.
    Truncated,
    /// A refused frame (over the cap, malformed).
    Decode(DecodeError),
    /// A request over the frame cap.
    TooLarge,
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => write!(f, "greetd closed the connection"),
            Self::Truncated => write!(f, "greetd's connection ended inside a frame"),
            Self::Decode(error) => error.fmt(f),
            Self::TooLarge => frame::TooLarge.fmt(f),
            Self::Io(error) => write!(f, "greetd socket: {error}"),
        }
    }
}

/// How long [`cancel_pending`] waits for greetd, per read and write.
const CANCEL_TIMEOUT: Duration = Duration::from_secs(5);

/// Connects, cancels whatever session is being configured, and closes: what
/// clears a session a dead greeter left behind. Bounded, because greetd
/// answers nobody while a PAM module blocks. It cannot undo a session
/// greetd has accepted.
pub fn cancel_pending(sock: &Path) -> Result<(), Error> {
    let mut client = Client::connect(sock).map_err(Error::Io)?;
    client
        .set_timeout(Some(CANCEL_TIMEOUT))
        .map_err(Error::Io)?;
    client.send(Request::CancelSession)?;
    // An error answer still means the session is gone (`conversation.rs`).
    client.recv().map(|_| ())
}

pub struct Client<S = UnixStream> {
    stream: S,
    read: Vec<u8>,
    write: Vec<u8>,
}

impl Client<UnixStream> {
    pub fn connect(path: &Path) -> io::Result<Self> {
        UnixStream::connect(path).map(Self::new)
    }

    /// Bounds every later read and write (`None`: block, the default).
    pub fn set_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(timeout)?;
        self.stream.set_write_timeout(timeout)
    }
}

impl<S: Read + Write> Client<S> {
    pub fn new(stream: S) -> Self {
        Self {
            stream,
            read: Vec::new(),
            write: Vec::with_capacity(256),
        }
    }

    /// The stream, for tests that read back what was written.
    #[cfg(test)]
    pub fn stream_mut(&mut self) -> &mut S {
        &mut self.stream
    }

    /// Sends a request that carries no secret.
    pub fn send(&mut self, request: Request<'_>) -> Result<(), Error> {
        frame::encode_request(request, &mut self.write)
            .map_err(|frame::TooLarge| Error::TooLarge)?;
        self.stream.write_all(&self.write).map_err(Error::Io)
    }

    /// Sends an already encoded frame (the answer frame).
    pub fn send_raw(&mut self, frame: &[u8]) -> Result<(), Error> {
        self.stream.write_all(frame).map_err(Error::Io)
    }

    /// Reads one response. The length header is checked against the cap
    /// before the body is read or any room made for it.
    pub fn recv(&mut self) -> Result<Response, Error> {
        let mut header = [0; HEADER];
        match read_full(&mut self.stream, &mut header) {
            Ok(0) => return Err(Error::Closed),
            Ok(n) if n < HEADER => return Err(Error::Truncated),
            Ok(_) => {}
            Err(error) => return Err(Error::Io(error)),
        }
        let len = frame::body_len(header).map_err(Error::Decode)?;
        self.read.clear();
        self.read.resize(len, 0);
        match read_full(&mut self.stream, &mut self.read) {
            Ok(n) if n == len => {}
            Ok(_) => return Err(Error::Truncated),
            Err(error) => return Err(Error::Io(error)),
        }
        frame::decode_response(&self.read).map_err(Error::Decode)
    }
}

/// Reads until `buf` is full or the stream ends; the count read.
fn read_full(stream: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match stream.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests;
