//! `scootgreet session`'s and `scootgreet greet`'s flags, and the arguments
//! of the child that `session` starts.
//! Every path is absolute: greetd's environment is not a place to look a
//! program up in, and the wrapper script has each path written into it.

use std::path::{Path, PathBuf};

use super::{Command, Error, set};

#[cfg(test)]
mod tests;

/// Where the packages put cage.
const CAGE: &str = "/usr/bin/cage";
const CONFIG: &str = "/etc/scoot/greet.toml";
const LOG: &str = "/var/lib/scootgreet/fallback.log";

/// The command word of the process that becomes cage. `session` runs it as
/// its own child; it is in no help text because nobody else should.
pub const CAGE_STAGE: &str = "run-cage";

/// The command word of the step between the login screen and its screen
/// reader (`screen::reader`): `run-screen-reader PARENT PROGRAM [ARG]...`.
pub const READER_STAGE: &str = "run-screen-reader";

/// What the login screen starts as its screen reader's parent; not for
/// people.
#[derive(Debug, PartialEq, Eq)]
pub struct ReaderArgs {
    /// The login screen's pid, checked against the real parent.
    pub parent: i32,
    /// The screen reader's command.
    pub argv: Vec<String>,
}

/// The command word of the login screen, which the stage has cage run.
pub const GREET: &str = "greet";

#[derive(Debug, PartialEq, Eq)]
pub struct SessionArgs {
    pub cage: PathBuf,
    /// The login screen cage runs; this program when not given.
    pub greeter: Option<PathBuf>,
    pub config: PathBuf,
    pub log: PathBuf,
    /// journald's stream socket, which the login screen's stderr goes to
    /// when it answers (`supervisor::journal`).
    pub journal: PathBuf,
    /// The script's pid, checked against the real parent.
    pub parent: Option<i32>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct GreetArgs {
    pub config: PathBuf,
}

/// `run-cage PARENT CAGE GREETER CONFIG`: what `supervisor::stage` does with them.
#[derive(Debug, PartialEq, Eq)]
pub struct StageArgs {
    /// The supervisor's pid, checked against the real parent.
    pub parent: i32,
    pub cage: PathBuf,
    pub greeter: PathBuf,
    /// For the greeter's `--config`.
    pub config: PathBuf,
}

/// `session`'s flags: [`Command::Session`], or [`Command::Help`] for `-h`.
pub(super) fn parse<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<Command, Error> {
    let (mut cage, mut greeter, mut config, mut log) = (None, None, None, None);
    let mut journal = None;
    let mut parent = None;
    while let Some(arg) = args.next() {
        let (name, attached) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value)),
            _ => (arg, None),
        };
        let (slot, flag) = match name {
            "-h" | "--help" => return Ok(Command::Help),
            "--cage" => (&mut cage, "--cage"),
            "--greeter" => (&mut greeter, "--greeter"),
            "--config" => (&mut config, "--config"),
            "--log" => (&mut log, "--log"),
            "--journal" => (&mut journal, "--journal"),
            "--parent" => {
                let value = attached
                    .or_else(|| args.next())
                    .ok_or(Error::MissingValue("--parent"))?;
                let pid = value.parse().ok().filter(|pid| *pid > 0);
                set(&mut parent, pid.ok_or(Error::BadParent)?, "--parent")?;
                continue;
            }
            other if other.starts_with('-') => {
                return Err(Error::UnknownSessionFlag(other.to_owned()));
            }
            _ => return Err(Error::Positional),
        };
        let value = attached
            .or_else(|| args.next())
            .ok_or(Error::MissingValue(flag))?;
        set(slot, absolute(value, flag)?, flag)?;
    }
    Ok(Command::Session(SessionArgs {
        cage: cage.unwrap_or_else(|| CAGE.into()),
        greeter,
        config: config.unwrap_or_else(|| CONFIG.into()),
        log: log.unwrap_or_else(|| LOG.into()),
        journal: journal.unwrap_or_else(|| crate::supervisor::journal::SOCKET.into()),
        parent,
    }))
}

/// `greet`'s flags: [`Command::Greet`], or [`Command::Help`] for `-h`.
pub(super) fn parse_greet<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<Command, Error> {
    let mut config = None;
    while let Some(arg) = args.next() {
        let (name, attached) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value)),
            _ => (arg, None),
        };
        match name {
            "-h" | "--help" => return Ok(Command::Help),
            "--config" => {
                let value = attached
                    .or_else(|| args.next())
                    .ok_or(Error::MissingValue("--config"))?;
                set(&mut config, absolute(value, "--config")?, "--config")?;
            }
            other if other.starts_with('-') => {
                return Err(Error::UnknownGreetFlag(other.to_owned()));
            }
            _ => return Err(Error::Positional),
        }
    }
    Ok(Command::Greet(GreetArgs {
        config: config.unwrap_or_else(|| CONFIG.into()),
    }))
}

pub(super) fn parse_stage<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<StageArgs, Error> {
    let (Some(parent), Some(cage), Some(greeter), Some(config), None) = (
        args.next(),
        args.next(),
        args.next(),
        args.next(),
        args.next(),
    ) else {
        return Err(Error::UnknownCommand);
    };
    Ok(StageArgs {
        parent: parent.parse().map_err(|_| Error::UnknownCommand)?,
        cage: absolute(cage, "--cage")?,
        greeter: absolute(greeter, "--greeter")?,
        config: absolute(config, "--config")?,
    })
}

pub(super) fn parse_reader<'a>(
    mut args: impl Iterator<Item = &'a str>,
) -> Result<ReaderArgs, Error> {
    let parent = args
        .next()
        .and_then(|pid| pid.parse().ok())
        .ok_or(Error::UnknownCommand)?;
    let argv: Vec<String> = args.map(str::to_owned).collect();
    if argv.first().is_none_or(String::is_empty) {
        return Err(Error::UnknownCommand);
    }
    Ok(ReaderArgs { parent, argv })
}

fn absolute(value: &str, flag: &'static str) -> Result<PathBuf, Error> {
    let path = Path::new(value);
    if path.is_absolute() {
        Ok(path.to_owned())
    } else {
        Err(Error::NotAbsolute(flag))
    }
}
