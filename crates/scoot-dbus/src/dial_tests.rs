//! [`conn::Dial`]'s edges on a socketpair, the test playing the bus a
//! byte at a time where it matters: a refusal, lines out of turn or split
//! over reads, a bus that hangs up, a line with no end, a full listen
//! queue, and a signal before the `Hello` reply.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use super::conn::{self, Dial, Event, SetupError};
use super::proto::{Message, Writer, frame_at};
use scoot_rt::test_support::hang_up;

/// A dial on one end of a pair, the other end the test's bus.
fn pair() -> (Dial, UnixStream) {
    let (ours, bus) = UnixStream::pair().unwrap();
    bus.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    (Dial::start(ours).unwrap(), bus)
}

/// Steps until the dial has written everything it has.
fn flushed(dial: &mut Dial) -> bool {
    let mut done = false;
    for _ in 0..8 {
        done = dial.step().unwrap();
        if !dial.want_write() {
            break;
        }
    }
    done
}

/// Reads what the dial sent up to and with `want`.
fn read_until(bus: &mut UnixStream, want: &[u8]) -> Vec<u8> {
    let mut got = Vec::new();
    let mut byte = [0u8; 1];
    while !got.ends_with(want) {
        assert_eq!(bus.read(&mut byte).unwrap(), 1, "the dial hung up");
        got.push(byte[0]);
    }
    got
}

/// Up to `OK`: the dial has sent `BEGIN` and `Hello`; the `Hello`
/// call's serial.
fn to_hello(dial: &mut Dial, bus: &mut UnixStream) -> u32 {
    assert!(!flushed(dial));
    read_until(bus, b"AUTH EXTERNAL\r\n");
    bus.write_all(b"DATA\r\n").unwrap();
    assert!(!flushed(dial));
    read_until(bus, b"DATA\r\n");
    bus.write_all(b"OK 0123456789abcdef\r\n").unwrap();
    assert!(!flushed(dial));
    read_until(bus, b"BEGIN\r\n");
    let mut staged = Vec::new();
    let mut chunk = [0u8; 512];
    let len = loop {
        if let Ok(Some(len)) = frame_at(&staged) {
            break len;
        }
        let n = bus.read(&mut chunk).unwrap();
        assert_ne!(n, 0, "the dial hung up");
        staged.extend_from_slice(&chunk[..n]);
    };
    let call = Message::parse(&staged[..len]).unwrap();
    assert_eq!(call.member, Some("Hello"));
    call.serial
}

#[track_caller]
fn refused(result: Result<bool, SetupError>) -> &'static str {
    match result {
        Err(SetupError::Refused(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_bus_that_rejects_external_fails_the_dial() {
    let (mut dial, mut bus) = pair();
    assert!(!flushed(&mut dial));
    read_until(&mut bus, b"AUTH EXTERNAL\r\n");
    bus.write_all(b"REJECTED EXTERNAL\r\n").unwrap();
    assert_eq!(refused(dial.step()), "the bus rejected EXTERNAL");
}

#[test]
fn a_bus_that_says_data_and_ok_at_once_speaks_out_of_turn() {
    let (mut dial, mut bus) = pair();
    assert!(!flushed(&mut dial));
    read_until(&mut bus, b"AUTH EXTERNAL\r\n");
    bus.write_all(b"DATA\r\nOK 0123456789abcdef\r\n").unwrap();
    assert_eq!(refused(dial.step()), "the bus answered out of turn");
}

#[test]
fn a_line_split_over_reads_is_read_whole() {
    let (mut dial, mut bus) = pair();
    assert!(!flushed(&mut dial));
    read_until(&mut bus, b"AUTH EXTERNAL\r\n");
    bus.write_all(b"DA").unwrap();
    assert!(!dial.step().unwrap());
    bus.write_all(b"TA\r").unwrap();
    assert!(!dial.step().unwrap());
    bus.write_all(b"\n").unwrap();
    assert!(!flushed(&mut dial));
    read_until(&mut bus, b"DATA\r\n");
}

#[test]
fn a_bus_that_hangs_up_at_once_or_mid_auth_fails_the_dial() {
    let (mut dial, bus) = pair();
    assert!(!flushed(&mut dial));
    hang_up(bus);
    assert!(dial.step().is_err());

    let (mut dial, mut bus) = pair();
    assert!(!flushed(&mut dial));
    read_until(&mut bus, b"AUTH EXTERNAL\r\n");
    bus.write_all(b"DATA\r\n").unwrap();
    assert!(!flushed(&mut dial));
    hang_up(bus);
    assert!(dial.step().is_err());
    // And it stays failed: a step after the end is no spin.
    assert!(dial.step().is_err());
}

#[test]
fn a_line_with_no_end_fails_the_dial() {
    let (mut dial, mut bus) = pair();
    assert!(!flushed(&mut dial));
    read_until(&mut bus, b"AUTH EXTERNAL\r\n");
    bus.write_all(&[b'D'; 600]).unwrap();
    let mut result = dial.step();
    for _ in 0..8 {
        if result.is_err() {
            break;
        }
        result = dial.step();
    }
    assert_eq!(refused(result), "a set-up line too long");
}

#[test]
fn a_signal_before_the_hello_reply_fed_a_byte_at_a_time_is_kept_for_the_first_pump() {
    let (mut dial, mut bus) = pair();
    let hello = to_hello(&mut dial, &mut bus);
    let mut body = Writer::new();
    body.str(":1.7");
    let body = body.take_body().unwrap();
    let mut signal = Writer::new();
    signal.begin_signal_to(
        1,
        ":1.7",
        conn::BUS_PATH,
        conn::BUS_INTERFACE,
        "NameAcquired",
        "s",
    );
    signal.raw(&body);
    let mut reply = Writer::new();
    reply.begin_return_to(2, ":1.7", hello, "s");
    reply.raw(&body);
    let mut bytes = signal.finish().unwrap();
    bytes.extend_from_slice(&reply.finish().unwrap());
    let (last, before) = bytes.split_last().unwrap();
    for byte in before {
        bus.write_all(&[*byte]).unwrap();
        assert!(!dial.step().unwrap(), "named before the reply was whole");
    }
    bus.write_all(&[*last]).unwrap();
    assert!(dial.step().unwrap(), "named once the reply was whole");
    let mut conn = dial.into_conn();
    assert_eq!(conn.unique(), ":1.7");
    let (events, _) = conn.pump();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Signal { member, .. } if member == "NameAcquired"
        )),
        "{events:?}"
    );
}

#[test]
fn a_full_listen_queue_is_busy_not_refused() {
    use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
    let dir = std::env::temp_dir().join(format!("scoot-dbus-dial-busy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("bus");
    let _ = std::fs::remove_file(&path);
    let socket = || {
        rustix::net::socket_with(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )
        .unwrap()
    };
    let addr = SocketAddrUnix::new(path.as_path()).unwrap();
    let listener = socket();
    rustix::net::bind(&listener, &addr).unwrap();
    rustix::net::listen(&listener, 0).unwrap();
    let queued = socket();
    rustix::net::connect(&queued, &addr).unwrap();
    assert!(matches!(conn::dial(&path), Err(SetupError::Busy)));
    drop(rustix::net::accept(&listener).unwrap());
    assert!(
        conn::dial(&path).is_ok(),
        "room made: the dial goes through"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
