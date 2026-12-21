//! The command line: `scootgreet login --user USER [--session NAME]
//! [--answers-fd N] [--max-attempts N]`, `scootgreet session` and
//! `scootgreet greet` (`session_args`), plus `--help` and `--version`.
//! Arguments arrive as `OsString`s; one that is not UTF-8 is a usage error
//! (never echoed), not a panic.
//!
//! Anything else is a loud error (exit 2). A value flag takes its value
//! attached (`--user=alice`) or as the next argument (`--user alice`).
//! **No answer is ever taken from argv**: argv is readable by every local
//! user through `/proc/PID/cmdline`, and a `visible` answer can be an OTP.
//! A flag that looks like one (`--password`, `--answer`, …) is refused
//! with a pointer to stdin.

use std::ffi::OsString;
use std::fmt;

mod session_args;
#[cfg(test)]
mod site_copy_tests;
#[cfg(test)]
mod tests;

pub use session_args::{
    CAGE_STAGE, GREET, GreetArgs, READER_STAGE, ReaderArgs, SessionArgs, StageArgs,
};

pub const HELP: &str = "\
scootgreet: a greeter for greetd

Usage:
  scootgreet login --user USER [--session NAME] [--answers-fd N]
                   [--max-attempts N]
  scootgreet session [--cage PATH] [--greeter PATH] [--config FILE]
                     [--log FILE] [--journal SOCKET] [--parent PID]
  scootgreet greet [--config FILE]
  scootgreet --help | --version

login   Log USER in through greetd ($GREETD_SOCK), headless. Every PAM
        prompt is answered with the next line of stdin, or of file
        descriptor N with --answers-fd. Answers are never accepted on
        the command line. After a refusal it waits (1 s, doubling to
        16 s) and tries again with the next lines, until an attempt
        succeeds, the answers run out, PAM refuses without asking
        anything, or N attempts were made.

session Run the graphical login screen under cage and watch it. When it
        does not start, stops answering or exits without a login, stop
        it, say why on the console and in the log, and exit non-zero.
        The scootgreet-greeter script runs this, and a text login after
        any failure: set that script as greetd's command, not this.

greet   The login screen itself, a full-screen window on every output of
        the compositor it is started in. session runs it; started by
        hand it needs $GREETD_SOCK and $WAYLAND_DISPLAY, and shows how
        a setting looks. A setting it cannot use keeps its default and
        is named on the screen and in the log.

Options for login:
  --user USER        the account to log in (required)
  --session NAME     the session to start: wayland-sessions/NAME.desktop
                     under $XDG_DATA_DIRS (default: scoot)
  --answers-fd N     read answers from inherited file descriptor N
                     (a pipe, a socket or a file), not stdin
  --max-attempts N   at most N login attempts, 1 to 100 (default: 3)

Options for session (every PATH, FILE and SOCKET is absolute):
  --cage PATH        the cage program (default: /usr/bin/cage)
  --greeter PATH     the login screen (default: this program)
  --config FILE      the settings, startup-timeout among them
                     (default: /etc/scoot/greet.toml)
  --log FILE         where each failure is noted
                     (default: /var/lib/scootgreet/fallback.log)
  --journal SOCKET   journald's stream socket: the login screen's stderr
                     and each failure go there as `scootgreet` when it
                     answers (default: /run/systemd/journal/stdout)
  --parent PID       do nothing unless PID started this; the script's own
                     pid, so that no login screen outlives it

Options for greet:
  --config FILE      the settings (default: /etc/scoot/greet.toml)

  -h, --help         this text
  -V, --version      the version

Exit status of login:
  0  greetd accepted the session; it starts when scootgreet exits
  1  the login failed; nothing was started
  2  a usage or setup error, no answer on input, or an unusable
     answer (too long, not UTF-8, a NUL byte)
  3  the connection broke after the session was requested; greetd may
     or may not start it

Exit status of session:
  0  greetd accepted a session; it starts when scootgreet exits
  1  the login screen failed; a text login should follow
  2  a usage error

Exit status of greet:
  0  greetd accepted a session; it starts when scootgreet exits
  1  the screen ended without a login
  2  a usage or setup error: no compositor, no greetd, no session

Docs: https://www.scoot.sh/scootgreet/login/
";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    Login(LoginArgs),
    Session(SessionArgs),
    Greet(GreetArgs),
    /// What `session` starts as its child; not for people (`StageArgs`).
    CageStage(StageArgs),
    /// What `greet` starts as its screen reader; not for people
    /// (`ReaderArgs`).
    ReaderStage(ReaderArgs),
}

#[derive(Debug, PartialEq, Eq)]
pub struct LoginArgs {
    pub user: String,
    pub session: Option<String>,
    pub answers_fd: Option<u32>,
    pub max_attempts: u32,
}

/// The default and the bounds of `--max-attempts`. Every refused attempt
/// is one `pam_faillock` failure, so with `deny = N` a run of N wrong
/// attempts locks the account: 3 against a common `deny = 3` does. The
/// site tells scripts to pass a value below the system's `deny`.
pub const DEFAULT_ATTEMPTS: u32 = 3;
pub const MAX_ATTEMPTS: u32 = 100;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NoCommand,
    /// A word that is not a command. Not echoed: it could be an answer
    /// typed in the wrong place.
    UnknownCommand,
    UnknownFlag(String),
    /// A flag `session` does not take.
    UnknownSessionFlag(String),
    /// A flag `greet` does not take.
    UnknownGreetFlag(String),
    /// A `session` or `greet` path that is not absolute.
    NotAbsolute(&'static str),
    /// A `--parent` that is not a pid.
    BadParent,
    /// A word that is not a flag. Not echoed, for the same reason.
    Positional,
    /// A flag that would carry an answer on argv.
    AnswerOnArgv(String),
    MissingValue(&'static str),
    Repeated(&'static str),
    BadFd(String),
    BadAttempts(String),
    /// An argument that is not UTF-8. Not echoed.
    NotUtf8,
    NoUser,
    EmptyUser,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCommand => write!(f, "no command; try `scootgreet --help`"),
            Self::UnknownCommand => {
                write!(
                    f,
                    "unknown command; the commands are `login`, `session` and `greet`"
                )
            }
            Self::Positional => write!(
                f,
                "unexpected argument (not shown); scootgreet takes only flags after the \
                 command, and answers go on stdin or --answers-fd"
            ),
            Self::UnknownSessionFlag(flag) => write!(
                f,
                "unknown flag `{flag}`; session takes --cage, --greeter, --config, --log and \
                 --parent"
            ),
            Self::UnknownGreetFlag(flag) => {
                write!(f, "unknown flag `{flag}`; greet takes --config")
            }
            Self::BadParent => write!(f, "--parent needs a process id"),
            Self::NotAbsolute(flag) => write!(f, "{flag} needs an absolute path"),
            Self::UnknownFlag(flag) => write!(
                f,
                "unknown flag `{flag}`; login takes --user, --session, --answers-fd and \
                 --max-attempts"
            ),
            Self::AnswerOnArgv(flag) => write!(
                f,
                "`{flag}`: answers are never taken on the command line (any local user can \
                 read it); give them one per line on stdin or --answers-fd"
            ),
            Self::MissingValue(flag) => write!(f, "{flag} needs a value"),
            Self::Repeated(flag) => write!(f, "{flag} given twice"),
            Self::BadFd(value) => write!(f, "--answers-fd `{value}` is not a file descriptor"),
            Self::BadAttempts(value) => write!(
                f,
                "--max-attempts `{value}` is not a number from 1 to {MAX_ATTEMPTS}"
            ),
            Self::NotUtf8 => write!(f, "an argument is not valid UTF-8 (not shown)"),
            Self::NoUser => write!(f, "login needs --user USER"),
            Self::EmptyUser => write!(f, "--user is empty"),
        }
    }
}

/// Flags refused because they would put an answer in argv. The check is a
/// prefix match on the flag's name, so `--password=x` and `--pass x` both
/// land here, and the value is never echoed.
const ANSWER_FLAGS: [&str; 6] = [
    "--pass", "--answer", "--secret", "--otp", "--pin", "--token",
];

/// Parses the process's argv (`argv[0]` included), refusing an argument
/// that is not UTF-8.
pub fn parse_os(argv: Vec<OsString>) -> Result<Command, Error> {
    let argv: Vec<String> = argv
        .into_iter()
        .map(OsString::into_string)
        .collect::<Result<_, _>>()
        .map_err(|_| Error::NotUtf8)?;
    parse(&argv)
}

/// Parses argv (`argv[0]` included).
pub fn parse(argv: &[String]) -> Result<Command, Error> {
    let mut args = argv.iter().skip(1).map(String::as_str);
    match args.next() {
        None => return Err(Error::NoCommand),
        Some("-h" | "--help") => return Ok(Command::Help),
        Some("-V" | "--version") => return Ok(Command::Version),
        Some("login") => {}
        Some("session") => return session_args::parse(args),
        Some(GREET) => return session_args::parse_greet(args),
        Some(CAGE_STAGE) => return session_args::parse_stage(args).map(Command::CageStage),
        Some(READER_STAGE) => return session_args::parse_reader(args).map(Command::ReaderStage),
        Some(other) if other.starts_with('-') => return Err(flag_error(other)),
        Some(_) => return Err(Error::UnknownCommand),
    };
    let mut user = None;
    let mut session = None;
    let mut answers_fd = None;
    let mut max_attempts = None;
    while let Some(arg) = args.next() {
        let (name, attached) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value)),
            _ => (arg, None),
        };
        let mut value = |flag: &'static str| -> Result<String, Error> {
            match attached {
                Some(value) => Ok(value.to_owned()),
                None => args
                    .next()
                    .map(str::to_owned)
                    .ok_or(Error::MissingValue(flag)),
            }
        };
        match name {
            "-h" | "--help" => return Ok(Command::Help),
            "--user" => set(&mut user, value("--user")?, "--user")?,
            "--session" => set(&mut session, value("--session")?, "--session")?,
            "--answers-fd" => {
                let raw = value("--answers-fd")?;
                let fd = parse_fd(&raw)?;
                set(&mut answers_fd, fd, "--answers-fd")?;
            }
            "--max-attempts" => {
                let raw = value("--max-attempts")?;
                let n = match raw.parse::<u32>() {
                    Ok(n) if (1..=MAX_ATTEMPTS).contains(&n) => n,
                    _ => return Err(Error::BadAttempts(raw)),
                };
                set(&mut max_attempts, n, "--max-attempts")?;
            }
            other if other.starts_with('-') => return Err(flag_error(other)),
            _ => return Err(Error::Positional),
        }
    }
    let user = user.ok_or(Error::NoUser)?;
    if user.is_empty() {
        return Err(Error::EmptyUser);
    }
    Ok(Command::Login(LoginArgs {
        user,
        session,
        answers_fd,
        max_attempts: max_attempts.unwrap_or(DEFAULT_ATTEMPTS),
    }))
}

fn set<T>(slot: &mut Option<T>, value: T, flag: &'static str) -> Result<(), Error> {
    if slot.is_some() {
        return Err(Error::Repeated(flag));
    }
    *slot = Some(value);
    Ok(())
}

fn parse_fd(raw: &str) -> Result<u32, Error> {
    match raw.parse::<u32>() {
        // A file descriptor is a non-negative C int.
        Ok(fd) if i32::try_from(fd).is_ok() => Ok(fd),
        _ => Err(Error::BadFd(raw.to_owned())),
    }
}

/// An unknown flag's error, never echoing what follows an `=`.
fn flag_error(arg: &str) -> Error {
    let name = arg.split_once('=').map_or(arg, |(name, _)| name);
    if ANSWER_FLAGS.iter().any(|flag| name.starts_with(flag)) {
        Error::AnswerOnArgv(name.to_owned())
    } else {
        Error::UnknownFlag(name.to_owned())
    }
}
