use std::ffi::OsStr;

use super::{JOURNAL_STREAM, is_stream};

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

/// What the child run of [`each_level_marks_its_lines_on_the_journal`] is
/// told.
const LEVELS_CHILD: &str = "SCOOTGREET_SAY_LEVELS_TEST";

/// On the journal's stream, an error's line starts `<3>`, a warning's
/// `<4>` and news (the power confirm's lines) `<6>`: journald reads the
/// level from it. The child's stderr is a file that `JOURNAL_STREAM` names.
#[test]
fn each_level_marks_its_lines_on_the_journal() {
    if std::env::var_os(LEVELS_CHILD).is_some() {
        super::error(format_args!("said: an error"));
        super::warning(format_args!("said: a warning"));
        super::info(format_args!("said: news"));
        return;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let path =
        std::env::temp_dir().join(format!("scootgreet-say-{}-{nanos}.err", std::process::id()));
    let err = std::fs::File::create(&path).expect("a file for the child's stderr");
    let stat = rustix::fs::fstat(&err).expect("fstat");
    let name = concat!(
        module_path!(),
        "::each_level_marks_its_lines_on_the_journal"
    );
    let name = name.split_once("::").map_or(name, |(_, rest)| rest);
    let out = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(LEVELS_CHILD, "1")
        .env(JOURNAL_STREAM, super::stream_value(&stat))
        .stderr(err)
        .output()
        .expect("runs the child");
    let said = std::fs::read_to_string(&path).expect("the child's stderr");
    let _ = std::fs::remove_file(&path);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "the child failed:\n{stdout}\n{said}"
    );
    let said: Vec<&str> = said
        .lines()
        .filter(|line| line.contains("said: "))
        .collect();
    assert_eq!(
        said,
        ["<3>said: an error", "<4>said: a warning", "<6>said: news"]
    );
}
