use std::os::unix::process::ExitStatusExt as _;

use super::*;

const S: Duration = Duration::from_secs(1);

fn watch(now: Instant) -> Watch {
    Watch::new(&Limits::new(15 * S), now)
}

/// Every state the greeter can leave the watch in, against every way cage
/// can end: only an accepted session counts as a login, whatever cage's
/// status says.
#[test]
fn only_an_accepted_session_is_a_login() {
    let now = Instant::now();
    // `wait` statuses: exit 0, exit 1, SIGKILL, SIGABRT with a core.
    for raw in [0, 1 << 8, 9, 6 | 0x80] {
        let status = ExitStatus::from_raw(raw);
        for (said, login) in [
            (&b""[..], false),
            (b".", false),
            (b"...", false),
            (b"S", true),
            (b".S", true),
            (b"S.", true),
        ] {
            let mut watch = watch(now);
            if !said.is_empty() {
                watch.heard(said, now);
            }
            let want = if login {
                End::Accepted
            } else {
                End::Exited(status)
            };
            assert_eq!(watch.exited(status), want, "{status:?} after {said:?}");
        }
    }
}

#[test]
fn the_first_byte_is_due_within_the_startup_time() {
    let start = Instant::now();
    let watch = watch(start);
    assert_eq!(watch.deadline(), start + 15 * S);
    assert_eq!(watch.overdue(start + 15 * S - S / 1000), None);
    assert_eq!(watch.overdue(start + 15 * S), Some(End::NoFirstFrame));
}

#[test]
fn each_byte_buys_ninety_seconds() {
    let start = Instant::now();
    let mut watch = watch(start);
    let mut now = start + 14 * S;
    for _ in 0..3 {
        watch.heard(b".", now);
        assert_eq!(watch.overdue(now + 89 * S), None);
        assert_eq!(watch.overdue(now + 90 * S), Some(End::Quiet));
        now += 30 * S;
    }
}

#[test]
fn a_cage_that_lingers_after_a_login_is_not_a_failure() {
    let start = Instant::now();
    let mut watch = watch(start);
    watch.heard(b".", start + S);
    watch.heard(b"S", start + 2 * S);
    let due = start + 2 * S + CLOSING;
    // Later bytes do not move it.
    watch.heard(b".", start + 3 * S);
    assert_eq!(watch.deadline(), due);
    assert_eq!(watch.overdue(due - S / 1000), None);
    assert_eq!(watch.overdue(due), Some(End::Accepted));
}
