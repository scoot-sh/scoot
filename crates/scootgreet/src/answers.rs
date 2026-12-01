//! Answers to PAM prompts, one per line, from stdin or `--answers-fd`.
//!
//! The source is read one byte at a time, unbuffered: a buffered reader
//! (`std::io::Stdin` keeps 8 KiB) would hold every line still to come in a
//! buffer nobody clears, and would read past the current answer. Each byte
//! goes straight into one fixed-capacity, zeroize-on-drop buffer that is
//! wiped before the next answer is read. A line ends at `\n`; one `\r`
//! before it is dropped too (a file written on Windows). The last line
//! needs no newline. No error carries any part of an answer.

use std::fmt;
use std::io::{self, Read};

use zeroize::{Zeroize, Zeroizing};

use crate::greetd::secret::MAX_ANSWER;

#[cfg(test)]
mod tests;

/// Why no answer could be read.
#[derive(Debug)]
pub enum Error {
    /// A line longer than [`MAX_ANSWER`] bytes.
    TooLong,
    /// A line that is not UTF-8 (greetd's frames are JSON strings).
    NotUtf8,
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => write!(f, "an answer is longer than {MAX_ANSWER} bytes"),
            Self::NotUtf8 => write!(f, "an answer is not valid UTF-8"),
            Self::Io(error) => write!(f, "reading answers: {error}"),
        }
    }
}

/// Reads answers line by line from an unbuffered source.
pub struct Answers<R> {
    source: R,
    /// Capacity `MAX_ANSWER + 1`, fixed: a byte past the cap is the
    /// overflow check, so the vector never grows.
    line: Zeroizing<Vec<u8>>,
}

impl<R: Read> Answers<R> {
    pub fn new(source: R) -> Self {
        Self {
            source,
            line: Zeroizing::new(Vec::with_capacity(MAX_ANSWER + 1)),
        }
    }

    /// The next answer, or `None` at the end of the input. The previous
    /// answer is wiped first.
    pub fn next_answer(&mut self) -> Result<Option<&str>, Error> {
        self.wipe();
        let mut byte = [0u8; 1];
        let mut any = false;
        loop {
            match self.source.read(&mut byte) {
                Ok(0) => break,
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    byte.zeroize();
                    return Err(Error::Io(error));
                }
            }
            any = true;
            if byte[0] == b'\n' {
                break;
            }
            if self.line.len() == MAX_ANSWER {
                byte.zeroize();
                self.wipe();
                return Err(Error::TooLong);
            }
            self.line.push(byte[0]);
        }
        byte.zeroize();
        if !any {
            return Ok(None);
        }
        if self.line.last() == Some(&b'\r') {
            self.line.pop();
        }
        debug_assert!(self.line.capacity() == MAX_ANSWER + 1, "never grew");
        if std::str::from_utf8(&self.line).is_err() {
            self.wipe();
            return Err(Error::NotUtf8);
        }
        std::str::from_utf8(&self.line)
            .map(Some)
            .map_err(|_| Error::NotUtf8)
    }

    /// Zeroes the current answer in place and empties the buffer.
    pub fn wipe(&mut self) {
        self.zero_contents();
        // `Vec::zeroize` zeroes the spare capacity too, then clears; the
        // allocation is kept.
        self.line.zeroize();
    }

    /// Zeroes the bytes in place, keeping the length, so a test can read
    /// them back.
    fn zero_contents(&mut self) {
        self.line.as_mut_slice().zeroize();
    }

    /// The buffer, for the tests that read it back after a wipe.
    #[cfg(test)]
    fn raw(&self) -> &Vec<u8> {
        &self.line
    }
}
