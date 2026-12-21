//! What the login screen is doing: one field at a time, the username first
//! and then whatever PAM asks, over the same conversation `scootgreet
//! login` drives. It owns the conversation and what is typed, and knows
//! nothing of Wayland or of the socket ([`Wire`]), so every order of keys,
//! answers and failures is a test.
//!
//! **Nobody is stuck.** Every failure leads back to a field, or ends the
//! program, and the text login follows (`supervisor`):
//!
//! - A refusal leads to the next prompt once its wait is over, and an error
//!   from greetd to the username.
//! - A login service that goes away is reached again, and the login it
//!   interrupted goes on. Escape drops that login, also while the service is
//!   away, and Shift+Tab goes back to the username with the name kept. A name whose login breaks the connection [`LOSSES_PER_NAME`] times
//!   in a row is dropped too, which leaves an empty username field, and
//!   [`MAX_LOSSES`] losses in a row, whoever signs in, end the program.
//!   Only a service that cannot be reached at all is tried for ever: the
//!   text login needs the same one.
//! - A login service that owes an answer is waited for, since PAM may be slow
//!   for a reason. After [`QUIET`] without a word the screen says so and
//!   Escape ends the program; after [`GIVE_UP`] it ends by itself.
//! - Messages without end are cut off (`conversation::MAX_NOTICES`).
//!
//! **One wording for every refusal.** A typed username may not exist, so a
//! refusal always says the same, waits the same, and from the third on
//! counts down the same. greetd's own description of it goes nowhere.
//!
//! **What is typed ahead.** Between a refusal, or a username, and the next
//! prompt a person goes on typing. That text is kept for a prompt that is
//! the plain hidden "Password" and dropped for anything else: a password
//! must never land in a field that shows it, or answer another question.
//!
//! **Secrets.** A hidden answer is typed into locked pages and wiped when it
//! is sent, when Escape leaves it, and when nobody types for a while; an
//! answer PAM asks to show is on the screen and in ordinary memory, and is
//! wiped the same.

use std::time::{Duration, Instant};

use scootui::auth_screen::input::{KeyAction, KeyTarget};
use scootui::bound_text::{
    GREET_MAX_MESSAGES, GREETER_MESSAGE, NAME, bound_text, bound_text_into, prompt_label_into,
};
use scootui::entry::{
    Entry, FAILED, FAILED_TYPED_NAME, LOCKOUT_OVER, MessageKind, PasswordEntry, PasswordFieldState,
    SIGNING_IN, STILL_CHECKING, SecretBuf,
};
use scootui::surface::auth::{BUSY_DELAY_MS, BUSY_STOP_MS};

use crate::greetd::conversation::{Conversation, Login, Next, Reason};
use crate::greetd::frame::{Request, Response};
use crate::greetd::secret::MAX_ANSWER;

use super::choice::{Command, Launch};

#[cfg(test)]
mod choose_tests;
#[cfg(test)]
mod people_tests;
#[cfg(test)]
mod tests;

/// The login service went away, or was never there.
pub const OFFLINE: &str = "Login service unavailable. Trying again… Ctrl+Alt+F2 for a text login.";
/// greetd answered with an error that is not a refusal.
pub const SERVICE_ERROR: &str =
    "The login service reported an error. Try again, or Ctrl+Alt+F2 for a text login.";
/// The password was right and the session did not start.
pub const NOT_STARTED: &str = "Signed in, but your session did not start. Try again.";
/// After a message that asks for a finger.
const FINGER: &str = "Or wait to type your password.";
/// Escape or Shift+Tab was pressed while greetd had the turn: the screen
/// goes back once PAM is done.
pub const GOING_BACK: &str = "Going back once this check is done.";
/// The card's title until it names someone.
pub const TITLE: &str = "Sign in";
/// What the closed field says when no session is installed.
pub const CLOSED_PROMPT: &str = "No session to start";

/// greetd owes an answer and has said nothing for a while. greetd answers
/// nobody else meanwhile, so the text login may have to wait for it too;
/// another console does not.
pub const UNANSWERED: &str =
    "The login service isn't answering. Press Escape for a text login, or Ctrl+Alt+F2.";
/// The login of the name typed broke the connection again and again.
pub const DROPPED: &str = "The login service stopped while signing in. Type your username again.";

/// How long greetd may say nothing before the screen says so and Escape ends
/// it. PAM's usual waits are over by then: a fail delay takes 2 s, a
/// security key's touch and a `pam_fprintd` try 30 s each.
pub const QUIET: Duration = Duration::from_secs(45);
/// Under the `test-support` feature only, what the integration tests set
/// to wait less than [`QUIET`]. The shipped build never has the feature,
/// so it neither reads nor holds the name.
#[cfg(feature = "test-support")]
pub const QUIET_FOR_TESTS: &str = "SCOOTGREET_TEST_QUIET_MS";
/// The same at a fingerprint reader, whose time can be set longer. The screen
/// says what to do there until then.
const QUIET_FINGER: Duration = Duration::from_secs(120);
/// How long greetd may take to ask or decide, whatever it says meanwhile.
/// Past the longest wait known: SSSD's client gives its service 5 minutes
/// (`SSS_CLI_SOCKET_TIMEOUT`), systemd-homed 2.
pub const GIVE_UP: Duration = Duration::from_secs(6 * 60);
/// Connections lost in a row in one name's login before the name is dropped.
pub const LOSSES_PER_NAME: u32 = 3;

/// [`QUIET`].
#[cfg(not(feature = "test-support"))]
fn quiet() -> Duration {
    QUIET
}

/// [`QUIET`], or the milliseconds [`QUIET_FOR_TESTS`] names, read once.
#[cfg(feature = "test-support")]
fn quiet() -> Duration {
    static SET: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();
    *SET.get_or_init(|| {
        std::env::var(QUIET_FOR_TESTS)
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(QUIET, Duration::from_millis)
    })
}
/// Connections lost in a row, with no login decided in between, before the
/// text login's turn: two names' worth.
pub const MAX_LOSSES: u32 = 2 * LOSSES_PER_NAME;

/// How long until the next try at a login service that is gone.
pub const RECONNECT: Duration = Duration::from_secs(2);
/// A wait longer than this is shown as a countdown with the field closed;
/// a shorter one leaves it open, and what is typed is kept.
const SHORT_WAIT: Duration = Duration::from_secs(2);
/// The longest username typed, in bytes.
const MAX_USERNAME: usize = 256;
/// About what two lines under the field hold, in characters: older messages
/// are dropped so that the newest always shows.
const ROOM: usize = 100;

const BUSY: Duration = Duration::from_millis(BUSY_DELAY_MS as u64);
const SLOW: Duration = Duration::from_millis(BUSY_STOP_MS as u64);

/// The way to greetd. An error means the connection is of no more use.
pub trait Wire {
    fn send(&mut self, request: Request<'_>) -> Result<(), Broken>;
    /// Sends `answer` in its own frame and wipes that frame.
    fn answer(&mut self, answer: &[u8]) -> Result<(), Broken>;
}

/// The connection to greetd cannot be used any more. Said where it is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Broken;

/// What the card is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Asking who. `closing`: the login left behind is still being
    /// cancelled, and `go` says Enter was pressed meanwhile.
    Username {
        closing: bool,
        go: bool,
    },
    /// greetd has the turn. `answered`: PAM has had an answer in this
    /// attempt, so nothing typed now is for it.
    Waiting {
        since: Instant,
        answered: bool,
    },
    /// PAM asks.
    Prompt {
        echo: bool,
    },
    /// Refused, until then; `again`: the same person is asked again after.
    Refused {
        until: Instant,
        long: bool,
        again: bool,
    },
    /// No login service; the next try is then.
    Offline {
        retry_at: Instant,
    },
    Done(Ending),
    /// Nothing can be started here (no session installed): the field stays
    /// closed, and Escape leaves for the text login.
    Closed,
}

/// How the screen ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// greetd has the session.
    Accepted,
    /// The connection broke while greetd was starting the session: it may
    /// have, and it starts one only once the greeter is gone.
    Unknown,
    /// No login can be had here: the text login's turn.
    GaveUp(&'static str),
}

/// The message row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row<'a> {
    Empty,
    Line(MessageKind, &'a str),
    /// Closed for this long.
    Countdown {
        left_ms: u32,
    },
}

/// What is typed into, for the painter.
#[derive(Debug, Clone, Copy)]
pub enum Field<'a> {
    Plain(&'a Entry),
    Hidden(&'a PasswordEntry<SecretBuf>),
}

/// Where what is typed goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Username,
    Shown,
    Hidden,
}

/// Everything but the conversation, so that what it hands out (borrowed from
/// it) can be taken in here.
struct Card {
    stage: Stage,
    username: Entry,
    hidden: PasswordEntry<SecretBuf>,
    shown: Entry,
    /// Enter was pressed on text typed ahead.
    go: bool,
    /// Escape or Shift+Tab was pressed while greetd had the turn: back to
    /// the username once it answers (`Flow::back`).
    back: bool,
    /// The username field holds a person picked from the list, not a typed
    /// name ([`Flow::choose`]): their login is the picked one's.
    pick: bool,
    /// A back was asked for while the username field held the screen's
    /// name (the remembered or picked person's), not one typed: once the
    /// back happens the field is emptied, so a name typed then is not
    /// added to theirs.
    forget_name: bool,
    /// Someone was picked while greetd had the turn: once the card is back
    /// at the username, their login begins.
    enter_after_back: bool,
    /// The prompt's label, bounded.
    prompt: String,
    /// PAM's messages in this attempt, oldest first, bounded.
    notes: Vec<String>,
    /// What the row says, and how; empty for nothing.
    said: String,
    kind: MessageKind,
    /// `said` is about something over: the next key takes it away.
    stale: bool,
    /// The last attempt was refused and nothing was typed since.
    refused: bool,
    /// Who the card names, bounded.
    name: String,
    /// `name` was picked from the list, not typed: a refusal can say the
    /// password was wrong, since the account is known to be there.
    picked: bool,
    /// PAM's message has been taken in and greetd waits to hear so.
    owes_ack: bool,
    /// The conversation ended: make it ready for another.
    ended: bool,
    /// The connection is of no more use.
    broken: bool,
    /// When greetd was asked what it has not decided yet, and when it last
    /// said anything: of meaning only while it owes an answer
    /// ([`Card::owed`]).
    asked: Instant,
    heard: Instant,
    /// Connections lost since a login was last decided, and those of the
    /// name's own login.
    losses: u32,
    name_losses: u32,
    /// The name was dropped for its losses: said once greetd is back.
    dropped: bool,
    last_key: Option<Instant>,
}

pub struct Flow {
    conversation: Conversation,
    card: Card,
    /// Each person's session, when the screen knows more than one command.
    launch: Option<Launch>,
    /// The installed sessions, in the chip's order ([`Flow::choose_session`]).
    sessions: Vec<Command>,
    /// A session chosen on the screen ([`Flow::choose_session`]).
    chosen: Option<Chosen>,
    /// Whose the chosen session is, unless it is anyone's: its room made
    /// once, so that choosing allocates nothing.
    chosen_for: String,
    /// A session was chosen since greetd was last given the command: it is
    /// given with greetd's next answer, before it can start anything.
    command_stale: bool,
}

/// A session chosen on the screen: an index into `Flow::sessions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Chosen {
    at: usize,
    /// Chosen before anyone was named: whoever is named gets it, until
    /// another is chosen. Otherwise it is `Flow::chosen_for`'s only.
    anyone: bool,
}

impl Flow {
    /// Asking who, with greetd not reached yet: [`Self::connected`] or
    /// [`Self::offline`] comes next. `hidden` is where a password goes.
    pub fn new(cmd: Vec<String>, env: Vec<String>, hidden: SecretBuf) -> Self {
        let login = Login {
            username: String::new(),
            cmd,
            env,
        };
        let now = Instant::now();
        Self {
            // PAM and the wait between refusals bound the attempts here.
            conversation: Conversation::new(login, u32::MAX),
            card: Card {
                stage: Stage::Username {
                    closing: false,
                    go: false,
                },
                username: Entry::new(MAX_USERNAME),
                hidden: PasswordEntry::new(hidden),
                shown: Entry::new(MAX_ANSWER),
                go: false,
                back: false,
                pick: false,
                forget_name: false,
                enter_after_back: false,
                prompt: String::new(),
                notes: Vec::with_capacity(GREET_MAX_MESSAGES + 1),
                said: String::new(),
                kind: MessageKind::Info,
                stale: false,
                refused: false,
                name: String::new(),
                picked: false,
                owes_ack: false,
                ended: false,
                broken: false,
                asked: now,
                heard: now,
                losses: 0,
                name_losses: 0,
                dropped: false,
                last_key: None,
            },
            launch: None,
            sessions: Vec::new(),
            chosen: None,
            chosen_for: String::with_capacity(MAX_USERNAME),
            command_stale: false,
        }
    }

    /// The installed sessions, in the chip's order: what
    /// [`Self::choose_session`] picks from.
    pub fn with_sessions(mut self, sessions: Vec<Command>) -> Self {
        self.sessions = sessions;
        self
    }

    /// Starts each login with its person's session.
    pub fn with_launch(mut self, launch: Launch) -> Self {
        self.launch = Some(launch);
        self
    }

    /// Names `login`, picked from the list, at once: once greetd is reached
    /// its login begins, and the field asks PAM's first question. Escape
    /// goes back to a typed name, the field empty.
    pub fn with_picked(mut self, login: &str) -> Self {
        self.card.username.clear();
        let _ = self.card.username.insert_text(login);
        self.card.name = bound_text(login, &NAME);
        if self.card.name.is_empty() {
            self.card.name.push('?');
        }
        self.card.picked = true;
        self.card.pick = true;
        self.conversation.restart(login);
        self
    }

    /// Takes no login: `why` stays on the screen, the field stays closed,
    /// and Escape ends the screen for the text login.
    pub fn closed(mut self, why: &str) -> Self {
        self.card.stage = Stage::Closed;
        self.card.say(MessageKind::Warning, why, false);
        self
    }

    /// Whether the screen takes no login ([`Self::closed`]).
    pub fn is_closed(&self) -> bool {
        self.card.stage == Stage::Closed
    }

    /// The login picked from the list, while the card names them.
    pub fn picked(&self) -> Option<&str> {
        (self.card.picked && self.names_someone()).then(|| self.conversation.username())
    }

    /// The person picked from the list who signs in next: the one the card
    /// names, or one picked while greetd still had the turn. `None` for a
    /// typed name or none: the list's "Other…".
    pub fn chosen_person(&self) -> Option<&str> {
        self.card
            .pick
            .then(|| self.card.username.text().trim())
            .filter(|login| !login.is_empty())
    }

    /// Someone picked from the list (`Some` login), or "Other…" (`None`).
    /// The login under way, if any, is cancelled as Shift+Tab cancels it,
    /// and the picked person's begins as if their name had been entered:
    /// the field asks what PAM asks them. While greetd has the turn (PAM
    /// checking an answer, or waiting for a finger) the cancel waits for its
    /// answer, as Shift+Tab's does, and their login begins after; a login
    /// that succeeds meanwhile goes on. "Other…" leaves the username asked
    /// for, the field empty. Picking whoever is already picked changes
    /// nothing.
    pub fn choose(&mut self, wire: &mut impl Wire, who: Option<&str>, now: Instant) {
        if matches!(self.card.stage, Stage::Done(_) | Stage::Closed) || who == self.chosen_person()
        {
            return;
        }
        self.card.enter_after_back = false;
        self.card.forget_name = false;
        self.card.username.clear();
        if let Some(login) = who {
            let _ = self.card.username.insert_text(login);
        }
        match self.card.stage {
            Stage::Prompt { .. } | Stage::Refused { .. } => {
                self.back(wire, KeyAction::Previous, now);
            }
            Stage::Waiting { .. } => {
                // Enter typed ahead is superseded, as by Shift+Tab.
                self.card.go = false;
                self.card.set_back(true);
                self.card.pick = who.is_some();
                self.card.enter_after_back = who.is_some();
                return;
            }
            _ => {}
        }
        self.card.pick = who.is_some();
        match self.card.stage {
            Stage::Username { closing: false, .. } if who.is_some() => {
                self.enter_username(wire, now);
            }
            Stage::Username { closing: true, .. } => {
                self.card.stage = Stage::Username {
                    closing: true,
                    go: who.is_some(),
                };
            }
            // No login service (or it went while the cancel was sent): who
            // is named, for when it is back (`connected`).
            Stage::Offline { .. } => {
                self.card.wipe();
                self.card.name.clear();
                self.card.picked = false;
                self.card.name_losses = 0;
                if let Some(login) = who {
                    self.card.name = bound_text(login, &NAME);
                    if self.card.name.is_empty() {
                        self.card.name.push('?');
                    }
                    self.card.picked = true;
                }
                self.restart();
            }
            _ => {}
        }
    }

    /// Whether who signs in can still be chosen: not once the screen is
    /// done, or closed.
    pub fn takes_choice(&self) -> bool {
        !matches!(self.card.stage, Stage::Done(_) | Stage::Closed)
    }

    /// Whether the session can still be chosen: not once greetd is
    /// starting one either.
    pub fn takes_session(&self) -> bool {
        self.takes_choice() && !self.conversation.start_pending()
    }

    /// Session `at` (of [`Self::with_sessions`]) for whoever signs in next:
    /// the one the card names or is about to, or, with nobody named yet,
    /// whoever is named, until another session is chosen. greetd starts it
    /// for them, and it is remembered with them once it does. It holds
    /// through a wrong password; picking another person shows theirs.
    /// False, and nothing changes, past the last session or once greetd
    /// has been asked to start one (or the screen takes no login).
    /// Allocates nothing: greetd is given the command with its next answer.
    pub fn choose_session(&mut self, at: usize) -> bool {
        if matches!(self.card.stage, Stage::Done(_) | Stage::Closed)
            || self.conversation.start_pending()
            || at >= self.sessions.len()
        {
            return false;
        }
        let mut whom = std::mem::take(&mut self.chosen_for);
        whom.clear();
        let who = self.who();
        whom.push_str(who.unwrap_or(""));
        let anyone = who.is_none();
        self.chosen_for = whom;
        self.chosen = Some(Chosen { at, anyone });
        self.command_stale = true;
        true
    }

    /// The id of the session whoever signs in next starts (`None` for the
    /// fallback command, which is no listed session).
    pub fn session_id(&self) -> Option<&str> {
        let command = match (self.chosen_session(), self.who()) {
            (Some((command, anyone)), who)
                if anyone || who.is_some_and(|w| w == self.chosen_for) =>
            {
                Some(command)
            }
            (_, who) => self.launch.as_ref().map(|launch| match who {
                Some(who) => launch.for_user(who),
                None => launch.default_command(),
            }),
        };
        command.and_then(|command| command.id.as_deref())
    }

    /// The session chosen on the screen, and whether it is anyone's.
    fn chosen_session(&self) -> Option<(&Command, bool)> {
        let chosen = self.chosen?;
        Some((self.sessions.get(chosen.at)?, chosen.anyone))
    }

    /// Who signs in next: a person picked, else the one the card names.
    fn who(&self) -> Option<&str> {
        self.chosen_person()
            .or_else(|| self.names_someone().then(|| self.conversation.username()))
    }

    /// Once greetd has the session: whose, and which listed session it is
    /// (`None` for a command that is none).
    pub fn accepted(&self) -> Option<(&str, Option<&str>)> {
        if self.ending() != Some(Ending::Accepted) {
            return None;
        }
        let login = self.conversation.username();
        let id = self
            .command_for(login)
            .and_then(|command| command.id.as_deref());
        Some((login, id))
    }

    /// greetd is reachable. Cancels what an earlier greeter left there, and
    /// takes up the login a broken connection interrupted.
    pub fn connected(&mut self, wire: &mut impl Wire, now: Instant) {
        if self.is_closed() {
            return;
        }
        self.card.hush();
        if self.card.name.is_empty() {
            self.card.ask_who();
            if std::mem::take(&mut self.card.dropped) {
                self.card.say(MessageKind::Warning, DROPPED, true);
            }
        } else {
            self.begin(wire, now);
        }
    }

    /// greetd is gone, or could not be reached.
    pub fn offline(&mut self, now: Instant) {
        self.card.back = false;
        if matches!(self.card.stage, Stage::Done(_) | Stage::Closed) {
            return;
        }
        self.card.wipe();
        if self.conversation.start_pending() {
            self.card.stage = Stage::Done(Ending::Unknown);
            return;
        }
        // A try that did not reach it is no loss.
        if !matches!(self.card.stage, Stage::Offline { .. }) {
            self.card.losses = self.card.losses.saturating_add(1);
            if self.card.losses >= MAX_LOSSES {
                self.card.stage =
                    Stage::Done(Ending::GaveUp("greetd keeps closing the connection"));
                return;
            }
            if !self.card.name.is_empty() {
                self.card.name_losses += 1;
            }
        }
        // An Enter on a username waiting for the connection goes ahead when
        // there is one, and so does a person picked while greetd had the
        // turn.
        if let Stage::Username { go: true, .. } = self.card.stage {
            self.card.name = bound_text(self.card.username.text().trim(), &NAME);
            self.card.picked = self.card.pick;
        } else if std::mem::take(&mut self.card.enter_after_back) {
            self.card.name = bound_text(self.card.username.text().trim(), &NAME);
            self.card.picked = true;
            self.card.pick = true;
            self.card.name_losses = 0;
        }
        if self.card.name_losses >= LOSSES_PER_NAME {
            self.card.drop_name();
            self.card.dropped = true;
        }
        self.restart();
        self.card.notes.clear();
        self.card.say(MessageKind::Warning, OFFLINE, true);
        self.card.stage = Stage::Offline {
            retry_at: now + RECONNECT,
        };
    }

    /// When to try greetd again, while it is gone.
    pub fn reconnect_at(&self) -> Option<Instant> {
        match self.card.stage {
            Stage::Offline { retry_at } => Some(retry_at),
            _ => None,
        }
    }

    pub fn ending(&self) -> Option<Ending> {
        match self.card.stage {
            Stage::Done(ending) => Some(ending),
            _ => None,
        }
    }

    /// greetd answered.
    pub fn on_response(&mut self, wire: &mut impl Wire, response: &Response, now: Instant) {
        self.card.heard = now;
        if let Stage::Username { closing, go } = self.card.stage {
            // The answer to the cancel that left a login, whatever it says
            // (`conversation`: an error means the session is gone too).
            // Nothing else is ever outstanding here.
            if closing {
                self.card.ask_who();
                if go || std::mem::take(&mut self.card.enter_after_back) {
                    self.enter_username(wire, now);
                }
            }
            return;
        }
        // A session chosen since the login began: greetd has it before it
        // could start one.
        if std::mem::take(&mut self.command_stale) {
            self.give_command();
        }
        let next = self.conversation.on_response(response, now);
        self.card.take(next, wire, now);
        self.settle(wire, now);
        // A back pressed while greetd had the turn: now that it has
        // answered, as if pressed now. Still its turn (a message was
        // acknowledged): it keeps waiting.
        if std::mem::take(&mut self.card.back) {
            match self.card.stage {
                Stage::Waiting { .. } => self.card.set_back(true),
                Stage::Prompt { .. } | Stage::Refused { .. } => {
                    self.back(wire, KeyAction::Previous, now);
                }
                _ => {}
            }
        }
        // Someone picked meanwhile: their login, now that the card is back
        // at the username (or once the cancel that took it there is answered).
        if self.card.enter_after_back && !self.card.back {
            match self.card.stage {
                Stage::Username { closing: false, .. } => {
                    self.card.enter_after_back = false;
                    self.card.pick = true;
                    self.enter_username(wire, now);
                }
                Stage::Username { closing: true, .. } => self.card.pick = true,
                Stage::Waiting { .. } => {}
                // A login that went on (started, refused for good) or a
                // connection lost: the pick is not carried further here.
                _ => self.card.enter_after_back = false,
            }
        }
    }

    /// One key, after [`Self::target`] took its text.
    pub fn key(&mut self, wire: &mut impl Wire, action: KeyAction, now: Instant) {
        match action {
            // A person picked while greetd had the turn is on the way: the
            // Enter has nothing of theirs to send yet.
            KeyAction::Submit if self.card.enter_after_back => {}
            KeyAction::Submit => {
                // The latest key wins over a back still waiting.
                self.card.set_back(false);
                self.submit(wire, now);
            }
            // Tab enters a typed username, moving on to the password; it
            // never submits an answer (the power row's `Control` takes Tab
            // everywhere else, when there is a row).
            KeyAction::Next if self.tab_submits() => self.submit(wire, now),
            KeyAction::Cancel | KeyAction::Previous => {
                // Back to the username: a person picked meanwhile is not
                // signed in after all.
                if std::mem::take(&mut self.card.enter_after_back) {
                    self.card.pick = false;
                }
                // The remembered or picked person's name is not the
                // person's at the keyboard: they type their own.
                self.card.forget_name = self.card.picked;
                self.back(wire, action, now);
            }
            KeyAction::Cleared | KeyAction::Edited => self.card.edited(now),
            KeyAction::Next
            | KeyAction::Indicators
            | KeyAction::ScreenReader
            | KeyAction::Ignored => {}
        }
    }

    /// Whether Shift+Tab is the field's: on any step after the username it
    /// goes back to the username (`back`), and on the username it moves
    /// to the power row. With greetd gone the step is the one the lost
    /// connection interrupted: a later one while someone is named.
    pub fn previous_goes_back(&self) -> bool {
        match self.card.stage {
            Stage::Prompt { .. } | Stage::Waiting { .. } | Stage::Refused { .. } => true,
            Stage::Offline { .. } => !self.card.name.is_empty(),
            _ => false,
        }
    }

    /// Whether Tab is the field's: a username typed into an open field,
    /// which Tab enters (`key`) to move on to the password. Anywhere else
    /// Tab moves focus, never submitting an answer.
    pub fn tab_submits(&self) -> bool {
        matches!(self.card.stage, Stage::Username { .. })
            && self.card.open()
            && !self.card.username.is_empty()
    }

    /// What the keys edit, and whether they may.
    pub fn target(&mut self) -> (&mut dyn KeyTarget, bool) {
        let open = self.card.open();
        let target: &mut dyn KeyTarget = match self.card.target() {
            Target::Username => &mut self.card.username,
            Target::Shown => &mut self.card.shown,
            Target::Hidden => &mut self.card.hidden,
        };
        (target, open)
    }

    /// Time passed: the next attempt after a wait, a forgotten answer.
    pub fn tick(&mut self, wire: &mut impl Wire, now: Instant) {
        if self.card.owed() && now >= self.card.asked + GIVE_UP {
            self.give_up();
            return;
        }
        if let Stage::Refused { until, long, again } = self.card.stage
            && now >= until
        {
            if long {
                self.card.hush();
                self.card.say(MessageKind::Info, LOCKOUT_OVER, true);
            }
            if again {
                self.begin(wire, now);
            } else {
                self.restart();
                self.card.ask_who();
            }
        }
    }

    /// Wipes an answer nobody has added to for `after`. Whether it did.
    pub fn forget_if_idle(&mut self, now: Instant, after: Duration) -> bool {
        let due = self.forget_at(after).is_some_and(|at| now >= at);
        if due {
            self.card.wipe();
            self.card.last_key = None;
        }
        due
    }

    /// When a half-typed answer is wiped. A username is no secret.
    pub fn forget_at(&self, after: Duration) -> Option<Instant> {
        if self.card.hidden.is_empty() && self.card.shown.is_empty() {
            return None;
        }
        self.card.last_key.and_then(|at| at.checked_add(after))
    }

    /// When the screen next changes by itself.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        let card = &self.card;
        let busy = match card.stage {
            Stage::Waiting { since, .. } => [since + BUSY, since + SLOW],
            _ => [now, now],
        };
        match card.stage {
            // The end of the whole wait is kept once it is past, so that a
            // wake at that very moment (before `tick` gave up) still has
            // one more: the next `tick` ends the screen.
            _ if card.owed() => [busy[0], busy[1], card.quiet_at()]
                .into_iter()
                .filter(|at| now < *at)
                .chain(std::iter::once(card.asked + GIVE_UP))
                .min(),
            Stage::Refused { until, long, .. } => Some(if long {
                // The next whole second of the countdown.
                let left = until.saturating_duration_since(now);
                until
                    .checked_sub(Duration::from_secs(whole_seconds(left).saturating_sub(1)))
                    .unwrap_or(until)
            } else {
                until
            }),
            Stage::Offline { retry_at } => Some(retry_at),
            Stage::Waiting { .. }
            | Stage::Username { .. }
            | Stage::Prompt { .. }
            | Stage::Done(_)
            | Stage::Closed => None,
        }
    }

    /// The card's title: who is signing in.
    pub fn title(&self) -> &str {
        if self.names_someone() {
            &self.card.name
        } else {
            TITLE
        }
    }

    /// Whether the card is about someone, rather than asking who.
    pub fn names_someone(&self) -> bool {
        !self.card.name.is_empty()
    }

    /// Whether the field takes typing now (`Self::target`'s second).
    pub fn takes_typing(&self) -> bool {
        self.card.open()
    }

    pub fn field(&self) -> Field<'_> {
        match self.card.target() {
            Target::Username => Field::Plain(&self.card.username),
            Target::Shown => Field::Plain(&self.card.shown),
            Target::Hidden => Field::Hidden(&self.card.hidden),
        }
    }

    /// The field's label; empty for the plain password.
    pub fn prompt(&self) -> &str {
        match self.card.stage {
            Stage::Closed => CLOSED_PROMPT,
            _ if self.card.target() == Target::Username => "Username",
            Stage::Prompt { .. } => &self.card.prompt,
            // By name, since a closed field says "Locked" without one: here it
            // is only this screen's own wait, not the person's account.
            Stage::Refused { .. } => "Password",
            _ => "",
        }
    }

    pub fn state(&self) -> PasswordFieldState {
        let card = &self.card;
        let empty = match card.target() {
            Target::Username => card.username.is_empty(),
            Target::Shown => card.shown.is_empty(),
            Target::Hidden => card.hidden.is_empty(),
        };
        match card.stage {
            // Drawn as the lockout's field: no ring, no caret, a padlock, so
            // that it does not look like an input it is not taking.
            Stage::Closed => PasswordFieldState::Lockout,
            Stage::Offline { .. } | Stage::Done(_) => PasswordFieldState::Disabled,
            Stage::Refused { long: true, .. } => PasswordFieldState::Lockout,
            Stage::Waiting { .. } if card.wants_finger() => PasswordFieldState::Disabled,
            Stage::Waiting { answered: true, .. } => PasswordFieldState::Checking,
            _ if card.refused => PasswordFieldState::Failed,
            _ if !empty => PasswordFieldState::Typing,
            Stage::Waiting { .. } => PasswordFieldState::Checking,
            _ => PasswordFieldState::Idle,
        }
    }

    pub fn row(&self, now: Instant) -> Row<'_> {
        let card = &self.card;
        if card.is_quiet(now) {
            return Row::Line(MessageKind::Warning, UNANSWERED);
        }
        match card.stage {
            Stage::Refused {
                until, long: true, ..
            } => {
                let left = whole_seconds(until.saturating_duration_since(now));
                return Row::Countdown {
                    left_ms: u32::try_from(left.saturating_mul(1000)).unwrap_or(u32::MAX),
                };
            }
            // A back waits for greetd: say so, unless PAM's own words say
            // it (`Card::compose`).
            Stage::Waiting { .. } if card.back && (card.said.is_empty() || card.stale) => {
                return Row::Line(MessageKind::Info, GOING_BACK);
            }
            Stage::Waiting { since, .. } if card.said.is_empty() => {
                let passed = now.saturating_duration_since(since);
                return if passed >= SLOW {
                    Row::Line(MessageKind::Info, STILL_CHECKING)
                } else if passed >= BUSY {
                    Row::Line(MessageKind::Info, SIGNING_IN)
                } else {
                    Row::Empty
                };
            }
            _ => {}
        }
        if card.said.is_empty() {
            Row::Empty
        } else {
            Row::Line(card.kind, &card.said)
        }
    }

    /// Whether the card waits for someone to type and has nothing to say.
    pub fn at_rest(&self) -> bool {
        matches!(
            self.card.stage,
            Stage::Username { .. } | Stage::Prompt { .. }
        ) && self.card.said.is_empty()
    }

    /// Whether Escape leads back to the username.
    pub fn can_go_back(&self) -> bool {
        matches!(
            self.card.stage,
            Stage::Prompt { .. } | Stage::Refused { .. }
        )
    }

    fn submit(&mut self, wire: &mut impl Wire, now: Instant) {
        match self.card.stage {
            Stage::Username { closing: true, .. } => {
                if !self.card.username.text().trim().is_empty() {
                    self.card.stage = Stage::Username {
                        closing: true,
                        go: true,
                    };
                }
            }
            Stage::Username { closing: false, .. } => self.enter_username(wire, now),
            Stage::Prompt { echo } => self.answer(wire, echo, now),
            // For the prompt that is about to come.
            Stage::Waiting { .. } | Stage::Refused { .. } => {
                if self.card.open() && !self.card.hidden.is_empty() {
                    self.card.go = true;
                }
            }
            Stage::Offline { .. } | Stage::Done(_) | Stage::Closed => {}
        }
    }

    fn enter_username(&mut self, wire: &mut impl Wire, now: Instant) {
        let name = self.card.username.text().trim();
        if name.is_empty() {
            return;
        }
        self.card.name = bound_text(name, &NAME);
        if self.card.name.is_empty() {
            // Nothing in it can be drawn, and no account is called that.
            self.card.name.push('?');
        }
        self.card.picked = self.card.pick;
        self.card.hush();
        self.card.name_losses = 0;
        self.restart();
        self.begin(wire, now);
    }

    fn answer(&mut self, wire: &mut impl Wire, echo: bool, now: Instant) {
        // An empty password is a slip of the finger that PAM would count.
        // Any other prompt may mean "press Enter".
        if !echo && self.card.hidden.is_empty() && self.card.asks_password() {
            return;
        }
        let sent = if echo {
            wire.answer(self.card.shown.text().as_bytes())
        } else {
            wire.answer(self.card.hidden.secret_bytes())
        };
        self.card.wipe();
        self.card.hush();
        if sent.is_err() {
            self.offline(now);
            return;
        }
        let next = self.conversation.answer_sent();
        self.card.stage = Stage::Waiting {
            since: now,
            answered: true,
        };
        self.card.ask(now);
        self.card.take(next, wire, now);
        self.settle(wire, now);
    }

    /// Whether greetd has been quiet so long that the screen says so:
    /// Escape then leaves for the text login, wherever focus is.
    pub fn is_quiet(&self, now: Instant) -> bool {
        self.card.is_quiet(now)
    }

    /// Escape, or Shift+Tab: back to the username, which is kept, and the
    /// login is cancelled, so the next Enter or Tab starts a fresh one.
    /// While greetd has the turn (PAM checking an answer, or waiting for a
    /// finger) the back waits for its answer: greetd reads one request at a
    /// time on a connection and answers nobody until PAM is done
    /// (`greetd/src/server.rs:69-93`, `context.rs:233-236` at 0.10.3), so
    /// a cancel would wait behind it anyway. Then the next prompt is
    /// cancelled, or a refusal left, as if the key came then. A login that
    /// succeeds meanwhile goes on. Escape leaves for the text login once
    /// the screen has said greetd is quiet.
    fn back(&mut self, wire: &mut impl Wire, action: KeyAction, now: Instant) {
        if self.card.is_quiet(now) {
            if action == KeyAction::Cancel {
                self.give_up();
            }
            return;
        }
        // Waiting, the back (and the forgetting) happens once greetd answers.
        let forget = !matches!(self.card.stage, Stage::Waiting { .. })
            && std::mem::take(&mut self.card.forget_name);
        if forget {
            self.card.username.clear();
        }
        match self.card.stage {
            // With nothing to cancel, Shift+Tab only forgets who was being
            // signed in: the name stays in the field, and once greetd is
            // back (`connected`) the card asks who, and Enter starts afresh.
            Stage::Offline { .. } if action == KeyAction::Previous => {
                if !self.card.name.is_empty() {
                    self.card.wipe();
                    self.card.name.clear();
                    self.card.picked = false;
                    self.card.pick = false;
                    self.restart();
                }
            }
            // Escape: the name may be what breaks the connection, so it
            // goes too.
            Stage::Offline { .. } => {
                self.card.drop_name();
                self.card.dropped = false;
                self.restart();
            }
            Stage::Prompt { .. } => {
                self.card.wipe();
                self.card.hush();
                self.card.pick = false;
                let sent = match self.conversation.abort() {
                    Next::Send(request) => wire.send(request),
                    _ => Err(Broken),
                };
                if sent.is_err() {
                    self.offline(now);
                    return;
                }
                self.card.ask_who();
                self.card.ask(now);
                self.card.stage = Stage::Username {
                    closing: true,
                    go: false,
                };
            }
            Stage::Refused { .. } => {
                // Already cancelled. The wait stays with the conversation.
                self.card.hush();
                self.card.wipe();
                self.card.pick = false;
                self.restart();
                self.card.ask_who();
            }
            Stage::Waiting { .. } => {
                // Enter typed ahead is superseded: nothing is sent for the
                // prompt that comes.
                self.card.go = false;
                self.card.set_back(true);
            }
            Stage::Username { .. } if action == KeyAction::Cancel => self.card.edited(now),
            Stage::Closed if action == KeyAction::Cancel => {
                self.card.stage = Stage::Done(Ending::GaveUp("no session is installed"));
            }
            _ => {}
        }
    }

    /// What greetd starts for `login`.
    fn command_for(&self, login: &str) -> Option<&Command> {
        command_for(
            &self.sessions,
            self.chosen,
            &self.chosen_for,
            self.launch.as_ref(),
            login,
        )
    }

    /// Gives greetd the command for the person signing in.
    fn give_command(&mut self) {
        self.command_stale = false;
        let command = command_for(
            &self.sessions,
            self.chosen,
            &self.chosen_for,
            self.launch.as_ref(),
            self.conversation.username(),
        );
        if let Some(command) = command {
            self.conversation.set_command(&command.cmd, &command.env);
        }
    }

    fn begin(&mut self, wire: &mut impl Wire, now: Instant) {
        self.give_command();
        self.card.notes.clear();
        self.card.stage = Stage::Waiting {
            since: now,
            answered: false,
        };
        self.card.ask(now);
        let next = self.conversation.begin(now);
        self.card.take(next, wire, now);
        self.settle(wire, now);
    }

    /// Acknowledges PAM's messages, and makes an ended conversation ready.
    fn settle(&mut self, wire: &mut impl Wire, now: Instant) {
        if std::mem::take(&mut self.card.owes_ack) {
            let next = self.conversation.acknowledged();
            self.card.take(next, wire, now);
        }
        if std::mem::take(&mut self.card.ended) {
            self.restart();
        }
        if std::mem::take(&mut self.card.broken) {
            self.offline(now);
        }
        if let Stage::Prompt { echo: false } = self.card.stage
            && std::mem::take(&mut self.card.go)
        {
            self.answer(wire, false, now);
        }
    }

    fn give_up(&mut self) {
        self.card.wipe();
        self.card.stage = Stage::Done(Ending::GaveUp("greetd does not answer"));
    }

    fn restart(&mut self) {
        let name = self.card.username.text().trim();
        self.conversation.restart(name);
    }
}

impl Card {
    /// Takes in what the conversation says comes next.
    fn take(&mut self, next: Next<'_>, wire: &mut impl Wire, now: Instant) {
        match next {
            Next::Send(request) => {
                if wire.send(request).is_err() {
                    self.broken = true;
                }
            }
            Next::Await => {}
            Next::Ask { echo, prompt } => {
                prompt_label_into(prompt, &mut self.prompt);
                if echo || !self.asks_password() {
                    self.wipe();
                }
                self.stage = Stage::Prompt { echo };
                if !self.stale && !self.notes.is_empty() {
                    // The sensor is no longer waited for.
                    self.notes.retain(|note| !names_finger(note));
                    self.compose();
                }
            }
            Next::Notice { error, text } => {
                self.note(error, text);
                self.owes_ack = true;
            }
            Next::Rejected {
                locked_until,
                retry,
            } => {
                self.refused = true;
                self.losses = 0;
                self.name_losses = 0;
                self.wait(locked_until, retry, now);
                // What PAM said about it (no session while the system goes
                // down) says more than that it failed.
                if self.notes.is_empty() {
                    let failed = if self.picked {
                        FAILED
                    } else {
                        FAILED_TYPED_NAME
                    };
                    self.say(MessageKind::Error, failed, true);
                } else {
                    self.kind = MessageKind::Error;
                    self.stale = true;
                }
            }
            // Another name does not shorten the wait.
            Next::Wait(until) => {
                self.wait(until, true, now);
            }
            Next::Started => {
                self.wipe();
                self.stage = Stage::Done(Ending::Accepted);
            }
            Next::Failed(failure) => {
                self.wipe();
                self.ended = true;
                if !failure.cancelled {
                    log_failure(failure.reason);
                    self.broken = true;
                    return;
                }
                let text = match failure.reason {
                    Reason::StartFailed(_) => NOT_STARTED,
                    _ => SERVICE_ERROR,
                };
                log_failure(failure.reason);
                self.ask_who();
                self.say(MessageKind::Error, text, true);
            }
        }
    }

    fn wait(&mut self, until: Instant, again: bool, now: Instant) {
        let long = until.saturating_duration_since(now) > SHORT_WAIT;
        if long {
            self.wipe();
        }
        self.stage = Stage::Refused { until, long, again };
    }

    /// greetd was asked something that is the login's next step.
    fn ask(&mut self, now: Instant) {
        self.asked = now;
        self.heard = now;
    }

    /// Whether greetd owes an answer.
    fn owed(&self) -> bool {
        matches!(
            self.stage,
            Stage::Waiting { .. } | Stage::Username { closing: true, .. }
        )
    }

    /// When greetd has said nothing for too long, if it owes an answer.
    fn quiet_at(&self) -> Instant {
        self.heard
            + if self.wants_finger() {
                QUIET_FINGER
            } else {
                quiet()
            }
    }

    fn is_quiet(&self, now: Instant) -> bool {
        self.owed() && now >= self.quiet_at()
    }

    /// Nobody is signing in any more, and the field is empty.
    fn drop_name(&mut self) {
        self.wipe();
        self.name.clear();
        self.picked = false;
        self.pick = false;
        self.name_losses = 0;
        self.username.clear();
    }

    /// The card asks who again. The name typed last is still in the field.
    fn ask_who(&mut self) {
        self.wipe();
        self.name.clear();
        self.picked = false;
        self.stage = Stage::Username {
            closing: false,
            go: false,
        };
    }

    /// A message from PAM: the newest few, as many as two lines hold.
    fn note(&mut self, error: bool, text: &str) {
        let mut note = String::new();
        bound_text_into(text, &GREETER_MESSAGE, &mut note);
        if note.is_empty() {
            return;
        }
        if self.stale {
            self.hush();
        }
        if self.notes.len() == GREET_MAX_MESSAGES {
            self.notes.remove(0);
        }
        if self.notes.is_empty() {
            self.kind = MessageKind::Info;
        }
        if error {
            self.kind = MessageKind::Error;
        }
        self.notes.push(note);
        if self.wants_finger() {
            // Typed before the sensor was asked for: nothing reads it now.
            self.wipe();
        }
        self.compose();
    }

    /// The row from PAM's messages: the newest, with as many before it as
    /// fit.
    fn compose(&mut self) {
        self.said.clear();
        let Some(last) = self.notes.len().checked_sub(1) else {
            return;
        };
        let mut room = ROOM;
        let mut first = last;
        for (at, note) in self.notes.iter().enumerate().rev() {
            let length = note.chars().count() + 1;
            if at != first && length > room {
                break;
            }
            room = room.saturating_sub(length);
            first = at;
        }
        for note in &self.notes[first..] {
            if !self.said.is_empty() {
                self.said.push(' ');
            }
            self.said.push_str(note);
        }
        let after = if self.back && matches!(self.stage, Stage::Waiting { .. }) {
            GOING_BACK
        } else if self.wants_finger() {
            FINGER
        } else {
            return;
        };
        if !self.said.ends_with(['.', '!', '?', '…']) {
            self.said.push('.');
        }
        self.said.push(' ');
        self.said.push_str(after);
    }

    /// A back waits for greetd's answer (`true`), or no longer does: PAM's
    /// words on the row say so.
    fn set_back(&mut self, back: bool) {
        self.back = back;
        if !self.stale && !self.notes.is_empty() {
            self.compose();
        }
    }

    /// Whether PAM is at a fingerprint reader: greetd answers nothing until
    /// the module gives up, so neither a key nor Escape can do anything.
    /// `pam_fprintd` names the finger in each of its messages; a translated
    /// one is shown all the same, with the field merely busy.
    fn wants_finger(&self) -> bool {
        matches!(self.stage, Stage::Waiting { .. })
            && self.notes.last().is_some_and(|note| names_finger(note))
    }

    fn say(&mut self, kind: MessageKind, text: &str, stale: bool) {
        self.said.clear();
        self.said.push_str(text);
        self.kind = kind;
        self.stale = stale;
    }

    /// Nothing to say, and no refusal to show.
    fn hush(&mut self) {
        self.said.clear();
        self.notes.clear();
        self.stale = false;
        self.refused = false;
    }

    fn edited(&mut self, now: Instant) {
        self.last_key = Some(now);
        self.go = false;
        // A name edited is a typed one.
        if self.target() == Target::Username {
            self.pick = false;
        }
        if let Stage::Username { closing, .. } = self.stage {
            self.stage = Stage::Username { closing, go: false };
        }
        if self.stale {
            self.hush();
        }
    }

    /// Both answers, and an Enter waiting to send one.
    fn wipe(&mut self) {
        self.hidden.clear();
        self.shown.wipe();
        self.go = false;
    }

    fn asks_password(&self) -> bool {
        self.prompt.is_empty() || self.prompt.eq_ignore_ascii_case("password")
    }

    fn target(&self) -> Target {
        match self.stage {
            Stage::Username { .. } | Stage::Closed => Target::Username,
            Stage::Prompt { echo: true } => Target::Shown,
            // Interrupted before anyone was named.
            Stage::Offline { .. } if self.name.is_empty() => Target::Username,
            _ => Target::Hidden,
        }
    }

    /// Whether keys edit the field now.
    fn open(&self) -> bool {
        match self.stage {
            Stage::Username { .. } | Stage::Prompt { .. } => true,
            Stage::Waiting { answered, .. } => !answered && !self.wants_finger(),
            Stage::Refused { long, again, .. } => !long && again,
            Stage::Offline { .. } | Stage::Done(_) | Stage::Closed => false,
        }
    }
}

/// What greetd is asked to start for `login`: the session chosen on the
/// screen for them (or for anyone), else their own.
fn command_for<'a>(
    sessions: &'a [Command],
    chosen: Option<Chosen>,
    chosen_for: &str,
    launch: Option<&'a Launch>,
    login: &str,
) -> Option<&'a Command> {
    match chosen.and_then(|c| Some((sessions.get(c.at)?, c.anyone))) {
        Some((command, anyone)) if anyone || chosen_for == login => Some(command),
        _ => launch.map(|launch| launch.for_user(login)),
    }
}

fn names_finger(note: &str) -> bool {
    note.to_lowercase().contains("finger")
}

/// Why a login ended without a refusal, for the system log: the screen says
/// only that it did.
fn log_failure(reason: Reason<'_>) {
    use crate::login::clean;
    match reason {
        Reason::Greetd(text) => note(format_args!("greetd: {}", clean(text))),
        Reason::StartFailed(text) => note(format_args!(
            "greetd could not start the session: {}",
            clean(text)
        )),
        Reason::Protocol(why) | Reason::Misuse(why) => note(format_args!("greetd: {why}")),
        Reason::Aborted | Reason::Refused => {}
    }
}

fn note(message: std::fmt::Arguments<'_>) {
    crate::say::warning(format_args!("scootgreet: {message}"));
}

/// Rounded up, so a countdown never says 0 while it runs.
fn whole_seconds(left: Duration) -> u64 {
    left.as_secs() + u64::from(left.subsec_nanos() > 0)
}
