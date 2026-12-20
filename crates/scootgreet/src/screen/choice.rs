//! Who the screen offers to sign in, and which session each person gets:
//! the users, the sessions and the remembered state, decided once at start.
//! Pure, so every case is a test.
//!
//! - **Who.** The last listed user who signed in (the remembered state),
//!   when they are still listed; else the only listed user; else nobody,
//!   and the screen asks for a name as it does with no list. Several users
//!   and nothing remembered pick nobody: the screen does not guess.
//! - **Which session.** A user's last session when it is still installed;
//!   else greet.toml's `session`; else `scoot`; else the first found.
//! - **No session at all.** greet.toml's `fallback-session` command when it
//!   is set. Without it nothing can be started: the screen says so, names
//!   the directories it searched, and Escape leaves for the text login.

use std::path::{Path, PathBuf};

use crate::session;
use crate::sessions::{Listing, searched_text};
use crate::state::State;
use crate::users::Account;

#[cfg(test)]
mod tests;

/// What greetd is asked to start for one person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// The session's id, for the remembered state; `None` for the
    /// fallback command, which is no listed session.
    pub id: Option<String>,
    pub cmd: Vec<String>,
    pub env: Vec<String>,
}

/// The command for each person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    default: Command,
    /// Whoever's remembered session is not the default.
    by_user: Vec<(String, Command)>,
}

impl Launch {
    /// The command for anyone the state does not remember.
    pub fn default_command(&self) -> &Command {
        &self.default
    }

    pub fn for_user(&self, login: &str) -> &Command {
        self.by_user
            .iter()
            .find(|(who, _)| who == login)
            .map_or(&self.default, |(_, command)| command)
    }
}

/// What the screen starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    Ready {
        launch: Launch,
        /// The listed user the screen names at once.
        picked: Option<usize>,
    },
    /// Nothing can be started: the screen says this and takes no login.
    Closed(String),
}

/// What [`plan`] has to say besides the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notes {
    /// About a setting, for the screen as well as the system log: the
    /// `session` named is not installed.
    pub setting: Option<String>,
    /// For the system log only.
    pub log: Vec<String>,
}

/// The plan, and what to say about it.
pub fn plan(
    users: &[Account],
    listing: &Listing,
    state: &State,
    wanted: Option<&str>,
    fallback: Option<&str>,
) -> (Plan, Notes) {
    let mut notes = Notes::default();
    let command = |id: &str| {
        listing.get(id).map(|offered| Command {
            id: Some(offered.id.clone()),
            cmd: offered.cmd.clone(),
            env: offered.env.clone(),
        })
    };
    if let Some(name) = wanted
        && listing.get(name).is_none()
        && !listing.sessions.is_empty()
    {
        notes.setting = Some(format!("session \"{name}\" is not installed"));
    }
    let default = wanted
        .and_then(command)
        .or_else(|| command(session::DEFAULT))
        .or_else(|| {
            listing
                .sessions
                .first()
                .and_then(|first| command(&first.id))
        });
    let default = match (default, fallback) {
        (Some(default), _) => default,
        (None, Some(fallback)) => {
            notes
                .log
                .push("no session installed; starting fallback-session".to_owned());
            Command {
                id: None,
                cmd: vec![fallback.to_owned()],
                env: vec!["XDG_SESSION_TYPE=wayland".to_owned()],
            }
        }
        (None, None) => {
            let all = searched_text(&listing.searched);
            notes
                .log
                .push(format!("no session installed; looked in {all}"));
            return (Plan::Closed(closed_text(listing)), notes);
        }
    };
    let by_user = state
        .sessions()
        .filter(|(_, id)| default.id.as_deref() != Some(*id))
        .filter_map(|(login, id)| Some((login.to_owned(), command(id)?)))
        .collect();
    let picked = state
        .last_user()
        .and_then(|last| users.iter().position(|user| user.login == last))
        .or((users.len() == 1).then_some(0));
    (
        Plan::Ready {
            launch: Launch { default, by_user },
            picked,
        },
        notes,
    )
}

/// What the screen says when no session can be started: the data
/// directories searched (each one's `wayland-sessions`), the first two by
/// name and the rest counted, so that it fits the card's two-line row
/// with the way out. The system log names every directory in full.
pub fn closed_text(listing: &Listing) -> String {
    let data: Vec<&Path> = listing
        .searched
        .iter()
        .map(|dir| dir.parent().unwrap_or(dir))
        .collect();
    let named: Vec<PathBuf> = data.iter().take(2).map(|dir| dir.to_path_buf()).collect();
    let mut text = String::from("No session installed in ");
    match data.len() {
        0..=2 => text.push_str(&searched_text(&named).replace(" and ", " or ")),
        more => {
            text.push_str(&format!("{}, {}", named[0].display(), named[1].display()));
            text.push_str(&format!(" or {} more", more - 2));
        }
    }
    text.push_str(". Press Escape for a text login.");
    text
}
