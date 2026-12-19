//! Who the login screen lists, and where it reads them from: the accounts
//! in `/etc/passwd` within `/etc/login.defs`' `UID_MIN`..=`UID_MAX` whose
//! shell lets them in ([`passwd`] has the rules), each with their
//! AccountsService picture when they have one.
//!
//! No NSS: an account only a directory knows (LDAP, SSSD, systemd-homed)
//! is not listed, and signs in by typing its name, which always works.
//! Neither file has to be readable: without them nobody is listed.

pub mod passwd;

#[cfg(test)]
mod tests;

use std::io::Read as _;
use std::path::{Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags};
use scootui::auth_screen::account_picture::{self, NoPicture};
use scootui::entry::Avatar;

pub use passwd::Account;

/// The largest passwd read. One with more is read this far, up to the last
/// whole line: [`passwd::MAX_USERS`] are listed at most anyway.
pub const MAX_PASSWD: u64 = 4 * 1024 * 1024;
/// The largest login.defs read.
pub const MAX_LOGIN_DEFS: u64 = 256 * 1024;

/// Where the screen reads people and keeps its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub passwd: PathBuf,
    pub login_defs: PathBuf,
    /// AccountsService's picture directory.
    pub icons: PathBuf,
    /// The remembered state (`state`).
    pub state: PathBuf,
}

/// The variable that moves every path under one directory, for the tests:
/// `DIR/etc/passwd` and so on.
pub const TEST_ROOT: &str = "SCOOTGREET_TEST_ROOT";

impl Paths {
    /// The system's.
    pub fn system() -> Self {
        Self::under(Path::new("/"))
    }

    /// The same paths under `root`.
    pub fn under(root: &Path) -> Self {
        Self {
            passwd: root.join("etc/passwd"),
            login_defs: root.join("etc/login.defs"),
            icons: root.join(account_picture::ICONS_DIR.trim_start_matches('/')),
            state: root.join(crate::state::PATH.trim_start_matches('/')),
        }
    }

    /// The system's, or under [`TEST_ROOT`] when it names a directory.
    pub fn from_process() -> Self {
        match std::env::var_os(TEST_ROOT).filter(|root| !root.is_empty()) {
            Some(root) => Self::under(Path::new(&root)),
            None => Self::system(),
        }
    }
}

/// The accounts the screen lists, and what could not be read.
pub fn read(paths: &Paths) -> (Vec<Account>, Vec<String>) {
    let mut notes = Vec::new();
    let defs = match read_bounded(&paths.login_defs, MAX_LOGIN_DEFS) {
        Ok(Some((bytes, _))) => bytes,
        Ok(None) => Vec::new(),
        Err(why) => {
            notes.push(why);
            Vec::new()
        }
    };
    let (range, note) = passwd::uid_range(&defs);
    notes.extend(note);
    let passwd = match read_bounded(&paths.passwd, MAX_PASSWD) {
        Ok(Some((mut bytes, cut))) => {
            if cut {
                // The last line may be cut anywhere, even inside the shell.
                let end = bytes
                    .iter()
                    .rposition(|&b| b == b'\n')
                    .map_or(0, |end| end + 1);
                bytes.truncate(end);
                notes.push(format!(
                    "{}: larger than {MAX_PASSWD} bytes; read that far",
                    paths.passwd.display()
                ));
            }
            bytes
        }
        // Nobody to list, as with no account in range.
        Ok(None) => Vec::new(),
        Err(why) => {
            notes.push(why);
            Vec::new()
        }
    };
    (passwd::accounts(&passwd, range), notes)
}

/// A regular file's bytes up to `most`, and whether there was more;
/// `None` when it is missing.
fn read_bounded(path: &Path, most: u64) -> Result<Option<(Vec<u8>, bool)>, String> {
    let said = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let fd = match rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(error) => return Err(said(&error)),
    };
    let stat = rustix::fs::fstat(&fd).map_err(|error| said(&error))?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(said(&"not a regular file"));
    }
    let mut bytes = Vec::new();
    std::fs::File::from(fd)
        .take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| said(&error))?;
    let cut = bytes.len() as u64 > most;
    bytes.truncate(most as usize);
    Ok(Some((bytes, cut)))
}

/// `account`'s avatar: their AccountsService picture from `icons` when one
/// loads, else the initials tile; and why a picture that is there could
/// not be used.
pub fn avatar(icons: &Path, account: &Account) -> (Avatar, Option<String>) {
    let avatar = Avatar::new(&account.login, &account.name);
    match account_picture::load(icons, account.login.as_bytes()) {
        Ok(picture) => (avatar.with_picture(picture), None),
        Err(NoPicture::Missing) => (avatar, None),
        Err(NoPicture::Refused(why)) => (avatar, Some(format!("avatar: {why}"))),
    }
}
