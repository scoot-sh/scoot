use super::*;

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
    let capacity = answers.raw().capacity();
    assert_eq!(answers.next_answer().expect("reads"), Some("correct horse"));
    assert_eq!(answers.raw().capacity(), capacity);
    let len = answers.raw().len();
    answers.zero_contents();
    assert_eq!(answers.raw().len(), len);
    assert!(answers.raw().iter().all(|&b| b == 0), "{:?}", answers.raw());
    answers.wipe();
    assert!(answers.raw().is_empty());
    assert_eq!(answers.raw().capacity(), capacity, "the allocation is kept");
    // The next answer replaces it, never appends.
    assert_eq!(answers.next_answer().expect("reads"), Some("x"));
}

#[test]
fn an_interrupted_read_is_retried() {
    struct Flaky<'a> {
        data: &'a [u8],
        interrupt: bool,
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
