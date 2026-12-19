use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use scoot_xdg::locale::parse_locale;

use super::{Env, Listing, MAX_FILES, MAX_SESSIONS, list, searched_text};

/// Data directories under one scratch directory, searched in this order.
struct Dirs {
    root: tempfile::TempDir,
    names: Vec<&'static str>,
}

impl Dirs {
    fn new(names: &[&'static str]) -> Self {
        let root = tempfile::tempdir().unwrap();
        for name in names {
            std::fs::create_dir_all(root.path().join(name).join("wayland-sessions")).unwrap();
        }
        Self {
            root,
            names: names.to_vec(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn write(&self, dir: &str, file: &str, text: impl AsRef<[u8]>) {
        std::fs::write(self.path(dir).join("wayland-sessions").join(file), text).unwrap();
    }

    fn env(&self) -> Env {
        let joined = std::env::join_paths(self.names.iter().map(|name| self.path(name))).unwrap();
        Env {
            data_dirs: Some(joined),
            locale: None,
            path: Vec::new(),
        }
    }
}

fn entry(name: &str, exec: &str) -> String {
    format!("[Desktop Entry]\nName={name}\nExec={exec}\nType=Application\n")
}

fn ids(listing: &Listing) -> Vec<&str> {
    listing.sessions.iter().map(|s| s.id.as_str()).collect()
}

#[test]
fn every_session_in_every_data_dir_is_offered_in_search_order() {
    let dirs = Dirs::new(&["first", "second"]);
    dirs.write("second", "alpha.desktop", entry("Alpha", "alpha-session"));
    dirs.write("first", "zeta.desktop", entry("Zeta", "zeta-session"));
    dirs.write("first", "beta.desktop", entry("Beta", "beta-session"));
    let listing = list(&dirs.env());
    assert_eq!(ids(&listing), ["beta", "zeta", "alpha"]);
    assert_eq!(listing.sessions[0].name, "Beta");
    assert_eq!(listing.sessions[0].cmd, ["beta-session"]);
    assert_eq!(
        listing.searched,
        [
            dirs.path("first").join("wayland-sessions"),
            dirs.path("second").join("wayland-sessions")
        ]
    );
    assert!(listing.notes.is_empty(), "{:?}", listing.notes);
}

#[test]
fn the_first_data_dir_holding_an_id_wins() {
    let dirs = Dirs::new(&["mine", "system"]);
    dirs.write("mine", "sway.desktop", entry("My Sway", "my-sway"));
    dirs.write("system", "sway.desktop", entry("Sway", "sway"));
    let listing = list(&dirs.env());
    assert_eq!(ids(&listing), ["sway"]);
    assert_eq!(listing.sessions[0].cmd, ["my-sway"]);
}

#[test]
fn a_data_dir_named_twice_is_searched_once() {
    let dirs = Dirs::new(&["one", "one"]);
    dirs.write("one", "scoot.desktop", entry("scoot", "scoot-session"));
    let listing = list(&dirs.env());
    assert_eq!(ids(&listing), ["scoot"]);
    assert_eq!(listing.searched.len(), 1);
}

#[test]
fn hidden_no_display_and_a_missing_try_exec_hide_a_session_and_its_id() {
    let dirs = Dirs::new(&["mine", "system"]);
    let with = |key: &str| format!("{}{key}\n", entry("X", "x"));
    dirs.write("mine", "hidden.desktop", with("Hidden=true"));
    dirs.write("mine", "nodisplay.desktop", with("NoDisplay=true"));
    dirs.write(
        "mine",
        "tryexec.desktop",
        with("TryExec=no-such-program-here"),
    );
    dirs.write(
        "mine",
        "shown.desktop",
        with("Hidden=false\nNoDisplay=false"),
    );
    dirs.write("mine", "notbool.desktop", with("Hidden=yes"));
    // The same ids lower down stay hidden: the first file is the session.
    for id in ["hidden", "nodisplay", "tryexec"] {
        dirs.write("system", &format!("{id}.desktop"), entry("Y", "y"));
    }
    let listing = list(&dirs.env());
    assert_eq!(ids(&listing), ["notbool", "shown"]);
}

#[test]
fn try_exec_looks_on_the_path() {
    let dirs = Dirs::new(&["share"]);
    let bin = dirs.root.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let program = bin.join("sway");
    // repo-rules: not-run (TryExec only checks that it could be run)
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    dirs.write(
        "share",
        "sway.desktop",
        format!("{}TryExec=sway\n", entry("Sway", "sway")),
    );
    let mut env = dirs.env();
    assert!(list(&env).sessions.is_empty(), "not on an empty PATH");
    env.path = vec![bin];
    assert_eq!(ids(&list(&env)), ["sway"]);
}

#[test]
fn the_name_is_localized_cleaned_and_else_the_id() {
    let dirs = Dirs::new(&["share"]);
    dirs.write(
        "share",
        "plasma.desktop",
        "[Desktop Entry]\nName=Plasma\nName[de]=Plasma (Deutsch)\nExec=startplasma\n",
    );
    dirs.write("share", "bare.desktop", "[Desktop Entry]\nExec=bare\n");
    dirs.write(
        "share",
        "odd.desktop",
        "[Desktop Entry]\nName=A\\tB\u{7}C\nExec=odd\n",
    );
    let mut env = dirs.env();
    env.locale = parse_locale("de_DE.UTF-8");
    let listing = list(&env);
    let name = |id: &str| listing.get(id).unwrap().name.clone();
    assert_eq!(name("plasma"), "Plasma (Deutsch)");
    assert_eq!(name("bare"), "bare");
    assert_eq!(name("odd"), "ABC");
    env.locale = None;
    assert_eq!(list(&env).get("plasma").unwrap().name, "Plasma");
}

#[test]
fn desktop_names_set_the_session_variables() {
    let dirs = Dirs::new(&["share"]);
    dirs.write(
        "share",
        "gnome.desktop",
        "[Desktop Entry]\nName=GNOME\nExec=gnome-session\nDesktopNames=GNOME;ubuntu;\n",
    );
    let listing = list(&dirs.env());
    assert_eq!(
        listing.sessions[0].env,
        [
            "XDG_SESSION_TYPE=wayland",
            "XDG_SESSION_DESKTOP=GNOME",
            "XDG_CURRENT_DESKTOP=GNOME:ubuntu"
        ]
    );
}

#[test]
fn a_file_that_cannot_be_used_is_a_note_and_hides_its_id() {
    let dirs = Dirs::new(&["mine", "system"]);
    dirs.write("mine", "binary.desktop", b"[Desktop Entry]\nExec=\xff\n");
    dirs.write("mine", "nogroup.desktop", "Exec=x\n");
    dirs.write("mine", "noexec.desktop", "[Desktop Entry]\nName=No\n");
    dirs.write("mine", "field.desktop", entry("F", "run %f"));
    dirs.write("mine", "big.desktop", vec![b'#'; 64 * 1024 + 1]);
    dirs.write("mine", "long.desktop", entry("L", &"x".repeat(1100)));
    for id in ["binary", "nogroup", "noexec", "field", "big", "long"] {
        dirs.write("system", &format!("{id}.desktop"), entry("Fine", "fine"));
    }
    let listing = list(&dirs.env());
    assert!(listing.sessions.is_empty(), "{:?}", ids(&listing));
    assert_eq!(listing.notes.len(), 6, "{:?}", listing.notes);
}

#[test]
fn names_that_are_no_session_id_are_ignored() {
    let dirs = Dirs::new(&["share"]);
    dirs.write("share", "readme.txt", "hello");
    dirs.write("share", ".hidden.desktop", entry("H", "h"));
    dirs.write("share", "with space.desktop", entry("S", "s"));
    dirs.write("share", "ok.desktop", entry("Ok", "ok"));
    std::fs::create_dir_all(dirs.path("share").join("wayland-sessions/dir.desktop")).unwrap();
    let listing = list(&dirs.env());
    assert_eq!(ids(&listing), ["ok"]);
    // The directory named like a session is a note, not a block.
    assert_eq!(listing.notes.len(), 1, "{:?}", listing.notes);
}

#[test]
fn a_fifo_named_like_a_session_never_blocks() {
    let dirs = Dirs::new(&["share"]);
    rustix::fs::mknodat(
        rustix::fs::CWD,
        dirs.path("share").join("wayland-sessions/fifo.desktop"),
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    dirs.write("share", "ok.desktop", entry("Ok", "ok"));
    let listing = list(&dirs.env());
    assert_eq!(ids(&listing), ["ok"]);
    assert!(listing.notes[0].contains("not a regular file"));
}

#[test]
fn at_most_the_bound_is_offered() {
    let dirs = Dirs::new(&["share"]);
    for n in 0..MAX_SESSIONS + 5 {
        dirs.write("share", &format!("s{n:03}.desktop"), entry("S", "s"));
    }
    let listing = list(&dirs.env());
    assert_eq!(listing.sessions.len(), MAX_SESSIONS);
    assert!(listing.notes.iter().any(|note| note.contains("more than")));
}

#[test]
fn past_the_file_bound_the_first_names_are_kept_whatever_the_listing_order() {
    let dirs = Dirs::new(&["share"]);
    // Written last to first, so a listing in creation order or its reverse
    // both differ from the order by name.
    for n in (0..MAX_FILES + 100).rev() {
        dirs.write("share", &format!("s{n:05}.desktop"), entry("S", "s"));
    }
    let listing = list(&dirs.env());
    let expected: Vec<String> = (0..MAX_SESSIONS).map(|n| format!("s{n:05}")).collect();
    assert_eq!(ids(&listing), expected);
    assert!(
        listing
            .notes
            .iter()
            .any(|note| note.contains("first by name")),
        "{:?}",
        listing.notes
    );
}

#[test]
fn no_sessions_names_every_directory_searched() {
    let dirs = Dirs::new(&["a", "b"]);
    let mut env = dirs.env();
    // A directory with no wayland-sessions at all is searched too.
    let mut joined: Vec<PathBuf> = std::env::split_paths(env.data_dirs.as_ref().unwrap()).collect();
    joined.push(dirs.root.path().join("absent"));
    env.data_dirs = Some(std::env::join_paths(joined).unwrap());
    let listing = list(&env);
    assert!(listing.sessions.is_empty());
    assert_eq!(listing.searched.len(), 3);
    assert!(listing.notes.is_empty());
}

#[test]
fn the_default_data_dirs_apply_with_none_named() {
    let listing = list(&Env {
        data_dirs: Some("relative:".into()),
        ..Env::default()
    });
    assert_eq!(
        listing.searched,
        [
            Path::new("/usr/local/share/wayland-sessions"),
            Path::new("/usr/share/wayland-sessions")
        ]
    );
}

#[test]
fn the_searched_directories_read_as_a_list() {
    let p = |s: &str| PathBuf::from(s);
    assert_eq!(searched_text(&[]), "");
    assert_eq!(searched_text(&[p("/a")]), "/a");
    assert_eq!(searched_text(&[p("/a"), p("/b")]), "/a and /b");
    assert_eq!(searched_text(&[p("/a"), p("/b"), p("/c")]), "/a, /b and /c");
}

#[test]
fn the_shipped_scoot_entries_are_offered() {
    for file in [
        "../../packaging/arch/scoot/scoot.desktop",
        "../../packaging/deb/scoot.desktop",
        "../../packaging/rpm/scoot.desktop",
    ] {
        let dirs = Dirs::new(&["share"]);
        dirs.write("share", "scoot.desktop", std::fs::read(file).unwrap());
        let listing = list(&dirs.env());
        assert_eq!(ids(&listing), ["scoot"], "{file}: {:?}", listing.notes);
    }
}
