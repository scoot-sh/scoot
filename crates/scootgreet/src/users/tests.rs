use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use super::passwd::{self, Account, MAX_LINE, MAX_NAME, MAX_USERS, UidRange, accounts, uid_range};
use super::{MAX_PASSWD, Paths, avatar, read};

const ALICE: &str = "alice:x:1000:100:Alice Liddell,Room 1,,:/home/user:/bin/bash";

fn logins(text: &[u8], range: UidRange) -> Vec<String> {
    accounts(text, range).into_iter().map(|a| a.login).collect()
}

#[test]
fn an_account_line_gives_its_login_uid_full_name_and_shell() {
    assert_eq!(
        passwd::account(ALICE.as_bytes()),
        Some(Account {
            login: "alice".into(),
            uid: 1000,
            name: "Alice Liddell".into(),
            shell: "/bin/bash".into(),
        })
    );
}

#[test]
fn an_empty_shell_means_bin_sh_and_is_kept() {
    let line = b"sh:x:1001:100::/home/user:";
    assert_eq!(passwd::account(line).unwrap().shell, "/bin/sh");
    assert_eq!(logins(line, UidRange::default()), ["sh"]);
}

#[test]
fn shells_that_let_nobody_in_are_left_out() {
    let text = "a:x:1000:1::/:/usr/sbin/nologin\n\
                b:x:1001:1::/:/sbin/nologin\n\
                c:x:1002:1::/:/bin/false\n\
                d:x:1003:1::/:/usr/bin/false\n\
                e:x:1004:1::/:/run/current-system/sw/bin/nologin\n\
                f:x:1005:1::/:/bin/zsh\n\
                g:x:1006:1::/:/usr/bin/falsehood\n";
    assert_eq!(logins(text.as_bytes(), UidRange::default()), ["f", "g"]);
}

#[test]
fn only_uids_in_the_range_are_listed() {
    let text = "root:x:0:0:root:/root:/bin/bash\n\
                daemon:x:999:1::/:/bin/sh\n\
                low:x:1000:1::/:/bin/sh\n\
                high:x:60000:1::/:/bin/sh\n\
                nobody:x:65534:65534::/:/bin/sh\n";
    assert_eq!(
        logins(text.as_bytes(), UidRange::default()),
        ["low", "high"]
    );
    let range = UidRange { min: 500, max: 999 };
    assert_eq!(logins(text.as_bytes(), range), ["daemon"]);
}

#[test]
fn no_user_in_the_range_lists_nobody() {
    let text = b"root:x:0:0:root:/root:/bin/bash\nnobody:x:65534:65534::/:/bin/sh\n";
    assert!(accounts(text, UidRange::default()).is_empty());
    assert!(accounts(b"", UidRange::default()).is_empty());
}

#[test]
fn malformed_lines_are_skipped_and_the_rest_read() {
    let text = "\n\
                # a comment is no account\n\
                short:x:1000:1\n\
                long:x:1000:1::/:/bin/sh:extra\n\
                nouid:x::1::/:/bin/sh\n\
                worduid:x:ten:1::/:/bin/sh\n\
                signed:x:-1000:1::/:/bin/sh\n\
                huge:x:99999999999:1::/:/bin/sh\n\
                :x:1000:1::/:/bin/sh\n\
                +nis:x:1000:1::/:/bin/sh\n\
                -nis:x:1000:1::/:/bin/sh\n\
                two words:x:1000:1::/:/bin/sh\n\
                tab\there:x:1000:1::/:/bin/sh\n\
                ok:x:1000:1::/:/bin/sh\r\n";
    assert_eq!(logins(text.as_bytes(), UidRange::default()), ["ok"]);
}

#[test]
fn bytes_that_are_not_utf8_skip_a_login_and_are_replaced_in_a_name() {
    let mut text = b"caf\xe9:x:1000:1::/:/bin/sh\n".to_vec();
    text.extend_from_slice(b"bob:x:1001:1:Bj\xf6rn:/:/bin/sh\n");
    let listed = accounts(&text, UidRange::default());
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].login, "bob");
    assert_eq!(listed[0].name, "Bj\u{fffd}rn");
}

#[test]
fn a_long_name_is_cut_at_a_character_and_a_long_line_skipped() {
    let name = "\u{e9}".repeat(MAX_NAME);
    let line = format!("eve:x:1000:1:{name}:/:/bin/sh");
    let account = passwd::account(line.as_bytes()).unwrap();
    assert!(account.name.len() <= MAX_NAME && account.name.chars().all(|c| c == '\u{e9}'));
    let long = format!("far:x:1000:1:{}:/:/bin/sh", "a".repeat(MAX_LINE));
    assert_eq!(passwd::account(long.as_bytes()), None);
}

#[test]
fn a_login_seen_twice_keeps_its_first_line() {
    let text = b"a:x:1000:1:First:/:/bin/sh\na:x:1001:1:Second:/:/bin/sh\n";
    let listed = accounts(text, UidRange::default());
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "First");
}

#[test]
fn a_huge_passwd_lists_at_most_the_bound_quickly() {
    let mut text = String::new();
    for n in 0..200_000u32 {
        text.push_str(&format!(
            "user{n}:x:{}:1:User {n}:/home/user:/bin/sh\n",
            1000 + n % 50_000
        ));
    }
    let started = std::time::Instant::now();
    let listed = accounts(text.as_bytes(), UidRange::default());
    assert_eq!(listed.len(), MAX_USERS);
    assert_eq!(listed[0].login, "user0");
    // Generous: the bound is what is checked, not the speed of this box.
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn login_defs_sets_the_range_as_getdef_reads_numbers() {
    let defs = b"# comment\nUID_MIN\t 500\nUID_MAX 0x1F4\nGID_MIN 100\n";
    assert_eq!(uid_range(defs), (UidRange { min: 500, max: 500 }, None));
    assert_eq!(
        uid_range(b"UID_MIN 0144\n").0.min,
        100,
        "a leading 0 is octal"
    );
    assert_eq!(uid_range(b"").0, UidRange::default());
    assert_eq!(
        uid_range(b"UID_MIN\n").0,
        UidRange::default(),
        "a key with no value"
    );
}

#[test]
fn a_login_defs_value_that_makes_no_sense_keeps_the_defaults_and_says_so() {
    let (range, note) = uid_range(b"UID_MIN lots\n");
    assert_eq!(range, UidRange::default());
    assert!(note.unwrap().contains("UID_MIN"));
    let (range, note) = uid_range(b"UID_MIN 0x\nUID_MAX 08\n");
    assert_eq!(range, UidRange::default());
    assert!(note.is_some());
    let (range, note) = uid_range(b"UID_MIN 5000\nUID_MAX 4000\n");
    assert_eq!(range, UidRange::default());
    assert!(note.unwrap().contains("above"));
    let (range, _) = uid_range(b"UID_MAX 99999999999\n");
    assert_eq!(range, UidRange::default(), "past u32 is no number");
}

fn root() -> (tempfile::TempDir, Paths) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("etc")).unwrap();
    let paths = Paths::under(dir.path());
    (dir, paths)
}

#[test]
fn the_paths_move_under_a_root_and_default_to_the_system() {
    let system = Paths::system();
    assert_eq!(system.passwd, Path::new("/etc/passwd"));
    assert_eq!(system.login_defs, Path::new("/etc/login.defs"));
    assert_eq!(system.icons, Path::new("/var/lib/AccountsService/icons"));
    assert_eq!(system.state, Path::new("/var/lib/scootgreet/state"));
    let under = Paths::under(Path::new("/tmp/r"));
    assert_eq!(under.state, Path::new("/tmp/r/var/lib/scootgreet/state"));
}

#[test]
fn reading_needs_neither_file() {
    let (_dir, paths) = root();
    assert_eq!(read(&paths), (Vec::new(), Vec::new()));
}

#[test]
fn reading_takes_the_range_from_login_defs() {
    let (_dir, paths) = root();
    std::fs::write(
        &paths.passwd,
        "a:x:600:1::/:/bin/sh\nb:x:1000:1::/:/bin/sh\n",
    )
    .unwrap();
    std::fs::write(&paths.login_defs, "UID_MIN 500\nUID_MAX 700\n").unwrap();
    let (listed, notes) = read(&paths);
    assert_eq!(
        listed.iter().map(|a| a.login.as_str()).collect::<Vec<_>>(),
        ["a"]
    );
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_passwd_over_the_bound_is_read_to_its_last_whole_line() {
    let (_dir, paths) = root();
    let mut text = Vec::new();
    // The first line names a user; padding to just past the bound cuts a
    // second line in its shell: "/bin/nologin" cut to "/bin/no".
    text.extend_from_slice(b"first:x:1000:1::/:/bin/sh\n");
    let line = b"cut:x:1001:1::/:/bin/nologin\n";
    let kept = b"cut:x:1001:1::/:/bin/no".len();
    let pad = MAX_PASSWD as usize - text.len() - kept - 1;
    text.extend(std::iter::repeat_n(b'#', pad));
    text.push(b'\n');
    text.extend_from_slice(line);
    std::fs::write(&paths.passwd, &text).unwrap();
    let (listed, notes) = read(&paths);
    assert_eq!(
        listed.iter().map(|a| a.login.as_str()).collect::<Vec<_>>(),
        ["first"]
    );
    assert!(notes[0].contains("larger than"), "{notes:?}");
}

#[test]
fn a_passwd_that_is_no_file_is_a_note_and_never_blocks() {
    let (_dir, paths) = root();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &paths.passwd,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    let (listed, notes) = read(&paths);
    assert!(listed.is_empty());
    assert!(notes[0].contains("not a regular file"), "{notes:?}");
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![200; (width * height * 3) as usize])
        .unwrap();
    drop(writer);
    out
}

fn alice() -> Account {
    passwd::account(ALICE.as_bytes()).unwrap()
}

#[test]
fn an_avatar_is_the_picture_when_one_loads() {
    let (_dir, paths) = root();
    std::fs::create_dir_all(&paths.icons).unwrap();
    std::fs::write(paths.icons.join("alice"), png(32, 32)).unwrap();
    let (shown, note) = avatar(&paths.icons, &alice());
    assert!(shown.picture().is_some());
    assert_eq!(note, None);
    assert_eq!(shown.initials(), "AL");
}

#[test]
fn no_picture_file_is_the_initials_and_says_nothing() {
    let (_dir, paths) = root();
    let (shown, note) = avatar(&paths.icons, &alice());
    assert!(shown.picture().is_none());
    assert_eq!(note, None);
}

#[test]
fn a_picture_that_cannot_be_used_is_the_initials_and_a_note() {
    let (_dir, paths) = root();
    std::fs::create_dir_all(&paths.icons).unwrap();
    let icon = paths.icons.join("alice");
    // Not an image.
    std::fs::write(&icon, b"#!/bin/sh\necho hello\n").unwrap();
    let (shown, note) = avatar(&paths.icons, &alice());
    assert!(shown.picture().is_none());
    assert!(note.is_some());
    // Too big to read.
    let file = std::fs::File::create(&icon).unwrap();
    file.set_len(5 * 1024 * 1024).unwrap();
    let (shown, note) = avatar(&paths.icons, &alice());
    assert!(shown.picture().is_none());
    assert!(note.unwrap().contains("bytes"));
    // Too many pixels to decode.
    std::fs::write(&icon, png(4096, 4096)).unwrap();
    let (shown, note) = avatar(&paths.icons, &alice());
    assert!(shown.picture().is_none());
    assert!(note.is_some());
}

#[test]
fn an_unreadable_picture_is_the_initials_and_a_note() {
    let (_dir, paths) = root();
    std::fs::create_dir_all(&paths.icons).unwrap();
    let icon = paths.icons.join("alice");
    std::fs::write(&icon, png(8, 8)).unwrap();
    std::fs::set_permissions(&icon, std::fs::Permissions::from_mode(0o000)).unwrap();
    // As root, permission bits do not bind: the premise does not hold.
    if std::fs::File::open(&icon).is_ok() {
        eprintln!("skipped: this user reads a file with no read bit (root?)");
        return;
    }
    let (shown, note) = avatar(&paths.icons, &alice());
    assert!(shown.picture().is_none());
    assert!(note.is_some());
}
