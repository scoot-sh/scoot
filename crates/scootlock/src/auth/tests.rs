use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::note::sanitize;
use super::policy::{
    BASE_BACKOFF, FREE_ATTEMPTS, MAX_BACKOFF, PROGRESS_DELAY, Policy, Progress, SLOW_DELAY,
    UiState, backoff,
};
use super::worker::{Event, Gone, MAX_SECRET_BYTES, SubmitError, Worker};
use super::*;
use scootui::bound_text::{LOCK_MESSAGE, bound_text};

#[test]
fn a_note_goes_through_the_shared_sanitizer_with_the_lock_bound() {
    for text in [
        "  account\n\tlocked \x1b[2J  for 5 min ",
        "a\u{202e}b\u{200b}c",
        "one\ntwo\nthree",
        "",
        "\n\n",
    ] {
        assert_eq!(sanitize(text.as_bytes()), bound_text(text, &LOCK_MESSAGE));
    }
    assert_eq!(sanitize(b"\xff\xfeok"), "\u{fffd}\u{fffd}ok");
    // No escape, no bidi override, no zero-width character survives.
    let clean = sanitize("a\u{202e}b\u{200b}c\x1b[2J".as_bytes());
    assert!(
        !clean
            .chars()
            .any(|c| c.is_control() || c == '\u{202e}' || c == '\u{200b}')
    );
    // Two lines at most, 120 characters, the cut marked.
    let long = sanitize(&[b'x'; 1000]);
    assert_eq!(long.chars().count(), 120);
    assert!(long.ends_with('…'));
    assert!(sanitize(b"one\ntwo\nthree").lines().count() <= 2);
    assert_eq!(sanitize(b""), "");
    assert_eq!(sanitize(b"\n\n"), "");
}

#[test]
fn an_unanswerable_prompt_says_so() {
    let note = Note::from_pam(crate::sys::pam::NoteKind::Unanswerable, b"Login:");
    assert_eq!(note.kind, NoteKind::Error);
    assert!(note.text.contains("cannot answer"));
}

#[test]
fn rejections_say_what_went_wrong_and_which_count() {
    use crate::sys::pam::{PAM_AUTH_ERR, PAM_NEW_AUTHTOK_REQD, Step};
    let wrong = rejection_for(Step::Authenticate, PAM_AUTH_ERR, "Authentication failure");
    assert!(wrong.wrong_password);
    assert!(wrong.message.is_empty());
    let expired = rejection_for(Step::Account, PAM_NEW_AUTHTOK_REQD, "x");
    assert!(!expired.wrong_password);
    assert!(expired.message.contains("expired"));
    let start = rejection_for(Step::Start, 4, "System error");
    assert!(!start.wrong_password);
    assert!(start.message.contains("System error"));
    // Any other authentication refusal still counts against the backoff.
    let other = rejection_for(
        Step::Authenticate,
        11,
        "Have exhausted maximum number of retries",
    );
    assert!(other.wrong_password);
}

/// Answers from a script, in order, and records what it was given.
struct Scripted {
    verdicts: Vec<Verdict>,
    seen: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Authenticator for Scripted {
    fn check(&mut self, secret: &[u8], note: &mut dyn FnMut(Note)) -> Verdict {
        self.seen.lock().unwrap().push(secret.to_vec());
        note(Note {
            kind: NoteKind::Info,
            text: String::from("checking"),
        });
        if self.verdicts.is_empty() {
            return Verdict::Rejected(Rejection {
                wrong_password: true,
                message: String::new(),
            });
        }
        self.verdicts.remove(0)
    }
}

/// Wait for the worker's eventfd and collect events until a `Done`.
fn wait_done(worker: &mut Worker) -> (Vec<Note>, Result<Authenticated, Rejection>) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut notes = Vec::new();
    loop {
        let mut done = None;
        let wake = worker.wake_fd();
        let mut fds = [rustix::event::PollFd::new(
            &wake,
            rustix::event::PollFlags::IN,
        )];
        let _ = rustix::event::poll(
            &mut fds,
            Some(&rustix::time::Timespec {
                tv_sec: 1,
                tv_nsec: 0,
            }),
        );
        worker
            .poll(|event| match event {
                Event::Note(note) => notes.push(note),
                Event::Done(result) => done = Some(result),
            })
            .expect("the worker is alive");
        if let Some(done) = done {
            return (notes, done);
        }
        assert!(Instant::now() < deadline, "no Done");
    }
}

fn rejected() -> Verdict {
    Verdict::Rejected(Rejection {
        wrong_password: true,
        message: String::new(),
    })
}

#[test]
fn only_an_accepted_verdict_makes_the_proof() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut worker = Worker::spawn(Scripted {
        verdicts: vec![rejected(), Verdict::Accepted],
        seen: Arc::clone(&seen),
    })
    .unwrap();
    worker.submit(b"nope").unwrap();
    let (notes, first) = wait_done(&mut worker);
    assert!(first.is_err());
    assert_eq!(notes.len(), 1);
    worker.submit(b"yes").unwrap();
    let (_, second) = wait_done(&mut worker);
    assert!(second.is_ok());
    assert_eq!(
        *seen.lock().unwrap(),
        vec![b"nope".to_vec(), b"yes".to_vec()]
    );
}

#[test]
fn the_workers_copy_is_wiped_after_every_check() {
    let mut worker = Worker::spawn(Scripted {
        verdicts: vec![Verdict::Accepted],
        seen: Arc::new(Mutex::new(Vec::new())),
    })
    .unwrap();
    worker.submit(b"hunter2").unwrap();
    let _ = wait_done(&mut worker);
    assert!(worker.secret_snapshot().iter().all(|&b| b == 0));
}

#[test]
fn one_check_at_a_time_and_bounded_secrets() {
    let mut worker = Worker::spawn(Blocking).unwrap();
    assert_eq!(
        worker.submit(&vec![b'a'; MAX_SECRET_BYTES + 1]),
        Err(SubmitError::TooLong)
    );
    worker.submit(b"a").unwrap();
    assert!(worker.in_flight());
    assert_eq!(worker.submit(b"b"), Err(SubmitError::Busy));
}

/// Never returns: a PAM module asleep forever.
struct Blocking;

impl Authenticator for Blocking {
    fn check(&mut self, _: &[u8], _: &mut dyn FnMut(Note)) -> Verdict {
        loop {
            std::thread::park();
        }
    }
}

/// Panics inside the check.
struct Panicking;

impl Authenticator for Panicking {
    fn check(&mut self, _: &[u8], _: &mut dyn FnMut(Note)) -> Verdict {
        panic!("a module blew up");
    }
}

#[test]
fn a_worker_that_dies_is_gone_never_a_success() {
    let mut worker = Worker::spawn(Panicking).unwrap();
    worker.submit(b"pw").unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let wake = worker.wake_fd();
        let mut fds = [rustix::event::PollFd::new(
            &wake,
            rustix::event::PollFlags::IN,
        )];
        let _ = rustix::event::poll(
            &mut fds,
            Some(&rustix::time::Timespec {
                tv_sec: 1,
                tv_nsec: 0,
            }),
        );
        let mut succeeded = false;
        let result = worker.poll(|event| {
            if let Event::Done(Ok(_)) = event {
                succeeded = true;
            }
        });
        assert!(!succeeded, "a panic made a proof");
        if result == Err(Gone) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the dead worker was never noticed"
        );
    }
    assert_eq!(worker.submit(b"again"), Err(SubmitError::Gone));
}

/// Panics inside the check, and is slow to drop: the thread's teardown
/// after its last local (the authenticator is dropped with the thread's
/// other state) takes this long.
struct PanickingSlowToDrop;

impl Authenticator for PanickingSlowToDrop {
    fn check(&mut self, _: &[u8], _: &mut dyn FnMut(Note)) -> Verdict {
        panic!("a module blew up");
    }
}

impl Drop for PanickingSlowToDrop {
    fn drop(&mut self) {
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// A worker that dies is reported `Gone` from the wakeups its death
/// makes, with no timer to re-poll: the locker's loop sleeps on the wake
/// fd with no timeout, so a last wakeup that comes before the channel
/// reads as disconnected (and the thread as finished) would hang it
/// forever, the session locked with nothing to unlock it. The slow drop
/// holds the thread's teardown open across that wakeup.
#[test]
fn a_dying_worker_is_noticed_from_its_own_wakeups_alone() {
    let mut worker = Worker::spawn(PanickingSlowToDrop).unwrap();
    worker.submit(b"pw").unwrap();
    loop {
        let wake = worker.wake_fd();
        let mut fds = [rustix::event::PollFd::new(
            &wake,
            rustix::event::PollFlags::IN,
        )];
        let ready = rustix::event::poll(
            &mut fds,
            Some(&rustix::time::Timespec {
                tv_sec: 5,
                tv_nsec: 0,
            }),
        )
        .unwrap();
        assert!(ready > 0, "the worker died but no wakeup reported it");
        if worker.poll(|_| {}) == Err(Gone) {
            break;
        }
    }
}

/// A small deterministic generator for the property tests.
struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn over_random_verdict_sequences_a_proof_comes_exactly_from_accepted() {
    let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
    for _ in 0..20 {
        let len = 1 + (rng.next() % 12) as usize;
        let verdicts: Vec<Verdict> = (0..len)
            .map(|_| match rng.next() % 4 {
                0 => Verdict::Accepted,
                1 => Verdict::Rejected(Rejection {
                    wrong_password: false,
                    message: String::from("System error"),
                }),
                _ => rejected(),
            })
            .collect();
        let expected: Vec<bool> = verdicts.iter().map(|v| *v == Verdict::Accepted).collect();
        let mut worker = Worker::spawn(Scripted {
            verdicts,
            seen: Arc::new(Mutex::new(Vec::new())),
        })
        .unwrap();
        for accepted in expected {
            worker.submit(b"x").unwrap();
            let (_, result) = wait_done(&mut worker);
            assert_eq!(result.is_ok(), accepted);
        }
    }
}

#[test]
fn backoff_is_free_then_doubles_to_a_cap() {
    for failures in 0..FREE_ATTEMPTS {
        assert_eq!(backoff(failures), None);
    }
    assert_eq!(backoff(FREE_ATTEMPTS), Some(BASE_BACKOFF));
    assert_eq!(backoff(FREE_ATTEMPTS + 1), Some(BASE_BACKOFF * 2));
    assert_eq!(backoff(FREE_ATTEMPTS + 2), Some(BASE_BACKOFF * 4));
    assert_eq!(backoff(FREE_ATTEMPTS + 10), Some(MAX_BACKOFF));
    assert_eq!(backoff(u32::MAX), Some(MAX_BACKOFF));
}

#[test]
fn nothing_is_accepted_before_the_lock_is_confirmed() {
    let mut policy = Policy::new();
    let now = Instant::now();
    assert_eq!(policy.ui_state(now, true), UiState::Disabled);
    assert!(!policy.accepts_typing());
    assert!(!policy.may_submit(now, false));
    policy.locked();
    assert!(policy.accepts_typing());
    assert!(policy.may_submit(now, false));
    assert!(!policy.may_submit(now, true), "an empty field does nothing");
}

#[test]
fn a_check_blocks_typing_and_submits_and_shows_progress_late() {
    let mut policy = Policy::new();
    policy.locked();
    let t0 = Instant::now();
    policy.submitted(t0);
    assert!(!policy.accepts_typing());
    assert!(!policy.may_submit(t0, false));
    assert_eq!(
        policy.ui_state(t0, true),
        UiState::Checking {
            progress: Progress::Quiet
        }
    );
    assert_eq!(policy.next_deadline(t0), Some(t0 + PROGRESS_DELAY));
    let t1 = t0 + PROGRESS_DELAY;
    assert_eq!(
        policy.ui_state(t1, true),
        UiState::Checking {
            progress: Progress::Working
        }
    );
    assert_eq!(policy.next_deadline(t1), Some(t0 + SLOW_DELAY));
    assert_eq!(
        policy.ui_state(t0 + SLOW_DELAY, true),
        UiState::Checking {
            progress: Progress::Slow
        }
    );
    assert_eq!(policy.next_deadline(t0 + SLOW_DELAY), None);
}

#[test]
fn wrong_passwords_lock_out_after_the_free_ones_and_count_down() {
    let mut policy = Policy::new();
    policy.locked();
    let mut now = Instant::now();
    for _ in 0..FREE_ATTEMPTS - 1 {
        assert!(policy.may_submit(now, false));
        policy.submitted(now);
        policy.rejected(now, true);
        assert!(matches!(policy.ui_state(now, true), UiState::Failed { .. }));
    }
    policy.submitted(now);
    policy.rejected(now, true);
    assert_eq!(
        policy.ui_state(now, true),
        UiState::Lockout {
            seconds: 2,
            failures: FREE_ATTEMPTS
        }
    );
    assert!(
        !policy.may_submit(now, false),
        "Enter is ignored in a lockout"
    );
    assert!(policy.accepts_typing(), "typing is not");
    // The countdown wakes on whole seconds.
    let half = now + Duration::from_millis(500);
    assert_eq!(
        policy.next_deadline(half),
        Some(now + Duration::from_secs(1))
    );
    assert_eq!(
        policy.ui_state(half, false),
        UiState::Lockout {
            seconds: 2,
            failures: FREE_ATTEMPTS
        }
    );
    now += BASE_BACKOFF;
    assert!(policy.may_submit(now, false));
}

#[test]
fn a_finished_lockout_rests_and_says_you_can_try_again_until_the_next_key() {
    let mut policy = Policy::new();
    policy.locked();
    let now = Instant::now();
    for _ in 0..FREE_ATTEMPTS {
        policy.submitted(now);
        policy.rejected(now, true);
    }
    assert!(!policy.lockout_over(now), "not over while it runs");
    let end = now + BASE_BACKOFF;
    // At 0 s left: at rest (no failure ring), the line says it is over,
    // whether or not tick has run yet.
    assert_eq!(policy.ui_state(end, true), UiState::Idle);
    assert_eq!(policy.ui_state(end, false), UiState::Typing);
    assert!(policy.lockout_over(end));
    policy.tick(end);
    assert_eq!(policy.ui_state(end, true), UiState::Idle);
    assert!(policy.lockout_over(end));
    assert!(policy.may_submit(end, false));
    // The next key ends the line...
    policy.edited();
    assert!(!policy.lockout_over(end));
    // ...and so does the next Enter.
    for _ in 0..FREE_ATTEMPTS {
        policy.submitted(end);
        policy.rejected(end, true);
    }
    let later = end + MAX_BACKOFF;
    assert!(policy.lockout_over(later));
    policy.submitted(later);
    assert!(!policy.lockout_over(later));
}

#[test]
fn a_system_failure_does_not_count_against_the_backoff() {
    let mut policy = Policy::new();
    policy.locked();
    let now = Instant::now();
    for _ in 0..10 {
        policy.submitted(now);
        policy.rejected(now, false);
        assert!(policy.may_submit(now, false));
    }
    assert_eq!(policy.failures(), 0);
}

#[test]
fn over_random_event_sequences_the_policy_keeps_its_invariants() {
    let mut rng = XorShift(0x1234_5678_9abc_def1);
    for _ in 0..200 {
        let mut policy = Policy::new();
        let mut now = Instant::now();
        let mut locked = false;
        let mut checking = false;
        let mut lockout_until: Option<Instant> = None;
        for _ in 0..60 {
            now += Duration::from_millis(rng.next() % 4000);
            match rng.next() % 5 {
                0 => {
                    policy.locked();
                    locked = true;
                }
                1 | 2 => {
                    let may = policy.may_submit(now, rng.next().is_multiple_of(4));
                    if may {
                        assert!(locked, "a submit before locked");
                        assert!(!checking, "two checks at once");
                        if let Some(until) = lockout_until {
                            assert!(now >= until, "a submit inside a lockout");
                        }
                        policy.submitted(now);
                        checking = true;
                    }
                }
                _ => {
                    if checking {
                        let wrong = !rng.next().is_multiple_of(3);
                        policy.rejected(now, wrong);
                        checking = false;
                        lockout_until = backoff(policy.failures())
                            .filter(|_| wrong)
                            .map(|d| now + d);
                    }
                }
            }
            if let Some(deadline) = policy.next_deadline(now) {
                assert!(deadline > now);
                assert!(deadline - now <= MAX_BACKOFF);
            }
        }
    }
}

fn note(text: &str) -> Note {
    Note {
        kind: NoteKind::Error,
        text: text.to_owned(),
    }
}

#[test]
fn a_modules_note_survives_the_rejection_that_follows_it() {
    let mut notes = AttemptNotes::default();
    notes.push(note("The account is locked due to 3 failed logins."));
    notes.push(note("(10 minutes left to unlock)"));
    let wrong = Rejection {
        wrong_password: true,
        message: String::new(),
    };
    assert_eq!(
        notes.message_for(&wrong).as_deref(),
        Some("The account is locked due to 3 failed logins. (10 minutes left to unlock)")
    );
    // The "cannot answer" note beats pam_strerror's "Conversation error".
    let mut notes = AttemptNotes::default();
    notes.push(Note::from_pam(crate::sys::pam::NoteKind::Unanswerable, b""));
    let conv = rejection_for(
        crate::sys::pam::Step::Authenticate,
        19,
        "Conversation error",
    );
    assert!(notes.message_for(&conv).unwrap().contains("cannot answer"));
    // Only the last two are kept; a new attempt starts empty.
    let mut notes = AttemptNotes::default();
    for text in ["one", "two", "three"] {
        notes.push(note(text));
    }
    assert_eq!(notes.joined().as_deref(), Some("two three"));
    notes.clear();
    assert_eq!(notes.message_for(&wrong), None);
    assert_eq!(
        notes.message_for(&conv).as_deref(),
        Some("Conversation error")
    );
}

#[test]
fn arabic_letter_mark_and_word_joiners_are_stripped() {
    // The shared sanitizer drops invisible format controls outright, so a
    // note cannot smuggle bidi or joiner marks onto the lock screen.
    assert_eq!(sanitize("a\u{061c}b\u{2060}c".as_bytes()), "abc");
}

#[test]
fn dropping_the_worker_mid_check_does_not_wait_for_the_check() {
    let mut worker = Worker::spawn(Blocking).unwrap();
    worker.submit(b"pw").unwrap();
    // Let the thread take the secret's lock inside the check.
    std::thread::sleep(Duration::from_millis(100));
    let start = Instant::now();
    drop(worker);
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "drop blocked on the check"
    );
}

#[test]
fn hardening_makes_the_process_undumpable_with_no_core() {
    crate::harden();
    assert_eq!(
        rustix::process::dumpable_behavior().unwrap(),
        rustix::process::DumpableBehavior::NotDumpable
    );
    let core = rustix::process::getrlimit(rustix::process::Resource::Core);
    assert_eq!(core.current, Some(0));
}

#[test]
fn the_idle_clear_waits_out_a_lockout_and_counts_from_its_end() {
    let idle = Duration::from_secs(10);
    let mut policy = Policy::new();
    policy.locked();
    let t0 = Instant::now();
    assert_eq!(policy.idle_clear_at(t0, idle), Some(t0 + idle));
    // Into a long lockout (the seventh wrong password: 30 s).
    for _ in 0..FREE_ATTEMPTS + 4 {
        policy.submitted(t0);
        policy.rejected(t0, true);
    }
    let until = t0 + MAX_BACKOFF;
    // Typing early in the lockout is not wiped before it ends...
    let typed = t0 + Duration::from_secs(1);
    let due = policy.idle_clear_at(typed, idle).unwrap();
    assert!(due >= until + idle, "wiped inside the lockout");
    assert!(!policy.may_submit(until - Duration::from_millis(1), false));
    assert!(policy.may_submit(until, false));
    // ...and a key after it counts from that key.
    let later = until + Duration::from_secs(5);
    assert_eq!(policy.idle_clear_at(later, idle), Some(later + idle));
}

#[test]
fn the_field_times_its_spinner_from_enter_and_its_shake_from_the_answer() {
    let mut policy = Policy::new();
    let t0 = Instant::now();
    assert_eq!(policy.elapsed_ms(t0), 0, "disabled has no timed state");
    policy.locked();
    assert_eq!(policy.elapsed_ms(t0 + Duration::from_secs(5)), 0, "at rest");
    policy.submitted(t0);
    assert_eq!(policy.elapsed_ms(t0), 0);
    assert_eq!(policy.elapsed_ms(t0 + Duration::from_millis(450)), 450);
    // The answer restarts the count: the shake runs from the failure.
    let t1 = t0 + Duration::from_millis(900);
    policy.rejected(t1, true);
    assert_eq!(policy.ui_state(t1, true), UiState::Failed { failures: 1 });
    assert_eq!(policy.elapsed_ms(t1), 0);
    assert_eq!(policy.elapsed_ms(t1 + Duration::from_millis(120)), 120);
    // A clock that went backwards reads as no time, never a panic.
    assert_eq!(policy.elapsed_ms(t0), 0);
    // A check that never answers saturates instead of wrapping.
    policy.submitted(t1);
    let far = t1 + Duration::from_secs(u64::from(u32::MAX) / 500);
    assert_eq!(policy.elapsed_ms(far), u32::MAX);
    // A lockout is not timed here (its countdown is the row's).
    let mut locked_out = Policy::new();
    locked_out.locked();
    for _ in 0..FREE_ATTEMPTS {
        locked_out.submitted(t0);
        locked_out.rejected(t0, true);
    }
    assert!(matches!(
        locked_out.ui_state(t0, true),
        UiState::Lockout { .. }
    ));
    assert_eq!(locked_out.elapsed_ms(t0 + Duration::from_millis(50)), 0);
}
