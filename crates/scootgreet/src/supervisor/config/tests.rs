use super::*;

fn from(text: &str) -> (Duration, Option<String>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("greet.toml");
    std::fs::write(&path, text).expect("write");
    startup_timeout(&path)
}

#[test]
fn a_set_timeout_is_used_and_other_keys_are_left_alone() {
    let text = "background = \"#000\"\nstartup-timeout = 40\n[fonts]\nsans = \"Inter\"\n";
    assert_eq!(from(text), (Duration::from_secs(40), None));
    assert_eq!(from("startup-timeout = 1"), (Duration::from_secs(1), None));
    assert_eq!(
        from("startup-timeout = 600"),
        (Duration::from_secs(600), None)
    );
}

#[test]
fn nothing_set_is_the_default_without_a_complaint() {
    assert_eq!(from(""), (DEFAULT, None));
    let dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(
        startup_timeout(&dir.path().join("missing.toml")),
        (DEFAULT, None)
    );
}

#[test]
fn a_bad_file_is_the_default_and_a_complaint() {
    let too_big = format!("# {}", "x".repeat(64 * 1024));
    for text in [
        "startup-timeout = ",
        "startup-timeout = 0",
        "startup-timeout = -5",
        "startup-timeout = 601",
        "startup-timeout = 15.5",
        "startup-timeout = \"15\"",
        "startup-timeout = 99999999999999999999",
        "[startup-timeout]",
        &too_big,
    ] {
        let (timeout, complaint) = from(text);
        assert_eq!(timeout, DEFAULT, "{text:.40}");
        let complaint = complaint.unwrap_or_else(|| panic!("no complaint about {text:.40}"));
        assert!(!complaint.contains('\n'), "{complaint}");
    }
}

#[test]
fn a_path_that_is_no_file_does_not_hold_the_login_up() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fifo = dir.path().join("fifo");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    assert!(made.expect("mkfifo runs").success());
    for path in [fifo.as_path(), dir.path()] {
        let started = std::time::Instant::now();
        let (timeout, complaint) = startup_timeout(path);
        assert_eq!(timeout, DEFAULT);
        assert!(complaint.is_some(), "{}", path.display());
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
