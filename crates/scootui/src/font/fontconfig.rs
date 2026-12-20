//! The font directories fontconfig's own configuration names, read without
//! fontconfig: the `<dir>` elements of `fonts.conf` (or `$FONTCONFIG_FILE`)
//! and of every file its `<include>` elements reach. A relative name, the
//! main file's or an `<include>`'s, is looked up as fontconfig does: in
//! each folder of `$FONTCONFIG_PATH`, then in [`CONFIG_DIR`], the first that
//! has it. An included folder gives the files fontconfig reads from one:
//! those named `[0-9]*.conf`, in name order.
//!
//! This is how a font installed the NixOS way is found. NixOS links
//! `fonts.packages` nowhere a fixed path or `$XDG_DATA_DIRS` reaches (only
//! `fonts.fontDir.enable` does, and it is off by default): it lists each
//! package as a `<dir>` in `/etc/fonts/conf.d/00-nixos-cache.conf`, and
//! nixpkgs' own `fonts.conf` names DejaVu's package the same way. Other
//! distributions name their usual directories here too, which the fixed
//! list in [`super::family::font_dirs`] already has.
//!
//! Only what finds directories is read: `<dir>` and `<include>`, with their
//! `prefix` and `ignore_missing` attributes, outside comments. Matching,
//! rules and caches are fontconfig's business and are not looked at. It is
//! a text scan, not an XML parser: a document fontconfig itself would refuse
//! may still give directories, which costs at most a longer walk.
//!
//! Bounded: at most [`MAX_FILES`] files of at most [`MAX_BYTES`] each,
//! [`MAX_DEPTH`] includes deep, [`MAX_DIRS`] directories. A file must be a
//! regular file before it is opened (`O_NONBLOCK`, and checked again once
//! open), so a FIFO or a device named in a configuration is never read and
//! cannot hang start-up. Read only when a font
//! must be looked for by name, at start or on a reload.

use std::io::Read as _;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use rustix::fs::{Access, FileType, Mode, OFlags, access, fstat, open};

#[cfg(test)]
mod tests;

/// The configuration fontconfig reads when `$FONTCONFIG_FILE` is not set,
/// looked up like any relative name ([`Env::config_path`]).
pub const MAIN: &str = "fonts.conf";
/// Where fontconfig looks a relative configuration name up after
/// `$FONTCONFIG_PATH`'s folders: its build's configuration directory,
/// `/etc/fonts` on every distribution and on NixOS.
pub const CONFIG_DIR: &str = "/etc/fonts";
/// The most configuration files read in one search (NixOS has about 60).
pub const MAX_FILES: usize = 256;
/// The largest configuration file read, in bytes; past it, the file is
/// skipped. fontconfig's own largest is about 30 KiB.
pub const MAX_BYTES: u64 = 256 * 1024;
/// The deepest `<include>` followed (fontconfig.conf → conf.d → a file is 2).
pub const MAX_DEPTH: usize = 8;
/// The most directories returned.
pub const MAX_DIRS: usize = 256;
/// The most entries of one included directory looked at.
pub const MAX_LISTED: usize = 4096;

/// What the configuration's paths are resolved against: the variables
/// fontconfig reads, taken once.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub home: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub xdg_data_home: Option<PathBuf>,
    /// The folders a relative configuration name (`fonts.conf`, an
    /// `<include>` with no `prefix`) is looked up in, in order: the first
    /// that has it wins. [`Env::current`]'s are `$FONTCONFIG_PATH`'s, then
    /// [`CONFIG_DIR`].
    pub config_path: Vec<PathBuf>,
}

impl Env {
    /// The process's own.
    pub fn current() -> Self {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        Self {
            home: var("HOME"),
            xdg_config_home: var("XDG_CONFIG_HOME"),
            xdg_data_home: var("XDG_DATA_HOME"),
            config_path: config_path(std::env::var_os("FONTCONFIG_PATH").as_deref()),
        }
    }

    /// The file a relative configuration name is: in the first folder of
    /// [`Env::config_path`] that has it readable. `None` when none has.
    fn find_config(&self, name: &Path) -> Option<PathBuf> {
        self.config_path
            .iter()
            .map(|dir| dir.join(name))
            // Readable, as fontconfig's `access(R_OK)` asks: a file it
            // cannot read is passed over for the next folder's.
            .find(|file| access(file, Access::READ_OK).is_ok())
    }

    fn config_home(&self) -> Option<PathBuf> {
        self.xdg_config_home
            .clone()
            .or_else(|| self.home.as_ref().map(|home| home.join(".config")))
    }

    fn data_home(&self) -> Option<PathBuf> {
        self.xdg_data_home
            .clone()
            .or_else(|| self.home.as_ref().map(|home| home.join(".local/share")))
    }
}

/// The folders fontconfig looks a relative configuration name up in, given
/// `$FONTCONFIG_PATH`'s value: each of its `:`-separated folders, then
/// [`CONFIG_DIR`]. As fontconfig splits it: an empty folder is `/`, but an
/// empty value or a trailing `:` adds none. A relative folder (the working
/// directory's) is left out.
pub fn config_path(value: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
    let mut path: Vec<PathBuf> = Vec::new();
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        let bytes = value.as_bytes();
        let bytes = bytes.strip_suffix(b":").unwrap_or(bytes);
        for folder in bytes.split(|&byte| byte == b':') {
            let folder = if folder.is_empty() {
                PathBuf::from("/")
            } else {
                PathBuf::from(std::ffi::OsStr::from_bytes(folder))
            };
            if folder.is_absolute() {
                path.push(folder);
            }
        }
    }
    path.push(PathBuf::from(CONFIG_DIR));
    path
}

/// The directories the system's fontconfig configuration names, in the
/// order it names them, each once.
pub fn dirs() -> Vec<PathBuf> {
    let env = Env::current();
    let name = std::env::var_os("FONTCONFIG_FILE")
        .filter(|file| !file.is_empty())
        .map_or_else(|| PathBuf::from(MAIN), PathBuf::from);
    main_file(&name, &env).map_or_else(Vec::new, |main| dirs_from(&main, &env))
}

/// The main configuration file `name` (`$FONTCONFIG_FILE`, else [`MAIN`])
/// is: itself when absolute, under the home for `~/`, else the first
/// match on the configuration path.
pub fn main_file(name: &Path, env: &Env) -> Option<PathBuf> {
    if let Some(mut rest) = name.as_os_str().as_bytes().strip_prefix(b"~") {
        while let Some(after) = rest.strip_prefix(b"/") {
            rest = after;
        }
        let rest = std::ffi::OsStr::from_bytes(rest);
        return env.home.as_ref().map(|home| home.join(rest));
    }
    if name.is_absolute() {
        return Some(name.to_owned());
    }
    env.find_config(name)
}

/// The directories the configuration `main` names, with `env` for the
/// paths that depend on the user's.
pub fn dirs_from(main: &Path, env: &Env) -> Vec<PathBuf> {
    let mut scan = Scan {
        env,
        files: 0,
        read: Vec::new(),
        dirs: Vec::new(),
    };
    scan.file(main, 0);
    scan.dirs
}

/// One search: its budget and what it found.
struct Scan<'a> {
    env: &'a Env,
    files: usize,
    /// The files read, so an include loop reads each once.
    read: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
}

impl Scan<'_> {
    /// Reads `path`, a file, or each file fontconfig reads in it, a
    /// directory ([`is_read_in_a_folder`]).
    fn include(&mut self, path: &Path, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        if path.is_dir() {
            let Ok(entries) = std::fs::read_dir(path) else {
                return;
            };
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .take(MAX_LISTED)
                .map(|entry| entry.path())
                .filter(|file| file.file_name().is_some_and(is_read_in_a_folder))
                .collect();
            // In name order, as fontconfig reads them, and the first
            // [`MAX_FILES`] of that order, not of the listing's.
            files.sort_unstable();
            files.truncate(MAX_FILES);
            for file in files {
                self.file(&file, depth);
            }
        } else {
            self.file(path, depth);
        }
    }

    fn file(&mut self, path: &Path, depth: usize) {
        if self.files >= MAX_FILES || self.read.iter().any(|seen| seen == path) {
            return;
        }
        self.files += 1;
        self.read.push(path.to_owned());
        let Some(text) = read(path) else {
            return;
        };
        let here = path.parent().unwrap_or(Path::new("/")).to_owned();
        for element in elements(&text) {
            match element {
                Element::Dir { prefix, path } => {
                    let Some(dir) = self.resolve(prefix, &path, &here, Kind::Dir) else {
                        continue;
                    };
                    if self.dirs.len() < MAX_DIRS && !self.dirs.contains(&dir) {
                        self.dirs.push(dir);
                    }
                }
                Element::Include { prefix, path } => {
                    if let Some(target) = self.resolve(prefix, &path, &here, Kind::Include) {
                        self.include(&target, depth + 1);
                    }
                }
            }
        }
    }

    /// The absolute path an element names, or `None` for one that depends
    /// on what this does not know (the working directory, a user with no
    /// home).
    fn resolve(&self, prefix: Prefix, path: &str, here: &Path, kind: Kind) -> Option<PathBuf> {
        if path.is_empty() {
            return None;
        }
        if let Some(rest) = path.strip_prefix('~') {
            let rest = rest.trim_start_matches('/');
            return self.env.home.as_ref().map(|home| home.join(rest));
        }
        let path = Path::new(path);
        if path.is_absolute() {
            return Some(path.to_owned());
        }
        match (prefix, kind) {
            (Prefix::Xdg, Kind::Dir) => self.env.data_home().map(|data| data.join(path)),
            (Prefix::Xdg, Kind::Include) => self.env.config_home().map(|config| config.join(path)),
            (Prefix::Relative, Kind::Dir) => Some(here.join(path)),
            // Looked up on the configuration path, as fontconfig does,
            // wherever the element is.
            // `prefix="relative"` too: fontconfig honours only `xdg` on an
            // include.
            (Prefix::Default | Prefix::Relative, Kind::Include) => self.env.find_config(path),
            // Relative to the working directory: nothing to go on.
            (Prefix::Default, Kind::Dir) => None,
        }
    }
}

/// Whether fontconfig reads the file `name` when it includes the folder
/// it is in: `[0-9]*.conf`, a name that starts with a digit and ends with
/// `.conf` (case and all, as fontconfig compares it).
fn is_read_in_a_folder(name: &std::ffi::OsStr) -> bool {
    let name = name.as_bytes();
    name.first().is_some_and(u8::is_ascii_digit) && name.ends_with(b".conf")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dir,
    Include,
}

/// A `prefix` attribute: what a relative path is relative to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prefix {
    /// None, `default` or `cwd`.
    Default,
    /// `xdg`: `$XDG_DATA_HOME` for a `<dir>`, `$XDG_CONFIG_HOME` for an
    /// `<include>`.
    Xdg,
    /// `relative`: for a `<dir>`, the folder of the file it is in. An
    /// `<include>` ignores it, as fontconfig does, and is looked up on the
    /// configuration path.
    Relative,
}

/// An element that names a place.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Element {
    Dir { prefix: Prefix, path: String },
    Include { prefix: Prefix, path: String },
}

/// The file's text, if it is a regular file within [`MAX_BYTES`] of
/// UTF-8 (fontconfig's own encoding).
fn read(path: &Path) -> Option<String> {
    // Before it is opened: opening a device can do something by itself.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    )
    .ok()?;
    let stat = fstat(&fd).ok()?;
    // Again, for a file swapped in between.
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return None;
    }
    if u64::try_from(stat.st_size).ok()? > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::from(fd)
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// The `<dir>` and `<include>` elements of `text`, in order, outside
/// comments, CDATA and processing instructions.
fn elements(text: &str) -> Vec<Element> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        // What cannot hold an element: skipped whole.
        if let Some(skipped) = skip(rest, "<!--", "-->")
            .or_else(|| skip(rest, "<![CDATA[", "]]>"))
            .or_else(|| skip(rest, "<?", "?>"))
        {
            rest = skipped;
            continue;
        }
        let name_len = rest[1..]
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .unwrap_or(rest.len() - 1);
        let name = &rest[1..1 + name_len];
        let Some(close) = rest.find('>') else {
            break;
        };
        let tag = &rest[1 + name_len..close];
        rest = &rest[close + 1..];
        if (name != "dir" && name != "include") || tag.ends_with('/') {
            continue;
        }
        let end = format!("</{name}>");
        let Some(stop) = rest.find(&end) else {
            break;
        };
        let path = unescape(rest[..stop].trim());
        rest = &rest[stop + end.len()..];
        let prefix = match attribute(tag, "prefix") {
            Some("xdg") => Prefix::Xdg,
            Some("relative") => Prefix::Relative,
            _ => Prefix::Default,
        };
        found.push(if name == "dir" {
            Element::Dir { prefix, path }
        } else {
            Element::Include { prefix, path }
        });
    }
    found
}

/// `text` after the construct it starts with, when it starts with `open`.
fn skip<'t>(text: &'t str, open: &str, close: &str) -> Option<&'t str> {
    let inner = text.strip_prefix(open)?;
    Some(
        inner
            .find(close)
            .map_or("", |at| &inner[at + close.len()..]),
    )
}

/// The value of the attribute `name` in a tag's attribute text.
fn attribute<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim();
        let value = rest[eq + 1..].trim_start();
        let quote = value.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let value = &value[1..];
        let end = value.find(quote)?;
        // The key is the last word before `=`.
        if key.rsplit(char::is_whitespace).next() == Some(name) {
            return Some(&value[..end]);
        }
        rest = &value[end + 1..];
    }
    None
}

/// XML's five named entities and numeric references, decoded; anything
/// else is left as written.
fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').and_then(|end| {
            let entity = &rest[1..end];
            let ch = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => entity
                    .strip_prefix("#x")
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                    .and_then(char::from_u32),
            }?;
            Some((ch, end + 1))
        });
        match decoded {
            Some((ch, len)) => {
                out.push(ch);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
