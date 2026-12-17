//! Answers to PAM prompts, one per line, from stdin or `--answers-fd`.
//!
//! The source is read one byte at a time, unbuffered: a buffered reader
//! (`std::io::Stdin` keeps 8 KiB) would hold every line still to come in a
//! buffer nobody clears, and would read past the current answer. Each byte
//! goes straight into one fixed, locked buffer (`scootui::entry::SecretBuf`)
//! that is wiped before the next answer is read and on every error. A line ends at
//! `\n`; one `\r` before it is dropped too (a file written on Windows). The
//! last line needs no newline. No error carries any part of an answer; the
//! ones about a line name it by number.

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek as _};

use scootui::entry::{SecretBuf, SecretProtection};

use crate::greetd::secret::MAX_ANSWER;

#[cfg(test)]
mod tests;

/// Why no answer could be read.
#[derive(Debug)]
pub enum Error {
    /// Line `n` (from 1) is longer than [`MAX_ANSWER`] bytes.
    TooLong(usize),
    /// Line `n` is not UTF-8 (greetd's frames are JSON strings).
    NotUtf8(usize),
    /// Line `n` holds a NUL byte. greetd hands answers to PAM as C strings,
    /// which end at the first NUL, so `pw\0junk` would be checked as `pw`.
    Nul(usize),
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong(n) => write!(f, "answer line {n} is longer than {MAX_ANSWER} bytes"),
            Self::NotUtf8(n) => write!(f, "answer line {n} is not valid UTF-8"),
            Self::Nul(n) => write!(f, "answer line {n} contains a NUL byte"),
            Self::Io(error) => write!(f, "reading answers: {error}"),
        }
    }
}

/// An answer source that can say, without blocking, that it holds no more
/// bytes.
pub trait Source: Read {
    /// True only when the source is known to be at its end. False when it
    /// cannot tell (a pipe whose writer is still open).
    fn drained(&self) -> bool;

    /// True when bytes can be read now without waiting: a file short of its
    /// end, or a pipe or socket with unread bytes (`FIONREAD`).
    fn has_data(&self) -> bool;

    /// Blocks until a read can make progress (bytes, end of input or an
    /// error), after a read answered `WouldBlock`.
    fn wait_readable(&self) -> io::Result<()>;
}

impl Source for File {
    fn drained(&self) -> bool {
        match self.metadata() {
            Ok(meta) if meta.is_file() => {
                let mut file = self;
                file.stream_position().is_ok_and(|at| at >= meta.len())
            }
            // A pipe or a socket: hung up (`POLLHUP`, or `POLLRDHUP` when a
            // socket's peer shut down only its write side) with nothing left
            // to read. `poll` alone cannot tell: a closed socket reports
            // `POLLIN` too, since end of file is readable. So the count of
            // unread bytes decides (`FIONREAD`, which copies no data, so no
            // answer byte lands outside the zeroized buffer). A zero
            // timeout: this never waits for a writer.
            Ok(_) => {
                use rustix::event::{PollFd, PollFlags, Timespec, poll};
                let mut fds = [PollFd::new(self, PollFlags::IN | PollFlags::RDHUP)];
                let zero = Timespec {
                    tv_sec: 0,
                    tv_nsec: 0,
                };
                match poll(&mut fds, Some(&zero)) {
                    Ok(_) => {
                        let got = fds[0].revents();
                        got.intersects(PollFlags::HUP | PollFlags::RDHUP)
                            && rustix::io::ioctl_fionread(self).is_ok_and(|unread| unread == 0)
                    }
                    Err(_) => false,
                }
            }
            Err(_) => false,
        }
    }

    fn has_data(&self) -> bool {
        match self.metadata() {
            Ok(meta) if meta.is_file() => {
                let mut file = self;
                file.stream_position().is_ok_and(|at| at < meta.len())
            }
            // A pipe or socket: its count of unread bytes. A character
            // device has none to give (`/dev/null` answers `ENOTTY`, and
            // greetd hands a greeter systemd's `/dev/null` as stdin under
            // `vt = "none"`): there, readable now by a zero-timeout `poll`
            // decides, and the read that follows (into the zeroized line,
            // like any other) finds the end of input.
            Ok(_) => match rustix::io::ioctl_fionread(self) {
                Ok(unread) => unread > 0,
                Err(_) => readable_now(self),
            },
            Err(_) => false,
        }
    }

    // A source with `O_NONBLOCK` set (event-loop parents leave inherited
    // stdio that way, and `--answers-fd` is adopted as is) answers `EAGAIN`
    // until the writer catches up. Waiting in `poll` reads it as if it
    // blocked, without clearing the flag: the open file description is
    // shared with whoever handed it over, and clearing it there would
    // change their reads too.
    fn wait_readable(&self) -> io::Result<()> {
        use rustix::event::{PollFd, PollFlags, poll};
        let mut fds = [PollFd::new(self, PollFlags::IN)];
        loop {
            match poll(&mut fds, None) {
                Ok(_) => return Ok(()),
                Err(rustix::io::Errno::INTR) => continue,
                Err(error) => return Err(error.into()),
            }
        }
    }
}

/// Whether `file` can be read without waiting, by `poll` with a zero
/// timeout.
fn readable_now(file: &File) -> bool {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let mut fds = [PollFd::new(file, PollFlags::IN)];
    let zero = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    poll(&mut fds, Some(&zero)).is_ok_and(|_| fds[0].revents().contains(PollFlags::IN))
}

impl<S: Source + ?Sized> Source for &mut S {
    fn drained(&self) -> bool {
        (**self).drained()
    }

    fn has_data(&self) -> bool {
        (**self).has_data()
    }

    fn wait_readable(&self) -> io::Result<()> {
        (**self).wait_readable()
    }
}

impl Source for &[u8] {
    fn drained(&self) -> bool {
        self.is_empty()
    }

    fn has_data(&self) -> bool {
        !self.is_empty()
    }

    /// A slice never answers `WouldBlock`.
    fn wait_readable(&self) -> io::Result<()> {
        Ok(())
    }
}

/// What [`Answers::prefetch`] found.
#[derive(Debug, PartialEq, Eq)]
pub enum Prefetch {
    /// The next answer is read and valid, held for the next prompt.
    Ready,
    /// The input has no answer left.
    Exhausted,
    /// Nothing to read yet (a pipe whose writer is still open): unknown.
    Unknown,
}

/// Reads answers line by line from an unbuffered source.
pub struct Answers<R> {
    source: R,
    /// `MAX_ANSWER + 1` bytes, fixed: the last is where a byte past the cap
    /// lands before it is refused.
    line: SecretBuf,
    /// How many bytes of `line` the current answer takes.
    len: usize,
    /// Lines read so far, for the errors that name one.
    lines: usize,
    /// A read has returned end of input.
    eof: bool,
    /// `line` holds a validated answer read ahead by `prefetch`, not yet
    /// handed out.
    ready: bool,
}

impl<R: Source> Answers<R> {
    pub fn new(source: R) -> Self {
        Self {
            source,
            line: SecretBuf::locked(MAX_ANSWER + 1),
            len: 0,
            lines: 0,
            eof: false,
            ready: false,
        }
    }

    /// True when no answer is left: end of input already seen, or the
    /// source says so without blocking.
    pub fn exhausted(&self) -> bool {
        !self.ready && (self.eof || self.source.drained())
    }

    /// Reads and validates the next answer ahead of the prompt for it, when
    /// that needs no waiting (the input is a file short of its end, or a
    /// pipe or socket with bytes unread), so an unusable or missing answer
    /// is found before an attempt is opened: an attempt abandoned at a
    /// prompt counts as a PAM failure. With nothing to read yet, it answers
    /// [`Prefetch::Unknown`] and reads nothing.
    pub fn prefetch(&mut self) -> Result<Prefetch, Error> {
        if self.ready {
            return Ok(Prefetch::Ready);
        }
        if self.exhausted() {
            return Ok(Prefetch::Exhausted);
        }
        if !self.source.has_data() {
            return Ok(Prefetch::Unknown);
        }
        match self.read_line()? {
            true => {
                self.ready = true;
                Ok(Prefetch::Ready)
            }
            false => Ok(Prefetch::Exhausted),
        }
    }

    /// The next answer, or `None` at the end of the input. The previous
    /// answer is wiped first, and the current one on any error.
    pub fn next_answer(&mut self) -> Result<Option<&str>, Error> {
        if !std::mem::take(&mut self.ready) && !self.read_line()? {
            return Ok(None);
        }
        std::str::from_utf8(self.answer())
            .map(Some)
            .map_err(|_| Error::NotUtf8(self.lines))
    }

    /// Reads one line into `line` and validates it; false at end of input.
    fn read_line(&mut self) -> Result<bool, Error> {
        self.wipe();
        let mut any = false;
        let number = self.lines + 1;
        let failed = loop {
            // Straight into its place in the locked buffer: no copy of it
            // ever sits on the stack. `len` is at most `MAX_ANSWER`.
            let at = self.len;
            let slot = &mut self.line.as_mut_bytes()[at..=at];
            match self.source.read(slot) {
                Ok(0) => {
                    self.eof = true;
                    break None;
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                // `O_NONBLOCK` on the source: wait for the writer, as a
                // blocking read would, rather than abandon an attempt PAM
                // already counts.
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    match self.source.wait_readable() {
                        Ok(()) => continue,
                        Err(error) => break Some(Error::Io(error)),
                    }
                }
                Err(error) => break Some(Error::Io(error)),
            }
            any = true;
            if self.line.as_bytes()[at] == b'\n' {
                break None;
            }
            if at == MAX_ANSWER {
                break Some(Error::TooLong(number));
            }
            self.len = at + 1;
        };
        if let Some(error) = failed {
            self.wipe();
            return Err(error);
        }
        if !any {
            return Ok(false);
        }
        self.lines = number;
        if self.answer().last() == Some(&b'\r') {
            self.len -= 1;
        }
        if self.answer().contains(&0) {
            self.wipe();
            return Err(Error::Nul(number));
        }
        if std::str::from_utf8(self.answer()).is_err() {
            self.wipe();
            return Err(Error::NotUtf8(number));
        }
        Ok(true)
    }

    fn answer(&self) -> &[u8] {
        &self.line.as_bytes()[..self.len]
    }

    /// Zeroes the whole buffer in place: no current answer.
    pub fn wipe(&mut self) {
        self.ready = false;
        self.len = 0;
        self.line.clear();
    }

    /// What the kernel granted the buffer's pages. Not a secret.
    pub fn protection(&self) -> SecretProtection {
        self.line.protection()
    }

    /// The whole buffer, for the tests that read it back after a wipe.
    #[cfg(test)]
    pub fn raw(&self) -> &[u8] {
        self.line.as_bytes()
    }
}
