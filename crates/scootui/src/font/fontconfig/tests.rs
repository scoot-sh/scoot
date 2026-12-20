use std::path::{Path, PathBuf};

use super::{
    CONFIG_DIR, Element, Env, MAX_DEPTH, MAX_DIRS, MAX_FILES, Prefix, config_path, dirs_from,
    elements, main_file,
};
use std::os::fd::OwnedFd;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let dir =
            std::env::temp_dir().join(format!("scootui-fc-{}-{nanos}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }

    /// A configuration file at `rel`, `@` in `body` standing for the
    /// scratch directory, parents made.
    fn conf(&self, rel: &str, body: &str) -> PathBuf {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let body = body.replace('@', self.0.to_str().unwrap());
        std::fs::write(
            &path,
            format!("<?xml version='1.0'?>\n<fontconfig>\n{body}\n</fontconfig>\n"),
        )
        .unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn no_env() -> Env {
    Env::default()
}

/// No user, and relative configuration names looked up in `path` only.
fn config_path_env(path: &[PathBuf]) -> Env {
    Env {
        config_path: path.to_vec(),
        ..Env::default()
    }
}

/// The shape NixOS gives `/etc/fonts`: nixpkgs' own `fonts.conf` (an
/// absolute include of `conf.d`, an xdg `<dir>` and DejaVu's package as a
/// `<dir>`), and `conf.d/00-nixos-cache.conf` with one `<dir>` per
/// `fonts.packages` entry beside `<cachedir>`s, which are not directories
/// of fonts.
#[test]
fn the_nixos_layout_gives_every_font_package() {
    let s = Scratch::new("nixos");
    let main = s.conf(
        "etc/fonts/fonts.conf",
        r#"<!-- Font directory list -->
<dir>/usr/share/fonts</dir>
<dir>/usr/local/share/fonts</dir>
<dir prefix="xdg">fonts</dir>
<!-- the following element will be removed in the future -->
<dir>~/.fonts</dir>
<include ignore_missing="yes">@/etc/fonts/conf.d</include>
<dir>@/store/dejavu-fonts-minimal-2.37</dir>
<cachedir>@/var/cache/fontconfig</cachedir>"#,
    );
    s.conf(
        "etc/fonts/conf.d/00-nixos-cache.conf",
        r#"<!-- Font directories -->
<dir>@/store/dejavu-fonts-2.37</dir>
<dir>@/store/inter-4.1</dir>
<!-- Pre-generated font caches -->
<cachedir>@/store/fc-cache</cachedir>"#,
    );
    s.conf(
        "etc/fonts/conf.d/10-hinting-slight.conf",
        r#"<match target="pattern"><edit name="hintstyle" mode="append"><const>hintslight</const></edit></match>"#,
    );
    let env = Env {
        home: Some("/home/user".into()),
        ..Env::default()
    };
    let s0 = |rel: &str| s.path(rel);
    assert_eq!(
        dirs_from(&main, &env),
        vec![
            PathBuf::from("/usr/share/fonts"),
            PathBuf::from("/usr/local/share/fonts"),
            PathBuf::from("/home/user/.local/share/fonts"),
            PathBuf::from("/home/user/.fonts"),
            s0("store/dejavu-fonts-2.37"),
            s0("store/inter-4.1"),
            s0("store/dejavu-fonts-minimal-2.37"),
        ]
    );
}

#[test]
fn what_cannot_be_resolved_or_read_is_skipped() {
    let s = Scratch::new("skip");
    // No home: the home-relative entries go; a cwd-relative dir goes.
    let main = s.conf(
        "fonts.conf",
        r#"<dir prefix="xdg">fonts</dir>
<dir>~/.fonts</dir>
<dir>relative/fonts</dir>
<dir prefix="relative">here</dir>
<dir></dir>
<dir/>
<include ignore_missing="yes">@/missing.conf</include>
<include ignore_missing="yes">conf.d</include>
<include>@/not-xml.conf</include>"#,
    );
    std::fs::write(s.path("not-xml.conf"), [0xff, 0xfe, b'<']).unwrap();
    s.conf("conf.d/50-a.conf", "<dir>/from/relative/include</dir>");
    s.conf("conf.d/README", "<dir>/not/a/conf/file</dir>");
    assert_eq!(
        dirs_from(&main, &config_path_env(std::slice::from_ref(&s.0))),
        vec![s.path("here"), PathBuf::from("/from/relative/include")]
    );
}

#[test]
fn comments_cdata_and_lookalike_tags_name_nothing() {
    let got = elements(
        r#"<!-- <dir>/in/a/comment</dir> -->
<![CDATA[<dir>/in/cdata</dir>]]>
<?pi <dir>/in/a/pi</dir> ?>
<cachedir>/a/cache</cachedir>
<remap-dir as-path="/x">/remapped</remap-dir>
<dirs>/plural</dirs>
<dir salt="a" prefix='xdg'> fonts </dir>
<include prefix="relative" ignore_missing="yes">x.conf</include>
<dir>/a&amp;b/&#x41;&#66;/&bogus;</dir>"#,
    );
    assert_eq!(
        got,
        vec![
            Element::Dir {
                prefix: Prefix::Xdg,
                path: "fonts".into()
            },
            Element::Include {
                prefix: Prefix::Relative,
                path: "x.conf".into()
            },
            Element::Dir {
                prefix: Prefix::Default,
                path: "/a&b/AB/&bogus;".into()
            },
        ]
    );
}

#[test]
fn unterminated_markup_ends_the_scan_without_a_panic() {
    for text in [
        "<dir>/no/end",
        "<dir",
        "<!-- open comment <dir>/x</dir>",
        "<dir prefix=\"xdg>/x</dir>",
        "<",
        "&",
        "<dir>&#xFFFFFFFF;</dir>",
        "<dir>é&é;</dir>",
    ] {
        let _ = elements(text);
    }
    assert!(elements("<dir>/no/end").is_empty());
}

#[test]
fn an_include_loop_reads_each_file_once() {
    let s = Scratch::new("loop");
    let main = s.conf(
        "fonts.conf",
        "<dir>/one</dir><include>@/fonts.conf</include><include>@/other.conf</include>",
    );
    s.conf(
        "other.conf",
        "<dir>/two</dir><include>@/fonts.conf</include>",
    );
    assert_eq!(
        dirs_from(&main, &no_env()),
        vec![PathBuf::from("/one"), PathBuf::from("/two")]
    );
}

#[test]
fn a_chain_of_includes_stops_at_the_depth_limit() {
    let s = Scratch::new("deep");
    let main = s.conf("c0.conf", "<dir>/d0</dir><include>@/c1.conf</include>");
    for n in 1..=MAX_DEPTH + 3 {
        s.conf(
            &format!("c{n}.conf"),
            &format!("<dir>/d{n}</dir><include>@/c{}.conf</include>", n + 1),
        );
    }
    let got = dirs_from(&main, &no_env());
    assert_eq!(got.len(), MAX_DEPTH + 1, "{got:?}");
    assert_eq!(got.last(), Some(&PathBuf::from(format!("/d{MAX_DEPTH}"))));
}

#[test]
fn the_file_and_directory_counts_are_bounded() {
    let s = Scratch::new("many");
    let many: String = (0..MAX_DIRS + 10)
        .map(|n| format!("<dir>/d{n}</dir>"))
        .collect();
    let main = s.conf("fonts.conf", &format!("{many}<include>@/conf.d</include>"));
    for n in 0..MAX_FILES + 10 {
        s.conf(&format!("conf.d/{n:04}.conf"), "<dir>/more</dir>");
    }
    let got = dirs_from(&main, &no_env());
    assert_eq!(got.len(), MAX_DIRS);
}

#[test]
fn a_fifo_or_a_huge_file_is_not_read() {
    let s = Scratch::new("fifo");
    let fifo = s.path("fifo.conf");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o644),
        0,
    )
    .unwrap();
    let huge = s.path("huge.conf");
    let file = std::fs::File::create(&huge).unwrap();
    file.set_len(super::MAX_BYTES + 1).unwrap();
    let main = s.conf(
        "fonts.conf",
        "<include>@/fifo.conf</include><include>@/huge.conf</include><dir>/after</dir>",
    );
    // Returns at once (a FIFO with no writer would block a plain open).
    assert_eq!(dirs_from(&main, &no_env()), vec![PathBuf::from("/after")]);
}

#[test]
fn xdg_prefixes_follow_the_xdg_variables_before_home() {
    let s = Scratch::new("xdg");
    s.conf(
        "config/fontconfig/fonts.conf",
        "<dir>/from/user/config</dir>",
    );
    let main = s.conf(
        "fonts.conf",
        r#"<dir prefix="xdg">fonts</dir><include prefix="xdg" ignore_missing="yes">fontconfig/fonts.conf</include>"#,
    );
    let env = Env {
        home: Some("/home/user".into()),
        xdg_config_home: Some(s.path("config")),
        xdg_data_home: Some("/data".into()),
        config_path: Vec::new(),
    };
    assert_eq!(
        dirs_from(&main, &env),
        vec![
            PathBuf::from("/data/fonts"),
            PathBuf::from("/from/user/config")
        ]
    );
}

#[test]
fn a_missing_main_file_names_nothing() {
    assert!(dirs_from(Path::new("/nonexistent/fonts.conf"), &no_env()).is_empty());
}

/// A FIFO that holds a configuration (a reader keeps its bytes, no writer
/// is left, so a read would get them and then its end) is still not read:
/// only a regular file is.
#[test]
fn a_fifo_holding_a_configuration_is_not_read() {
    use rustix::fs::{CWD, FileType, Mode, OFlags, mknodat, open};
    let s = Scratch::new("fifo-data");
    let fifo = s.path("held.conf");
    mknodat(CWD, &fifo, FileType::Fifo, Mode::from_raw_mode(0o644), 0).unwrap();
    let _reader: OwnedFd = open(&fifo, OFlags::RDONLY | OFlags::NONBLOCK, Mode::empty()).unwrap();
    {
        let writer: OwnedFd =
            open(&fifo, OFlags::WRONLY | OFlags::NONBLOCK, Mode::empty()).unwrap();
        rustix::io::write(
            &writer,
            b"<fontconfig><dir>/from/the/fifo</dir></fontconfig>",
        )
        .unwrap();
    }
    let main = s.conf(
        "fonts.conf",
        "<include>@/held.conf</include><dir>/after</dir>",
    );
    assert_eq!(dirs_from(&main, &no_env()), vec![PathBuf::from("/after")]);
}

/// A relative `<include>` is looked up on the configuration path, as
/// fontconfig does: the first folder that has the name wins, wherever the
/// element is. Not beside the including file, and not in the main file's
/// folder unless the path has it.
#[test]
fn a_relative_include_is_the_first_on_the_configuration_path() {
    let s = Scratch::new("rel-path");
    let main = s.conf(
        "main/fonts.conf",
        "<include>@/main/conf.d/50-a.conf</include><include>y.conf</include><include ignore_missing=\"yes\">z.conf</include>",
    );
    s.conf("main/conf.d/50-a.conf", "<include>x.conf</include>");
    // Beside the including file and beside the main one: neither is on
    // the path.
    s.conf("main/conf.d/x.conf", "<dir>/including/folder</dir>");
    s.conf("main/x.conf", "<dir>/main/folder</dir>");
    s.conf("main/y.conf", "<dir>/main/folder/y</dir>");
    // On the path: x in the second and third folders, y in the third.
    s.conf("two/x.conf", "<dir>/two/x</dir>");
    s.conf("three/x.conf", "<dir>/three/x</dir>");
    s.conf("three/y.conf", "<dir>/three/y</dir>");
    let path = [s.path("one"), s.path("two"), s.path("three")];
    assert_eq!(
        dirs_from(&main, &config_path_env(&path)),
        vec![PathBuf::from("/two/x"), PathBuf::from("/three/y")]
    );
    // An empty path finds nothing relative.
    assert!(dirs_from(&main, &no_env()).is_empty());
}

/// `prefix="relative"` on an `<include>` changes nothing: fontconfig
/// honours only `xdg` there, so the name is looked up on the
/// configuration path, not beside the including file. On a `<dir>` it is
/// the including file's folder.
#[test]
fn a_relative_prefix_on_an_include_is_ignored() {
    let s = Scratch::new("rel-prefix");
    let main = s.conf(
        "main/fonts.conf",
        r#"<include prefix="relative">rel.conf</include><dir prefix="relative">beside-dir</dir>"#,
    );
    s.conf("main/rel.conf", "<dir>/beside/include</dir>");
    s.conf("path/rel.conf", "<dir>/on/path</dir>");
    assert_eq!(
        dirs_from(&main, &config_path_env(&[s.path("path")])),
        vec![PathBuf::from("/on/path"), s.path("main/beside-dir")]
    );
}

/// A name the first folder has but cannot be read is taken from the next
/// folder, as fontconfig's `access(R_OK)` check does.
#[test]
fn an_unreadable_file_on_the_path_is_passed_over() {
    use std::os::unix::fs::PermissionsExt as _;
    let s = Scratch::new("unreadable");
    let main = s.conf("fonts.conf", "<include>other.conf</include>");
    let locked = s.conf("a/other.conf", "<dir>/from/a</dir>");
    s.conf("b/other.conf", "<dir>/from/b</dir>");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    // As root, permission bits do not bind: nothing to test then.
    if std::fs::File::open(&locked).is_ok() {
        eprintln!("skipped: an unreadable file can be read here (root?)");
        return;
    }
    let got = dirs_from(&main, &config_path_env(&[s.path("a"), s.path("b")]));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(got, vec![PathBuf::from("/from/b")]);
}

/// An included folder gives only what fontconfig reads from one: names
/// that start with a digit and end in `.conf`, in name order.
#[test]
fn an_included_folder_reads_only_numbered_conf_files() {
    let s = Scratch::new("numbered");
    let main = s.conf("fonts.conf", "<include>@/conf.d</include>");
    for (name, read) in [
        ("50-a.conf", true),
        ("9.conf", true),
        ("10-b.conf", true),
        ("a.conf", false),
        ("-1.conf", false),
        (".conf", false),
        ("README", false),
        ("51-c.conf.bak", false),
        ("52-d.CONF", false),
    ] {
        let dir = if read {
            format!("/read/{name}")
        } else {
            format!("/skipped/{name}")
        };
        s.conf(&format!("conf.d/{name}"), &format!("<dir>{dir}</dir>"));
    }
    assert_eq!(
        dirs_from(&main, &no_env()),
        vec![
            PathBuf::from("/read/10-b.conf"),
            PathBuf::from("/read/50-a.conf"),
            PathBuf::from("/read/9.conf"),
        ]
    );
}

/// `$FONTCONFIG_PATH`'s folders as fontconfig splits them, then its own
/// configuration directory, always last.
#[test]
fn the_configuration_path_is_fontconfig_path_then_etc_fonts() {
    let os = |s: &'static str| Some(std::ffi::OsStr::new(s));
    let etc = PathBuf::from(CONFIG_DIR);
    let p = PathBuf::from;
    for (value, want) in [
        (None, vec![etc.clone()]),
        (os(""), vec![etc.clone()]),
        (os("/a"), vec![p("/a"), etc.clone()]),
        (os("/a:/b"), vec![p("/a"), p("/b"), etc.clone()]),
        (os("/a:"), vec![p("/a"), etc.clone()]),
        (os("/a::"), vec![p("/a"), p("/"), etc.clone()]),
        (os(":/a"), vec![p("/"), p("/a"), etc.clone()]),
        (os("relative:/a"), vec![p("/a"), etc.clone()]),
    ] {
        assert_eq!(config_path(value), want, "{value:?}");
    }
    assert_eq!(CONFIG_DIR, "/etc/fonts");
}

/// The main file: an absolute name is itself, `~` the home's, anything
/// else the first match on the configuration path.
#[test]
fn the_main_file_is_found_like_any_configuration_name() {
    let s = Scratch::new("main");
    s.conf("b/fonts.conf", "");
    s.conf("c/fonts.conf", "");
    let env = Env {
        home: Some("/home/user".into()),
        config_path: vec![s.path("a"), s.path("b"), s.path("c")],
        ..Env::default()
    };
    let file = |name: &str| main_file(Path::new(name), &env);
    assert_eq!(file("fonts.conf"), Some(s.path("b/fonts.conf")));
    assert_eq!(file("missing.conf"), None);
    assert_eq!(
        file("/abs/fonts.conf"),
        Some(PathBuf::from("/abs/fonts.conf"))
    );
    assert_eq!(
        file("~/x/fonts.conf"),
        Some(PathBuf::from("/home/user/x/fonts.conf"))
    );
    assert_eq!(main_file(Path::new("~/x.conf"), &no_env()), None);
}

/// What the child runs of [`the_system_search_follows_fontconfig_path`]
/// are told: which case, and the scratch folder.
const PATH_CHILD: &str = "SCOOTUI_FONTCONFIG_PATH_TEST";

/// The search the apps run (`dirs`) takes the main file and relative
/// includes from `$FONTCONFIG_PATH` before `/etc/fonts`, and a relative
/// `$FONTCONFIG_FILE` from the same path. In a child process, so that no
/// other test sees the environment.
#[test]
fn the_system_search_follows_fontconfig_path() {
    if let Some(case) = std::env::var_os(PATH_CHILD) {
        let case = case.to_str().expect("UTF-8");
        let (case, root) = case.split_once('=').expect("case=root");
        let want = match case {
            "default" => vec![
                PathBuf::from(format!("{root}/b/fonts.conf")),
                PathBuf::from(format!("{root}/a/conf.d")),
            ],
            _ => vec![PathBuf::from(format!("{root}/a/other.conf"))],
        };
        assert_eq!(super::dirs(), want);
        return;
    }
    let s = Scratch::new("fc-path");
    // Each `<dir>` names the file it is in, to show which was read.
    s.conf(
        "b/fonts.conf",
        "<dir>@/b/fonts.conf</dir><include>conf.d</include>",
    );
    s.conf("a/conf.d/50-x.conf", "<dir>@/a/conf.d</dir>");
    s.conf("b/conf.d/50-x.conf", "<dir>@/b/conf.d</dir>");
    s.conf("a/other.conf", "<dir>@/a/other.conf</dir>");
    let name = concat!(
        module_path!(),
        "::the_system_search_follows_fontconfig_path"
    );
    let name = name.split_once("::").map_or(name, |(_, rest)| rest);
    let path = format!("{}:{}", s.path("a").display(), s.path("b").display());
    for (case, file) in [("default", None), ("relative-file", Some("other.conf"))] {
        let mut child =
            std::process::Command::new(std::env::current_exe().expect("this test binary"));
        child
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(PATH_CHILD, format!("{case}={}", s.0.display()))
            .env("FONTCONFIG_PATH", &path)
            .env_remove("FONTCONFIG_FILE");
        if let Some(file) = file {
            child.env("FONTCONFIG_FILE", file);
        }
        let out = child.output().expect("runs the child");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && stdout.contains("1 passed"),
            "{case}: the child failed:\n{stdout}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// The check before a configuration file is opened: a FIFO is never
/// opened, not even `O_NONBLOCK`, since an open alone can do something (it
/// lets a writer blocked in its own open go on). inotify sees every open
/// of the FIFO.
#[test]
fn a_fifo_is_never_opened() {
    use rustix::fs::inotify::{CreateFlags, WatchFlags, add_watch, init};
    use rustix::fs::{CWD, FileType, Mode, OFlags, mknodat, open};
    let s = Scratch::new("fifo-open");
    let fifo = s.path("fifo.conf");
    mknodat(CWD, &fifo, FileType::Fifo, Mode::from_raw_mode(0o644), 0).unwrap();
    let main = s.conf(
        "fonts.conf",
        "<include>@/fifo.conf</include><dir>/after</dir>",
    );
    let inotify = init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).unwrap();
    add_watch(&inotify, &fifo, WatchFlags::OPEN).unwrap();
    let opened = || {
        let mut buf = [0u8; 256];
        match rustix::io::read(&inotify, &mut buf) {
            Ok(n) => n > 0,
            Err(rustix::io::Errno::AGAIN) => false,
            Err(error) => panic!("inotify: {error}"),
        }
    };
    assert_eq!(dirs_from(&main, &no_env()), vec![PathBuf::from("/after")]);
    assert!(!opened(), "the scan opened the FIFO");
    // The probe sees an open: a non-blocking one, as the scan's would be.
    let _reader: OwnedFd = open(&fifo, OFlags::RDONLY | OFlags::NONBLOCK, Mode::empty()).unwrap();
    assert!(opened(), "inotify did not see an open");
}

/// A file named many times is read once, so repeats do not use up the
/// file budget the files after them need.
#[test]
fn a_file_included_many_times_is_read_once() {
    let s = Scratch::new("repeat");
    s.conf("x.conf", "<dir>/x</dir>");
    s.conf("y.conf", "<dir>/y</dir>");
    let repeats = "<include>@/x.conf</include>".repeat(MAX_FILES + 5);
    let main = s.conf(
        "fonts.conf",
        &format!("{repeats}<include>@/y.conf</include>"),
    );
    assert_eq!(
        dirs_from(&main, &no_env()),
        vec![PathBuf::from("/x"), PathBuf::from("/y")]
    );
}

/// Past [`MAX_FILES`] files in one directory, the first ones by name are
/// read, whatever order the directory lists them in.
#[test]
fn a_crowded_directory_reads_its_first_files_by_name() {
    let s = Scratch::new("crowded");
    let main = s.conf("fonts.conf", "<include>@/conf.d</include>");
    // Two of the last names created first and two last, the rest between:
    // a listing in creation order or its reverse then starts with names
    // past the budget, which a cut before sorting would keep.
    let total = MAX_FILES + 40;
    let order = [total - 1, total - 2]
        .into_iter()
        .chain(0..total - 4)
        .chain([total - 4, total - 3]);
    for n in order {
        s.conf(
            &format!("conf.d/{n:04}.conf"),
            &format!("<dir>/d{n:04}</dir>"),
        );
    }
    let got = dirs_from(&main, &no_env());
    assert_eq!(got.first(), Some(&PathBuf::from("/d0000")));
    assert!(got.len() < MAX_FILES);
    assert!(
        got.iter()
            .all(|dir| dir < &PathBuf::from(format!("/d{MAX_FILES:04}"))),
        "{got:?}"
    );
}
