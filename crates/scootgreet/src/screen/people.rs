//! Who the login screen offers to sign in and what each gets, read once at
//! start (`users`, `sessions`, `state`, decided by `choice`), and what it
//! remembers once greetd has a session. The state file is read again just
//! before that write, and only the lines of the person who signed in
//! change: an edit made from another console or over SSH while the screen
//! showed is kept.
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
//! and not replaced. Nor does the session say: everyone gets the machine's
//! last session (`last-session`), else the `session` setting's, and a
//! login there is remembered as the machine's, never as the person's. A
//! chip that turned to a typed name's own session would tell, before any
//! password, that the name is an account that has signed in here.

use std::ffi::OsStr;
use std::path::PathBuf;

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
            crate::say::warning(format_args!("scootgreet: {note}; showing the initials"));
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
    /// greet.toml's `user-list`: off, a login is remembered as the
    /// machine's last session, never as the person's.
    user_list: bool,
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
        // Hidden, nobody's own session is offered: only the machine's
        // last, while it is still installed.
        let anyone = State::default();
        let (shown, wanted) = if config.user_list {
            (&state, config.session.as_deref())
        } else {
            let last = state.last_session().filter(|id| listing.get(id).is_some());
            (&anyone, last.or(config.session.as_deref()))
        };
        let (plan, notes) = choice::plan(
            &accounts,
            &listing,
            shown,
            wanted,
            config.fallback_session.as_deref(),
        );
        log.extend(notes.log);
        let choice = Choice::new(&accounts, &listing, Some(&paths.icons), &mut log);
        for note in &log {
            crate::say::warning(format_args!("scootgreet: {note}"));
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
            user_list: config.user_list,
            chosen,
            state,
            state_path: paths.state,
        };
        (flow, people, notes.setting)
    }

    /// The card's title and avatar while it names the picked person.
    /// The picked person's name as the list shows it, as [`Self::shown`].
    pub fn shown_title(&self, flow: &Flow) -> Option<&str> {
        let chosen = self.chosen.as_ref()?;
        (flow.picked() == Some(chosen.login.as_str())).then_some(chosen.title.as_str())
    }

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

    /// Nobody read from the machine, and the state at `state_path` as it
    /// is now, as the screen reads it at start.
    #[cfg(test)]
    pub fn for_tests(state_path: PathBuf) -> Self {
        Self {
            choice: Choice::none(),
            listed: Vec::new(),
            user_list: true,
            chosen: None,
            state: state::load(&state_path).0,
            state_path,
        }
    }

    fn remember(&mut self, flow: &Flow) {
        let Some((login, id)) = flow.accepted() else {
            return;
        };
        // The file as it is now, not as the screen read it at start: a
        // line deleted meanwhile (the way to move someone to another
        // session) stays deleted, and only this login's lines change.
        // A file that is there and cannot be read is left as it is: saving
        // over it would lose what it holds.
        let (now, note) = match state::reread(&self.state_path) {
            Ok(now) => now,
            Err(why) => {
                crate::say::warning(format_args!(
                    "scootgreet: {why}; the login is not remembered"
                ));
                return;
            }
        };
        if let Some(note) = note {
            crate::say::warning(format_args!("scootgreet: {note}"));
        }
        self.state = now;
        let changed = if self.user_list {
            let listed = self.listed.iter().any(|known| known == login);
            self.state.remember(login, id, listed)
        } else {
            self.state.remember_session(id)
        };
        if !changed {
            return;
        }
        if let Err(why) = state::save(&self.state_path, &self.state) {
            crate::say::warning(format_args!("scootgreet: remembering the login: {why}"));
        }
    }
}
