//! The greetd conversation as a pure state machine: responses in, the next
//! step out. No I/O and no clock of its own (the caller passes `now`), so
//! every order of responses, and the retry delay, is testable without a
//! socket or a sleep. The headless `scootgreet login` and the login screen
//! (`screen::flow`) drive the same machine.
//!
//! **The cancel discipline.** greetd 0.10.3 keeps a session under
//! configuration until someone cancels it: an EOF on the greeter's
//! connection returns without a cancel (`greetd/src/server.rs:73`), a
//! failed session's last message stays cached (`session/interface.rs:159-165`),
//! and the next `create_session` then fails with "a session is already being
//! configured" (`context.rs:185-186`). So this machine sends
//! `cancel_session` before every `create_session` (which covers the first
//! one after a connect or a reconnect) and after every `error` response.
//! Cancelling with nothing pending is a no-op returning `success`
//! (`context.rs:224-230`). A cancel answered with an `error` still counts:
//! greetd drops the session before it reports failing to tell the session's
//! worker, which after an `auth_error` has already exited (see
//! `on_cancelled`).
//!
//! **The start invariant.** `start_session` is sent from one place only:
//! the `success` that ends authentication (the answer to `create_session`
//! or to a `post_auth_message_response`). greetd starts a session only once
//! `start_session` has succeeded and the greeter has exited
//! (`context.rs:270-299,338-371`), so a client that dies at any earlier
//! step leaves no session behind, only a configuring one the next client
//! cancels.
//!
//! **Rate limiting, uniform.** After every `auth_error`, whatever caused it
//! (a wrong answer, an unknown user, `pam_faillock`), the next [`begin`]
//! waits: 1 s after the first failure, doubling to a cap of 16 s
//! ([`retry_delay`]). The count resets only when a login succeeds. Every
//! client of this machine inherits it; [`Conversation::locked_until`] is the
//! "locked until T" a screen shows. It sits on top of PAM's own failure
//! delay and lockout, and it is not a boundary against a hostile process
//! running as the greeter user, which can talk to greetd directly.
//!
//! **Nothing says whether an account exists.** A refusal carries no text:
//! greetd's description names PAM's return code (`pam_authenticate:
//! AUTH_ERR`, or `USER_UNKNOWN` from some modules), which can differ
//! between an account that exists and one that does not. And
//! `pam_faillock`'s messages ("The account is locked due to 3 failed
//! logins.", "(5 minutes left to unlock)", or their translation in any
//! language Linux-PAM ships) are sent only for an account it tracks, so
//! they are acknowledged to greetd and never surfaced
//! ([`is_lockout_message`]). A caller shows the same thing for every
//! refusal: its own fixed wording and the time until the next attempt.
//!
//! [`begin`]: Conversation::begin

use std::time::{Duration, Instant};

use super::frame::{ErrorType, MessageKind, Request, Response};
use super::lockout::is_lockout_message;

#[cfg(test)]
mod tests;

/// The first retry delay after an `auth_error`.
pub const RETRY_BASE: Duration = Duration::from_secs(1);
/// The longest retry delay.
pub const RETRY_CAP: Duration = Duration::from_secs(16);

/// The most messages PAM may send without asking anything. Real stacks send
/// a handful (`pam_fprintd` two or three for each of its three tries); a
/// module that never stops would otherwise keep both ends busy for ever.
pub const MAX_NOTICES: u32 = 100;

/// How long to wait before the next attempt after `failures` consecutive
/// `auth_error`s: 0 for none, then 1 s, 2 s, 4 s, 8 s and 16 s from then on.
pub fn retry_delay(failures: u32) -> Duration {
    match failures {
        0 => Duration::ZERO,
        n => {
            // 2^(n-1) seconds, saturating well before any overflow.
            let shift = (n - 1).min(4);
            RETRY_BASE.saturating_mul(1 << shift).min(RETRY_CAP)
        }
    }
}

/// Who to log in, and the session to start once authenticated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Login {
    pub username: String,
    /// `start_session`'s `cmd`. greetd joins it with spaces and runs it
    /// with `/bin/sh -c "exec …"` (`session/worker.rs:228-235,267-272`).
    pub cmd: Vec<String>,
    /// `start_session`'s `env`, `NAME=value` each.
    pub env: Vec<String>,
}

/// What the caller does next.
#[derive(Debug, PartialEq, Eq)]
pub enum Next<'a> {
    /// Send this request, then pass greetd's response to
    /// [`Conversation::on_response`].
    Send(Request<'a>),
    /// PAM asks a question. Send the answer as a `secret::AnswerFrame` and
    /// call [`Conversation::answer_sent`], or call [`Conversation::abort`]
    /// when there is no answer. `echo` is false for a `secret` prompt.
    Ask { echo: bool, prompt: &'a str },
    /// PAM says something (`error` true for an error message). Show it,
    /// then call [`Conversation::acknowledged`].
    Notice { error: bool, text: &'a str },
    /// An answer was sent: read greetd's response.
    Await,
    /// The login was refused (`auth_error`, for any reason) and the session
    /// has been cancelled. Carries no text, so nothing can tell an unknown
    /// account from a wrong answer: show fixed wording. Call
    /// [`Conversation::begin`] next either way: it answers [`Next::Wait`]
    /// until `locked_until`, then starts the next attempt when `retry` is
    /// true, or fails with [`Reason::Refused`] when it is false. The wait
    /// comes first in both cases, so a last refusal takes as long as any
    /// other.
    Rejected { locked_until: Instant, retry: bool },
    /// Too soon after a refusal: call [`Conversation::begin`] again at or
    /// after this instant.
    Wait(Instant),
    /// `start_session` succeeded. The greeter exits now; greetd starts the
    /// session once it has.
    Started,
    /// The login cannot go on.
    Failed(Failure<'a>),
}

/// Why a conversation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure<'a> {
    pub reason: Reason<'a>,
    /// Whether greetd has confirmed a `cancel_session` since the last
    /// `create_session`. When false (a protocol error mid-conversation),
    /// the caller reconnects and cancels before giving up, so it never
    /// leaves a configuring session behind.
    pub cancelled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason<'a> {
    /// greetd answered `error` (or an `error_type` this client does not
    /// know) while authenticating. Its description.
    Greetd(&'a str),
    /// `start_session` failed. greetd's description.
    StartFailed(&'a str),
    /// A response that does not fit the conversation (an unknown message
    /// kind, a prompt after `start_session`, a response with nothing
    /// asked).
    Protocol(&'static str),
    /// The caller had no answer for a prompt.
    Aborted,
    /// No further attempt: the attempt cap was reached, or PAM refused an
    /// attempt without asking anything (`pam_deny`, `pam_succeed_if`
    /// requisite, a `pam_faillock preauth` lockout), which another attempt
    /// would only repeat.
    Refused,
    /// The caller called a method in a state that does not take it: a bug
    /// in the driver, reported rather than panicked on.
    Misuse(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Nothing under configuration (never started, or cancelled after a
    /// refusal).
    Idle,
    /// `cancel_session` sent; what follows its `success`.
    Cancelling(AfterCancel),
    /// `create_session`, an answer or an acknowledgement sent: greetd
    /// answers with the next message, `success` or an error.
    Authenticating,
    /// A `visible` or `secret` prompt is waiting for the caller's answer.
    Asking,
    /// An `info` or `error` message is waiting to be acknowledged.
    Noticing,
    /// `start_session` sent.
    Starting,
    /// Terminal: the session is scheduled.
    Started,
    /// Terminal.
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterCancel {
    /// Send `create_session`.
    Create,
    /// Report the `auth_error` held in `message`, back in `Idle`.
    Reject,
    /// Fail for this reason (`Greetd` and `StartFailed` read `message`).
    Fail(Failed),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failed {
    Greetd,
    Start,
    Protocol(&'static str),
    Aborted,
}

/// One login's conversation with greetd.
#[derive(Debug)]
pub struct Conversation {
    login: Login,
    state: State,
    /// Consecutive `auth_error`s, for the retry delay.
    failures: u32,
    /// Attempts (`create_session`s) begun so far, and the most allowed.
    attempts: u32,
    max_attempts: u32,
    /// Whether the current attempt has sent an answer to a prompt.
    answered: bool,
    /// Messages since the attempt began or a prompt was answered.
    notices: u32,
    /// Set when an attempt was refused before any answer: nothing the
    /// caller can send will change the next one.
    unanswerable: bool,
    /// Set by the caller when its answers have run out.
    answers_exhausted: bool,
    /// No new attempt before this.
    retry_at: Option<Instant>,
    /// greetd's last error description, kept across the cancel that follows
    /// it. Reused, so a retry loop does not allocate per attempt.
    message: String,
}

impl Conversation {
    /// A conversation allowing at most `max_attempts` attempts (at least 1).
    pub fn new(login: Login, max_attempts: u32) -> Self {
        Self {
            login,
            state: State::Idle,
            failures: 0,
            attempts: 0,
            max_attempts: max_attempts.max(1),
            answered: false,
            notices: 0,
            unanswerable: false,
            answers_exhausted: false,
            retry_at: None,
            message: String::new(),
        }
    }

    /// Starts (or, after [`Next::Rejected`], restarts) the login: always
    /// `cancel_session` first, then `create_session`. Before the retry delay
    /// has passed, answers [`Next::Wait`] and changes nothing.
    pub fn begin(&mut self, now: Instant) -> Next<'_> {
        if self.state != State::Idle {
            return self.misuse("begin outside Idle");
        }
        if let Some(at) = self.retry_at
            && now < at
        {
            return Next::Wait(at);
        }
        // After the wait, so the last refusal takes as long as any other.
        if !self.may_retry() {
            self.state = State::Failed;
            return Next::Failed(Failure {
                reason: Reason::Refused,
                cancelled: true,
            });
        }
        self.attempts = self.attempts.saturating_add(1);
        self.answered = false;
        self.notices = 0;
        self.state = State::Cancelling(AfterCancel::Create);
        Next::Send(Request::CancelSession)
    }

    /// The answer to an `Ask` has been written to greetd.
    pub fn answer_sent(&mut self) -> Next<'_> {
        if self.state != State::Asking {
            return self.misuse("answer_sent without a prompt");
        }
        self.answered = true;
        self.notices = 0;
        self.state = State::Authenticating;
        Next::Await
    }

    /// The `Notice` has been shown: acknowledge it to greetd.
    pub fn acknowledged(&mut self) -> Next<'_> {
        if self.state != State::Noticing {
            return self.misuse("acknowledged without a message");
        }
        self.state = State::Authenticating;
        Next::Send(Request::Acknowledge)
    }

    /// The caller cannot answer (no more answers, the user pressed
    /// Escape). Cancels whatever is configured, then fails.
    pub fn abort(&mut self) -> Next<'_> {
        match self.state {
            State::Asking | State::Noticing => {
                self.state = State::Cancelling(AfterCancel::Fail(Failed::Aborted));
                Next::Send(Request::CancelSession)
            }
            State::Idle => {
                self.state = State::Failed;
                Next::Failed(Failure {
                    reason: Reason::Aborted,
                    cancelled: true,
                })
            }
            _ => self.misuse("abort while a request is in flight"),
        }
    }

    /// greetd's response to the request last sent.
    pub fn on_response<'a>(&'a mut self, response: &'a Response, now: Instant) -> Next<'a> {
        match self.state {
            State::Cancelling(after) => self.on_cancelled(after, response),
            State::Authenticating => self.on_authenticating(response, now),
            State::Starting => match response {
                Response::Success => {
                    self.state = State::Started;
                    // The only reset of the rate limit: a login succeeded.
                    self.failures = 0;
                    self.retry_at = None;
                    self.attempts = 0;
                    self.unanswerable = false;
                    Next::Started
                }
                Response::Error { description, .. } => {
                    self.cancel_then_fail(Failed::Start, description)
                }
                Response::AuthMessage { .. } => {
                    self.cancel_then_fail(Failed::Protocol("a prompt after start_session"), "")
                }
            },
            State::Idle | State::Asking | State::Noticing | State::Started | State::Failed => {
                // Nothing was asked: whatever greetd thinks is configured is
                // unknown here, so the caller must reconnect and cancel.
                self.state = State::Failed;
                Next::Failed(Failure {
                    reason: Reason::Protocol("a response with no request outstanding"),
                    cancelled: false,
                })
            }
        }
    }

    fn on_authenticating<'a>(&'a mut self, response: &'a Response, now: Instant) -> Next<'a> {
        match response {
            // The one path to `start_session`: authentication succeeded.
            Response::Success => {
                self.state = State::Starting;
                Next::Send(Request::StartSession {
                    cmd: &self.login.cmd,
                    env: &self.login.env,
                })
            }
            Response::AuthMessage {
                auth_message_type,
                auth_message,
            } => match auth_message_type {
                MessageKind::Visible | MessageKind::Secret => {
                    self.state = State::Asking;
                    Next::Ask {
                        echo: *auth_message_type == MessageKind::Visible,
                        prompt: auth_message,
                    }
                }
                MessageKind::Info | MessageKind::Error if self.notices >= MAX_NOTICES => {
                    self.cancel_then_fail(Failed::Protocol("PAM sends messages without end"), "")
                }
                // Lockout wording exists only for a tracked account: answer
                // it, never show it.
                MessageKind::Info | MessageKind::Error if is_lockout_message(auth_message) => {
                    self.notices += 1;
                    Next::Send(Request::Acknowledge)
                }
                MessageKind::Info | MessageKind::Error => {
                    self.notices += 1;
                    self.state = State::Noticing;
                    Next::Notice {
                        error: *auth_message_type == MessageKind::Error,
                        text: auth_message,
                    }
                }
                MessageKind::Unknown => {
                    self.cancel_then_fail(Failed::Protocol("an unknown auth message type"), "")
                }
            },
            Response::Error {
                error_type: ErrorType::AuthError,
                ..
            } => {
                self.failures = self.failures.saturating_add(1);
                if !self.answered {
                    self.unanswerable = true;
                }
                self.retry_at = Some(now.checked_add(retry_delay(self.failures)).unwrap_or(now));
                self.state = State::Cancelling(AfterCancel::Reject);
                Next::Send(Request::CancelSession)
            }
            Response::Error {
                error_type: ErrorType::Error | ErrorType::Unknown,
                description,
            } => self.cancel_then_fail(Failed::Greetd, description),
        }
    }

    fn on_cancelled<'a>(&'a mut self, after: AfterCancel, response: &'a Response) -> Next<'a> {
        match response {
            // An error counts as cancelled too. greetd 0.10.3 drops the
            // configuring session before it tells its worker
            // (`context.rs:224-230`: `configuring.take()`, then the send),
            // and after an `auth_error` that worker has already exited, so
            // the send fails ("unable to send message: Connection refused")
            // with the session gone either way. Measured on a real greetd
            // 0.10.3: treating it as fatal ended every wrong-then-right
            // login. A future greetd that refuses a cancel outright is still
            // caught: the `create_session` after it fails, and that error
            // ends the login.
            Response::Success | Response::Error { .. } => {}
            Response::AuthMessage { .. } => {
                self.state = State::Failed;
                return Next::Failed(Failure {
                    reason: Reason::Protocol("a prompt in answer to cancel_session"),
                    cancelled: false,
                });
            }
        }
        match after {
            AfterCancel::Create => {
                self.state = State::Authenticating;
                Next::Send(Request::CreateSession {
                    username: &self.login.username,
                })
            }
            AfterCancel::Reject => {
                self.state = State::Idle;
                match self.retry_at {
                    Some(locked_until) => Next::Rejected {
                        locked_until,
                        retry: self.may_retry(),
                    },
                    None => self.misuse("a refusal with no retry time"),
                }
            }
            AfterCancel::Fail(failed) => {
                self.state = State::Failed;
                let reason = match failed {
                    Failed::Greetd => Reason::Greetd(&self.message),
                    Failed::Start => Reason::StartFailed(&self.message),
                    Failed::Protocol(why) => Reason::Protocol(why),
                    Failed::Aborted => Reason::Aborted,
                };
                Next::Failed(Failure {
                    reason,
                    cancelled: true,
                })
            }
        }
    }

    /// Makes the conversation ready for [`Conversation::begin`] again, for
    /// `username` (the same one or another): after a failure, after the
    /// connection broke, or when someone else wants to log in. `begin`
    /// cancels first, so whatever greetd still has configured goes. The
    /// refusals so far and the wait after them stay: another name is no way
    /// around the wait. Does nothing once a session is scheduled.
    /// The login as it stands, for tests.
    #[cfg(test)]
    pub fn login_for_tests(&self) -> &Login {
        &self.login
    }

    /// Who the conversation is for.
    pub fn username(&self) -> &str {
        &self.login.username
    }

    /// The session to start once authenticated, for the next
    /// [`Conversation::begin`]. Does nothing once a session is scheduled.
    pub fn set_command(&mut self, cmd: &[String], env: &[String]) {
        if self.state == State::Started || self.state == State::Starting {
            return;
        }
        self.login.cmd.clear();
        self.login.cmd.extend_from_slice(cmd);
        self.login.env.clear();
        self.login.env.extend_from_slice(env);
    }

    pub fn restart(&mut self, username: &str) {
        if self.state == State::Started {
            return;
        }
        self.login.username.clear();
        self.login.username.push_str(username);
        self.state = State::Idle;
        self.attempts = 0;
        self.answered = false;
        self.unanswerable = false;
        self.answers_exhausted = false;
    }

    fn cancel_then_fail(&mut self, failed: Failed, description: &str) -> Next<'_> {
        self.keep(description);
        self.state = State::Cancelling(AfterCancel::Fail(failed));
        Next::Send(Request::CancelSession)
    }

    fn keep(&mut self, description: &str) {
        self.message.clear();
        self.message.push_str(description);
    }

    fn misuse(&mut self, why: &'static str) -> Next<'_> {
        // A driver bug: what is configured in greetd is unknown, so the
        // caller reconnects and cancels.
        self.state = State::Failed;
        Next::Failed(Failure {
            reason: Reason::Misuse(why),
            cancelled: false,
        })
    }

    /// Whether another attempt may begin after a refusal.
    fn may_retry(&self) -> bool {
        !self.unanswerable && !self.answers_exhausted && self.attempts < self.max_attempts
    }

    /// The caller has no answer left to give: after the current refusal's
    /// wait, [`Conversation::begin`] fails with [`Reason::Refused`] instead
    /// of starting an attempt PAM would count as another failure.
    pub fn out_of_answers(&mut self) {
        self.answers_exhausted = true;
    }

    /// Whether `start_session` is in flight: if the connection breaks now,
    /// greetd may or may not have scheduled the session.
    pub fn start_pending(&self) -> bool {
        self.state == State::Starting
    }

    /// The instant before which [`Conversation::begin`] will not start a new
    /// attempt, while that is still ahead of `now`.
    pub fn locked_until(&self, now: Instant) -> Option<Instant> {
        self.retry_at.filter(|at| now < *at)
    }

    /// Consecutive `auth_error`s so far.
    #[cfg(test)]
    pub fn failures(&self) -> u32 {
        self.failures
    }
}
