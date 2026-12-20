use std::os::unix::fs::PermissionsExt as _;

use super::{MAX_BYTES, State, load, save};

fn scratch() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state");
    (dir, path)
}

fn remembered() -> State {
    let mut state = State::default();
    state.remember("alice", Some("scoot"), true);
    state.remember("bob", Some("sway"), true);
    state
}

#[test]
fn a_missing_file_is_a_first_start_and_says_nothing() {
    let (_dir, path) = scratch();
    assert_eq!(load(&path), (State::default(), None));
}

#[test]
fn what_is_saved_is_loaded() {
    let (dir, path) = scratch();
    let state = remembered();
    save(&path, &state).unwrap();
    assert_eq!(load(&path), (state.clone(), None));
    assert_eq!(state.last_user(), Some("bob"));
    assert_eq!(state.session_of("alice"), Some("scoot"));
    assert_eq!(state.session_of("carol"), None);
    // Nothing but the file is left in the directory.
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["state"]);
}

#[test]
fn a_typed_name_has_its_session_remembered_and_is_never_the_last_user() {
    let mut state = remembered();
    assert!(state.remember("ldap-user", Some("scoot"), false));
    assert_eq!(state.last_user(), Some("bob"));
    assert_eq!(state.session_of("ldap-user"), Some("scoot"));
}

#[test]
fn remembering_the_same_again_changes_nothing() {
    let mut state = remembered();
    assert!(!state.remember("bob", Some("sway"), true));
    // A command that is no listed session leaves the user's session be.
    assert!(!state.remember("bob", None, true));
    assert_eq!(state.session_of("bob"), Some("sway"));
    assert!(
        state.remember("alice", Some("scoot"), true),
        "alice is the last user now"
    );
}

#[test]
fn names_that_could_break_the_file_are_never_remembered() {
    let mut state = State::default();
    for login in ["", "two words", "new\nline", "-dash"] {
        assert!(!state.remember(login, Some("scoot"), true), "{login:?}");
    }
    assert!(state.remember("ok", Some("bad id"), true));
    assert_eq!(state.session_of("ok"), None);
    assert_eq!(state, {
        let mut only = State::default();
        only.remember("ok", None, true);
        only
    });
}

#[test]
fn a_corrupt_file_keeps_what_can_be_read_and_says_the_rest_was_left_out() {
    let mut bytes = b"# scootgreet\nlast-user alice\ngarbage here\n".to_vec();
    bytes.extend_from_slice(b"session \xff\xfe scoot\n");
    bytes.extend_from_slice(b"session bob sway extra\nsession bob sway\nlast-user\n");
    let (state, note) = State::parse(&bytes);
    assert_eq!(state.last_user(), Some("alice"));
    assert_eq!(state.session_of("bob"), Some("sway"));
    assert!(note.unwrap().starts_with("4 "));
    let (state, note) = State::parse(&[0xff; 64]);
    assert_eq!(state, State::default());
    assert!(note.is_some());
}

#[test]
fn a_file_cut_short_drops_its_last_line() {
    let whole = remembered().encode();
    // Cut inside the last line: "session bob sw".
    let cut = &whole.as_bytes()[..whole.len() - 3];
    let (state, note) = State::parse(cut);
    assert_eq!(state.last_user(), Some("bob"));
    assert_eq!(state.session_of("alice"), Some("scoot"));
    assert_eq!(
        state.session_of("bob"),
        None,
        "a cut \"sw\" is never read as a session"
    );
    assert!(note.is_some());
}

#[test]
fn a_file_over_the_bound_is_not_read() {
    let (_dir, path) = scratch();
    std::fs::write(&path, vec![b'\n'; MAX_BYTES + 1]).unwrap();
    let (state, note) = load(&path);
    assert_eq!(state, State::default());
    assert!(note.unwrap().contains("larger"));
}

#[test]
fn a_state_path_that_is_no_file_is_a_note_and_never_blocks() {
    let (_dir, path) = scratch();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &path,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    let (state, note) = load(&path);
    assert_eq!(state, State::default());
    assert!(note.unwrap().contains("not a regular file"));
}

#[test]
fn many_users_keep_the_file_within_the_bound_forgetting_the_oldest() {
    let mut state = State::default();
    for n in 0..2000 {
        state.remember(&format!("user{n:04}"), Some("scoot"), true);
    }
    let text = state.encode();
    assert!(text.len() <= MAX_BYTES, "{}", text.len());
    let (read, note) = State::parse(text.as_bytes());
    assert_eq!(note, None);
    assert_eq!(read.last_user(), Some("user1999"));
    assert_eq!(read.session_of("user1999"), Some("scoot"));
    assert_eq!(read.session_of("user0000"), None);
}

#[test]
fn a_save_into_a_missing_directory_fails_and_writes_nothing() {
    let (dir, _) = scratch();
    let path = dir.path().join("missing/state");
    assert!(save(&path, &remembered()).is_err());
    assert!(!dir.path().join("missing").exists());
}

#[test]
fn a_save_into_an_unwritable_directory_fails_and_keeps_the_old_state() {
    let (dir, path) = scratch();
    save(&path, &remembered()).unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
    // As root, permission bits do not bind: the premise does not hold.
    let premise = std::fs::File::create(dir.path().join("probe")).is_err();
    if premise {
        let mut newer = remembered();
        newer.remember("carol", Some("scoot"), true);
        assert!(save(&path, &newer).is_err());
        assert_eq!(load(&path).0, remembered());
    } else {
        eprintln!("skipped: this user writes into a read-only directory (root?)");
    }
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn a_save_replaces_a_symlink_and_never_writes_through_it() {
    let (dir, path) = scratch();
    let elsewhere = dir.path().join("elsewhere");
    std::fs::write(&elsewhere, "untouched\n").unwrap();
    std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
    save(&path, &remembered()).unwrap();
    assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "untouched\n");
    assert!(!std::fs::symlink_metadata(&path).unwrap().is_symlink());
    assert_eq!(load(&path).0, remembered());
}

/// Written as `name`, and last written two minutes ago when `old`.
fn left_behind(dir: &std::path::Path, name: &str, old: bool) {
    let path = dir.join(name);
    std::fs::write(&path, "half").unwrap();
    if old {
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(120);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(then).unwrap();
    }
}

#[test]
fn loading_removes_what_a_stopped_save_left_and_nothing_else() {
    let (dir, path) = scratch();
    save(&path, &remembered()).unwrap();
    let keep = [
        "state.new",
        "state.12a.new",
        "state..new",
        "other.123.new",
        "state.123",
    ];
    // Above the highest pid Linux hands out, and past what a pid can hold.
    let gone = ["state.4194304.new", "state.99999999999.new"];
    for name in keep.iter().chain(&gone) {
        left_behind(dir.path(), name, true);
    }
    assert_eq!(load(&path), (remembered(), None));
    for name in gone {
        assert!(!dir.path().join(name).exists(), "{name}");
    }
    for name in keep {
        assert!(dir.path().join(name).exists(), "{name}");
    }
}

#[test]
fn a_save_another_screen_may_still_be_making_is_left_alone() {
    let (dir, path) = scratch();
    save(&path, &remembered()).unwrap();
    // Its process runs (pid 1 is another user's, this test is its own),
    // however long ago it was written.
    let running = [
        "state.1.new".to_owned(),
        format!("state.{}.new", std::process::id()),
    ];
    for name in &running {
        left_behind(dir.path(), name, true);
    }
    // Nothing runs as that pid, but it was written a moment ago: the pid
    // may be in another namespace.
    left_behind(dir.path(), "state.4194305.new", false);
    assert_eq!(load(&path), (remembered(), None));
    for name in running
        .iter()
        .map(String::as_str)
        .chain(["state.4194305.new"])
    {
        assert!(dir.path().join(name).exists(), "{name}");
    }
}

#[test]
fn the_state_is_readable_by_its_owner_alone() {
    let (_dir, path) = scratch();
    save(&path, &remembered()).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn a_temporary_file_left_by_a_killed_save_does_not_stop_the_next() {
    let (dir, path) = scratch();
    let left = dir.path().join(format!("state.{}.new", std::process::id()));
    std::fs::write(&left, "half").unwrap();
    save(&path, &remembered()).unwrap();
    assert!(!left.exists());
    assert_eq!(load(&path).0, remembered());
}

#[test]
fn the_machines_last_session_is_kept_apart_from_anyone_and_round_trips() {
    let (_dir, path) = scratch();
    let mut state = remembered();
    assert!(state.remember_session(Some("sway")));
    assert!(!state.remember_session(Some("sway")), "the same again");
    assert!(!state.remember_session(None), "no listed session");
    assert!(!state.remember_session(Some("../evil")));
    assert_eq!(state.last_session(), Some("sway"));
    // Nobody's own session moved.
    assert_eq!(state.session_of("alice"), Some("scoot"));
    assert_eq!(state.last_user(), Some("bob"));
    save(&path, &state).unwrap();
    let (loaded, note) = load(&path);
    assert_eq!(note, None);
    assert_eq!(loaded.last_session(), Some("sway"));
    assert_eq!(loaded, state);
    let (parsed, note) = State::parse(b"last-session gnome\nlast-session ../x\n");
    assert_eq!(parsed.last_session(), Some("gnome"));
    assert!(note.is_some(), "the bad line is said");
}
