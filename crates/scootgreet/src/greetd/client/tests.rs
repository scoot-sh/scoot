use std::io::Cursor;

use super::*;
use crate::greetd::frame::MAX_FRAME;

/// greetd's side of the socket, in memory: what it will say, and what it
/// was told. Reads come in chunks of at most `chunk` bytes, to exercise
/// short reads.
struct Duplex {
    input: Cursor<Vec<u8>>,
    output: Vec<u8>,
    chunk: usize,
}

impl Read for Duplex {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(self.chunk);
        self.input.read(&mut buf[..n])
    }
}

impl Write for Duplex {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.output.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn frame(body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32).to_ne_bytes().to_vec();
    out.extend_from_slice(body);
    out
}

fn client(input: Vec<u8>, chunk: usize) -> Client<Duplex> {
    Client::new(Duplex {
        input: Cursor::new(input),
        output: Vec::new(),
        chunk,
    })
}

#[test]
fn responses_arrive_across_short_reads() {
    let mut input = frame(br#"{"type":"success"}"#);
    input.extend(frame(
        br#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#,
    ));
    for chunk in [1, 3, 4, 5, 4096] {
        let mut c = client(input.clone(), chunk);
        assert_eq!(c.recv().expect("first"), Response::Success);
        assert!(matches!(
            c.recv().expect("second"),
            Response::AuthMessage { .. }
        ));
        assert!(matches!(c.recv(), Err(Error::Closed)));
    }
}

#[test]
fn a_truncated_header_or_body_is_an_error() {
    let mut c = client(vec![1, 0], 4096);
    assert!(matches!(c.recv(), Err(Error::Truncated)));
    let mut whole = frame(br#"{"type":"success"}"#);
    whole.pop();
    let mut c = client(whole, 4096);
    assert!(matches!(c.recv(), Err(Error::Truncated)));
}

#[test]
fn an_oversized_header_is_refused_without_reading_the_body() {
    let mut input = ((MAX_FRAME + 1) as u32).to_ne_bytes().to_vec();
    input.extend_from_slice(b"{}");
    let mut c = client(input, 4096);
    assert!(matches!(
        c.recv(),
        Err(Error::Decode(DecodeError::TooLarge(_)))
    ));
    assert_eq!(c.read.capacity(), 0, "nothing was allocated for it");
    assert_eq!(c.stream.input.position(), 4, "only the header was read");
}

#[test]
fn a_huge_header_never_allocates() {
    let mut c = client(u32::MAX.to_ne_bytes().to_vec(), 4096);
    assert!(matches!(c.recv(), Err(Error::Decode(_))));
    assert_eq!(c.read.capacity(), 0);
}

#[test]
fn a_malformed_body_is_an_error() {
    let mut c = client(frame(b"not json"), 4096);
    assert!(matches!(
        c.recv(),
        Err(Error::Decode(DecodeError::Malformed(_)))
    ));
}

#[test]
fn requests_are_written_as_frames() {
    let mut c = client(Vec::new(), 4096);
    c.send(Request::CancelSession).expect("sends");
    c.send(Request::CreateSession { username: "bob" })
        .expect("sends");
    let out = &c.stream.output;
    let first = frame(br#"{"type":"cancel_session"}"#);
    assert_eq!(&out[..first.len()], first.as_slice());
    assert_eq!(
        &out[first.len()..],
        frame(br#"{"type":"create_session","username":"bob"}"#).as_slice()
    );
}

#[test]
fn the_read_buffer_is_reused() {
    let mut input = Vec::new();
    for _ in 0..3 {
        input.extend(frame(br#"{"type":"success"}"#));
    }
    let mut c = client(input, 4096);
    c.recv().expect("first");
    let pointer = c.read.as_ptr();
    c.recv().expect("second");
    c.recv().expect("third");
    assert_eq!(c.read.as_ptr(), pointer);
}
