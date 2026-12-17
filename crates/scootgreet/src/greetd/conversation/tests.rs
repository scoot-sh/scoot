use super::*;

fn login() -> Login {
    Login {
        username: "alice".into(),
        cmd: vec!["/usr/bin/scoot-session".into()],
        env: vec!["XDG_SESSION_TYPE=wayland".into()],
    }
}

fn success() -> Response {
    Response::Success
}

fn prompt(kind: MessageKind, text: &str) -> Response {
    Response::AuthMessage {
        auth_message_type: kind,
        auth_message: text.into(),
    }
}

fn error(error_type: ErrorType, text: &str) -> Response {
    Response::Error {
        error_type,
        description: text.into(),
    }
}

/// Owned form of `Next`, so a test can hold one across calls.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Cancel,
    Create(String),
    Ack,
    Start,
    Ask(bool, String),
    Notice(bool, String),
    Await,
    Rejected(Instant, bool),
    Wait(Instant),
    Started,
    Failed(String, bool),
}

fn step(next: Next<'_>) -> Step {
    match next {
        Next::Send(Request::CancelSession) => Step::Cancel,
        Next::Send(Request::CreateSession { username }) => Step::Create(username.into()),
        Next::Send(Request::Acknowledge) => Step::Ack,
        Next::Send(Request::StartSession { .. }) => Step::Start,
        Next::Ask { echo, prompt } => Step::Ask(echo, prompt.into()),
        Next::Notice { error, text } => Step::Notice(error, text.into()),
        Next::Await => Step::Await,
        Next::Rejected {
            locked_until,
            retry,
        } => Step::Rejected(locked_until, retry),
        Next::Wait(at) => Step::Wait(at),
        Next::Started => Step::Started,
        Next::Failed(Failure { reason, cancelled }) => {
            Step::Failed(format!("{reason:?}"), cancelled)
        }
    }
}

#[test]
fn a_password_login_cancels_first_then_creates_answers_and_starts() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    assert_eq!(step(c.begin(now)), Step::Cancel);
    assert_eq!(
        step(c.on_response(&success(), now)),
        Step::Create("alice".into())
    );
    assert_eq!(
        step(c.on_response(&prompt(MessageKind::Secret, "Password: "), now)),
        Step::Ask(false, "Password: ".into())
    );
    assert_eq!(step(c.answer_sent()), Step::Await);
    let done = success();
    let Next::Send(Request::StartSession { cmd, env }) = c.on_response(&done, now) else {
        panic!("success after the answer starts the session");
    };
    assert_eq!(cmd, ["/usr/bin/scoot-session"]);
    assert_eq!(env, ["XDG_SESSION_TYPE=wayland"]);
    assert_eq!(step(c.on_response(&success(), now)), Step::Started);
}

#[test]
fn no_prompt_at_all_still_starts() {
    // pam_permit: create_session answers success at once.
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    assert_eq!(step(c.on_response(&success(), now)), Step::Start);
}

#[test]
fn visible_then_secret_then_otp_with_info_between() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    assert_eq!(
        step(c.on_response(&prompt(MessageKind::Visible, "Username: "), now)),
        Step::Ask(true, "Username: ".into())
    );
    c.answer_sent();
    assert_eq!(
        step(c.on_response(&prompt(MessageKind::Secret, "Password: "), now)),
        Step::Ask(false, "Password: ".into())
    );
    c.answer_sent();
    assert_eq!(
        step(c.on_response(&prompt(MessageKind::Info, "Check your phone"), now)),
        Step::Notice(false, "Check your phone".into())
    );
    assert_eq!(step(c.acknowledged()), Step::Ack);
    assert_eq!(
        step(c.on_response(&prompt(MessageKind::Error, "Clock skew"), now)),
        Step::Notice(true, "Clock skew".into())
    );
    assert_eq!(step(c.acknowledged()), Step::Ack);
    assert_eq!(
        step(c.on_response(&prompt(MessageKind::Visible, "OTP: "), now)),
        Step::Ask(true, "OTP: ".into())
    );
    c.answer_sent();
    assert_eq!(step(c.on_response(&success(), now)), Step::Start);
}

#[test]
fn a_password_change_asks_three_secrets() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    for text in [
        "Current password: ",
        "New password: ",
        "Retype new password: ",
    ] {
        assert_eq!(
            step(c.on_response(&prompt(MessageKind::Secret, text), now)),
            Step::Ask(false, text.into())
        );
        c.answer_sent();
    }
    assert_eq!(step(c.on_response(&success(), now)), Step::Start);
}

#[test]
fn an_auth_error_cancels_then_rejects_then_waits_then_cancels_again() {
    let t0 = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(t0);
    c.on_response(&success(), t0);
    c.on_response(&prompt(MessageKind::Secret, "Password: "), t0);
    c.answer_sent();
    // The error is followed by a cancel, before anything else.
    assert_eq!(
        step(c.on_response(&error(ErrorType::AuthError, "Authentication failure"), t0)),
        Step::Cancel
    );
    assert_eq!(
        step(c.on_response(&success(), t0)),
        Step::Rejected(t0 + RETRY_BASE, true)
    );
    assert_eq!(c.failures(), 1);
    assert_eq!(step(c.begin(t0)), Step::Wait(t0 + RETRY_BASE));
    let almost = t0 + RETRY_BASE - Duration::from_millis(1);
    assert_eq!(step(c.begin(almost)), Step::Wait(t0 + RETRY_BASE));
    // On time: cancel again (before every create), then create.
    let t1 = t0 + RETRY_BASE;
    assert_eq!(step(c.begin(t1)), Step::Cancel);
    assert_eq!(
        step(c.on_response(&success(), t1)),
        Step::Create("alice".into())
    );
    c.on_response(&prompt(MessageKind::Secret, "Password: "), t1);
    c.answer_sent();
    assert_eq!(step(c.on_response(&success(), t1)), Step::Start);
    assert_eq!(step(c.on_response(&success(), t1)), Step::Started);
}

#[test]
fn the_retry_delay_doubles_to_its_cap() {
    assert_eq!(retry_delay(0), Duration::ZERO);
    assert_eq!(retry_delay(1), Duration::from_secs(1));
    assert_eq!(retry_delay(2), Duration::from_secs(2));
    assert_eq!(retry_delay(3), Duration::from_secs(4));
    assert_eq!(retry_delay(4), Duration::from_secs(8));
    assert_eq!(retry_delay(5), RETRY_CAP);
    assert_eq!(retry_delay(6), RETRY_CAP);
    assert_eq!(retry_delay(u32::MAX), RETRY_CAP);
}

#[test]
fn repeated_refusals_wait_longer_each_time_on_an_injected_clock() {
    let mut now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    for failure in 1..=7u32 {
        loop {
            match step(c.begin(now)) {
                Step::Wait(at) => now = at,
                Step::Cancel => break,
                other => panic!("{other:?}"),
            }
        }
        c.on_response(&success(), now);
        c.on_response(&prompt(MessageKind::Secret, "Password: "), now);
        c.answer_sent();
        c.on_response(&error(ErrorType::AuthError, "no"), now);
        let refused_at = now;
        assert!(matches!(
            step(c.on_response(&success(), now)),
            Step::Rejected(..)
        ));
        assert_eq!(c.failures(), failure);
        assert_eq!(
            step(c.begin(refused_at)),
            Step::Wait(refused_at + retry_delay(failure))
        );
    }
}

#[test]
fn a_fatal_error_cancels_then_fails_with_greetds_text() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    assert_eq!(
        step(c.on_response(&error(ErrorType::Error, "user not found"), now)),
        Step::Cancel
    );
    assert_eq!(
        step(c.on_response(&success(), now)),
        Step::Failed("Greetd(\"user not found\")".into(), true)
    );
}

/// What a real greetd 0.10.3 does: after an `auth_error` the session
/// worker has exited, so the cancel that follows comes back as an error,
/// with the session dropped anyway. The retry goes on.
#[test]
fn a_cancel_answered_with_an_error_still_counts_as_cancelled() {
    let refused = error(
        ErrorType::Error,
        "unable to send message: Connection refused (os error 111)",
    );
    let t0 = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(t0);
    c.on_response(&success(), t0);
    c.on_response(&prompt(MessageKind::Secret, "Password: "), t0);
    c.answer_sent();
    assert_eq!(
        step(c.on_response(
            &error(ErrorType::AuthError, "pam_authenticate: AUTH_ERR"),
            t0
        )),
        Step::Cancel
    );
    assert_eq!(
        step(c.on_response(&refused, t0)),
        Step::Rejected(t0 + RETRY_BASE, true),
        "a refusal, not a failure"
    );
    let t1 = t0 + RETRY_BASE;
    assert_eq!(step(c.begin(t1)), Step::Cancel);
    assert_eq!(
        step(c.on_response(&refused, t1)),
        Step::Create("alice".into())
    );
}

#[test]
fn a_cancel_greetd_truly_refuses_still_ends_the_login() {
    // If a cancel error ever meant "still configured", the create after it
    // fails, and that error ends the login: no loop.
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    assert_eq!(
        step(c.on_response(&error(ErrorType::Error, "nope"), now)),
        Step::Create("alice".into())
    );
    assert_eq!(
        step(c.on_response(
            &error(ErrorType::Error, "a session is already being configured"),
            now
        )),
        Step::Cancel
    );
    assert_eq!(
        step(c.on_response(&error(ErrorType::Error, "nope"), now)),
        Step::Failed(
            "Greetd(\"a session is already being configured\")".into(),
            true
        )
    );
}

#[test]
fn an_unknown_error_type_is_fatal_not_a_retry() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    assert_eq!(
        step(c.on_response(&error(ErrorType::Unknown, "x"), now)),
        Step::Cancel
    );
    assert_eq!(
        step(c.on_response(&success(), now)),
        Step::Failed("Greetd(\"x\")".into(), true)
    );
    assert_eq!(c.failures(), 0);
}

#[test]
fn an_unknown_prompt_kind_is_cancelled_never_answered() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    assert_eq!(
        step(c.on_response(&prompt(MessageKind::Unknown, "Touch the key"), now)),
        Step::Cancel
    );
    assert_eq!(
        step(c.on_response(&success(), now)),
        Step::Failed("Protocol(\"an unknown auth message type\")".into(), true)
    );
}

#[test]
fn a_start_failure_cancels_then_fails() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    c.on_response(&success(), now);
    assert_eq!(
        step(c.on_response(&error(ErrorType::Error, "session is not ready"), now)),
        Step::Cancel
    );
    assert_eq!(
        step(c.on_response(&success(), now)),
        Step::Failed("StartFailed(\"session is not ready\")".into(), true)
    );
}

#[test]
fn abort_at_a_prompt_cancels_first() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    c.on_response(&prompt(MessageKind::Secret, "Password: "), now);
    assert_eq!(step(c.abort()), Step::Cancel);
    assert_eq!(
        step(c.on_response(&success(), now)),
        Step::Failed("Aborted".into(), true)
    );
}

#[test]
fn abort_when_idle_needs_no_cancel() {
    let mut c = Conversation::new(login(), 100);
    assert_eq!(step(c.abort()), Step::Failed("Aborted".into(), true));
}

#[test]
fn misuse_fails_without_panicking_and_asks_for_cleanup() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    assert_eq!(
        step(c.answer_sent()),
        Step::Failed("Misuse(\"answer_sent without a prompt\")".into(), false)
    );
    let mut c = Conversation::new(login(), 100);
    assert!(matches!(step(c.acknowledged()), Step::Failed(_, false)));
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    assert!(matches!(step(c.begin(now)), Step::Failed(_, false)));
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    assert!(matches!(step(c.abort()), Step::Failed(_, false)));
}

#[test]
fn a_response_with_nothing_asked_is_a_protocol_failure() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    assert_eq!(
        step(c.on_response(&success(), now)),
        Step::Failed(
            "Protocol(\"a response with no request outstanding\")".into(),
            false
        )
    );
    // Nor while a prompt waits for the caller.
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    c.on_response(&prompt(MessageKind::Secret, "Password: "), now);
    assert!(matches!(
        step(c.on_response(&success(), now)),
        Step::Failed(_, false)
    ));
}

#[test]
fn nothing_follows_started() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    c.on_response(&success(), now);
    assert_eq!(step(c.on_response(&success(), now)), Step::Started);
    assert!(matches!(
        step(c.on_response(&success(), now)),
        Step::Failed(_, false)
    ));
    assert!(matches!(step(c.begin(now)), Step::Failed(_, false)));
}

/// Every response alphabet entry, as greetd could send any of them at any
/// point (a hostile or buggy server, or a version this client does not
/// know).
fn alphabet() -> Vec<Response> {
    vec![
        success(),
        error(ErrorType::AuthError, "auth"),
        error(ErrorType::Error, "err"),
        error(ErrorType::Unknown, "unk"),
        prompt(MessageKind::Visible, "v"),
        prompt(MessageKind::Secret, "s"),
        prompt(MessageKind::Info, "i"),
        prompt(MessageKind::Error, "e"),
        prompt(MessageKind::Unknown, "u"),
    ]
}

/// What a driver sent, for the invariant checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sent {
    Cancel,
    Create,
    Answer,
    Ack,
    Start,
}

/// Drives one conversation through `responses` the way a driver would
/// (answering every prompt, acknowledging every notice, retrying every
/// refusal at once with the clock moved past the delay), and checks the
/// invariants after every step. Returns whether it reached `Started`.
fn drive_checked(responses: &[usize], table: &[Response]) -> bool {
    let mut now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    let mut sent: Vec<(Sent, Option<usize>)> = Vec::new();
    let mut next = step(c.begin(now));
    let mut feed = responses.iter();
    loop {
        match next {
            Step::Cancel | Step::Create(_) | Step::Ack | Step::Start | Step::Await => {
                let what = match next {
                    Step::Cancel => Sent::Cancel,
                    Step::Create(_) => Sent::Create,
                    Step::Ack => Sent::Ack,
                    Step::Start => Sent::Start,
                    _ => Sent::Answer,
                };
                check_before_send(what, &sent, table);
                sent.push((what, None));
                let Some(&index) = feed.next() else {
                    return false;
                };
                if let Some(last) = sent.last_mut() {
                    last.1 = Some(index);
                }
                next = step(c.on_response(&table[index], now));
            }
            Step::Ask(..) => next = step(c.answer_sent()),
            Step::Notice(..) => next = step(c.acknowledged()),
            Step::Rejected(..) => next = step(c.begin(now)),
            Step::Wait(at) => {
                now = at;
                next = step(c.begin(now));
            }
            Step::Started => {
                // Started only right after start_session got success.
                assert!(matches!(
                    sent.last(),
                    Some((Sent::Start, Some(index))) if table[*index] == Response::Success
                ));
                assert_ne!(c.on_response(&success(), now), Next::Started);
                return true;
            }
            Step::Failed(..) => {
                // Nothing goes out after a failure.
                assert!(matches!(step(c.begin(now)), Step::Failed(..)));
                return false;
            }
        }
    }
}

fn check_before_send(what: Sent, sent: &[(Sent, Option<usize>)], table: &[Response]) {
    let last = sent.last().copied();
    match what {
        // Before every create_session: a cancel greetd answered (an error
        // counts: greetd 0.10.3 drops the session before reporting it).
        Sent::Create => assert!(
            matches!(
                last,
                Some((Sent::Cancel, Some(i))) if !matches!(table[i], Response::AuthMessage { .. })
            ),
            "create without a confirmed cancel: {sent:?}"
        ),
        // start_session only after success to create, an answer or an ack.
        Sent::Start => assert!(
            matches!(
                last,
                Some((Sent::Create | Sent::Answer | Sent::Ack, Some(i))) if table[i] == Response::Success
            ),
            "start without authentication: {sent:?}"
        ),
        Sent::Cancel | Sent::Answer | Sent::Ack => {}
    }
    // After any error response, the very next request is a cancel.
    if let Some((_, Some(i))) = last
        && matches!(table[i], Response::Error { .. })
        && !matches!(last, Some((Sent::Cancel, _)))
    {
        assert_eq!(what, Sent::Cancel, "no cancel after an error: {sent:?}");
    }
    // The very first request is a cancel.
    if sent.is_empty() {
        assert_eq!(what, Sent::Cancel);
    }
}

#[test]
fn every_response_sequence_keeps_the_invariants() {
    // Every sequence of up to seven responses over the nine-entry
    // alphabet: 9 + 81 + … + 9^7 ≈ 5.4M conversations, each checked step
    // by step.
    let table = alphabet();
    let n = table.len();
    let mut started = 0usize;
    let mut total = 0usize;
    for len in 1..=7u32 {
        let count = n.pow(len);
        let mut seq = vec![0usize; len as usize];
        for mut code in 0..count {
            for slot in seq.iter_mut() {
                *slot = code % n;
                code /= n;
            }
            total += 1;
            if drive_checked(&seq, &table) {
                started += 1;
            }
        }
    }
    assert!(started > 0, "some sequences log in");
    assert!(started < total, "most do not");
}

#[test]
fn every_refusal_looks_the_same_whatever_pam_said() {
    // greetd's description names PAM's return code, which can differ for
    // an account that does not exist: the refusal must not carry it.
    let mut seen = Vec::new();
    for description in [
        "pam_authenticate: AUTH_ERR",
        "pam_authenticate: USER_UNKNOWN",
        "pam_authenticate: MAXTRIES",
    ] {
        let t0 = Instant::now();
        let mut c = Conversation::new(login(), 100);
        c.begin(t0);
        c.on_response(&success(), t0);
        c.on_response(&prompt(MessageKind::Secret, "Password: "), t0);
        c.answer_sent();
        c.on_response(&error(ErrorType::AuthError, description), t0);
        let Next::Rejected { locked_until, .. } = c.on_response(&success(), t0) else {
            panic!("refused");
        };
        seen.push(locked_until - t0);
    }
    assert!(seen.iter().all(|d| *d == RETRY_BASE), "{seen:?}");
}

#[test]
fn lockout_wording_is_acknowledged_and_never_surfaced() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 100);
    c.begin(now);
    c.on_response(&success(), now);
    for text in [
        "The account is locked due to 3 failed logins.",
        "(5 minutes left to unlock)",
        "(1 minute left to unlock)",
        "Account locked due to 4 failed logins",
        "Account temporary locked (60 seconds left)",
        // pam_faillock in a German locale.
        "Das Konto ist wegen 3 fehlgeschlagener Anmelde-Versuche gesperrt.",
        "(noch 5 Minuten zum Entsperren)",
    ] {
        for kind in [MessageKind::Error, MessageKind::Info] {
            assert_eq!(
                step(c.on_response(&prompt(kind, text), now)),
                Step::Ack,
                "{text}"
            );
        }
    }
    // Other messages still show.
    assert_eq!(
        step(c.on_response(&prompt(MessageKind::Info, "Touch your key"), now)),
        Step::Notice(false, "Touch your key".into())
    );
}

#[test]
fn lockout_phrases_match_without_case_and_nothing_else() {
    assert!(is_lockout_message(
        "THE ACCOUNT IS LOCKED due to 9 failed logins."
    ));
    assert!(is_lockout_message("(12 minutes left to unlock)"));
    for other in [
        "",
        "Password: ",
        "Your password will expire in 3 days",
        "locked",
    ] {
        assert!(!is_lockout_message(other), "{other}");
    }
}

#[test]
fn locked_until_is_the_refusal_time_plus_the_delay_and_resets_on_success() {
    let t0 = Instant::now();
    let mut c = Conversation::new(login(), 100);
    assert_eq!(c.locked_until(t0), None);
    c.begin(t0);
    c.on_response(&success(), t0);
    c.on_response(&prompt(MessageKind::Secret, "Password: "), t0);
    c.answer_sent();
    c.on_response(&error(ErrorType::AuthError, "x"), t0);
    c.on_response(&success(), t0);
    assert_eq!(c.locked_until(t0), Some(t0 + RETRY_BASE));
    assert_eq!(c.locked_until(t0 + RETRY_BASE), None, "over once reached");
    let t1 = t0 + RETRY_BASE;
    c.begin(t1);
    c.on_response(&success(), t1);
    c.on_response(&success(), t1);
    assert_eq!(step(c.on_response(&success(), t1)), Step::Started);
    assert_eq!(c.failures(), 0, "a successful login resets the count");
    assert_eq!(c.locked_until(t1), None);
}

fn refuse(c: &mut Conversation, now: Instant, prompted: bool) -> Step {
    c.on_response(&success(), now);
    if prompted {
        c.on_response(&prompt(MessageKind::Secret, "Password: "), now);
        c.answer_sent();
    }
    c.on_response(&error(ErrorType::AuthError, "x"), now);
    step(c.on_response(&success(), now))
}

#[test]
fn a_refusal_without_an_answer_ends_after_the_wait() {
    let t0 = Instant::now();
    let mut c = Conversation::new(login(), 3);
    c.begin(t0);
    assert_eq!(
        (refuse(&mut c, t0, false)),
        Step::Rejected(t0 + RETRY_BASE, false)
    );
    assert_eq!(
        step(c.begin(t0)),
        Step::Wait(t0 + RETRY_BASE),
        "the wait first"
    );
    assert_eq!(
        step(c.begin(t0 + RETRY_BASE)),
        Step::Failed("Refused".into(), true)
    );
}

#[test]
fn the_cap_counts_attempts_and_ends_after_the_wait() {
    let mut now = Instant::now();
    let mut c = Conversation::new(login(), 2);
    assert_eq!(step(c.begin(now)), Step::Cancel);
    assert_eq!(
        (refuse(&mut c, now, true)),
        Step::Rejected(now + RETRY_BASE, true)
    );
    now += RETRY_BASE;
    assert_eq!(step(c.begin(now)), Step::Cancel);
    assert_eq!(
        (refuse(&mut c, now, true)),
        Step::Rejected(now + retry_delay(2), false)
    );
    assert!(matches!(step(c.begin(now)), Step::Wait(_)));
    now += retry_delay(2);
    assert_eq!(step(c.begin(now)), Step::Failed("Refused".into(), true));
}

#[test]
fn out_of_answers_stops_after_the_wait() {
    let t0 = Instant::now();
    let mut c = Conversation::new(login(), 3);
    c.begin(t0);
    assert_eq!(
        (refuse(&mut c, t0, true)),
        Step::Rejected(t0 + RETRY_BASE, true)
    );
    c.out_of_answers();
    assert!(matches!(step(c.begin(t0)), Step::Wait(_)));
    assert_eq!(
        step(c.begin(t0 + RETRY_BASE)),
        Step::Failed("Refused".into(), true)
    );
}

#[test]
fn a_cap_of_zero_still_allows_one_attempt() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 0);
    assert_eq!(step(c.begin(now)), Step::Cancel);
}

#[test]
fn start_pending_is_true_only_while_start_session_is_in_flight() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 3);
    assert!(!c.start_pending());
    c.begin(now);
    c.on_response(&success(), now);
    assert!(!c.start_pending());
    c.on_response(&success(), now);
    assert!(c.start_pending());
    c.on_response(&success(), now);
    assert!(!c.start_pending());
}

/// A conversation refused `times` times in a row, the last at `now`.
fn refused(times: u32, now: Instant) -> Conversation {
    let mut c = Conversation::new(login(), u32::MAX);
    let mut at = now - Duration::from_secs(60 * u64::from(times));
    for _ in 0..times {
        at += Duration::from_secs(60);
        assert_eq!(step(c.begin(at)), Step::Cancel);
        c.on_response(&success(), at);
        c.on_response(&prompt(MessageKind::Secret, "Password: "), at);
        c.answer_sent();
        c.on_response(&error(ErrorType::AuthError, "AUTH_ERR"), at);
        c.on_response(&success(), at);
    }
    c
}

#[test]
fn another_username_waits_out_the_refusals_of_the_last_one() {
    let now = Instant::now();
    let mut c = refused(3, now);
    c.restart("bob");
    let wait = now + Duration::from_secs(4);
    assert_eq!(step(c.begin(now)), Step::Wait(wait));
    assert_eq!(step(c.begin(wait)), Step::Cancel);
    assert_eq!(
        step(c.on_response(&success(), wait)),
        Step::Create("bob".into())
    );
    // And the next refusal waits twice as long again.
    c.on_response(&prompt(MessageKind::Secret, "Password: "), wait);
    c.answer_sent();
    c.on_response(&error(ErrorType::AuthError, "AUTH_ERR"), wait);
    assert_eq!(
        step(c.on_response(&success(), wait)),
        Step::Rejected(wait + Duration::from_secs(8), true)
    );
}

#[test]
fn a_restart_at_any_point_cancels_before_it_creates() {
    let now = Instant::now();
    type Reach = fn(&mut Conversation, Instant);
    let points: [(&str, Reach); 5] = [
        ("nothing sent", |_, _| {}),
        ("the cancel sent", |c, now| {
            c.begin(now);
        }),
        ("created", |c, now| {
            c.begin(now);
            c.on_response(&success(), now);
        }),
        ("asked", |c, now| {
            c.begin(now);
            c.on_response(&success(), now);
            c.on_response(&prompt(MessageKind::Secret, "Password: "), now);
        }),
        ("failed", |c, now| {
            c.begin(now);
            c.on_response(&success(), now);
            c.on_response(&error(ErrorType::Error, "no"), now);
            c.on_response(&success(), now);
        }),
    ];
    for (at, reach) in points {
        let mut c = Conversation::new(login(), 1);
        reach(&mut c, now);
        c.restart("bob");
        assert_eq!(step(c.begin(now)), Step::Cancel, "{at}");
        assert_eq!(
            step(c.on_response(&success(), now)),
            Step::Create("bob".into()),
            "{at}"
        );
    }
}

#[test]
fn a_restart_leaves_a_started_session_alone() {
    let now = Instant::now();
    let mut c = Conversation::new(login(), 1);
    c.begin(now);
    c.on_response(&success(), now);
    assert_eq!(step(c.on_response(&success(), now)), Step::Start);
    assert_eq!(step(c.on_response(&success(), now)), Step::Started);
    c.restart("bob");
    assert!(!matches!(
        step(c.begin(now)),
        Step::Cancel | Step::Create(_)
    ));
}
