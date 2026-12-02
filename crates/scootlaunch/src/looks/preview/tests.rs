use std::time::{Duration, Instant};

use super::*;

fn want(look: &str, wallpaper: Option<&str>) -> Want {
    Want {
        look: look.to_owned(),
        wallpaper: wallpaper.map(str::to_owned),
    }
}

#[test]
fn a_focus_is_previewed_once_it_settles() {
    let t0 = Instant::now();
    let mut d = Debounce::new(Some(want("afterglow", None)));
    d.focus("linen", None, t0);
    assert_eq!(d.deadline(false), Some(t0 + SETTLE));
    assert_eq!(d.due(t0 + Duration::from_millis(50), false), None);
    assert_eq!(d.due(t0 + SETTLE, true), None, "one apply at a time");
    assert_eq!(d.due(t0 + SETTLE, false), Some(want("linen", None)));
    assert!(!d.pending());
    assert_eq!(d.deadline(false), None);
}

#[test]
fn only_the_newest_focus_is_previewed() {
    let t0 = Instant::now();
    let mut d = Debounce::new(None);
    d.focus("a", None, t0);
    d.focus("b", None, t0 + Duration::from_millis(100));
    assert_eq!(d.due(t0 + SETTLE, false), None, "b has not settled");
    assert_eq!(
        d.due(t0 + Duration::from_millis(100) + SETTLE, false),
        Some(want("b", None))
    );
}

#[test]
fn what_is_already_applied_is_not_applied_again() {
    let t0 = Instant::now();
    let mut d = Debounce::new(Some(want("afterglow", Some("sumi"))));
    d.focus("afterglow", Some("sumi"), t0);
    assert_eq!(d.due(t0 + SETTLE, false), None);
    // Away and straight back before settling: nothing runs.
    d.focus("linen", None, t0);
    d.focus("afterglow", Some("sumi"), t0);
    assert_eq!(d.due(t0 + SETTLE, false), None);
}

#[test]
fn a_preview_skips_the_toolkit_and_the_kept_choice_does_not() {
    assert_eq!(
        apply_args(&want("linen", Some("sumi")), false, Some(7)),
        [
            "look",
            "apply",
            "linen",
            "--wallpaper",
            "sumi",
            "--no-toolkit",
            "--no-helix",
            "--no-btop",
            "--no-leaves",
            "--only-if-generation",
            "7"
        ]
    );
    assert_eq!(
        apply_args(&want("linen", None), true, Some(7)),
        ["look", "apply", "linen", "--wallpaper", "own"]
    );
}

#[test]
fn without_scoot_an_apply_is_a_refusal_not_a_panic() {
    let mut runner = Runner::new(None, None);
    assert!(!runner.available());
    assert!(runner.start(want("linen", None), false).is_err());
    assert!(runner.run(want("linen", None), true).is_err());
    assert_eq!(runner.reap(), None);
    assert!(runner.fd().is_none());
}

#[test]
fn a_failing_apply_reports_its_error_line() {
    let dir = tempfile::tempdir().expect("tmp");
    let fake = dir.path().join("scoot");
    std::fs::write(&fake, "#!/bin/sh\necho 'note: something' >&2\necho \"error: cannot apply \\`$3\\`: nope\" >&2\nexit 1\n").unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut runner = Runner::new(Some(fake), None);
    let error = runner.run(want("linen", None), false).expect_err("fails");
    assert!(error.contains("cannot apply `linen`"), "{error}");
    let ok = dir.path().join("ok");
    std::fs::write(&ok, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&ok, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut runner = Runner::new(Some(ok), None);
    runner.start(want("linen", None), false).expect("starts");
    assert!(runner.fd().is_some() || runner.needs_ticks());
    assert_eq!(runner.wait(), Some(Ended::Applied(want("linen", None))));
}

#[test]
fn no_deadline_is_armed_while_an_apply_runs() {
    // A settled focus waiting on a running apply must not arm a deadline
    // already in the past (a poll with no wait: a spin until the apply
    // ends); the apply's exit wakes the loop instead.
    let t0 = Instant::now();
    let mut d = Debounce::new(Some(want("afterglow", None)));
    d.focus("linen", None, t0);
    assert_eq!(d.deadline(true), None);
    assert_eq!(d.due(t0 + SETTLE * 4, true), None);
    assert!(d.pending(), "the choice still waits for the apply to end");
    assert_eq!(d.deadline(false), Some(t0 + SETTLE));
    assert_eq!(d.due(t0 + SETTLE * 4, false), Some(want("linen", None)));
}

#[cfg(target_os = "linux")]
#[test]
fn a_focus_move_allocates_nothing() {
    // `App::focus_moved` runs per key: the focus is copied into buffers
    // kept across moves, never into a new `Want`.
    let t0 = Instant::now();
    let mut d = Debounce::new(Some(want("afterglow", None)));
    d.focus("matte-ink", Some("afterglow"), t0);
    d.focus("a", None, t0);
    let (_, allocs) = scootbg_mem::count_allocations(|| {
        for step in 0..100u64 {
            let at = t0 + Duration::from_millis(step);
            d.focus("linen", Some("sumi"), at);
            d.focus("frostline", None, at);
            d.focus("matte-ink", Some("afterglow"), at);
        }
    });
    assert_eq!(allocs, 0);
    assert!(d.pending());
}
