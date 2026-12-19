//! The sessions the login screen offers: every `wayland-sessions/*.desktop`
//! under `$XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`), read
//! through the shared desktop-entry parser (`scoot_xdg`), with the
//! launcher's id and precedence rules:
//!
//! - **Precedence.** The data directories are searched in order and the
//!   first file with an id (its name less `.desktop`) is that session; the
//!   same id further on is never read. A directory named twice is searched
//!   once.
//! - **Masking.** A first file that is `Hidden=true` (deleted, in the
//!   spec's words), `NoDisplay=true`, whose `TryExec` program is not on
//!   `$PATH`, or that cannot be used hides that id, so a session a system
//!   directory installs can be taken away from a higher one.
//! - **Names.** `Name`, localized by `LC_ALL`, `LC_MESSAGES` or `LANG` as
//!   the launcher does, with control characters dropped; the id when it has
//!   none.
//! - **Commands.** `Exec` and `DesktopNames` become greetd's `cmd` and
//!   `env` by [`session::command`], the rules `scootgreet login --session`
//!   uses.
//!
//! Files are opened without blocking (a FIFO cannot stall the screen), must
//! be regular, and are read up to [`session::MAX_FILE`]. Each directory's
//! names are sorted and the first [`MAX_FILES`] kept (of at most
//! [`MAX_SCAN`] entries looked at, so that a huge directory costs little),
//! and at most [`MAX_SESSIONS`] sessions are offered. Nothing here fails:
//! what cannot be read is a note for the system log.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags};
use scoot_xdg::desktop_entry::{self, MAX_STRING};
use scoot_xdg::locale::{self, Locale};

use crate::session;

#[cfg(test)]
mod tests;

/// The most sessions offered: scootui's session picker's bound.
pub const MAX_SESSIONS: usize = 32;
/// The most names read from one `wayland-sessions` directory.
pub const MAX_FILES: usize = 1024;
/// The most entries looked at in one `wayland-sessions` directory, sorted
/// before [`MAX_FILES`] are kept. Only past this many is what is kept up to
/// the order the file system lists them in.
pub const MAX_SCAN: usize = 65_536;

/// One session that can be started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The file's name less `.desktop`: what greet.toml's `session` and
    /// the remembered state name.
    pub id: String,
    /// What the screen calls it.
    pub name: String,
    pub cmd: Vec<String>,
    pub env: Vec<String>,
}

/// What [`list`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    pub sessions: Vec<Offered>,
    /// Every `wayland-sessions` directory looked in, in order: what the
    /// screen names when there is no session.
    pub searched: Vec<PathBuf>,
    /// What could not be read or used, for the system log.
    pub notes: Vec<String>,
}

impl Listing {
    pub fn get(&self, id: &str) -> Option<&Offered> {
        self.sessions.iter().find(|offered| offered.id == id)
    }
}

/// The environment a listing reads.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// `$XDG_DATA_DIRS`'s value.
    pub data_dirs: Option<std::ffi::OsString>,
    pub locale: Option<Locale>,
    /// `$PATH`, in order, for `TryExec`.
    pub path: Vec<PathBuf>,
}

impl Env {
    /// The process's own.
    pub fn from_process() -> Self {
        let raw = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|value| value.to_string_lossy().into_owned())
            .find(|value| !value.is_empty())
            .unwrap_or_default();
        Self {
            data_dirs: std::env::var_os("XDG_DATA_DIRS"),
            locale: locale::parse_locale(&raw),
            path: std::env::var_os("PATH")
                .map(|raw| std::env::split_paths(&raw).collect())
                .unwrap_or_default(),
        }
    }
}

/// Every session there is, in search order and then by file name.
pub fn list(env: &Env) -> Listing {
    let mut listing = Listing::default();
    let mut taken: HashSet<String> = HashSet::new();
    let mut seen_dirs: HashSet<PathBuf> = HashSet::new();
    for data_dir in session::search_dirs(env.data_dirs.as_deref()) {
        let dir = data_dir.join("wayland-sessions");
        if !seen_dirs.insert(dir.clone()) {
            continue;
        }
        listing.searched.push(dir.clone());
        for (id, path) in names(&dir, &mut listing.notes) {
            if listing.sessions.len() >= MAX_SESSIONS {
                listing.notes.push(format!(
                    "more than {MAX_SESSIONS} sessions; the rest are not offered"
                ));
                return listing;
            }
            if !taken.insert(id.clone()) {
                continue;
            }
            match read(&id, &path, env) {
                Ok(Some(offered)) => listing.sessions.push(offered),
                Ok(None) => {}
                Err(why) => listing.notes.push(format!("{}: {why}", path.display())),
            }
        }
    }
    listing
}

/// The `.desktop` files in `dir`, by name, with their ids.
fn names(dir: &Path, notes: &mut Vec<String>) -> Vec<(String, PathBuf)> {
    let listing = match std::fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            notes.push(format!("{}: {error}", dir.display()));
            return Vec::new();
        }
    };
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for entry in listing.take(MAX_SCAN).flatten() {
        let name = entry.file_name();
        // A name that is not UTF-8, or not a plain id, names no session.
        let Some(id) = name
            .to_str()
            .and_then(|name| name.strip_suffix(".desktop"))
            .filter(|id| session::valid_name(id))
        else {
            continue;
        };
        out.push((id.to_owned(), entry.path()));
    }
    out.sort_unstable();
    if out.len() > MAX_FILES {
        notes.push(format!(
            "{}: more than {MAX_FILES} sessions; reading the first by name",
            dir.display()
        ));
        out.truncate(MAX_FILES);
    }
    out
}

/// The session in one file: `None` when it is hidden from the list.
fn read(id: &str, path: &Path, env: &Env) -> Result<Option<Offered>, String> {
    let bytes = read_bounded(path)?;
    let parsed = desktop_entry::parse(&bytes).map_err(|error| format!("{error:?}"))?;
    let Some(main) = parsed.groups.first() else {
        return Err("no [Desktop Entry] group".to_owned());
    };
    let yes = |key: &str| main.get(key).and_then(desktop_entry::parse_bool) == Some(true);
    if yes("Hidden") || yes("NoDisplay") {
        return Ok(None);
    }
    if let Some(program) = main.get("TryExec")
        && !scoot_xdg::try_exec::found(program, &env.path)
    {
        return Ok(None);
    }
    let exec = main.get("Exec");
    // The parser cuts a value at 1 KiB: a command that long may be cut, and
    // a cut command is a wrong one.
    if exec.is_some_and(|exec| exec.len() + 4 > MAX_STRING) {
        return Err("Exec is too long to be sure it is whole".to_owned());
    }
    let (cmd, env_vars) = session::command(id, exec, main.get("DesktopNames"))?;
    let name = locale::get_localized(|key| main.get(key), "Name", env.locale.as_ref())
        .map(|name| desktop_entry::clean_display(&name))
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| id.to_owned());
    Ok(Some(Offered {
        id: id.to_owned(),
        name,
        cmd,
        env: env_vars,
    }))
}

/// A regular file's bytes, up to [`session::MAX_FILE`], opened without
/// blocking.
fn read_bounded(path: &Path) -> Result<Vec<u8>, String> {
    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    )
    .map_err(|error| error.to_string())?;
    let stat = rustix::fs::fstat(&fd).map_err(|error| error.to_string())?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err("not a regular file".to_owned());
    }
    let mut bytes = Vec::new();
    File::from(fd)
        .take(session::MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > session::MAX_FILE {
        return Err("larger than 64 KiB".to_owned());
    }
    Ok(bytes)
}

/// The directories searched, for a person: `a, b and c`.
pub fn searched_text(searched: &[PathBuf]) -> String {
    let mut text = String::new();
    for (at, dir) in searched.iter().enumerate() {
        if at > 0 {
            text.push_str(if at + 1 == searched.len() {
                " and "
            } else {
                ", "
            });
        }
        text.push_str(&dir.display().to_string());
    }
    text
}
