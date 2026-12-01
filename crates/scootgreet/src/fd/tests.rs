use super::*;

// Adoption itself is tested on the real binary (tests/login.rs: a pipe, a
// socket, a partly read file, a root-only file): in this process every
// descriptor above 2 belongs to the test harness.

#[test]
fn the_standard_streams_and_out_of_range_numbers_are_refused_first() {
    for fd in [0, 1, 2] {
        assert!(matches!(adopt(fd), Err(Error::Stdio)), "{fd}");
    }
    assert!(matches!(adopt(u32::MAX), Err(Error::Range)));
    assert!(
        !ADOPTED.load(Ordering::SeqCst),
        "a refusal before the check does not use up the one adoption"
    );
}
