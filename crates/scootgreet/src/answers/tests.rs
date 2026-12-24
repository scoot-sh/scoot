use super::*;
use scoot_rt::test_support::{hang_up, wait_for_hang_up};

fn all(input: &[u8]) -> Vec<Result<String, String>> {
    let mut answers = Answers::new(input);
    let mut out = Vec::new();
    loop {
        match answers.next_answer() {
            Ok(Some(answer)) => out.push(Ok(answer.to_owned())),
            Ok(None) => return out,
            Err(error) => {
                out.push(Err(error.to_string()));
                return out;
            }
        }
    }
}

/// No byte of any answer is left anywhere in the buffer.
fn wiped<R: Source>(answers: &Answers<R>) -> bool {
    answers.raw().len() == MAX_ANSWER + 1 && answers.raw().iter().all(|&byte| byte == 0)
}

#[test]
fn answers_live_in_locked_undumped_pages() {
    let answers = Answers::new(&b""[..]);
    let protection = answers.protection();
    assert_eq!(protection.storage, scootui::entry::SecretStorage::Region);
    assert!(protection.dont_dump && protection.wipe_on_fork);
}

#[test]
fn every_refused_line_leaves_no_byte_behind() {
    for input in [
        &b"s3cret\0junk\n"[..],
        b"s3cret\xff\n",
        &[b'x'; MAX_ANSWER + 1],
    ] {
        let mut answers = Answers::new(input);
        assert!(answers.next_answer().is_err());
        assert!(wiped(&answers));
    }
}

#[test]
fn lines_are_answers() {
    assert_eq!(
        all(b"alice\nhunter2\n123456\n"),
        [
            Ok("alice".into()),
            Ok("hunter2".into()),
            Ok("123456".into())
        ]
    );
}

#[test]
fn the_last_line_needs_no_newline() {
    assert_eq!(all(b"one\ntwo"), [Ok("one".into()), Ok("two".into())]);
}

#[test]
fn empty_input_has_no_answers_but_an_empty_line_is_one() {
    assert_eq!(all(b""), []);
    assert_eq!(all(b"\n"), [Ok(String::new())]);
    assert_eq!(all(b"\n\n"), [Ok(String::new()), Ok(String::new())]);
}

#[test]
fn one_carriage_return_before_the_newline_is_dropped() {
    assert_eq!(all(b"pw\r\n"), [Ok("pw".into())]);
    assert_eq!(all(b"pw\r\r\n"), [Ok("pw\r".into())]);
    assert_eq!(all(b"p\rw\n"), [Ok("p\rw".into())]);
}

#[test]
fn spaces_and_unicode_are_kept() {
    assert_eq!(all(" a b \n".as_bytes()), [Ok(" a b ".into())]);
    assert_eq!(all("pässwörd 🔑\n".as_bytes()), [Ok("pässwörd 🔑".into())]);
}

#[test]
fn a_line_at_the_cap_is_read_and_one_past_is_refused() {
    let mut at = vec![b'x'; MAX_ANSWER];
    at.push(b'\n');
    assert_eq!(all(&at), [Ok("x".repeat(MAX_ANSWER))]);
    let over = vec![b'y'; MAX_ANSWER + 1];
    let got = all(&over);
    assert_eq!(got.len(), 1);
    assert!(got[0].is_err());
}

#[test]
fn errors_never_carry_the_answer() {
    let mut over = b"s3cret".repeat(MAX_ANSWER);
    over.push(b'\n');
    let text = all(&over).pop().expect("one").expect_err("too long");
    assert!(!text.contains("s3cret"), "{text}");
    let text = all(b"s3cret\xff\n")
        .pop()
        .expect("one")
        .expect_err("not utf-8");
    assert!(!text.contains("s3cret"), "{text}");
}

#[test]
fn reading_stops_at_the_newline() {
    // The rest of the input stays in the source, not in this process.
    let mut source: &[u8] = b"first\nsecond\n";
    let mut answers = Answers::new(&mut source);
    assert_eq!(answers.next_answer().expect("reads"), Some("first"));
    drop(answers);
    assert_eq!(source, b"second\n");
}

#[test]
fn the_buffer_never_grows_and_reads_back_zero_after_a_wipe() {
    let mut answers = Answers::new(&b"correct horse\nx\n"[..]);
    let at = answers.raw().as_ptr_range();
    assert_eq!(answers.next_answer().expect("reads"), Some("correct horse"));
    assert!(answers.raw().starts_with(b"correct horse"), "it was there");
    answers.wipe();
    assert!(wiped(&answers));
    assert_eq!(answers.raw().as_ptr_range(), at, "the same pages, whole");
    // The next answer replaces it, never appends.
    assert_eq!(answers.next_answer().expect("reads"), Some("x"));
}

#[test]
fn an_interrupted_read_is_retried() {
    struct Flaky<'a> {
        data: &'a [u8],
        interrupt: bool,
    }
    impl Source for Flaky<'_> {
        fn drained(&self) -> bool {
            self.data.is_empty()
        }
        fn has_data(&self) -> bool {
            !self.data.is_empty()
        }
        fn wait_readable(&self) -> io::Result<()> {
            Ok(())
        }
    }
    impl Read for Flaky<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.interrupt = !self.interrupt;
            if self.interrupt {
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.data.read(buf)
        }
    }
    let mut answers = Answers::new(Flaky {
        data: b"pw\n",
        interrupt: false,
    });
    assert_eq!(answers.next_answer().expect("reads"), Some("pw"));
}

#[test]
fn a_nul_byte_is_refused_by_line_number_without_echoing() {
    let mut answers = Answers::new(&b"first\npw\0junk\n"[..]);
    assert_eq!(answers.next_answer().expect("reads"), Some("first"));
    let error = answers.next_answer().expect_err("refused");
    assert!(matches!(error, Error::Nul(2)), "{error:?}");
    let text = error.to_string();
    assert_eq!(text, "answer line 2 contains a NUL byte");
    assert!(wiped(&answers));
}

#[test]
fn errors_name_the_line() {
    let mut long = b"ok\n".to_vec();
    long.extend(vec![b'x'; MAX_ANSWER + 1]);
    let mut answers = Answers::new(&long[..]);
    answers.next_answer().expect("first");
    assert!(matches!(answers.next_answer(), Err(Error::TooLong(2))));
    let mut answers = Answers::new(&b"\xff\n"[..]);
    assert!(matches!(answers.next_answer(), Err(Error::NotUtf8(1))));
}

#[test]
fn a_read_error_wipes_the_partial_answer() {
    struct Breaks<'a>(&'a [u8]);
    impl Source for Breaks<'_> {
        fn drained(&self) -> bool {
            false
        }
        fn has_data(&self) -> bool {
            false
        }
        fn wait_readable(&self) -> io::Result<()> {
            Ok(())
        }
    }
    impl Read for Breaks<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            self.0.read(&mut buf[..1])
        }
    }
    let mut answers = Answers::new(Breaks(b"partial-secret"));
    assert!(matches!(answers.next_answer(), Err(Error::Io(_))));
    assert!(wiped(&answers));
}

#[test]
fn exhaustion_is_known_at_eof_or_from_the_source() {
    let mut answers = Answers::new(&b"one\n"[..]);
    assert!(!answers.exhausted());
    answers.next_answer().expect("reads");
    assert!(answers.exhausted(), "the slice is empty after the line");
    let mut answers = Answers::new(&b"one"[..]);
    answers.next_answer().expect("reads");
    assert!(answers.exhausted(), "EOF ended the line");
}

#[test]
fn a_file_is_exhausted_at_its_end_and_a_pipe_at_hangup() {
    use std::io::Write as _;
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("answers");
    std::fs::write(&path, "a\nb\n").expect("write");
    let mut answers = Answers::new(File::open(&path).expect("opens"));
    answers.next_answer().expect("a");
    assert!(!answers.exhausted(), "a line is left");
    answers.next_answer().expect("b");
    assert!(answers.exhausted(), "at the end, before any EOF read");

    let (reader, mut writer) = std::io::pipe().expect("pipe");
    writer.write_all(b"x\n").expect("writes");
    let probe = reader.try_clone().expect("a second handle");
    let mut answers = Answers::new(File::from(std::os::fd::OwnedFd::from(reader)));
    answers.next_answer().expect("x");
    assert!(
        !answers.exhausted(),
        "the writer is open: unknown, not exhausted"
    );
    drop(writer);
    wait_for_hang_up(&probe);
    assert!(answers.exhausted(), "hung up with nothing left");
}

#[test]
fn a_socket_is_exhausted_once_its_peer_closes_or_shuts_down() {
    use std::io::Write as _;
    use std::os::unix::net::UnixStream;
    // Fully closed: poll says IN|HUP (end of file is readable).
    let (mut ours, theirs) = UnixStream::pair().expect("socketpair");
    ours.write_all(b"x\ny\n").expect("writes");
    let mut answers = Answers::new(File::from(std::os::fd::OwnedFd::from(theirs)));
    answers.next_answer().expect("x");
    hang_up(ours);
    assert!(!answers.exhausted(), "a line is still unread");
    answers.next_answer().expect("y");
    assert!(answers.exhausted(), "closed with nothing unread");

    // Write side shut, the peer still open: poll says IN|RDHUP.
    let (mut ours, theirs) = UnixStream::pair().expect("socketpair");
    ours.write_all(b"x\n").expect("writes");
    let mut answers = Answers::new(File::from(std::os::fd::OwnedFd::from(theirs)));
    answers.next_answer().expect("x");
    assert!(!answers.exhausted(), "the writer is open: unknown");
    ours.shutdown(std::net::Shutdown::Write).expect("shutdown");
    assert!(answers.exhausted(), "shut down with nothing unread");
    drop(ours);
}

#[test]
fn prefetch_validates_ahead_and_hands_the_answer_out_once() {
    let mut answers = Answers::new(&b"first\nsecond\n"[..]);
    assert_eq!(answers.prefetch().expect("reads"), Prefetch::Ready);
    assert_eq!(answers.prefetch().expect("idempotent"), Prefetch::Ready);
    assert!(!answers.exhausted(), "a held answer is not exhausted");
    assert_eq!(answers.next_answer().expect("reads"), Some("first"));
    assert_eq!(answers.next_answer().expect("reads"), Some("second"));
    assert_eq!(answers.prefetch().expect("reads"), Prefetch::Exhausted);
}

#[test]
fn prefetch_finds_an_unusable_answer_before_any_prompt() {
    let mut answers = Answers::new(&b"pw\0junk\n"[..]);
    assert!(matches!(answers.prefetch(), Err(Error::Nul(1))));
    assert!(wiped(&answers));
    let mut answers = Answers::new(&b""[..]);
    assert_eq!(answers.prefetch().expect("empty"), Prefetch::Exhausted);
}

#[test]
fn prefetch_never_waits_on_an_open_empty_pipe() {
    let (reader, writer) = std::io::pipe().expect("pipe");
    let probe = reader.try_clone().expect("a second handle");
    let mut answers = Answers::new(File::from(std::os::fd::OwnedFd::from(reader)));
    assert_eq!(answers.prefetch().expect("no wait"), Prefetch::Unknown);
    drop(writer);
    wait_for_hang_up(&probe);
    assert_eq!(answers.prefetch().expect("hung up"), Prefetch::Exhausted);
}

/// A pipe whose read end has `O_NONBLOCK` set, as an event-loop parent
/// leaves inherited stdio.
fn nonblocking_pipe() -> (File, std::io::PipeWriter) {
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    let (reader, writer) = std::io::pipe().expect("pipe");
    let reader = File::from(std::os::fd::OwnedFd::from(reader));
    let flags = fcntl_getfl(&reader).expect("getfl");
    fcntl_setfl(&reader, flags | OFlags::NONBLOCK).expect("setfl");
    (reader, writer)
}

#[test]
fn a_nonblocking_pipe_waits_for_an_answer_written_later() {
    use std::io::Write as _;
    let (mut reader, mut writer) = nonblocking_pipe();
    let late = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(1));
        writer.write_all(b"right\n").expect("writes");
        writer
    });
    let mut answers = Answers::new(&mut reader);
    assert_eq!(answers.prefetch().expect("no wait"), Prefetch::Unknown);
    assert_eq!(answers.next_answer().expect("waits"), Some("right"));
    let writer = late.join().expect("writer thread");
    // Split across writes: the line is completed, not cut at `EAGAIN`.
    let late = std::thread::spawn(move || {
        let mut writer = writer;
        writer.write_all(b"sec").expect("writes");
        std::thread::sleep(std::time::Duration::from_millis(200));
        writer.write_all(b"ond\n").expect("writes");
    });
    assert_eq!(answers.next_answer().expect("waits"), Some("second"));
    late.join().expect("writer thread");
    assert_eq!(answers.next_answer().expect("eof"), None);
    drop(answers);
    let flags = rustix::fs::fcntl_getfl(&reader).expect("getfl");
    assert!(
        flags.contains(rustix::fs::OFlags::NONBLOCK),
        "the shared description's flag is left alone"
    );
}

#[test]
fn a_failed_wait_wipes_the_partial_answer() {
    struct Stalls<'a>(&'a [u8]);
    impl Source for Stalls<'_> {
        fn drained(&self) -> bool {
            false
        }
        fn has_data(&self) -> bool {
            false
        }
        fn wait_readable(&self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    impl Read for Stalls<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            self.0.read(&mut buf[..1])
        }
    }
    let mut answers = Answers::new(Stalls(b"partial-secret"));
    assert!(matches!(answers.next_answer(), Err(Error::Io(_))));
    assert!(wiped(&answers));
}

#[test]
fn dev_null_is_exhausted_before_any_prompt() {
    let mut answers = Answers::new(File::open("/dev/null").expect("opens"));
    assert_eq!(answers.prefetch().expect("reads"), Prefetch::Exhausted);
}
