//! A connection to greetd that never blocks, for the login screen's loop:
//! requests out at once, responses when the socket has them.
//!
//! A request is a few hundred bytes and greetd answers one before it reads
//! the next, so a write the socket does not take whole means greetd has
//! stopped reading: that ends the connection rather than waiting in a
//! buffer (an answer must never be left in one). A response is read in
//! whatever pieces arrive, its length checked against the frame cap before
//! any room is made for it.

use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType};

use super::client::Error;
use super::frame::{self, HEADER, Request, Response};

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct Link {
    stream: UnixStream,
    write: Vec<u8>,
    header: [u8; HEADER],
    /// The body of the response being read, at its full length once the
    /// header is whole.
    body: Vec<u8>,
    /// Bytes of the header and the body read so far.
    got: usize,
}

impl Link {
    /// Connects without waiting: a greetd whose queue is full is an error,
    /// and the caller tries again later.
    pub fn connect(path: &Path) -> io::Result<Self> {
        let socket = rustix::net::socket_with(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )?;
        rustix::net::connect(&socket, &SocketAddrUnix::new(path)?)?;
        Ok(Self::new(UnixStream::from(socket)))
    }

    fn new(stream: UnixStream) -> Self {
        Self {
            stream,
            write: Vec::with_capacity(256),
            header: [0; HEADER],
            body: Vec::new(),
            got: 0,
        }
    }

    /// Sends a request that carries no secret.
    pub fn send(&mut self, request: Request<'_>) -> Result<(), Error> {
        frame::encode_request(request, &mut self.write)
            .map_err(|frame::TooLarge| Error::TooLarge)?;
        whole(&mut self.stream, &self.write)
    }

    /// Sends an already encoded frame (the answer frame).
    pub fn send_raw(&mut self, frame: &[u8]) -> Result<(), Error> {
        whole(&mut self.stream, frame)
    }

    /// The next response, or `None` until the rest of it arrives.
    pub fn recv(&mut self) -> Result<Option<Response>, Error> {
        loop {
            let into = if self.got < HEADER {
                &mut self.header[self.got..]
            } else {
                &mut self.body[self.got - HEADER..]
            };
            let read = match self.stream.read(into) {
                Ok(0) if self.got == 0 => return Err(Error::Closed),
                Ok(0) => return Err(Error::Truncated),
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(error) => return Err(Error::Io(error)),
            };
            self.got += read;
            if self.got == HEADER {
                let len = frame::body_len(self.header).map_err(Error::Decode)?;
                self.body.clear();
                self.body.resize(len, 0);
            }
            if self.got >= HEADER && self.got == HEADER + self.body.len() {
                self.got = 0;
                return frame::decode_response(&self.body)
                    .map(Some)
                    .map_err(Error::Decode);
            }
        }
    }
}

/// Writes all of `bytes` or fails.
fn whole(stream: &mut UnixStream, bytes: &[u8]) -> Result<(), Error> {
    stream.write_all(bytes).map_err(Error::Io)
}

impl AsFd for Link {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }
}
