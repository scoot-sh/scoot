//! Which session `start_session` starts: a `wayland-sessions` desktop entry
//! found by id (`--session NAME` or the login screen's `session` setting,
//! default `scoot`) under
//! `$XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`), the first
//! directory holding `wayland-sessions/NAME.desktop` winning.
//!
//! Only the `[Desktop Entry]` group's `Exec`, `DesktopNames` and `Hidden`
//! are read, with the file and its lines bounded. The full desktop-entry
//! parser lives in scootlaunch and moves to a shared crate when the
//! graphical greeter lists sessions (`greet-users-sessions`); this reader is
//! the subset a headless login needs.
//!
//! **`cmd` is the whole `Exec` string, not its words.** greetd joins `cmd`
//! with spaces and runs `exec <joined>` under `/bin/sh -c`
//! (`greetd/src/session/worker.rs:228-235,267-272`). The Desktop Entry
//! quoting rules for `Exec` (double quotes, with `\"`, `` \` ``, `\$` and
//! `\\` escaped inside) are the shell's double-quote rules, so the string
//! reaches `sh` with its quoting intact. Splitting it into words first
//! would lose the quotes when greetd joins them again. `%%` is a literal
//! `%`; field codes (`%f` and the rest) have no meaning for a session and
//! are refused.

use std::ffi::OsStr;
use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::PathBuf;

#[cfg(test)]
mod tests;

/// The session started when `--session` is not given.
pub const DEFAULT: &str = "scoot";

/// The search path when `$XDG_DATA_DIRS` is unset or empty (XDG Base
/// Directory Specification).
const DEFAULT_DATA_DIRS: [&str; 2] = ["/usr/local/share", "/usr/share"];

/// A session file larger than this is refused. Real ones are a few hundred
/// bytes.
const MAX_FILE: u64 = 64 * 1024;

/// What `start_session` gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// Where the entry was found.
    pub path: PathBuf,
    /// `start_session`'s `cmd`: the `Exec` string, whole.
    pub cmd: Vec<String>,
    /// `start_session`'s `env`.
    pub env: Vec<String>,
}

#[derive(Debug)]
pub enum Error {
    /// The name is not a plain desktop-file id.
    BadName,
    /// No `wayland-sessions/NAME.desktop` under any data directory.
    NotFound(Vec<PathBuf>),
    /// The entry is there but unusable.
    Invalid(PathBuf, &'static str),
    Io(PathBuf, io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName => write!(
                f,
                "a session name is letters, digits, '.', '_' and '-', not starting with '.'"
            ),
            Self::NotFound(searched) => {
                write!(f, "no such session; looked for")?;
                for (index, path) in searched.iter().enumerate() {
                    let sep = if index == 0 { " " } else { ", " };
                    write!(f, "{sep}{}", path.display())?;
                }
                Ok(())
            }
            Self::Invalid(path, why) => write!(f, "{}: {why}", path.display()),
            Self::Io(path, error) => write!(f, "{}: {error}", path.display()),
        }
    }
}

/// Finds session `name` under `data_dirs` (`$XDG_DATA_DIRS`'s value).
pub fn find(name: &str, data_dirs: Option<&OsStr>) -> Result<Session, Error> {
    if !valid_name(name) {
        return Err(Error::BadName);
    }
    let file = format!("{name}.desktop");
    let mut searched = Vec::new();
    for dir in search_dirs(data_dirs) {
        let path = dir.join("wayland-sessions").join(&file);
        match File::open(&path) {
            Ok(opened) => return load(name, path, opened),
            Err(error) if error.kind() == io::ErrorKind::NotFound => searched.push(path),
            Err(error) => return Err(Error::Io(path, error)),
        }
    }
    Err(Error::NotFound(searched))
}

/// The session the login screen starts: `wanted` when it can be used, else
/// [`DEFAULT`], else the first by name that can. The note says why it is not
/// the one that was wanted. An error is [`DEFAULT`]'s: no session is usable.
pub fn choose(
    wanted: Option<&str>,
    data_dirs: Option<&OsStr>,
) -> Result<(Session, Option<String>), Error> {
    let note = match wanted.map(|name| (name, find(name, data_dirs))) {
        None => None,
        Some((_, Ok(session))) => return Ok((session, None)),
        Some((name, Err(error))) => Some(format!("session \"{name}\": {error}")),
    };
    let missing = match find(DEFAULT, data_dirs) {
        Ok(session) => return Ok((session, note)),
        Err(error) => error,
    };
    installed(data_dirs)
        .iter()
        .find_map(|name| find(name, data_dirs).ok())
        .map(|session| (session, note))
        .ok_or(missing)
}

/// The names of the session files there are, sorted.
fn installed(data_dirs: Option<&OsStr>) -> Vec<String> {
    let mut names: Vec<String> = search_dirs(data_dirs)
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir.join("wayland-sessions")).ok())
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some(name.strip_suffix(".desktop")?.to_owned())
        })
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn load(name: &str, path: PathBuf, file: File) -> Result<Session, Error> {
    let mut bytes = Vec::new();
    if let Err(error) = file.take(MAX_FILE + 1).read_to_end(&mut bytes) {
        return Err(Error::Io(path, error));
    }
    if bytes.len() as u64 > MAX_FILE {
        return Err(Error::Invalid(path, "larger than 64 KiB"));
    }
    match parse(name, &bytes) {
        Ok((cmd, env)) => Ok(Session { path, cmd, env }),
        Err(why) => Err(Error::Invalid(path, why)),
    }
}

/// The absolute directories of `$XDG_DATA_DIRS`, in order, or the default
/// when it names none.
fn search_dirs(data_dirs: Option<&OsStr>) -> Vec<PathBuf> {
    let dirs: Vec<PathBuf> = data_dirs
        .map(|value| {
            std::env::split_paths(value)
                .filter(|dir| dir.is_absolute())
                .collect()
        })
        .unwrap_or_default();
    if dirs.is_empty() {
        DEFAULT_DATA_DIRS.iter().map(PathBuf::from).collect()
    } else {
        dirs
    }
}

/// A desktop-file id with no path in it: `[A-Za-z0-9._-]`, 1 to 255 bytes,
/// not starting with `.` (so never `.` or `..`).
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// `cmd` and `env` from a session file's bytes.
pub fn parse(id: &str, bytes: &[u8]) -> Result<(Vec<String>, Vec<String>), &'static str> {
    let text = std::str::from_utf8(bytes).map_err(|_| "not UTF-8")?;
    let mut in_entry = false;
    let mut seen_group = false;
    let mut exec: Option<&str> = None;
    let mut names: Option<&str> = None;
    let mut hidden: Option<&str> = None;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            if !seen_group && trimmed != "[Desktop Entry]" {
                return Err("the first group is not [Desktop Entry]");
            }
            in_entry = !seen_group;
            seen_group = true;
            continue;
        }
        if !in_entry {
            if !seen_group {
                return Err("a key before [Desktop Entry]");
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let slot = match key.trim() {
            "Exec" => &mut exec,
            "DesktopNames" => &mut names,
            "Hidden" => &mut hidden,
            _ => continue,
        };
        // The first occurrence wins, as in scootlaunch's parser.
        if slot.is_none() {
            *slot = Some(value.trim());
        }
    }
    if !seen_group {
        return Err("no [Desktop Entry] group");
    }
    if hidden == Some("true") {
        return Err("the entry is Hidden");
    }
    let exec = unescape(exec.ok_or("no Exec key")?)?;
    if exec.trim().is_empty() {
        return Err("an empty Exec");
    }
    if exec.chars().any(char::is_control) {
        return Err("a control character in Exec");
    }
    let exec = literal_percents(&exec)?;
    let names = desktop_names(names)?;
    let desktop = names.first().map_or(id, String::as_str);
    let current = if names.is_empty() {
        id.to_owned()
    } else {
        names.join(":")
    };
    let env = vec![
        "XDG_SESSION_TYPE=wayland".to_owned(),
        format!("XDG_SESSION_DESKTOP={desktop}"),
        format!("XDG_CURRENT_DESKTOP={current}"),
    ];
    Ok((vec![exec], env))
}

/// `%%` becomes a literal `%` (Desktop Entry Specification, "The Exec
/// key"); any other `%` is a field code, which has no meaning for a
/// session, and is refused.
fn literal_percents(exec: &str) -> Result<String, &'static str> {
    let mut out = String::with_capacity(exec.len());
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            _ => return Err("a field code in Exec; a session takes none"),
        }
    }
    Ok(out)
}

/// The Desktop Entry string escapes: `\s`, `\n`, `\t`, `\r` and `\\`.
fn unescape(value: &str) -> Result<String, &'static str> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next() {
            Some('s') => ' ',
            Some('n') => '\n',
            Some('t') => '\t',
            Some('r') => '\r',
            Some('\\') => '\\',
            _ => return Err("an unknown escape in Exec"),
        });
    }
    Ok(out)
}

/// `DesktopNames`, split on `;`, empty items dropped. Each must be usable
/// in `XDG_CURRENT_DESKTOP`, which is `:`-separated.
fn desktop_names(value: Option<&str>) -> Result<Vec<String>, &'static str> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let mut names = Vec::new();
    for name in value.split(';').map(str::trim).filter(|n| !n.is_empty()) {
        if name
            .chars()
            .any(|c| c == ':' || c == '\\' || c == '=' || c.is_control() || c.is_whitespace())
        {
            return Err("an unusable name in DesktopNames");
        }
        names.push(name.to_owned());
    }
    Ok(names)
}
