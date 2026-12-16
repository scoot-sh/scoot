use super::*;

fn lines(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

#[test]
fn a_line_is_dated_and_added_at_the_end() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("fallback.log");
    append(&path, "one");
    append(&path, "two");
    let lines = lines(&path);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].ends_with("Z one") && lines[1].ends_with("Z two"));
}

#[test]
fn timestamps_are_utc() {
    let at = |seconds| timestamp(UNIX_EPOCH + Duration::from_secs(seconds));
    assert_eq!(at(0), "1970-01-01T00:00:00Z");
    assert_eq!(at(951_827_696), "2000-02-29T12:34:56Z");
    assert_eq!(at(1_797_411_900), "2026-12-16T09:05:00Z");
}

#[test]
fn only_the_last_lines_are_kept() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("fallback.log");
    for n in 0..KEEP + 5 {
        append(&path, &format!("n{n}"));
    }
    let kept = lines(&path);
    assert_eq!(kept.len(), KEEP);
    assert!(kept[0].ends_with(" n5"), "{}", kept[0]);
    assert!(kept[KEEP - 1].ends_with(&format!(" n{}", KEEP + 4)));
    // A file grown far past the bound is cut, not read whole.
    std::fs::write(&path, "old\n".repeat(100_000)).expect("write");
    append(&path, "new");
    let kept = lines(&path);
    assert_eq!(kept.len(), KEEP);
    assert!(kept[KEEP - 1].ends_with(" new"));
    let left: Vec<_> = std::fs::read_dir(dir.path()).expect("dir").collect();
    assert_eq!(left.len(), 1, "no second file left: {left:?}");
}

#[test]
fn a_log_that_cannot_be_written_costs_neither_an_error_nor_time() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fifo = dir.path().join("fifo");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    assert!(made.expect("mkfifo runs").success());
    let target = dir.path().join("target");
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&target, &link).expect("symlink");
    for path in [
        &fifo,
        &link,
        &dir.path().join("no/such/dir/fallback.log"),
        &dir.path().to_owned(),
        &PathBuf::from("/dev/full"),
    ] {
        let started = std::time::Instant::now();
        append(path, "lost");
        assert!(started.elapsed() < PATIENCE, "{}", path.display());
    }
    assert!(!target.exists(), "never through a symlink");
}
