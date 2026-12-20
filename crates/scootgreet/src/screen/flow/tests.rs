use super::*;
use crate::greetd::frame::{ErrorType, MessageKind as Pam};

/// What went to greetd: each request's name, and each answer in brackets.
#[derive(Default)]
pub(super) struct Sent {
    log: Vec<String>,
    broken: bool,
}

impl Sent {
    pub(super) fn take(&mut self) -> String {
        std::mem::take(&mut self.log).join(" ")
    }

    fn push(&mut self, what: String) -> Result<(), Broken> {
        if self.broken {
            return Err(Broken);
        }
        self.log.push(what);
        Ok(())
    }
}

impl Wire for Sent {
    fn send(&mut self, request: Request<'_>) -> Result<(), Broken> {
        self.push(match request {
            Request::CancelSession => "cancel".into(),
            Request::CreateSession { username } => format!("create:{username}"),
            Request::Acknowledge => "ack".into(),
            Request::StartSession { .. } => "start".into(),
        })
    }

    fn answer(&mut self, answer: &[u8]) -> Result<(), Broken> {
        self.push(format!("[{}]", std::str::from_utf8(answer).unwrap()))
    }
}

pub(super) struct Desk {
    pub(super) flow: Flow,
    pub(super) sent: Sent,
    pub(super) now: Instant,
}

pub(super) const ENTER: KeyAction = KeyAction::Submit;
pub(super) const ESCAPE: KeyAction = KeyAction::Cancel;

impl Desk {
    /// The username asked for, with a login service.
    fn new() -> Self {
        Self::with(|flow| flow)
    }

    /// As [`Self::new`], with the flow made by `make` first.
    pub(super) fn with(make: impl FnOnce(Flow) -> Flow) -> Self {
        let flow = Flow::new(vec!["scoot".into()], Vec::new(), SecretBuf::new(MAX_ANSWER));
        let mut desk = Self {
            flow: make(flow),
            sent: Sent::default(),
            now: Instant::now(),
        };
        desk.flow.connected(&mut desk.sent, desk.now);
        desk
    }

    pub(super) fn type_text(&mut self, text: &str) {
        let (target, open) = self.flow.target();
        if open && target.apply_key(0, false, text) {
            self.flow.key(&mut self.sent, KeyAction::Edited, self.now);
        }
    }

    pub(super) fn key(&mut self, action: KeyAction) {
        if action == ESCAPE {
            let (target, open) = self.flow.target();
            if open {
                target.clear();
            }
        }
        self.flow.key(&mut self.sent, action, self.now);
    }

    pub(super) fn say(&mut self, response: Response) {
        self.flow.on_response(&mut self.sent, &response, self.now);
    }

    pub(super) fn pam(&mut self, kind: Pam, text: &str) {
        self.say(Response::AuthMessage {
            auth_message_type: kind,
            auth_message: text.into(),
        });
    }

    pub(super) fn refuse(&mut self) {
        self.say(Response::Error {
            error_type: ErrorType::AuthError,
            description: "pam_authenticate: USER_UNKNOWN".into(),
        });
        self.say(Response::Success);
    }

    fn pass(&mut self, time: Duration) {
        self.now += time;
        self.flow.tick(&mut self.sent, self.now);
    }

    /// As far as the cancel and the create: PAM has the turn.
    pub(super) fn enter_name(&mut self, name: &str) {
        self.type_text(name);
        self.key(ENTER);
        assert_eq!(self.sent.take(), "cancel");
        self.say(Response::Success);
        assert_eq!(self.sent.take(), format!("create:{name}"));
    }

    /// As far as the password prompt.
    fn at_password() -> Self {
        let mut desk = Self::new();
        desk.enter_name("alice");
        desk.pam(Pam::Secret, "Password: ");
        desk
    }

    /// One wrong password from the prompt, up to the refusal.
    fn wrong(&mut self) {
        self.type_text("wrong");
        self.key(ENTER);
        assert_eq!(self.sent.take(), "[wrong]");
        self.refuse();
        assert_eq!(self.sent.take(), "cancel");
    }

    /// A refusal's wait, and the prompt after it.
    fn next_prompt(&mut self, wait: Duration) {
        self.pass(wait);
        assert_eq!(self.sent.take(), "cancel");
        self.say(Response::Success);
        self.pam(Pam::Secret, "Password: ");
        assert_eq!(self.sent.take(), "create:alice");
    }

    fn typed(&self) -> String {
        match self.flow.field() {
            Field::Plain(entry) => entry.text().to_owned(),
            Field::Hidden(entry) => {
                format!("*{}", std::str::from_utf8(entry.secret_bytes()).unwrap())
            }
        }
    }

    fn row(&self) -> String {
        match self.flow.row(self.now) {
            Row::Empty => String::new(),
            Row::Line(_, text) => text.to_owned(),
            Row::Countdown { left_ms } => format!("<{left_ms}>"),
        }
    }

    fn state(&self) -> PasswordFieldState {
        self.flow.state()
    }
}

const SEC: Duration = Duration::from_secs(1);

#[test]
fn a_login_asks_who_then_the_password_then_starts_the_session() {
    let mut desk = Desk::new();
    assert_eq!((desk.flow.title(), desk.flow.prompt()), (TITLE, "Username"));
    assert_eq!(desk.state(), PasswordFieldState::Idle);
    assert!(desk.flow.at_rest() && !desk.flow.names_someone());
    desk.enter_name("alice");
    assert_eq!((desk.flow.title(), desk.flow.prompt()), ("alice", ""));
    desk.pam(Pam::Secret, "Password: ");
    assert_eq!(desk.flow.prompt(), "Password");
    desk.type_text("hunter2");
    assert_eq!(desk.typed(), "*hunter2");
    assert_eq!(desk.state(), PasswordFieldState::Typing);
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "[hunter2]");
    assert_eq!(desk.typed(), "*", "wiped the moment it is sent");
    assert_eq!(desk.state(), PasswordFieldState::Checking);
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "start");
    assert_eq!(desk.flow.ending(), None);
    desk.say(Response::Success);
    assert_eq!(desk.flow.ending(), Some(Ending::Accepted));
}

#[test]
fn the_busy_line_comes_after_a_moment_and_changes_when_it_is_slow() {
    let mut desk = Desk::at_password();
    desk.type_text("x");
    desk.key(ENTER);
    assert_eq!(desk.row(), "");
    assert_eq!(desk.flow.deadline(desk.now), Some(desk.now + BUSY));
    desk.pass(BUSY);
    assert_eq!(desk.row(), SIGNING_IN);
    desk.pass(SLOW);
    assert_eq!(desk.row(), STILL_CHECKING);
    let quiet = desk.flow.card.asked + QUIET;
    assert_eq!(
        desk.flow.deadline(desk.now),
        Some(quiet),
        "nothing wakes it before"
    );
}

#[test]
fn an_empty_enter_sends_nothing_unless_the_prompt_is_not_a_password() {
    let mut desk = Desk::new();
    for blank in ["", "   "] {
        desk.type_text(blank);
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "");
    }
    let mut desk = Desk::at_password();
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "");
    for kind in [Pam::Secret, Pam::Visible] {
        let mut desk = Desk::new();
        desk.enter_name("alice");
        desk.pam(kind, "Touch the key, then press Enter: ");
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "[]", "{kind:?}");
    }
}

#[test]
fn a_second_prompt_is_labelled_and_a_visible_one_shows_its_answer() {
    let mut desk = Desk::at_password();
    desk.type_text("right");
    desk.key(ENTER);
    desk.sent.take();
    desk.pam(Pam::Info, "A code was sent to your phone.");
    assert_eq!(desk.sent.take(), "ack");
    desk.pam(Pam::Visible, "Verification code: ");
    assert_eq!(desk.flow.prompt(), "Verification code");
    assert_eq!(desk.row(), "A code was sent to your phone.");
    desk.type_text("123456");
    assert_eq!(desk.typed(), "123456");
    assert_eq!(desk.row(), "A code was sent to your phone.", "still of use");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "[123456]");
    assert_eq!(desk.row(), "");
    assert!(desk.flow.card.shown.is_empty());
}

/// Every mix of what the next prompt is, what was typed before it came, and
/// whether Enter was pressed on it.
#[test]
fn text_typed_ahead_only_ever_answers_the_plain_password() {
    for (kind, prompt, keeps) in [
        (Pam::Secret, "Password: ", true),
        (Pam::Secret, "password", true),
        (Pam::Secret, "Verification code: ", false),
        (Pam::Visible, "Password: ", false),
        (Pam::Visible, "Verification code: ", false),
    ] {
        for typed in ["", "ahead"] {
            for enter in [false, true] {
                for refused in [false, true] {
                    let at = format!("{kind:?} {prompt} {typed:?} {enter} {refused}");
                    let mut desk = if refused {
                        let mut desk = Desk::at_password();
                        desk.wrong();
                        desk
                    } else {
                        let mut desk = Desk::new();
                        desk.enter_name("alice");
                        desk
                    };
                    desk.type_text(typed);
                    if enter {
                        desk.key(ENTER);
                    }
                    if refused {
                        desk.pass(SEC);
                        desk.say(Response::Success);
                    }
                    desk.sent.take();
                    desk.pam(kind, prompt);
                    let sends = keeps && enter && !typed.is_empty();
                    assert_eq!(desk.sent.take(), if sends { "[ahead]" } else { "" }, "{at}");
                    let left = if keeps && !enter { typed } else { "" };
                    assert_eq!(desk.typed().trim_start_matches('*'), left, "{at}");
                }
            }
        }
    }
}

#[test]
fn nothing_typed_while_an_answer_is_checked_is_kept() {
    let mut desk = Desk::at_password();
    desk.type_text("right");
    desk.key(ENTER);
    desk.type_text("more");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "[right]");
    desk.pam(Pam::Secret, "Password: ");
    assert_eq!(desk.typed(), "*");
    assert_eq!(desk.sent.take(), "");
}

#[test]
fn refusals_say_the_same_wait_longer_and_then_count_down() {
    let mut desk = Desk::at_password();
    for wait in [1, 2] {
        desk.wrong();
        assert_eq!(desk.row(), FAILED_TYPED_NAME);
        assert_eq!(desk.state(), PasswordFieldState::Failed);
        assert!(desk.flow.target().1, "a short wait leaves the field open");
        desk.next_prompt(wait * SEC);
        assert_eq!(desk.row(), FAILED_TYPED_NAME, "said until the next key");
        assert_eq!(desk.state(), PasswordFieldState::Failed, "and not twice");
    }
    for wait in [4, 8, 16, 16] {
        desk.wrong();
        assert_eq!(desk.row(), format!("<{}>", wait * 1000));
        assert_eq!(desk.state(), PasswordFieldState::Lockout);
        assert!(!desk.flow.target().1);
        assert_eq!(desk.flow.deadline(desk.now), Some(desk.now + SEC));
        desk.pass(SEC + SEC / 2);
        assert_eq!(desk.row(), format!("<{}>", (wait - 1) * 1000));
        assert_eq!(desk.flow.deadline(desk.now), Some(desk.now + SEC / 2));
        assert_eq!(desk.sent.take(), "");
        desk.next_prompt(wait * SEC - SEC - SEC / 2);
        assert_eq!(desk.row(), LOCKOUT_OVER);
        assert_eq!(desk.state(), PasswordFieldState::Idle);
        desk.type_text("w");
        assert_eq!(desk.row(), "");
        desk.flow.target().0.clear();
    }
}

#[test]
fn greetds_own_words_for_a_refusal_are_never_shown() {
    let mut desk = Desk::at_password();
    desk.wrong();
    assert!(!desk.row().contains("USER_UNKNOWN"));
    // pam_faillock's wording exists only for an account it tracks.
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.pam(Pam::Error, "The account is locked due to 3 failed logins.");
    assert_eq!(
        (desk.sent.take().as_str(), desk.row().as_str()),
        ("ack", "")
    );
}

#[test]
fn what_pam_says_about_a_refusal_stays_with_it() {
    let mut desk = Desk::at_password();
    desk.type_text("right");
    desk.key(ENTER);
    desk.sent.take();
    desk.pam(Pam::Error, "The system is going down.");
    desk.refuse();
    assert_eq!(desk.row(), "The system is going down.");
    desk.sent.take();
    desk.next_prompt(SEC);
    assert_eq!(desk.row(), "The system is going down.");
    desk.type_text("x");
    assert_eq!(desk.row(), "");
}

#[test]
fn a_refusal_with_nothing_asked_waits_and_asks_who_again() {
    let mut desk = Desk::new();
    desk.enter_name("mallory");
    desk.refuse();
    assert_eq!(desk.sent.take(), "cancel");
    assert_eq!(desk.row(), FAILED_TYPED_NAME);
    desk.type_text("x");
    desk.pass(SEC);
    assert_eq!(desk.sent.take(), "", "no attempt that would only repeat");
    assert_eq!(
        (desk.flow.prompt(), desk.typed().as_str()),
        ("Username", "mallory")
    );
    assert_eq!(desk.row(), FAILED_TYPED_NAME);
}

#[test]
fn escape_goes_back_to_the_username_and_cancels() {
    for action in [ESCAPE, KeyAction::Previous] {
        let mut desk = Desk::at_password();
        desk.type_text("half");
        assert!(desk.flow.can_go_back());
        desk.key(action);
        assert_eq!(desk.sent.take(), "cancel");
        assert_eq!(desk.typed(), "alice", "the name is still there");
        assert!(desk.flow.card.hidden.is_empty());
        // Enter before greetd has answered the cancel waits for it.
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "");
        desk.say(Response::Success);
        assert_eq!(desk.sent.take(), "cancel");
        desk.say(Response::Success);
        assert_eq!(desk.sent.take(), "create:alice");
    }
}

#[test]
fn editing_the_name_takes_back_an_enter_that_still_waits() {
    let mut desk = Desk::at_password();
    desk.key(ESCAPE);
    desk.key(ENTER);
    desk.type_text("x");
    desk.sent.take();
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "");
    assert_eq!(desk.typed(), "alicex");
}

#[test]
fn another_username_does_not_shorten_the_wait() {
    let mut desk = Desk::at_password();
    desk.wrong();
    desk.next_prompt(SEC);
    desk.wrong();
    desk.next_prompt(2 * SEC);
    desk.wrong();
    desk.key(ESCAPE);
    assert_eq!(desk.flow.prompt(), "Username");
    desk.flow.target().0.clear();
    desk.type_text("bob");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "");
    assert_eq!(desk.row(), "<4000>");
    desk.pass(4 * SEC);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:bob");
}

#[test]
fn a_fingerprint_wait_closes_the_field_and_sends_nothing_for_a_key() {
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.type_text("ear");
    desk.pam(Pam::Info, "Place your finger on the fingerprint reader");
    assert_eq!(desk.sent.take(), "ack");
    assert_eq!(desk.state(), PasswordFieldState::Disabled);
    assert_eq!(
        desk.row(),
        "Place your finger on the fingerprint reader. Or wait to type your password."
    );
    assert_eq!(desk.typed(), "*", "what was typed before is gone");
    // Escape and Shift+Tab wait for greetd's turn to end (the tests
    // below); the Enter after them takes them back.
    for action in [ESCAPE, KeyAction::Previous, ENTER] {
        desk.type_text("x");
        desk.key(action);
        assert_eq!(
            (desk.sent.take().as_str(), desk.typed().as_str()),
            ("", "*")
        );
    }
    assert!(!desk.flow.can_go_back());
    // The sensor gave up: the password, with nothing said about fingers.
    desk.pam(Pam::Secret, "Password: ");
    assert_eq!(
        (desk.state(), desk.row().as_str()),
        (PasswordFieldState::Idle, "")
    );
    // Or it did not.
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.pam(Pam::Info, "Swipe your right index finger across the reader");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "ack start");
}

#[test]
fn a_security_key_message_keeps_the_field_busy_and_shown() {
    let mut desk = Desk::at_password();
    desk.type_text("right");
    desk.key(ENTER);
    desk.pam(Pam::Info, "Please touch the device.");
    assert_eq!(desk.state(), PasswordFieldState::Checking);
    desk.pass(SLOW);
    assert_eq!(desk.row(), "Please touch the device.");
}

#[test]
fn the_newest_messages_are_shown_and_odd_text_is_cleaned() {
    let mut desk = Desk::new();
    desk.enter_name("alice");
    for text in ["one", "two", "three", "four", "fi\u{202e}ve\u{1b}[2J\n"] {
        desk.pam(Pam::Info, text);
    }
    assert_eq!(desk.row(), "two three four fi ve [2J");
    desk.pam(Pam::Info, &"long ".repeat(400));
    assert!(desk.row().starts_with("long long"), "{}", desk.row());
    assert!(desk.row().len() <= 512);
    desk.pam(Pam::Info, "\u{200b} \n");
    assert!(
        desk.row().starts_with("long"),
        "an empty message says nothing"
    );
    // A prompt with nothing in it is the password's.
    desk.pam(Pam::Secret, "\u{7} : ");
    assert_eq!(desk.flow.prompt(), "");
}

#[test]
fn a_name_that_cannot_be_drawn_is_still_sent_as_typed() {
    let mut desk = Desk::new();
    desk.enter_name("مريم");
    assert_eq!(desk.flow.title(), "مريم");
    let mut desk = Desk::new();
    desk.type_text(&"n".repeat(5000));
    assert_eq!(desk.typed().len(), MAX_USERNAME);
    desk.key(ENTER);
    assert!(desk.flow.title().ends_with('…'));
    let mut desk = Desk::new();
    desk.type_text("\u{200e}");
    desk.key(ENTER);
    assert_eq!(desk.flow.title(), "?");
    assert!(desk.flow.names_someone());
}

#[test]
fn an_error_from_greetd_leads_back_to_the_username() {
    let error = || Response::Error {
        error_type: ErrorType::Error,
        description: "a session is already being configured".into(),
    };
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.say(error());
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "cancel");
    assert_eq!(desk.row(), SERVICE_ERROR);
    assert_eq!(
        (desk.flow.prompt(), desk.typed().as_str()),
        ("Username", "alice")
    );
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "cancel", "and it can be tried again");
    // The session itself failing to start reads differently.
    let mut desk = Desk::at_password();
    desk.type_text("right");
    desk.key(ENTER);
    desk.say(Response::Success);
    desk.say(error());
    desk.say(Response::Success);
    assert_eq!(desk.row(), NOT_STARTED);
    assert_eq!(desk.flow.ending(), None);
}

#[test]
fn a_prompt_of_an_unknown_kind_is_cancelled_not_answered() {
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.pam(Pam::Unknown, "Scan your retina");
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.row(), SERVICE_ERROR);
}

/// From every stage, a service that goes away is said, retried, and the
/// login it interrupted is taken up again.
#[test]
fn a_login_service_that_goes_away_is_retried_from_every_stage() {
    type At = (&'static str, fn() -> Desk, &'static str);
    let stages: [At; 5] = [
        ("username", Desk::new, ""),
        (
            "busy",
            || {
                let mut desk = Desk::new();
                desk.enter_name("alice");
                desk.type_text("ahead");
                desk
            },
            "cancel",
        ),
        (
            "prompt",
            || {
                let mut desk = Desk::at_password();
                desk.type_text("half");
                desk
            },
            "cancel",
        ),
        (
            "refused",
            || {
                let mut desk = Desk::at_password();
                desk.wrong();
                desk
            },
            "",
        ),
        (
            "leaving",
            || {
                let mut desk = Desk::at_password();
                desk.key(ESCAPE);
                desk.sent.take();
                desk
            },
            "",
        ),
    ];
    for (at, stage, then) in stages {
        let mut desk = stage();
        desk.flow.offline(desk.now);
        assert_eq!(desk.row(), OFFLINE, "{at}");
        assert_eq!(desk.state(), PasswordFieldState::Disabled, "{at}");
        assert!(desk.flow.card.hidden.is_empty(), "{at}");
        assert_eq!(desk.flow.reconnect_at(), Some(desk.now + RECONNECT), "{at}");
        desk.type_text("x");
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "", "{at}");
        desk.flow.connected(&mut desk.sent, desk.now);
        assert_eq!(desk.sent.take(), then, "{at}");
        assert_eq!(desk.flow.reconnect_at(), None, "{at}");
        assert_ne!(desk.row(), OFFLINE, "{at}");
    }
}

#[test]
fn an_enter_waiting_for_the_cancel_survives_a_lost_connection() {
    let mut desk = Desk::at_password();
    desk.key(ESCAPE);
    desk.key(ENTER);
    desk.sent.take();
    desk.flow.offline(desk.now);
    desk.flow.connected(&mut desk.sent, desk.now);
    assert_eq!(desk.sent.take(), "cancel");
}

#[test]
fn a_write_that_fails_is_a_lost_connection() {
    let mut desk = Desk::at_password();
    desk.type_text("half");
    desk.sent.broken = true;
    desk.key(ENTER);
    assert_eq!(desk.row(), OFFLINE);
    assert!(desk.flow.card.hidden.is_empty());
    let mut desk = Desk::new();
    desk.sent.broken = true;
    desk.type_text("alice");
    desk.key(ENTER);
    assert_eq!(desk.row(), OFFLINE);
    let mut desk = Desk::at_password();
    desk.sent.broken = true;
    desk.key(ESCAPE);
    assert_eq!(desk.row(), OFFLINE);
}

#[test]
fn a_connection_lost_while_the_session_starts_ends_the_screen() {
    for broken in [false, true] {
        let mut desk = Desk::at_password();
        desk.type_text("right");
        desk.key(ENTER);
        desk.sent.broken = broken;
        desk.say(Response::Success);
        if !broken {
            desk.flow.offline(desk.now);
        }
        assert_eq!(desk.flow.ending(), Some(Ending::Unknown), "{broken}");
    }
}

#[test]
fn a_half_typed_answer_is_forgotten_and_a_username_is_not() {
    let after = 10 * SEC;
    let mut desk = Desk::new();
    desk.type_text("ali");
    assert_eq!(desk.flow.forget_at(after), None);
    for kind in [Pam::Secret, Pam::Visible] {
        let mut desk = Desk::new();
        desk.enter_name("alice");
        desk.pam(kind, "Code: ");
        assert_eq!(desk.flow.forget_at(after), None, "nothing typed");
        desk.type_text("12");
        let due = desk.now + after;
        assert_eq!(desk.flow.forget_at(after), Some(due));
        assert!(!desk.flow.forget_if_idle(due - SEC, after));
        assert!(desk.flow.forget_if_idle(due, after));
        assert_eq!(desk.typed().trim_start_matches('*'), "");
        assert!(desk.flow.can_go_back(), "the prompt is still there");
    }
}

#[test]
fn escape_drops_the_login_a_lost_connection_interrupted() {
    for prompted in [false, true] {
        let mut desk = Desk::new();
        desk.enter_name("alcie");
        if prompted {
            desk.pam(Pam::Secret, "Password: ");
            desk.type_text("half");
        }
        desk.flow.offline(desk.now);
        assert_eq!(desk.flow.title(), "alcie");
        desk.key(ESCAPE);
        assert_eq!(desk.flow.title(), TITLE);
        assert_eq!(desk.typed(), "", "the name is gone from the field too");
        assert_eq!(desk.row(), OFFLINE);
        assert_eq!(desk.flow.reconnect_at(), Some(desk.now + RECONNECT));
        desk.flow.connected(&mut desk.sent, desk.now);
        assert_eq!(
            (desk.sent.take(), desk.row()),
            (String::new(), String::new())
        );
        desk.enter_name("alice");
    }
    // With nobody named there is nothing to drop, and it does no harm.
    let mut desk = Desk::new();
    desk.flow.offline(desk.now);
    desk.key(ESCAPE);
    assert_eq!(desk.row(), OFFLINE);
}

impl Desk {
    /// The connection breaks, and greetd is back at the next try.
    fn lose(&mut self) {
        self.flow.offline(self.now);
        if self.flow.ending().is_none() {
            self.now += RECONNECT;
            self.flow.connected(&mut self.sent, self.now);
        }
    }

    /// The login that goes on after [`Self::lose`].
    fn resumes(&mut self, name: &str) {
        assert_eq!(self.sent.take(), "cancel");
        self.say(Response::Success);
        assert_eq!(self.sent.take(), format!("create:{name}"));
    }
}

#[test]
fn a_name_that_keeps_breaking_the_connection_is_dropped_and_then_the_screen_ends() {
    let mut desk = Desk::new();
    for (name, last) in [("alcie", false), ("alcei", true)] {
        desk.enter_name(name);
        for _ in 1..LOSSES_PER_NAME {
            desk.lose();
            desk.resumes(name);
        }
        desk.lose();
        assert_eq!(desk.sent.take(), "", "{name} is not tried again");
        if last {
            break;
        }
        assert_eq!(desk.row(), DROPPED);
        assert_eq!((desk.flow.title(), desk.typed()), (TITLE, String::new()));
        assert_eq!(desk.flow.ending(), None);
    }
    assert!(matches!(desk.flow.ending(), Some(Ending::GaveUp(_))));
}

#[test]
fn a_service_that_breaks_every_connection_at_once_ends_the_screen_too() {
    let mut desk = Desk::new();
    for _ in 1..MAX_LOSSES {
        desk.lose();
        assert_eq!(desk.flow.ending(), None);
    }
    desk.lose();
    assert!(matches!(desk.flow.ending(), Some(Ending::GaveUp(_))));
}

#[test]
fn a_decided_login_forgives_the_losses_and_a_failed_try_is_none() {
    let mut desk = Desk::at_password();
    for _ in 1..LOSSES_PER_NAME {
        desk.lose();
        desk.resumes("alice");
    }
    desk.pam(Pam::Secret, "Password: ");
    desk.wrong();
    desk.next_prompt(SEC);
    for _ in 1..LOSSES_PER_NAME {
        desk.lose();
        desk.resumes("alice");
    }
    assert_eq!(desk.flow.title(), "alice");
    // The service is gone for an hour: tried for all of it.
    for _ in 0..1800 {
        desk.flow.offline(desk.now);
        desk.now += RECONNECT;
    }
    assert_eq!(desk.flow.ending(), None);
    assert_eq!(desk.row(), OFFLINE);
}

#[test]
fn an_answer_that_never_comes_is_said_and_then_ends_the_screen() {
    type At = (&'static str, fn() -> Desk);
    let stages: [At; 4] = [
        ("asking who", || {
            let mut desk = Desk::new();
            desk.enter_name("alice");
            desk
        }),
        ("checking", || {
            let mut desk = Desk::at_password();
            desk.type_text("right");
            desk.key(ENTER);
            desk
        }),
        ("starting", || {
            let mut desk = Desk::at_password();
            desk.type_text("right");
            desk.key(ENTER);
            desk.say(Response::Success);
            desk
        }),
        ("leaving", || {
            let mut desk = Desk::at_password();
            desk.key(ESCAPE);
            desk.key(ENTER);
            desk
        }),
    ];
    for (at, stage) in stages {
        let mut desk = stage();
        desk.sent.take();
        desk.pass(QUIET - SEC);
        assert_ne!(desk.row(), UNANSWERED, "{at}");
        if at != "leaving" {
            desk.key(ESCAPE);
        }
        assert_eq!(desk.flow.ending(), None, "{at}: too early for Escape");
        assert_eq!(desk.flow.deadline(desk.now), Some(desk.now + SEC), "{at}");
        desk.pass(SEC);
        assert_eq!(desk.row(), UNANSWERED, "{at}");
        for other in [KeyAction::Previous, ENTER, KeyAction::Next] {
            desk.key(other);
            assert_eq!(desk.flow.ending(), None, "{at}: only Escape leaves");
        }
        let end = desk.now + (GIVE_UP - QUIET);
        assert_eq!(desk.flow.deadline(desk.now), Some(end), "{at}");
        assert_eq!(desk.sent.take(), "", "{at}");
        desk.key(ESCAPE);
        assert!(
            matches!(desk.flow.ending(), Some(Ending::GaveUp(_))),
            "{at}"
        );
        // With nobody there it leaves by itself.
        let mut desk = stage();
        desk.pass(GIVE_UP - SEC);
        assert_eq!(desk.flow.ending(), None, "{at}");
        desk.pass(SEC);
        assert!(
            matches!(desk.flow.ending(), Some(Ending::GaveUp(_))),
            "{at}"
        );
    }
}

#[test]
fn a_late_answer_takes_the_warning_back() {
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.pass(QUIET);
    assert_eq!(desk.row(), UNANSWERED);
    desk.pam(Pam::Secret, "Password: ");
    assert_eq!(desk.row(), "");
    // Now it is the person who takes as long as they like.
    desk.pass(100 * GIVE_UP);
    assert_eq!((desk.flow.ending(), desk.row()), (None, String::new()));
}

#[test]
fn each_message_restarts_the_silence_but_not_the_whole_wait() {
    let mut desk = Desk::new();
    desk.enter_name("alice");
    let began = desk.now;
    for _ in 0..GIVE_UP.as_secs() / QUIET.as_secs() + 2 {
        if desk.flow.ending().is_some() {
            break;
        }
        assert_ne!(desk.row(), UNANSWERED);
        desk.pam(Pam::Info, "Touch your security key.");
        desk.pass(QUIET - SEC);
    }
    assert!(matches!(desk.flow.ending(), Some(Ending::GaveUp(_))));
    assert!(desk.now - began < GIVE_UP + QUIET);
    // A reader's own time may be set long: its instruction stays.
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.pam(Pam::Info, "Place your finger on the fingerprint reader");
    desk.pass(QUIET_FINGER - SEC);
    assert!(desk.row().starts_with("Place your finger"));
    desk.pass(SEC);
    assert_eq!(desk.row(), UNANSWERED);
    desk.key(ESCAPE);
    assert!(matches!(desk.flow.ending(), Some(Ending::GaveUp(_))));
}

#[test]
fn messages_without_end_lead_back_to_the_username() {
    use crate::greetd::conversation::MAX_NOTICES;
    // The second is one the screen never shows.
    for text in [
        "Still here.",
        "The account is locked due to 3 failed logins.",
    ] {
        let mut desk = Desk::new();
        desk.enter_name("alice");
        for _ in 0..MAX_NOTICES {
            desk.pam(Pam::Info, text);
            assert_eq!(desk.sent.take(), "ack");
        }
        desk.pam(Pam::Info, text);
        assert_eq!(desk.sent.take(), "cancel");
        desk.say(Response::Success);
        assert_eq!(
            (desk.flow.title(), desk.row().as_str()),
            (TITLE, SERVICE_ERROR)
        );
        assert_eq!(desk.sent.take(), "");
    }
}

#[test]
fn this_screens_own_wait_never_calls_the_account_locked() {
    let mut desk = Desk::at_password();
    for wait in [SEC, 2 * SEC, 4 * SEC] {
        desk.wrong();
        if wait > SHORT_WAIT {
            break;
        }
        desk.next_prompt(wait);
    }
    assert_eq!(desk.state(), PasswordFieldState::Lockout);
    // With no prompt the field would say "Locked".
    assert_eq!(desk.flow.prompt(), "Password");
}

/// Tab enters a typed username and moves on to the password, the next
/// field; it never submits an answer, typed or not, and does nothing with
/// an empty name. `tab_submits` says which.
#[test]
fn tab_enters_a_typed_name_and_never_submits_an_answer() {
    let mut desk = Desk::new();
    assert!(!desk.flow.tab_submits());
    desk.key(KeyAction::Next);
    assert_eq!(desk.sent.take(), "", "an empty name is not entered by Tab");
    desk.type_text("alice");
    assert!(desk.flow.tab_submits());
    desk.key(KeyAction::Next);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:alice");
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("right");
    assert!(!desk.flow.tab_submits());
    desk.key(KeyAction::Next);
    assert_eq!(desk.sent.take(), "", "a password is never sent by Tab");
    assert_eq!(desk.typed(), "*right", "and is kept");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "[right]");
    desk.pam(Pam::Visible, "Verification code: ");
    desk.type_text("123456");
    assert!(!desk.flow.tab_submits());
    desk.key(KeyAction::Next);
    assert_eq!(desk.sent.take(), "");
}

/// Shift+Tab (or Escape) while greetd has the turn, PAM checking a
/// password: nothing can be sent until greetd answers (it reads one request
/// at a time), so the back waits for that answer. A next prompt is then
/// cancelled and the username asked again, with the name kept, and the
/// next Enter starts a fresh login.
#[test]
fn a_back_while_pam_checks_waits_for_its_answer_then_cancels() {
    for action in [KeyAction::Previous, ESCAPE] {
        let mut desk = Desk::at_password();
        desk.type_text("guess");
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "[guess]");
        assert!(desk.flow.previous_goes_back());
        desk.key(action);
        assert_eq!(desk.sent.take(), "", "nothing goes while PAM checks");
        // PAM asks again (a second factor, or the password once more).
        desk.pam(Pam::Secret, "Password: ");
        assert_eq!(desk.sent.take(), "cancel", "{action:?}");
        assert_eq!(desk.flow.prompt(), "Username");
        assert_eq!(desk.typed(), "alice", "the name is kept");
        assert!(!desk.flow.previous_goes_back());
        desk.say(Response::Success);
        assert_eq!(desk.sent.take(), "");
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "cancel", "the next login cancels first");
        desk.say(Response::Success);
        assert_eq!(desk.sent.take(), "create:alice", "a fresh login");
    }
}

/// The checked answer is refused: the back lands on the username (the
/// refusal's own cancel already went), and the wait after a refusal stays.
#[test]
fn a_back_while_pam_checks_then_a_refusal_asks_who_again() {
    let mut desk = Desk::at_password();
    desk.type_text("wrong");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "[wrong]");
    desk.key(KeyAction::Previous);
    desk.refuse();
    assert_eq!(desk.sent.take(), "cancel");
    assert_eq!(desk.flow.prompt(), "Username");
    assert_eq!(desk.typed(), "alice");
    // The refusal's wait is not undone by going back.
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "");
    desk.pass(SEC);
    assert_eq!(desk.sent.take(), "cancel");
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:alice");
}

/// A login that succeeds while a back waits goes on: there is nothing to go
/// back to. An Enter after the back takes it back.
#[test]
fn a_back_waiting_gives_way_to_a_success_or_a_later_enter() {
    let mut desk = Desk::at_password();
    desk.type_text("right");
    desk.key(ENTER);
    desk.sent.take();
    desk.key(KeyAction::Previous);
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "start");

    let mut desk = Desk::at_password();
    desk.type_text("right");
    desk.key(ENTER);
    desk.sent.take();
    desk.key(KeyAction::Previous);
    desk.key(ENTER);
    desk.pam(Pam::Visible, "Verification code: ");
    assert_eq!(desk.sent.take(), "", "the code is asked, not cancelled");
    assert_eq!(desk.flow.prompt(), "Verification code");
}

/// Waiting for a finger is greetd's turn too: Shift+Tab waits until the
/// sensor gives up or is touched, and then goes back.
#[test]
fn a_back_at_a_fingerprint_prompt_goes_back_once_pam_moves_on() {
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.pam(Pam::Info, "Place your finger on the fingerprint reader");
    assert_eq!(desk.sent.take(), "ack");
    desk.key(KeyAction::Previous);
    assert_eq!(desk.sent.take(), "");
    // Another message: still greetd's turn, still waiting.
    desk.pam(Pam::Info, "Failed to match fingerprint");
    assert_eq!(desk.sent.take(), "ack");
    desk.pam(Pam::Secret, "Password: ");
    assert_eq!(desk.sent.take(), "cancel");
    assert_eq!(desk.flow.prompt(), "Username");
    assert_eq!(desk.typed(), "alice");
}

/// Shift+Tab from a later step goes back at once: the password, a second
/// prompt, and the countdown after refusals, so someone else can sign in.
/// On the username itself it is not the field's (the power row's, when
/// there is one).
#[test]
fn shift_tab_from_each_later_step_goes_back_to_the_username() {
    let mut desk = Desk::new();
    assert!(!desk.flow.previous_goes_back());
    desk.type_text("alice");
    desk.key(KeyAction::Previous);
    assert_eq!(
        (desk.sent.take().as_str(), desk.typed().as_str()),
        ("", "alice")
    );
    // The password.
    let mut desk = Desk::at_password();
    desk.type_text("half");
    assert!(desk.flow.previous_goes_back());
    desk.key(KeyAction::Previous);
    assert_eq!(desk.sent.take(), "cancel");
    assert_eq!(
        (desk.flow.prompt(), desk.typed().as_str()),
        ("Username", "alice")
    );
    // A second prompt.
    let mut desk = Desk::at_password();
    desk.type_text("right");
    desk.key(ENTER);
    desk.pam(Pam::Visible, "Verification code: ");
    desk.sent.take();
    desk.type_text("12");
    desk.key(KeyAction::Previous);
    assert_eq!(desk.sent.take(), "cancel");
    assert_eq!(
        (desk.flow.prompt(), desk.typed().as_str()),
        ("Username", "alice")
    );
    // The countdown after three refusals.
    let mut desk = Desk::at_password();
    desk.wrong();
    desk.next_prompt(SEC);
    desk.wrong();
    desk.next_prompt(2 * SEC);
    desk.wrong();
    assert!(desk.row().starts_with('<'), "{}", desk.row());
    assert!(desk.flow.previous_goes_back());
    desk.key(KeyAction::Previous);
    assert_eq!(desk.sent.take(), "");
    assert_eq!(
        (desk.flow.prompt(), desk.typed().as_str()),
        ("Username", "alice")
    );
}

/// With greetd gone, Shift+Tab from a later step goes back to the
/// username with the name kept, sending nothing (there is no connection);
/// from the username it is not the field's, and the name stays. Once
/// greetd is back the card asks who, and Enter starts a fresh login.
#[test]
fn shift_tab_with_greetd_gone_goes_back_keeping_the_name_and_then_leaves_the_field() {
    for prompted in [false, true] {
        let mut desk = Desk::new();
        desk.enter_name("alice");
        if prompted {
            desk.pam(Pam::Secret, "Password: ");
            desk.type_text("half");
        }
        desk.flow.offline(desk.now);
        let retry = desk.flow.reconnect_at();
        assert!(desk.flow.previous_goes_back(), "{prompted}");
        desk.key(KeyAction::Previous);
        assert_eq!(desk.sent.take(), "", "{prompted}");
        assert_eq!(
            (desk.flow.title(), desk.flow.prompt(), desk.typed().as_str()),
            (TITLE, "Username", "alice"),
            "{prompted}"
        );
        assert_eq!(desk.row(), OFFLINE, "{prompted}");
        assert_eq!(desk.flow.reconnect_at(), retry, "{prompted}");
        // Now on the username: Shift+Tab is the power row's, and one that
        // reaches the flow anyway (no row) does no harm.
        assert!(!desk.flow.previous_goes_back(), "{prompted}");
        desk.key(KeyAction::Previous);
        assert_eq!(desk.typed(), "alice", "{prompted}");
        desk.flow.connected(&mut desk.sent, desk.now);
        assert_eq!(desk.sent.take(), "", "{prompted}: nothing resumes");
        assert_eq!(
            (desk.flow.prompt(), desk.row()),
            ("Username", String::new())
        );
        desk.key(ENTER);
        assert_eq!(desk.sent.take(), "cancel", "{prompted}");
        desk.say(Response::Success);
        assert_eq!(desk.sent.take(), "create:alice", "{prompted}");
    }
    // Interrupted on the username: Shift+Tab is never the field's.
    let mut desk = Desk::new();
    desk.type_text("bob");
    desk.flow.offline(desk.now);
    assert!(!desk.flow.previous_goes_back());
    desk.key(KeyAction::Previous);
    assert_eq!(
        (desk.sent.take().as_str(), desk.typed().as_str()),
        ("", "bob")
    );
}

/// The end of the whole wait stays a deadline once it is past: a wake at
/// that very moment, before `tick` gave up, still has one more, and the
/// screen ends there.
#[test]
fn the_end_of_the_wait_is_still_a_deadline_once_it_is_past() {
    let mut desk = Desk::new();
    desk.enter_name("alice");
    let end = desk.now + GIVE_UP;
    for late in [Duration::ZERO, SEC] {
        let now = end + late;
        assert_eq!(desk.flow.deadline(now), Some(end), "{late:?} past the end");
    }
    desk.pass(GIVE_UP);
    assert!(matches!(desk.flow.ending(), Some(Ending::GaveUp(_))));
}

/// The whole wait counts from what greetd was last asked: an answer, or the
/// cancel Escape sends, starts it again, so a person who sat at the prompt
/// for longer than it is not sent to the text login a moment later.
#[test]
fn an_answer_or_an_escape_after_a_long_prompt_starts_the_wait_again() {
    for leave in [false, true] {
        let mut desk = Desk::at_password();
        desk.pass(GIVE_UP + SEC);
        assert_eq!(desk.flow.ending(), None, "the person's own time");
        if leave {
            desk.key(ESCAPE);
            assert_eq!(desk.sent.take(), "cancel");
        } else {
            desk.type_text("right");
            desk.key(ENTER);
            assert_eq!(desk.sent.take(), "[right]");
        }
        desk.pass(SEC);
        assert_eq!(desk.flow.ending(), None, "escape: {leave}");
        desk.pass(GIVE_UP - 2 * SEC);
        assert_eq!(desk.flow.ending(), None, "escape: {leave}");
        desk.pass(SEC);
        assert!(
            matches!(desk.flow.ending(), Some(Ending::GaveUp(_))),
            "escape: {leave}"
        );
    }
}

/// Giving up wipes what was typed ahead for the prompt that never came,
/// whether the wait ran out or Escape left it.
#[test]
fn giving_up_wipes_an_answer_typed_ahead() {
    for escape in [false, true] {
        let mut desk = Desk::new();
        desk.enter_name("alice");
        desk.type_text("secret");
        assert_eq!(desk.typed(), "*secret");
        if escape {
            desk.pass(QUIET);
            desk.key(ESCAPE);
        } else {
            desk.pass(GIVE_UP);
        }
        assert!(
            matches!(desk.flow.ending(), Some(Ending::GaveUp(_))),
            "escape: {escape}"
        );
        assert_eq!(desk.typed(), "*", "escape: {escape}");
    }
}

/// The bound on PAM's messages is per question: an answer starts the count
/// again, so a module that talks a lot before and after the password is not
/// taken for one that never stops.
#[test]
fn an_answer_starts_the_count_of_messages_again() {
    use crate::greetd::conversation::MAX_NOTICES;
    let mut desk = Desk::new();
    desk.enter_name("alice");
    for _ in 0..MAX_NOTICES - 1 {
        desk.pam(Pam::Info, "Still here.");
        assert_eq!(desk.sent.take(), "ack");
    }
    desk.pam(Pam::Secret, "Password: ");
    desk.type_text("right");
    desk.key(ENTER);
    assert_eq!(desk.sent.take(), "[right]");
    for _ in 0..MAX_NOTICES {
        desk.pam(Pam::Info, "Still here.");
        assert_eq!(desk.sent.take(), "ack");
    }
    assert_eq!(desk.flow.title(), "alice");
}

/// A back pressed while PAM checks says that the screen goes back once the
/// check is done, in place of the busy line; an Enter that takes the back
/// back takes the line too, and the back, once it happens, leaves no trace.
#[test]
fn a_back_waiting_for_pam_says_so_until_it_happens_or_an_enter_takes_it_back() {
    for action in [KeyAction::Previous, ESCAPE] {
        let mut desk = Desk::at_password();
        desk.type_text("guess");
        desk.key(ENTER);
        desk.sent.take();
        assert_eq!(desk.row(), "");
        desk.key(action);
        assert_eq!(desk.row(), GOING_BACK, "{action:?}");
        desk.pass(SLOW);
        assert_eq!(desk.row(), GOING_BACK, "{action:?}: over the busy line");
        // An Enter takes the back back: the busy line again.
        desk.key(ENTER);
        assert_eq!(desk.row(), STILL_CHECKING, "{action:?}");
        // Pressed again, it goes back once PAM asks, and says nothing then.
        desk.key(action);
        assert_eq!(desk.row(), GOING_BACK, "{action:?}");
        desk.pam(Pam::Secret, "Password: ");
        assert_eq!(desk.sent.take(), "cancel");
        assert_eq!(desk.flow.prompt(), "Username");
        assert_eq!(desk.row(), "", "{action:?}");
    }
}

/// At a fingerprint reader, or with another message from PAM on the row,
/// the row keeps PAM's words and says the screen goes back after them, in
/// place of the hint to wait for the password; a quiet greetd still says
/// so first.
#[test]
fn a_back_waiting_for_a_finger_keeps_pams_words_and_says_it_goes_back() {
    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.pam(Pam::Info, "Place your finger on the fingerprint reader");
    desk.key(KeyAction::Previous);
    let row = desk.row();
    assert!(row.starts_with("Place your finger"), "{row}");
    assert!(row.ends_with(GOING_BACK) && !row.contains(FINGER), "{row}");
    desk.pam(Pam::Info, "Failed to match fingerprint");
    assert!(desk.row().ends_with(GOING_BACK), "{}", desk.row());
    desk.pass(QUIET_FINGER);
    assert_eq!(desk.row(), UNANSWERED);

    let mut desk = Desk::new();
    desk.enter_name("alice");
    desk.pam(Pam::Info, "Touch your security key.");
    desk.key(ESCAPE);
    assert_eq!(desk.row(), format!("Touch your security key. {GOING_BACK}"));
    desk.key(ENTER);
    assert_eq!(desk.row(), "Touch your security key.");
}

/// A refusal still on the row once the next attempt has begun (said until
/// the next key) gives way to the line about a back waiting for greetd;
/// without a back it stays.
#[test]
fn a_back_waiting_says_so_over_a_refusal_still_on_the_row() {
    let mut desk = Desk::at_password();
    desk.wrong();
    desk.pass(SEC);
    assert_eq!(desk.sent.take(), "cancel", "the next attempt begins");
    assert_eq!(desk.row(), FAILED_TYPED_NAME, "no back: the refusal stays");
    desk.key(KeyAction::Previous);
    assert_eq!(desk.row(), GOING_BACK);
    desk.say(Response::Success);
    assert_eq!(desk.sent.take(), "create:alice");
    assert_eq!(desk.row(), GOING_BACK, "still greetd's turn");
    desk.pam(Pam::Secret, "Password: ");
    assert_eq!(desk.sent.take(), "cancel");
    assert_eq!((desk.flow.prompt(), desk.row().as_str()), ("Username", ""));
}
