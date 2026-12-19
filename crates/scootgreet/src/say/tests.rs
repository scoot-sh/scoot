use std::ffi::OsStr;

use super::is_stream;

/// Both conditions: the variable names a stream, and that stream is stderr.
#[test]
fn only_a_variable_naming_this_very_file_is_the_journal() {
    let some = |s: &'static str| Some(OsStr::new(s));
    assert!(is_stream(some("64769:12345"), 64769, 12345));
    // Named, but another file (stderr was redirected since).
    assert!(!is_stream(some("64769:12345"), 64769, 12346));
    assert!(!is_stream(some("64768:12345"), 64769, 12345));
    // Not named.
    assert!(!is_stream(None, 64769, 12345));
    // Named badly.
    for bad in [
        "",
        ":",
        "64769",
        "64769:",
        ":12345",
        "a:b",
        "64769:12345:1",
        "-1:2",
    ] {
        assert!(!is_stream(some(bad), 64769, 12345), "{bad}");
    }
}
