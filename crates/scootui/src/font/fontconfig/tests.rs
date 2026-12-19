use std::path::{Path, PathBuf};

use super::{Element, Env, MAX_DEPTH, MAX_DIRS, MAX_FILES, Prefix, dirs_from, elements};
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
        xdg_config_home: None,
        xdg_data_home: None,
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
        dirs_from(&main, &no_env()),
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

/// A relative `<include>` is fontconfig's configuration directory's (the
/// main file's folder), wherever the element is: fontconfig looks a
/// relative name up on its config path, not beside the including file.
#[test]
fn a_relative_include_in_an_included_file_is_the_main_folders() {
    let s = Scratch::new("rel-nested");
    let main = s.conf("fonts.conf", "<include>@/conf.d/50-a.conf</include>");
    s.conf("conf.d/50-a.conf", "<include>b.conf</include>");
    s.conf("b.conf", "<dir>/main/folder</dir>");
    s.conf("conf.d/b.conf", "<dir>/including/folder</dir>");
    assert_eq!(
        dirs_from(&main, &no_env()),
        vec![PathBuf::from("/main/folder")]
    );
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
