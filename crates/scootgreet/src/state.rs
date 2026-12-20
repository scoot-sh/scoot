//! What the login screen remembers: the last user it listed who signed in,
//! and each user's last session. One small text file,
//! `/var/lib/scootgreet/state`, in the directory the setup makes for the
//! greeter's user (it holds the fallback log too):
//!
//! ```text
//! # scootgreet: the last user, and each user's last session
//! last-user alice
//! session alice scoot
//! session bob sway
//! last-session scoot
//! ```
//!
//! `last-session` is the machine's last session, tied to nobody: what a
//! screen with its user list hidden (`user-list = false`) offers, since a
//! session remembered per person would tell which typed names are
//! accounts that have signed in.
//!
//! Usernames and session ids only, nothing secret, and readable by the
//! greeter's user alone (0600): it says who signed in last. **Reading never fails**:
//! a missing file is a first start, and a file that is too big, not text,
//! or holds lines that are not one of the two forms leaves what cannot be
//! read out, with a note for the system log. A last line with no newline
//! is dropped as cut short. **Writing is atomic**: a new file beside the
//! old one, flushed to the disk, then renamed over it, so a crash or a full
//! disk leaves the old state or the new, never half of one. A write that
//! fails (no directory, no permission, no room) is a note; the login it
//! follows has already been handed to greetd.
//!
//! The file is at most [`MAX_BYTES`]: past it the users who signed in
//! longest ago are forgotten first.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustix::fs::{FileType, Mode, OFlags};

use crate::session;
use crate::users::passwd::valid_login;

#[cfg(test)]
mod tests;

/// Where the state is kept.
pub const PATH: &str = "/var/lib/scootgreet/state";
/// The largest state file read or written.
pub const MAX_BYTES: usize = 16 * 1024;
const HEADER: &str = "# scootgreet: the last user, and each user's last session\n";

/// The remembered state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    last_user: Option<String>,
    /// `(login, session id)`, the newest last.
    sessions: Vec<(String, String)>,
    /// The last session started here, whoever started it.
    last_session: Option<String>,
}

impl State {
    /// The last listed user who signed in.
    pub fn last_user(&self) -> Option<&str> {
        self.last_user.as_deref()
    }

    /// The last session started here, whoever started it.
    pub fn last_session(&self) -> Option<&str> {
        self.last_session.as_deref()
    }

    /// Session `id` was started here (`None`: a command that is no listed
    /// session, which nothing remembers), by nobody in particular. Whether
    /// anything changed.
    pub fn remember_session(&mut self, id: Option<&str>) -> bool {
        let Some(id) = id.filter(|id| session::valid_name(id)) else {
            return false;
        };
        if self.last_session.as_deref() == Some(id) {
            return false;
        }
        self.last_session = Some(id.to_owned());
        true
    }

    /// `login`'s last session.
    #[cfg(test)]
    pub fn session_of(&self, login: &str) -> Option<&str> {
        self.sessions
            .iter()
            .find(|(who, _)| who == login)
            .map(|(_, id)| id.as_str())
    }

    /// Every user with a session remembered, oldest first.
    pub fn sessions(&self) -> impl Iterator<Item = (&str, &str)> {
        self.sessions
            .iter()
            .map(|(who, id)| (who.as_str(), id.as_str()))
    }

    /// `login` signed in to session `id` (`None`: a command that is no
    /// listed session, which nothing remembers). `listed`: the screen lists
    /// them, so they may be the one it offers next time; a typed name never
    /// is, so the screen never shows a name it was not given to show.
    /// Whether anything changed.
    pub fn remember(&mut self, login: &str, id: Option<&str>, listed: bool) -> bool {
        if !valid_login(login) {
            return false;
        }
        let mut changed = false;
        if listed && self.last_user.as_deref() != Some(login) {
            self.last_user = Some(login.to_owned());
            changed = true;
        }
        if let Some(id) = id.filter(|id| session::valid_name(id)) {
            let at = self.sessions.iter().position(|(who, _)| who == login);
            let same = at.is_some_and(|at| self.sessions[at].1 == id);
            let newest = at.is_some_and(|at| at + 1 == self.sessions.len());
            if !(same && newest) {
                if let Some(at) = at {
                    self.sessions.remove(at);
                }
                self.sessions.push((login.to_owned(), id.to_owned()));
                changed = true;
            }
        }
        changed
    }

    /// The state from a file's bytes, and what could not be read.
    pub fn parse(bytes: &[u8]) -> (Self, Option<String>) {
        if bytes.len() > MAX_BYTES {
            return (
                Self::default(),
                Some(format!("larger than {MAX_BYTES} bytes; starting afresh")),
            );
        }
        let mut state = Self::default();
        let mut skipped = 0usize;
        // A last line with no newline may be cut short: never trusted.
        let whole = match bytes.iter().rposition(|&byte| byte == b'\n') {
            Some(end) => &bytes[..=end],
            None => &[],
        };
        if whole.len() < bytes.len() {
            skipped += 1;
        }
        for line in whole.split(|&byte| byte == b'\n') {
            let Ok(line) = std::str::from_utf8(line) else {
                skipped += 1;
                continue;
            };
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let words: Vec<&str> = line.split(' ').collect();
            match words.as_slice() {
                ["last-user", login] if valid_login(login) => {
                    state.last_user = Some((*login).to_owned());
                }
                ["last-session", id] if session::valid_name(id) => {
                    state.last_session = Some((*id).to_owned());
                }
                ["session", login, id] if valid_login(login) && session::valid_name(id) => {
                    state.sessions.retain(|(who, _)| who != login);
                    state.sessions.push(((*login).to_owned(), (*id).to_owned()));
                }
                _ => skipped += 1,
            }
        }
        let note = (skipped > 0).then(|| format!("{skipped} unreadable line(s) left out"));
        (state, note)
    }

    /// The file's bytes: at most [`MAX_BYTES`], the oldest sessions left
    /// out to fit.
    pub fn encode(&self) -> String {
        let mut first = 0;
        loop {
            let mut out = String::from(HEADER);
            if let Some(login) = &self.last_user {
                out.push_str("last-user ");
                out.push_str(login);
                out.push('\n');
            }
            if let Some(id) = &self.last_session {
                out.push_str("last-session ");
                out.push_str(id);
                out.push('\n');
            }
            for (login, id) in &self.sessions[first..] {
                out.push_str("session ");
                out.push_str(login);
                out.push(' ');
                out.push_str(id);
                out.push('\n');
            }
            if out.len() <= MAX_BYTES || first == self.sessions.len() {
                return out;
            }
            first += 1;
        }
    }
}

/// The state at `path`, and what was wrong with it. A missing file says
/// nothing. Temporary files that a save cut short left beside it are
/// removed first: those whose process no longer runs and that nobody has
/// written for a while, since another seat's screen may be saving
/// ([`sweep`]).
pub fn load(path: &Path) -> (State, Option<String>) {
    reread(path).unwrap_or_else(|why| (State::default(), Some(why)))
}

/// As [`load`], but a file that is there and cannot be read (no
/// permission, not a regular file, an I/O error) is an `Err`, not an empty
/// state: a save after it would replace what could not be read.
pub fn reread(path: &Path) -> Result<(State, Option<String>), String> {
    sweep(path);
    match read(path) {
        Ok(Some(bytes)) => {
            let (state, note) = State::parse(&bytes);
            Ok((
                state,
                note.map(|note| format!("{}: {note}", path.display())),
            ))
        }
        Ok(None) => Ok((State::default(), None)),
        Err(why) => Err(format!("{}: {why}", path.display())),
    }
}

/// The most directory entries [`sweep`] looks at: the directory is the
/// greeter's own and holds a handful of files.
const MAX_SWEEP: usize = 4096;

/// How long a temporary file is left alone after it was last written. A
/// save takes milliseconds.
const SETTLE: Duration = Duration::from_secs(60);

/// Removes `NAME.PID.new` beside `path`: what [`save`] leaves when it is
/// stopped between creating its file and the rename. The directory is
/// shared by the login screens of every seat, so a file whose process still
/// runs, or that was written in the last [`SETTLE`], may be another
/// screen's save in progress and is left alone.
fn sweep(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return;
    };
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let Ok(listing) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in listing.take(MAX_SWEEP).flatten() {
        let file = entry.file_name();
        let pid = file
            .to_str()
            .and_then(|file| file.strip_prefix(name))
            .and_then(|rest| rest.strip_prefix('.'))
            .and_then(|rest| rest.strip_suffix(".new"))
            .filter(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()));
        if pid.is_some_and(|pid| abandoned(&entry, pid)) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// No process `pid` runs, and the file has not been written for
/// [`SETTLE`]. What cannot be told is not abandoned.
fn abandoned(entry: &std::fs::DirEntry, pid: &str) -> bool {
    let running = pid
        .parse()
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .is_some_and(|pid| rustix::process::test_kill_process(pid) != Err(rustix::io::Errno::SRCH));
    !running
        && entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age >= SETTLE))
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let fd = match rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let stat = rustix::fs::fstat(&fd).map_err(|error| error.to_string())?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err("not a regular file".to_owned());
    }
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(std::fs::File::from(fd), MAX_BYTES as u64 + 1),
        &mut bytes,
    )
    .map_err(|error| error.to_string())?;
    Ok(Some(bytes))
}

/// Writes `state` to `path` atomically: a new file in the same directory,
/// flushed, renamed over the old, and the directory flushed.
pub fn save(path: &Path, state: &State) -> Result<(), String> {
    let dir = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| format!("{}: not a file name", path.display()))?;
    let mut temporary = name.to_owned();
    temporary.push(format!(".{}.new", std::process::id()));
    let temporary: PathBuf = dir.join(temporary);
    let said = |what: &Path, error: &dyn std::fmt::Display| format!("{}: {error}", what.display());
    // One left by an earlier run under the same pid, killed between the
    // open and the rename.
    let _ = std::fs::remove_file(&temporary);
    let written = (|| {
        let fd = rustix::fs::open(
            &temporary,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .map_err(|error| said(&temporary, &error))?;
        let mut file = std::fs::File::from(fd);
        file.write_all(state.encode().as_bytes())
            .map_err(|error| said(&temporary, &error))?;
        file.sync_all().map_err(|error| said(&temporary, &error))?;
        std::fs::rename(&temporary, path).map_err(|error| said(path, &error))
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
        return written;
    }
    // The rename itself on the disk. A directory that cannot be opened or
    // flushed leaves the new state in place all the same.
    if let Ok(dir) = std::fs::File::open(dir) {
        let _ = dir.sync_all();
    }
    Ok(())
}
