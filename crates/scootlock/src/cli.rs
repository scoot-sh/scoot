//! The command line: `scootlock [--font PATH] [--ready-fd FD]`, `--help`,
//! `--version`.
//!
//! Deliberately small. There is no flag to pick another authenticator,
//! another PAM service or a PAM configuration directory, and no
//! environment variable is read for any of them: what checks the
//! password is not something the command line of a locker should be able
//! to change. Anything not listed is an error (exit 2), never ignored.

use std::path::PathBuf;

#[cfg(test)]
mod tests;

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Lock now; exit 0 after the password is accepted.
    Lock {
        font: Option<PathBuf>,
        /// `--ready-fd FD`: where to write the ready line (3 or more).
        ready_fd: Option<i32>,
    },
    Help,
    Version,
}

pub const HELP: &str = "\
scootlock: lock the session until the user's password is accepted.

Usage: scootlock [--font PATH] [--ready-fd FD]
       scootlock --help | --version

Locks every output through ext-session-lock-v1 at once and checks the
password through PAM (service `scootlock`: /etc/pam.d/scootlock, or
security.pam.services.scootlock on NixOS). If scootlock dies while
locked, the session stays locked; run it again to unlock.

Options:
  --font PATH     The font file for the text (default: the look's font)
  --ready-fd FD   Once the session is locked and the lock screen is shown
                  on every output (or 2 s after the lock, if an output
                  shows nothing), write a newline to FD (3 or more) and
                  close it. Nothing is written if it never locks.
  --help          Print this help
  --version       Print the version

Exit status: 0 unlocked; 1 did not lock (stopped before asking for the
lock); 2 bad command line; 3 another locker holds the lock;
4 stopped after asking for the lock (the session stays locked).
";

/// Parse `argv` (without the program name).
pub fn parse(argv: &[String]) -> Result<Command, String> {
    let mut font = None;
    let mut ready_fd = None;
    let mut args = argv.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--version" | "-V" => return Ok(Command::Version),
            "--font" => {
                let Some(path) = args.next() else {
                    return Err(String::from("--font needs a path"));
                };
                if font.replace(PathBuf::from(path)).is_some() {
                    return Err(String::from("--font given twice"));
                }
            }
            "--ready-fd" => {
                let Some(value) = args.next() else {
                    return Err(String::from("--ready-fd needs a descriptor number"));
                };
                set_ready_fd(&mut ready_fd, value)?;
            }
            other => {
                if let Some(path) = other.strip_prefix("--font=") {
                    if path.is_empty() {
                        return Err(String::from("--font needs a path"));
                    }
                    if font.replace(PathBuf::from(path)).is_some() {
                        return Err(String::from("--font given twice"));
                    }
                } else if let Some(value) = other.strip_prefix("--ready-fd=") {
                    set_ready_fd(&mut ready_fd, value)?;
                } else {
                    return Err(format!(
                        "unknown argument `{}` (try --help)",
                        other.escape_debug()
                    ));
                }
            }
        }
    }
    Ok(Command::Lock { font, ready_fd })
}

/// `--ready-fd`'s value: decimal digits only, 3 or more (0 to 2 are
/// stdin, stdout and stderr, which the locker keeps), given once.
fn set_ready_fd(slot: &mut Option<i32>, value: &str) -> Result<(), String> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "--ready-fd needs a descriptor number, not `{}`",
            value.escape_debug()
        ));
    }
    let fd = value
        .parse::<i32>()
        .map_err(|_| format!("--ready-fd {value} is out of range"))?;
    if fd < 3 {
        return Err(format!(
            "--ready-fd must be 3 or more (0 to 2 are stdin, stdout and stderr), not {fd}"
        ));
    }
    if slot.replace(fd).is_some() {
        return Err(String::from("--ready-fd given twice"));
    }
    Ok(())
}
