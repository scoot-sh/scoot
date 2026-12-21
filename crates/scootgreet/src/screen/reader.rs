//! The screen reader the login screen starts: `[screen-reader]` in
//! `greet.toml`, turned on and off with Super+Alt+S, or on from the start.
//!
//! ```toml
//! [screen-reader]
//! start = true                  # on from the first frame (default: false)
//! command = ["orca"]            # what to run (default)
//! ```
//!
//! It runs as this program's child through `scootgreet run-screen-reader`,
//! which asks the kernel to stop it when the login screen ends, then
//! becomes the command: so it never outlives the screen, and no `unsafe`
//! `pre_exec` is needed. It keeps `WAYLAND_DISPLAY` and the session bus,
//! which it reads the screen through; never greetd's socket.

use std::os::unix::process::CommandExt as _;
use std::process::{Child, Command, Stdio};

use rustix::process::{Pid, Signal, getppid, kill_process, set_parent_process_death_signal};

use crate::cli::{READER_STAGE, ReaderArgs};

#[cfg(test)]
mod tests;

/// What is never handed to the screen reader.
const GREETER_ONLY: [&str; 3] = ["GREETD_SOCK", "SCOOTGREET_ALIVE_FD", "SCOOTGREET_TEST_HANG"];

/// The default command: Orca, found on `PATH`.
pub const DEFAULT_COMMAND: &str = "orca";

/// `[screen-reader]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub start: bool,
    pub command: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start: false,
            command: vec![DEFAULT_COMMAND.to_owned()],
        }
    }
}

/// Takes `[screen-reader]` out of `table`; what was wrong goes to `notes`.
pub fn take(table: &mut toml::Table, notes: &mut Vec<String>) -> Settings {
    let mut settings = Settings::default();
    let reader = match table.remove("screen-reader") {
        None => return settings,
        Some(toml::Value::Table(reader)) => reader,
        Some(_) => {
            notes.push("`screen-reader` must be a table, [screen-reader]".to_owned());
            return settings;
        }
    };
    for (key, value) in &reader {
        match key.as_str() {
            "start" => match value.as_bool() {
                Some(on) => settings.start = on,
                None => notes.push("`screen-reader.start` must be true or false".to_owned()),
            },
            "command" => match super::power::settings::argv(value) {
                Some(argv) => settings.command = argv,
                None => notes.push(
                    "`screen-reader.command` must be a list of words, the program first, \
                     like [\"orca\"]"
                        .to_owned(),
                ),
            },
            other => notes.push(format!(
                "unknown setting `screen-reader.{}`",
                other
                    .chars()
                    .take(40)
                    .flat_map(char::escape_default)
                    .collect::<String>()
            )),
        }
    }
    settings
}

/// The running screen reader, if one is.
pub struct Reader {
    settings: Settings,
    child: Option<Child>,
    /// One asked to end and not yet reaped.
    stopping: Option<Child>,
    /// `start` has been acted on.
    began: bool,
}

impl Reader {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            child: None,
            stopping: None,
            began: false,
        }
    }

    /// The first frame is up: starts it when the settings say so, once.
    pub fn begin(&mut self) {
        if !std::mem::replace(&mut self.began, true) && self.settings.start {
            self.start();
        }
    }

    /// Whether it is running (and has not ended by itself).
    pub fn running(&mut self) -> bool {
        match self.child.as_mut().map(Child::try_wait) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.child = None;
                false
            }
            None => false,
        }
    }

    /// Super+Alt+S: on when off, off when on.
    pub fn toggle(&mut self) {
        if self.running() {
            self.stop();
        } else {
            self.start();
        }
    }

    fn start(&mut self) {
        if let Some(mut old) = self.stopping.take()
            && !matches!(old.try_wait(), Ok(Some(_)))
        {
            // Still going since it was asked to end: it ends now.
            let _ = old.kill();
            let _ = old.wait();
        }
        let mut command = Command::new("/proc/self/exe");
        command
            .arg(READER_STAGE)
            .arg(std::process::id().to_string())
            .args(&self.settings.command)
            .current_dir("/")
            .stdin(Stdio::null());
        for name in GREETER_ONLY {
            command.env_remove(name);
        }
        match command.spawn() {
            Ok(child) => {
                crate::say::info(format_args!(
                    "scootgreet: screen reader: started {}",
                    self.settings.command.first().map_or("", String::as_str)
                ));
                self.child = Some(child);
            }
            Err(error) => crate::say::warning(format_args!(
                "scootgreet: screen reader: cannot start: {error}"
            )),
        }
    }

    /// Asks it to end, and reaps it when it has.
    fn stop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let pid = Pid::from_child(&child);
        let _ = kill_process(pid, Signal::TERM);
        crate::say::info(format_args!("scootgreet: screen reader: stopped"));
        // It is reaped by the next look, or by init once this ends: a
        // screen reader slow to go never holds up the screen.
        if !matches!(child.try_wait(), Ok(Some(_))) {
            self.stopping = Some(child);
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Becomes the screen reader. Returns only when that failed: the exit
/// status.
pub fn run(args: &ReaderArgs) -> i32 {
    if let Err(why) = set_parent_process_death_signal(Some(Signal::TERM)) {
        crate::say::warning(format_args!(
            "scootgreet: screen reader: it may outlive the login screen ({why})"
        ));
    }
    // Gone before the line above: nobody would send the signal.
    if getppid().map(|parent| parent.as_raw_nonzero().get()) != Some(args.parent) {
        return 1;
    }
    let Some((program, rest)) = args.argv.split_first() else {
        return 127;
    };
    let error = Command::new(program).args(rest).exec();
    crate::say::warning(format_args!(
        "scootgreet: screen reader: starting {program}: {error}"
    ));
    127
}
