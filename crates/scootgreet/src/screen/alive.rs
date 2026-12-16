//! Telling the supervisor that the login screen is up (`supervisor` says
//! what it makes of it): a byte once the first frame is on screen, one every
//! [`BEAT`] after, and the last once greetd has a session.
//!
//! Started by hand, with no supervisor, there is nobody to tell and nothing
//! wakes for it.

use std::fs::File;
use std::io::Write as _;
use std::time::{Duration, Instant};

use crate::fd;
use crate::supervisor::stage::ALIVE_FD;
use crate::supervisor::watch::{ACCEPTED, HEARTBEAT};

/// A third of what the supervisor allows between two.
const BEAT: Duration = Duration::from_secs(HEARTBEAT.as_secs() / 3);
/// Any byte but [`ACCEPTED`].
const HERE: u8 = b'+';

pub struct Alive {
    signs: Option<File>,
    /// When the next byte is due, once the first frame is up.
    due: Option<Instant>,
}

impl Alive {
    /// The supervisor's descriptor, from the environment. Before anything
    /// else is opened (`fd::adopt`).
    pub fn from_process() -> Result<Self, String> {
        let signs = match std::env::var(ALIVE_FD) {
            Err(std::env::VarError::NotPresent) => None,
            Err(error) => return Err(format!("{ALIVE_FD}: {error}")),
            Ok(number) => {
                let number = number
                    .parse()
                    .map_err(|_| format!("{ALIVE_FD} is not a file descriptor"))?;
                Some(fd::adopt(number).map_err(|error| format!("{ALIVE_FD}: {error:?}"))?)
            }
        };
        Ok(Self { signs, due: None })
    }

    /// Nobody to tell.
    pub fn alone() -> Self {
        Self {
            signs: None,
            due: None,
        }
    }

    /// The first frame is on screen. Again changes nothing.
    pub fn shown(&mut self, now: Instant) {
        if self.due.is_none() {
            self.beat(now);
        }
    }

    /// When to call [`Self::tick`].
    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    pub fn tick(&mut self, now: Instant) {
        if self.due.is_some_and(|due| now >= due) {
            self.beat(now);
        }
    }

    /// greetd has a session to start.
    pub fn accepted(&mut self) {
        self.write(ACCEPTED);
        self.due = None;
    }

    fn beat(&mut self, now: Instant) {
        self.write(HERE);
        self.due = self.signs.is_some().then(|| now + BEAT);
    }

    fn write(&mut self, byte: u8) {
        // A supervisor that is gone takes cage, and so this, with it.
        if let Some(signs) = &mut self.signs {
            let _ = signs.write_all(&[byte]);
        }
    }
}
