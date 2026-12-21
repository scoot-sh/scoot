//! One blocking method call on the session bus with a total deadline:
//! dial, the SASL handshake, `Hello`, the call and its reply, each read
//! and write bounded by what is left of the deadline. For a process that
//! may block briefly but must never hang (scootlaunch's scope move and
//! activation, scootlock's screen reader stage), not for a poll loop:
//! that is [`crate::conn`].
//!
//! Lifted from scootlaunch (`spawn.rs`) when scootlock needed the same
//! scope move.

use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use crate::conn::{BUS_INTERFACE, BUS_NAME, BUS_PATH, BusAddr};
use crate::proto::{Kind, Message, Writer, frame_at};

/// One method call: its destination, object, interface, member and
/// pre-marshalled body, borrowed.
pub struct Call<'a> {
    pub dest: &'a str,
    pub path: &'a str,
    pub interface: &'a str,
    pub member: &'a str,
    pub sig: &'a str,
    pub body: &'a [u8],
}

/// One method call against `addr` with a total deadline: dial, the
/// SASL handshake, `Hello`, the call, its reply. Every read and write
/// is bounded by what is left of `deadline`; past it every path
/// answers `Err`, never a hang. Answers the reply's signature and
/// body; an error reply is an `Err` with the error's name.
pub fn call_at(
    addr: &BusAddr,
    call: &Call<'_>,
    deadline: Instant,
) -> Result<(String, Vec<u8>), String> {
    let mut stream = dial(addr)?;
    handshake(&mut stream, deadline)?;
    hello(&mut stream, deadline)?;
    let mut frame = Writer::new();
    frame.begin_call(
        2,
        call.dest,
        call.path,
        call.interface,
        call.member,
        call.sig,
        0,
    );
    frame.raw(call.body);
    let bytes = frame
        .finish()
        .ok_or_else(|| "the call does not fit".to_string())?;
    write_all(&mut stream, &bytes, deadline)?;
    let mut staged = Vec::new();
    loop {
        let frame = read_frame(&mut stream, &mut staged, deadline)?;
        let message = Message::parse(&frame).map_err(|()| "a bad bus frame".to_string())?;
        match message.kind {
            Kind::MethodReturn if message.reply_serial == Some(2) => {
                return Ok((message.signature.to_string(), message.body.rest().to_vec()));
            }
            Kind::Error if message.reply_serial == Some(2) => {
                return Err(message
                    .error
                    .unwrap_or("org.freedesktop.DBus.Error.Failed")
                    .to_string());
            }
            _ => {}
        }
    }
}

/// A plain connection to the bus at `addr`: no handshake, so a quick
/// probe of whether a bus is there at all.
pub fn dial(addr: &BusAddr) -> Result<UnixStream, String> {
    match addr {
        BusAddr::Path(path) => UnixStream::connect(path).map_err(|error| {
            format!(
                "cannot reach the session bus at {}: {error}",
                path.display()
            )
        }),
        BusAddr::Abstract(name) => {
            use std::os::linux::net::SocketAddrExt as _;
            let sock = std::os::unix::net::SocketAddr::from_abstract_name(name)
                .map_err(|_| "cannot reach the session bus: a bad abstract name".to_string())?;
            UnixStream::connect_addr(&sock)
                .map_err(|error| format!("cannot reach the session bus: {error}"))
        }
    }
}

fn left(deadline: Instant) -> Result<Duration, String> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|span| !span.is_zero())
        .ok_or_else(|| "the bus did not answer in time".to_string())
}

fn bound(stream: &UnixStream, deadline: Instant) -> Result<(), String> {
    let span = left(deadline)?;
    stream
        .set_read_timeout(Some(span))
        .map_err(|error| format!("cannot bound the bus: {error}"))?;
    stream
        .set_write_timeout(Some(span))
        .map_err(|error| format!("cannot bound the bus: {error}"))?;
    Ok(())
}

fn write_all(stream: &mut UnixStream, mut bytes: &[u8], deadline: Instant) -> Result<(), String> {
    while !bytes.is_empty() {
        bound(stream, deadline)?;
        match stream.write(bytes) {
            Ok(0) => return Err("the bus closed under a write".to_string()),
            // `n` is at most `bytes.len()` by `Write`'s contract; the
            // clamp keeps the slicing below total even so.
            Ok(n) => bytes = &bytes[n.min(bytes.len())..],
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(bus_io_error(error)),
        }
    }
    Ok(())
}

fn bus_io_error(error: std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => {
            "the bus did not answer in time".to_string()
        }
        _ => format!("bus I/O failed: {error}"),
    }
}

/// The bus's next line (to `\r\n`), at most 512 bytes: the SASL
/// handshake's shape. A peer that never finishes a line fails the
/// call instead of hanging it.
fn read_line(stream: &mut UnixStream, deadline: Instant) -> Result<String, String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        bound(stream, deadline)?;
        match stream.read(&mut byte) {
            Ok(0) => return Err("the bus went quiet".to_string()),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(bus_io_error(error)),
        }
        line.push(byte[0]);
        if line.len() > 512 {
            return Err("a set-up line too long".to_string());
        }
        if line.len() >= 2 && line[line.len() - 2] == b'\r' && line[line.len() - 1] == b'\n' {
            line.truncate(line.len() - 2);
            return String::from_utf8(line).map_err(|_| "a bad set-up line".to_string());
        }
    }
}

/// Dial, authenticate (`EXTERNAL`, the empty initial response — the
/// exact bytes `busctl` sends) and say `Hello`: the shaped-down twin
/// of the shared client's set-up, with the caller's deadline instead
/// of its own.
fn handshake(stream: &mut UnixStream, deadline: Instant) -> Result<(), String> {
    write_all(stream, &[0], deadline)?;
    write_all(stream, b"AUTH EXTERNAL\r\n", deadline)?;
    let line = read_line(stream, deadline)?;
    if line != "DATA" && !line.starts_with("DATA ") {
        return Err("the bus answered out of turn".to_string());
    }
    write_all(stream, b"DATA\r\n", deadline)?;
    let line = read_line(stream, deadline)?;
    if !line.starts_with("OK ") {
        return Err("no OK to EXTERNAL".to_string());
    }
    write_all(stream, b"BEGIN\r\n", deadline)?;
    Ok(())
}

fn hello(stream: &mut UnixStream, deadline: Instant) -> Result<(), String> {
    let mut call = Writer::new();
    call.begin_call(1, BUS_NAME, BUS_PATH, BUS_INTERFACE, "Hello", "", 0);
    let bytes = call
        .finish()
        .ok_or_else(|| "the Hello call does not fit".to_string())?;
    write_all(stream, &bytes, deadline)?;
    let mut staged = Vec::new();
    loop {
        let frame = read_frame(stream, &mut staged, deadline)?;
        let message = Message::parse(&frame).map_err(|()| "a bad Hello reply".to_string())?;
        match message.kind {
            Kind::MethodReturn if message.reply_serial == Some(1) => {
                if message.signature != "s" {
                    return Err("Hello answered out of shape".to_string());
                }
                return Ok(());
            }
            Kind::Error if message.reply_serial == Some(1) => {
                return Err("the bus errored Hello".to_string());
            }
            _ => {}
        }
    }
}

/// The next whole frame off the bus, staged across reads: at most
/// one capped message plus a read's worth staged, so a flood backs
/// up in the socket instead of this allocation.
fn read_frame(
    stream: &mut UnixStream,
    staged: &mut Vec<u8>,
    deadline: Instant,
) -> Result<Vec<u8>, String> {
    loop {
        match frame_at(staged) {
            Ok(Some(len)) => return Ok(staged.drain(..len).collect()),
            Ok(None) => {}
            Err(()) => return Err("a bad bus frame".to_string()),
        }
        if staged.len() > crate::proto::MAX_MESSAGE + 64 * 1024 {
            return Err("the set-up never framed".to_string());
        }
        bound(stream, deadline)?;
        let mut chunk = [0u8; 8192];
        match stream.read(&mut chunk) {
            Ok(0) => return Err("the bus went away".to_string()),
            Ok(n) => staged.extend_from_slice(&chunk[..n]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(bus_io_error(error)),
        }
    }
}
