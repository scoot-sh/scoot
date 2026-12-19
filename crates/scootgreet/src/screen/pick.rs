//! What a person picks on the login screen: who signs in (the auth kit's
//! user picker, drawn as the card's row with its menu, `users_row`) and
//! which session starts (the kit's session chip, leading the power row in
//! its corner, `power::row`). The kit's `UserPicker` and `SessionPicker`
//! hold what shows; [`Flow`] holds what counts, and the pickers follow it
//! ([`Choice::follow`]) so the two never disagree on screen.
//!
//! - **Who.** With two or more people listed (`users`), the row names the
//!   one the screen signs in next: the remembered person, one picked, or
//!   "Other…" for a typed name. Picking someone hands their login to
//!   [`Flow::choose`], which cancels the login under way and begins
//!   theirs. With one person or none there is no row: the card names the
//!   one, or asks for a name, as before.
//! - **Which session.** With two or more installed, the chip names the
//!   session of whoever signs in next ([`Flow::session_id`]); picking one
//!   hands it to [`Flow::choose_session`], which greetd then starts and
//!   the state remembers for them. With one there is no chip, and with
//!   none it says so and offers nothing.

use std::path::Path;

use scootui::entry::{PickerMode, Pickers, SessionPicker, Stop, StopKind, UserPicker};

use super::choice::Command;
use super::flow::Flow;
use crate::sessions::Listing;
use crate::users::{self, Account};

pub mod overlay;
pub mod users_row;

#[cfg(test)]
mod tests;

/// How many people the open menu shows before it scrolls, and on an
/// output shorter than 900 px (brief §1.9).
pub const ROWS: usize = 5;
pub const ROWS_COMPACT: usize = 4;

pub struct Choice {
    pub pickers: Pickers,
    /// Each installed session, in the chip's order.
    sessions: Vec<Command>,
}

impl Choice {
    /// The people listed (each with their picture from `icons`, when one
    /// loads) and the sessions installed. Pictures that do not load are
    /// lines in `notes`.
    pub fn new(
        accounts: &[Account],
        listing: &Listing,
        icons: Option<&Path>,
        notes: &mut Vec<String>,
    ) -> Self {
        let mut people = if accounts.len() >= 2 {
            UserPicker::listed(
                accounts
                    .iter()
                    .map(|account| (account.login.as_str(), account.name.as_str())),
            )
        } else {
            UserPicker::typed()
        };
        if let Some(icons) = icons {
            // By login: the picker lists a login once, however often it is
            // in /etc/passwd.
            for user in people.users_mut() {
                let Some(account) = accounts.iter().find(|a| a.login == user.login()) else {
                    continue;
                };
                let (avatar, note) = users::avatar(icons, account);
                *user.avatar_mut() = avatar;
                notes.extend(note.map(|note| format!("{}: {note}", account.login)));
            }
        }
        people.set_rows_shown(ROWS);
        let picker = SessionPicker::new(listing.sessions.iter().map(|s| s.name.as_str()));
        // As many as the chip keeps (`MAX_SESSIONS`), in its order.
        let sessions = listing
            .sessions
            .iter()
            .take(picker.names().len())
            .map(|offered| Command {
                id: Some(offered.id.clone()),
                cmd: offered.cmd.clone(),
                env: offered.env.clone(),
            })
            .collect();
        Self {
            pickers: Pickers::new(people, picker),
            sessions,
        }
    }

    /// Nothing to pick: no row, no chip.
    #[cfg(test)]
    pub fn none() -> Self {
        Self {
            pickers: Pickers::default(),
            sessions: Vec::new(),
        }
    }

    /// Whether the card's row lists people to pick from: two or more, told
    /// apart on screen (a list whose rows would look alike is held back,
    /// and the name is typed).
    pub fn users_shown(&self) -> bool {
        let users = &self.pickers.users;
        users.mode() == PickerMode::Menu && users.users().len() >= 2
    }

    /// Whether the chip offers a choice: two or more sessions.
    #[cfg(test)]
    pub fn sessions_live(&self) -> bool {
        self.pickers.sessions.is_live()
    }

    /// Who entry `index` of the menu is: `Some(login)`, or `None` for
    /// "Other…"; `None` past the last.
    pub fn person(&self, index: usize) -> Option<Option<&str>> {
        let users = self.pickers.users.users();
        match users.get(index) {
            Some(user) => Some(Some(user.login())),
            None => (index == users.len()).then_some(None),
        }
    }

    /// What greetd starts for session `index`.
    #[cfg(test)]
    pub fn session(&self, index: usize) -> Option<&Command> {
        self.sessions.get(index)
    }

    /// What greetd starts for each session, in the chip's order.
    pub fn commands(&self) -> &[Command] {
        &self.sessions
    }

    /// The pickers show what `flow` signs in next: its person (or
    /// "Other…"), and their session. Whether either changed.
    pub fn follow(&mut self, flow: &Flow) -> bool {
        let mut changed = false;
        if self.users_shown() {
            let users = self.pickers.users.users();
            let want = flow
                .chosen_person()
                .and_then(|login| users.iter().position(|user| user.login() == login))
                .unwrap_or(users.len());
            if want != self.pickers.users.chosen() {
                let open = self.pickers.users.is_open();
                self.pickers.users.pick(want);
                if open {
                    self.pickers.users.open();
                }
                changed = true;
            }
        }
        let want = flow.session_id().and_then(|id| {
            self.sessions
                .iter()
                .position(|session| session.id.as_deref() == Some(id))
        });
        if let Some(want) = want
            && want != self.pickers.sessions.current()
        {
            self.pickers.sessions.set_current(want);
            changed = true;
        }
        changed
    }

    /// The row's stop in the focus chain: on while it lists people and the
    /// screen takes a login.
    pub fn user_stop(&self, takes_login: bool) -> Stop {
        Stop {
            enabled: self.users_shown() && takes_login,
            open: self.pickers.users.is_open(),
            ..Stop::new(StopKind::UserPicker)
        }
    }

    /// The chip's: on while it offers a choice and the screen takes a login.
    pub fn session_stop(&self, takes_login: bool) -> Stop {
        let stop = self.pickers.sessions.stop();
        Stop {
            enabled: stop.enabled && takes_login,
            ..stop
        }
    }
}
