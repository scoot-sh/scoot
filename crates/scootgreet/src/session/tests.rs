use std::ffi::OsString;
use std::fs;
use std::path::Path;

use super::*;

const SCOOT: &str = "[Desktop Entry]\nName=scoot\nComment=c\nExec=/usr/bin/scoot-session\nType=Application\nDesktopNames=scoot\n";

#[test]
fn the_shipped_scoot_entry_parses() {
    let (cmd, env) = parse("scoot", SCOOT.as_bytes()).expect("parses");
    assert_eq!(cmd, ["/usr/bin/scoot-session"]);
    assert_eq!(
        env,
        [
            "XDG_SESSION_TYPE=wayland",
            "XDG_SESSION_DESKTOP=scoot",
            "XDG_CURRENT_DESKTOP=scoot"
        ]
    );
}

#[test]
fn the_repository_entries_parse() {
    // The scoot.desktop each package installs. A missing file fails: a
    // move or rename must update this list, never skip it.
    for path in [
        "../../packaging/arch/scoot/scoot.desktop",
        "../../packaging/deb/scoot.desktop",
        "../../packaging/rpm/scoot.desktop",
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let (cmd, env) = parse("scoot", &bytes).expect("parses");
        assert_eq!(cmd.len(), 1, "{}", path.display());
        assert!(
            cmd[0].ends_with("scoot-session"),
            "{}: {cmd:?}",
            path.display()
        );
        assert_eq!(env[2], "XDG_CURRENT_DESKTOP=scoot", "{}", path.display());
    }
}

#[test]
fn a_doubled_percent_is_a_literal_percent() {
    let (cmd, _) = parse("x", b"[Desktop Entry]\nExec=run --rate 50%% now\n").expect("parses");
    assert_eq!(cmd, ["run --rate 50% now"]);
    let (cmd, _) = parse("x", b"[Desktop Entry]\nExec=a%%%%b\n").expect("parses");
    assert_eq!(cmd, ["a%%b"]);
    for bad in [
        &b"[Desktop Entry]\nExec=run %U\n"[..],
        b"[Desktop Entry]\nExec=run %\n",
        b"[Desktop Entry]\nExec=a%%%b\n",
    ] {
        assert!(
            parse("x", bad).is_err(),
            "{:?}",
            String::from_utf8_lossy(bad)
        );
    }
}

#[test]
fn exec_is_kept_whole_with_its_quoting() {
    let file = "[Desktop Entry]\nExec=\"/opt/my session/run\" --flag \"a \\\\\"b\\\\\"\"\n";
    let (cmd, _) = parse("x", file.as_bytes()).expect("parses");
    assert_eq!(cmd, [r#""/opt/my session/run" --flag "a \"b\"""#]);
}

#[test]
fn string_escapes_are_undone_and_unknown_ones_refused() {
    let (cmd, _) = parse("x", b"[Desktop Entry]\nExec=a\\sb\n").expect("parses");
    assert_eq!(cmd, ["a b"]);
    assert!(parse("x", b"[Desktop Entry]\nExec=a\\qb\n").is_err());
    assert!(parse("x", b"[Desktop Entry]\nExec=a\\\n").is_err());
}

#[test]
fn desktop_names_set_the_desktop_variables() {
    let (_, env) = parse(
        "gnome-wayland",
        b"[Desktop Entry]\nExec=gnome-session\nDesktopNames=GNOME;Extra;\n",
    )
    .expect("parses");
    assert_eq!(env[1], "XDG_SESSION_DESKTOP=GNOME");
    assert_eq!(env[2], "XDG_CURRENT_DESKTOP=GNOME:Extra");
    let (_, env) = parse("mine", b"[Desktop Entry]\nExec=x\n").expect("parses");
    assert_eq!(env[1], "XDG_SESSION_DESKTOP=mine");
    assert_eq!(env[2], "XDG_CURRENT_DESKTOP=mine");
    assert!(parse("x", b"[Desktop Entry]\nExec=x\nDesktopNames=a:b\n").is_err());
}

#[test]
fn unusable_entries_are_refused() {
    for bad in [
        &b""[..],
        b"Exec=x\n",
        b"[Other]\nExec=x\n",
        b"[Desktop Entry]\nName=x\n",
        b"[Desktop Entry]\nExec=\n",
        b"[Desktop Entry]\nExec=   \n",
        b"[Desktop Entry]\nExec=run %f\n",
        b"[Desktop Entry]\nExec=a\\nrm -rf /\n",
        b"[Desktop Entry]\nExec=a\x01b\n",
        b"[Desktop Entry]\nExec=x\nHidden=true\n",
        b"[Desktop Entry]\nExec=\xff\n",
    ] {
        assert!(
            parse("x", bad).is_err(),
            "{:?}",
            String::from_utf8_lossy(bad)
        );
    }
}

#[test]
fn the_first_key_wins_and_later_groups_are_ignored() {
    let (cmd, _) = parse(
        "x",
        b"# c\n\n[Desktop Entry]\nExec = first \nExec=second\n[Desktop Action a]\nExec=third\n",
    )
    .expect("parses");
    assert_eq!(cmd, ["first"]);
    let (cmd, _) = parse("x", b"[Desktop Entry]\r\nExec=crlf\r\n").expect("parses");
    assert_eq!(cmd, ["crlf"]);
}

#[test]
fn names_are_plain_ids() {
    for good in ["scoot", "gnome-wayland", "a.b_c-1", "X"] {
        assert!(valid_name(good), "{good}");
    }
    let long = "a".repeat(256);
    for bad in [
        "",
        ".",
        "..",
        ".hidden",
        "a/b",
        "../etc/passwd",
        "a b",
        "é",
        &long,
    ] {
        assert!(!valid_name(bad), "{bad}");
        assert!(matches!(find(bad, None), Err(Error::BadName)));
    }
}

#[test]
fn find_searches_data_dirs_in_order() {
    let first = tempfile::tempdir().expect("tempdir");
    let second = tempfile::tempdir().expect("tempdir");
    for (dir, exec) in [(&first, "one"), (&second, "two")] {
        fs::create_dir_all(dir.path().join("wayland-sessions")).expect("mkdir");
        fs::write(
            dir.path().join("wayland-sessions/s.desktop"),
            format!("[Desktop Entry]\nExec={exec}\n"),
        )
        .expect("write");
    }
    let dirs: OsString = std::env::join_paths([first.path(), second.path()]).expect("joins");
    let found = find("s", Some(&dirs)).expect("found");
    assert_eq!(found.cmd, ["one"]);
    assert_eq!(found.path, first.path().join("wayland-sessions/s.desktop"));

    // Relative entries are skipped; a miss names every place it looked.
    let dirs: OsString =
        std::env::join_paths([Path::new("relative"), second.path()]).expect("joins");
    assert_eq!(find("s", Some(&dirs)).expect("found").cmd, ["two"]);
    let Err(Error::NotFound(searched)) = find("missing", Some(&dirs)) else {
        panic!("a missing session is not found");
    };
    assert_eq!(
        searched,
        [second.path().join("wayland-sessions/missing.desktop")]
    );
}

#[test]
fn the_default_search_path_applies_when_none_is_given() {
    assert_eq!(
        search_dirs(None),
        [
            PathBuf::from("/usr/local/share"),
            PathBuf::from("/usr/share")
        ]
    );
    assert_eq!(search_dirs(Some(OsStr::new(""))), search_dirs(None));
    assert_eq!(search_dirs(Some(OsStr::new("rel:also"))), search_dirs(None));
}

#[test]
fn an_oversized_file_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::create_dir_all(dir.path().join("wayland-sessions")).expect("mkdir");
    let mut big = b"[Desktop Entry]\nExec=x\n".to_vec();
    big.resize(MAX_FILE as usize + 1, b'#');
    fs::write(dir.path().join("wayland-sessions/big.desktop"), big).expect("write");
    assert!(matches!(
        find("big", Some(dir.path().as_os_str())),
        Err(Error::Invalid(_, _))
    ));
}

#[test]
fn the_login_screen_takes_the_wanted_session_then_scoot_then_any() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("wayland-sessions");
    fs::create_dir(&sessions).unwrap();
    let put = |name: &str, exec: &str| {
        fs::write(
            sessions.join(format!("{name}.desktop")),
            format!("[Desktop Entry]\nExec={exec}\n"),
        )
        .unwrap();
    };
    let dirs = OsString::from(dir.path());
    let chosen = |wanted: Option<&str>| {
        choose(wanted, Some(&dirs)).map(|(session, note)| (session.cmd[0].clone(), note.is_some()))
    };
    assert!(chosen(None).is_err() && chosen(Some("sway")).is_err());
    put("aaa-broken", "bad %U");
    assert!(chosen(None).is_err(), "nothing usable");
    put("sway", "sway");
    assert_eq!(chosen(None).unwrap(), ("sway".into(), false));
    put("scoot", "scoot-session");
    assert_eq!(chosen(None).unwrap(), ("scoot-session".into(), false));
    assert_eq!(chosen(Some("sway")).unwrap(), ("sway".into(), false));
    for bad in ["gone", "aaa-broken", "../x"] {
        assert_eq!(chosen(Some(bad)).unwrap(), ("scoot-session".into(), true));
    }
}
