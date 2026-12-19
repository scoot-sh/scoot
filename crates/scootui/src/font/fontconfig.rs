//! The font directories fontconfig's own configuration names, read without
//! fontconfig: the `<dir>` elements of `/etc/fonts/fonts.conf` (or
//! `$FONTCONFIG_FILE`) and of every file its `<include>` elements reach.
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
use std::path::{Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags, fstat, open};

#[cfg(test)]
mod tests;

/// The configuration fontconfig reads when `$FONTCONFIG_FILE` is not set.
pub const MAIN: &str = "/etc/fonts/fonts.conf";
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
        }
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

/// The directories the system's fontconfig configuration names, in the
/// order it names them, each once.
pub fn dirs() -> Vec<PathBuf> {
    let main = std::env::var_os("FONTCONFIG_FILE")
        .filter(|file| !file.is_empty())
        .map(PathBuf::from)
        .filter(|file| file.is_absolute())
        .unwrap_or_else(|| PathBuf::from(MAIN));
    dirs_from(&main, &Env::current())
}

/// The directories the configuration `main` names, with `env` for the
/// paths that depend on the user's.
pub fn dirs_from(main: &Path, env: &Env) -> Vec<PathBuf> {
    let mut scan = Scan {
        env,
        base: main.parent().map(Path::to_path_buf).unwrap_or_default(),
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
    /// Where a relative `<include>` is looked for: the main file's folder,
    /// as fontconfig's own configuration directory is.
    base: PathBuf,
    files: usize,
    /// The files read, so an include loop reads each once.
    read: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
}

impl Scan<'_> {
    /// Reads `path`, a file, or each `*.conf` in it, a directory.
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
                .filter(|file| file.extension().is_some_and(|ext| ext == "conf"))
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
            (Prefix::Relative, _) => Some(here.join(path)),
            (Prefix::Default, Kind::Include) => Some(self.base.join(path)),
            // Relative to the working directory: nothing to go on.
            (Prefix::Default, Kind::Dir) => None,
        }
    }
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
    /// `relative`: the folder of the file it is in.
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
