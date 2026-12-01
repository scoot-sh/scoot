//! The command line: `scootlock [--font PATH]`, `--help`, `--version`.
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
    },
    Help,
    Version,
}

pub const HELP: &str = "\
scootlock: lock the session until the user's password is accepted.

Usage: scootlock [--font PATH]
       scootlock --help | --version

Locks every output through ext-session-lock-v1 at once and checks the
password through PAM (service `scootlock`: /etc/pam.d/scootlock, or
security.pam.services.scootlock on NixOS). If scootlock dies while
locked, the session stays locked; run it again to unlock.

Options:
  --font PATH   The font file for the text (default: the look's font)
  --help        Print this help
  --version     Print the version

Exit status: 0 unlocked; 1 could not lock, or stopped while locked (the
session stays locked); 2 bad command line; 3 another locker holds the
lock.
";

/// Parse `argv` (without the program name).
pub fn parse(argv: &[String]) -> Result<Command, String> {
    let mut font = None;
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
            other => {
                if let Some(path) = other.strip_prefix("--font=") {
                    if path.is_empty() {
                        return Err(String::from("--font needs a path"));
                    }
                    if font.replace(PathBuf::from(path)).is_some() {
                        return Err(String::from("--font given twice"));
                    }
                } else {
                    return Err(format!(
                        "unknown argument `{}` (try --help)",
                        other.escape_debug()
                    ));
                }
            }
        }
    }
    Ok(Command::Lock { font })
}
