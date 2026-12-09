//! The shared lookup's own cases; the order and bounds the launcher relies
//! on are in `scootlaunch`'s icon tests.

use super::*;
use std::fs;

fn put(path: &Path, bytes: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, bytes).expect("write");
}

const INDEX: &str = "[Icon Theme]\nName=hicolor\nDirectories=48x48/apps\n\n\
                     [48x48/apps]\nSize=48\nType=Fixed\n";

#[test]
fn a_base_with_no_index_theme_of_its_own_is_searched() {
    let tmp = tempfile::tempdir().expect("tmp");
    let (user, system) = (tmp.path().join("user"), tmp.path().join("system"));
    put(&system.join("hicolor/index.theme"), INDEX);
    // What an installer drops under `~/.local/share/icons`: no index.
    let icon = user.join("hicolor/48x48/apps/web-app.png");
    put(&icon, "png");
    let found = find_file("hicolor", "web-app", 48, &[user, system], Formats::Png);
    assert_eq!(found, Some(icon));
}

/// The real `hicolor` lists 649 directories, `128x128/apps` among the last
/// of them, and a large theme's `index.theme` passes 64 KiB.
#[test]
fn a_theme_with_hundreds_of_directories_is_read_to_its_end() {
    let tmp = tempfile::tempdir().expect("tmp");
    let base = tmp.path().join("icons");
    let mut dirs: Vec<String> = (0..700).map(|n| format!("16x16/context{n}")).collect();
    dirs.push("128x128/apps".to_owned());
    let mut index = format!("[Icon Theme]\nDirectories={}\n", dirs.join(","));
    for dir in &dirs {
        let size = if dir.starts_with("128") { 128 } else { 16 };
        index.push_str(&format!(
            "\n[{dir}]\nSize={size}\nContext=Applications\nType=Threshold\n# {}\n",
            "pad ".repeat(20)
        ));
    }
    assert!(index.len() > 64 * 1024);
    put(&base.join("hicolor/index.theme"), &index);
    let icon = base.join("hicolor/128x128/apps/big-only.png");
    put(&icon, "png");
    let found = find_file("hicolor", "big-only", 36, &[base], Formats::Png);
    assert_eq!(found, Some(icon));
}

#[test]
fn a_read_of_the_themes_is_reused_until_it_goes_stale() {
    let tmp = tempfile::tempdir().expect("tmp");
    let base = tmp.path().join("icons");
    put(&base.join("hicolor/index.theme"), INDEX);
    let bases = [base.clone()];
    let mut lookup = Lookup::default();
    let start = Instant::now();
    let mut find =
        |at: Duration| lookup.find_at(start + at, "hicolor", "late", 48, &bases, Formats::Png);
    assert_eq!(find(Duration::ZERO), None);
    // Installed after the read: found once the read is stale.
    let icon = base.join("hicolor/48x48/apps/late.png");
    put(&icon, "png");
    assert_eq!(find(Duration::from_secs(1)), None);
    assert_eq!(find(FRESH), Some(icon));
}

#[test]
fn a_hit_never_reads_the_themes_again() {
    let tmp = tempfile::tempdir().expect("tmp");
    let base = tmp.path().join("icons");
    put(&base.join("hicolor/index.theme"), INDEX);
    put(&base.join("hicolor/48x48/apps/here.png"), "png");
    let bases = [base];
    let mut lookup = Lookup::default();
    let start = Instant::now();
    for at in [Duration::ZERO, FRESH * 10] {
        let found = lookup.find_at(start + at, "hicolor", "here", 48, &bases, Formats::Png);
        assert!(found.is_some());
    }
    assert_eq!(lookup.read.as_ref().map(|read| read.at), Some(start));
}

#[test]
fn png_only_never_answers_an_svg() {
    let tmp = tempfile::tempdir().expect("tmp");
    let base = tmp.path().join("icons");
    put(&base.join("hicolor/index.theme"), INDEX);
    put(&base.join("hicolor/48x48/apps/vector.svg"), "<svg/>");
    let bases = [base];
    assert_eq!(
        find_file("hicolor", "vector", 48, &bases, Formats::Png),
        None
    );
    assert!(find_file("hicolor", "vector", 48, &bases, Formats::PngAndSvg).is_some());
}

fn entry(dir: &Path, file: &str, icon: &str) {
    put(
        &dir.join("applications").join(file),
        &format!("[Desktop Entry]\nType=Application\nName=A\n{icon}\n"),
    );
}

#[test]
fn an_entrys_icon_comes_from_the_first_data_dir_that_has_it() {
    let tmp = tempfile::tempdir().expect("tmp");
    let (user, system) = (tmp.path().join("user"), tmp.path().join("system"));
    entry(&system, "org.example.Mail.desktop", "Icon=system-mail");
    let dirs = [user.clone(), system.clone()];
    assert_eq!(
        entry_icon("org.example.Mail", &dirs).as_deref(),
        Some("system-mail")
    );
    entry(&user, "org.example.Mail.desktop", "Icon=user-mail");
    assert_eq!(
        entry_icon("org.example.Mail", &dirs).as_deref(),
        Some("user-mail")
    );
    // A user's file shadows the system's even when it names no icon.
    entry(&user, "org.example.Mail.desktop", "");
    assert_eq!(entry_icon("org.example.Mail", &dirs), None);
}

#[test]
fn a_hint_with_the_suffix_and_an_id_ending_in_it_both_resolve() {
    let tmp = tempfile::tempdir().expect("tmp");
    let dir = tmp.path().to_path_buf();
    entry(&dir, "chat.desktop", "Icon=chat-icon");
    entry(&dir, "org.example.desktop.desktop", "Icon=desktop-app");
    let dirs = [dir];
    assert_eq!(
        entry_icon("chat.desktop", &dirs).as_deref(),
        Some("chat-icon")
    );
    assert_eq!(
        entry_icon("org.example.desktop", &dirs).as_deref(),
        Some("desktop-app")
    );
}

#[test]
fn a_hostile_id_or_file_answers_nothing() {
    let tmp = tempfile::tempdir().expect("tmp");
    let dir = tmp.path().join("data");
    // Reachable only by traversal out of `applications/`.
    put(
        &tmp.path().join("evil.desktop"),
        "[Desktop Entry]\nIcon=evil\n",
    );
    fs::create_dir_all(dir.join("applications")).expect("mkdir");
    let dirs = [dir.clone()];
    for id in ["../../evil", "/etc/passwd", "", ".hidden", &"a".repeat(200)] {
        assert_eq!(entry_icon(id, &dirs), None, "{id}");
    }
    // A FIFO must not block, an oversized file is not read.
    let fifo = dir.join("applications/pipe.desktop");
    rustix::fs::mkfifoat(rustix::fs::CWD, &fifo, rustix::fs::Mode::RWXU).expect("mkfifo");
    assert_eq!(entry_icon("pipe", &dirs), None);
    entry(
        &dir,
        "big.desktop",
        &format!("Icon=big\n{}", "# pad\n".repeat(20_000)),
    );
    assert_eq!(entry_icon("big", &dirs), None);
}

#[test]
fn a_read_of_the_themes_moves_to_another_thread_and_answers_there() {
    let tmp = tempfile::tempdir().expect("tmp");
    let base = tmp.path().join("icons");
    put(&base.join("hicolor/index.theme"), INDEX);
    let icon = base.join("hicolor/48x48/apps/moved.png");
    put(&icon, "png");
    let bases = vec![base];
    let themes = std::thread::spawn({
        let bases = bases.clone();
        move || Themes::read("hicolor", &bases)
    })
    .join()
    .expect("read");
    assert_eq!(themes.configured(), "hicolor");
    assert_eq!(themes.search("moved", 48, Formats::Png), Some(icon));
    assert_eq!(themes.search("absent", 48, Formats::Png), None);
    // What is no plain name is no theme lookup.
    assert_eq!(themes.search("../moved", 48, Formats::Png), None);
    assert_eq!(themes.search("", 48, Formats::Png), None);
}

#[test]
fn a_direct_path_reads_no_theme_and_refuses_what_a_lookup_would() {
    let tmp = tempfile::tempdir().expect("tmp");
    let file = tmp.path().join("logo.png");
    put(&file, "png");
    let path = file.to_str().expect("utf-8");
    assert_eq!(direct(path, Formats::Png), Some(file.clone()));
    assert_eq!(direct(&format!("{path}/../logo.png"), Formats::Png), None);
    assert_eq!(direct("relative/logo.png", Formats::Png), None);
    assert_eq!(direct(&format!("{path}.png"), Formats::Png), None);
}
