//! Who the login screen offers to sign in and what each gets, read once at
//! start (`users`, `sessions`, `state`, decided by `choice`), and what it
//! remembers once greetd has a session.
//!
//! The person picked from the list shows as the list shows them: their
//! full name and their AccountsService picture, read once here. A typed name
//! never does: the card shows what was typed and its initials, so nothing on
//! the screen says whether such an account exists.
//!
//! With greet.toml's `user-list = false` the machine's people are not read
//! at all: no row, nobody named or prefilled, no picture loaded and no log
//! line about an account, so neither the screen nor the system log says
//! which accounts exist. The remembered person stays in the state, unused
//! and not replaced; a typed person's remembered session still applies.

use std::ffi::OsStr;
use std::path::PathBuf;

use scoot_rt::print::warn;
use scootui::bound_text::{NAME, bound_text};
use scootui::entry::{Avatar, SecretBuf};

use super::choice::{self, Plan};
use super::config::Config;
use super::flow::Flow;
use super::pick::Choice;
use crate::sessions;
use crate::state::{self, State};
use crate::users::{self, Account, Paths};

/// The picked person, as the card shows them.
pub struct Chosen {
    pub login: String,
    /// Their full name, or their login when it has none.
    pub title: String,
    pub avatar: Avatar,
}

impl Chosen {
    fn new(account: &Account, paths: &Paths) -> Self {
        let (avatar, note) = users::avatar(&paths.icons, account);
        if let Some(note) = note {
            warn(format_args!("scootgreet: {note}; showing the initials"));
        }
        let name = bound_text(&account.name, &NAME);
        let title = if name.trim().is_empty() {
            bound_text(&account.login, &NAME)
        } else {
            name
        };
        Self {
            login: account.login.clone(),
            title,
            avatar,
        }
    }
}

pub struct People {
    /// Who to pick from, and which session.
    pub choice: Choice,
    /// The logins the screen lists: only these are remembered as the last
    /// user.
    listed: Vec<String>,
    chosen: Option<Chosen>,
    state: State,
    state_path: PathBuf,
}

impl People {
    /// Reads the people, the sessions and the state. The flow the screen
    /// starts with, and what is wrong with the `session` setting.
    pub fn load(
        config: &Config,
        data_dirs: Option<&OsStr>,
        hidden: SecretBuf,
    ) -> (Flow, Self, Option<String>) {
        let paths = Paths::from_process();
        let (accounts, mut log) = if config.user_list {
            users::read(&paths)
        } else {
            (Vec::new(), Vec::new())
        };
        let listing = sessions::list(&sessions::Env {
            data_dirs: data_dirs.map(OsStr::to_owned),
            ..sessions::Env::from_process()
        });
        log.extend(listing.notes.iter().cloned());
        let (state, note) = state::load(&paths.state);
        log.extend(note);
        let (plan, notes) = choice::plan(
            &accounts,
            &listing,
            &state,
            config.session.as_deref(),
            config.fallback_session.as_deref(),
        );
        log.extend(notes.log);
        let choice = Choice::new(&accounts, &listing, Some(&paths.icons), &mut log);
        for note in &log {
            warn(format_args!("scootgreet: {note}"));
        }
        let flow = Flow::new(Vec::new(), Vec::new(), hidden);
        let (flow, chosen) = match plan {
            Plan::Closed(why) => (flow.closed(&why), None),
            Plan::Ready { launch, picked } => {
                let flow = flow
                    .with_launch(launch)
                    .with_sessions(choice.commands().to_vec());
                match picked.map(|at| &accounts[at]) {
                    Some(account) => (
                        flow.with_picked(&account.login),
                        Some(Chosen::new(account, &paths)),
                    ),
                    None => (flow, None),
                }
            }
        };
        let people = Self {
            choice,
            listed: accounts.into_iter().map(|account| account.login).collect(),
            chosen,
            state,
            state_path: paths.state,
        };
        (flow, people, notes.setting)
    }

    /// The card's title and avatar while it names the picked person.
    pub fn shown(&mut self, flow: &Flow) -> Option<(&str, &mut Avatar)> {
        let chosen = self.chosen.as_mut()?;
        (flow.picked() == Some(chosen.login.as_str()))
            .then_some((chosen.title.as_str(), &mut chosen.avatar))
    }

    /// greetd has the session: who signed in, and to which session, goes
    /// into the state, and then `announce` tells the supervisor. In that
    /// order: the supervisor stops this process a few seconds after it
    /// hears, which could cut a slow write short. A write that fails is a
    /// line in the system log.
    pub fn accept(&mut self, flow: &Flow, announce: impl FnOnce()) {
        self.remember(flow);
        announce();
    }

    /// Nobody read from the machine, and the state at `state_path`.
    #[cfg(test)]
    pub fn for_tests(state_path: PathBuf) -> Self {
        Self {
            choice: Choice::none(),
            listed: Vec::new(),
            chosen: None,
            state: State::default(),
            state_path,
        }
    }

    fn remember(&mut self, flow: &Flow) {
        let Some((login, id)) = flow.accepted() else {
            return;
        };
        let listed = self.listed.iter().any(|known| known == login);
        if !self.state.remember(login, id, listed) {
            return;
        }
        if let Err(why) = state::save(&self.state_path, &self.state) {
            warn(format_args!("scootgreet: remembering the login: {why}"));
        }
    }
}
