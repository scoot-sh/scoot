use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::{
    Config, DEFAULT_COMMAND, MAX_CONFIG_BYTES, Plan, Quiet, Settings, find, load, parse, plan,
};

/// A fresh scratch directory, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "scootlock-reader-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn settings(key: Option<bool>) -> Settings {
    Settings {
        key,
        ..Settings::default()
    }
}

#[test]
fn with_no_file_the_key_follows_whether_orca_is_installed() {
    assert_eq!(
        Settings::default(),
        Settings {
            key: None,
            command: vec![DEFAULT_COMMAND.to_owned()],
        }
    );
    assert_eq!(DEFAULT_COMMAND, "orca");
    assert_eq!(parse("").unwrap(), Settings::default());
    assert_eq!(load(None), Settings::default());
}

#[test]
fn the_file_turns_the_key_off_or_on_and_names_a_command() {
    let off = parse("[screen-reader]\nkey = false\n").unwrap();
    assert_eq!(off.key, Some(false));
    assert_eq!(off.command, vec!["orca".to_owned()]);
    let other =
        parse("[screen-reader]\nkey = true\ncommand = [\"my-reader\", \"--quiet\"]\n").unwrap();
    assert_eq!(other.key, Some(true));
    assert_eq!(
        other.command,
        vec!["my-reader".to_owned(), "--quiet".to_owned()]
    );
}

#[test]
fn unknown_keys_bad_types_and_an_empty_command_are_refused() {
    for bad in [
        "[screen-reader]\nstart = true\n",
        "shade = 1\n",
        "[screen-reader]\nkey = \"yes\"\n",
        "[screen-reader]\ncommand = \"orca\"\n",
        "[screen-reader]\ncommand = []\n",
        "[screen-reader]\ncommand = [\"\"]\n",
        "screen-reader = 1\n",
        "[screen-reader\n",
    ] {
        assert!(parse(bad).is_err(), "{bad:?} was taken");
    }
}

#[test]
fn a_missing_unreadable_or_bad_file_is_the_defaults() {
    let scratch = Scratch::new();
    assert_eq!(
        load(Some(&scratch.0.join("lock.toml"))),
        Settings::default()
    );
    // A directory where the file should be cannot be read.
    assert_eq!(load(Some(&scratch.0)), Settings::default());
    let bad = scratch.0.join("bad.toml");
    std::fs::write(&bad, "[screen-reader]\nkey = maybe\n").unwrap();
    assert_eq!(load(Some(&bad)), Settings::default());
    let good = scratch.0.join("good.toml");
    std::fs::write(&good, "[screen-reader]\nkey = false\n").unwrap();
    assert_eq!(load(Some(&good)).key, Some(false));
}

#[test]
fn a_file_past_the_cap_is_not_read() {
    let scratch = Scratch::new();
    let big = scratch.0.join("big.toml");
    let mut text = String::from("[screen-reader]\nkey = false\n");
    while text.len() as u64 <= MAX_CONFIG_BYTES {
        text.push_str("# padding padding padding padding padding padding\n");
    }
    std::fs::write(&big, &text).unwrap();
    assert_eq!(load(Some(&big)), Settings::default());
}

/// Every `key` against installed or not.
#[test]
fn the_plan_for_every_key_setting_installed_or_not() {
    let here = || Some(PathBuf::from("/opt/reader/orca"));
    let gone = || None;
    let run = Plan::Run(PathBuf::from("/opt/reader/orca"));
    assert_eq!(plan(&settings(None), |_| here()), run);
    assert_eq!(
        plan(&settings(None), |_| gone()),
        Plan::Quiet(Quiet::NotInstalled)
    );
    assert_eq!(plan(&settings(Some(true)), |_| here()), run);
    assert_eq!(plan(&settings(Some(true)), |_| gone()), Plan::Missing);
    assert_eq!(
        plan(&settings(Some(false)), |_| here()),
        Plan::Quiet(Quiet::TurnedOff)
    );
    assert_eq!(
        plan(&settings(Some(false)), |_| gone()),
        Plan::Quiet(Quiet::TurnedOff)
    );
}

#[test]
fn the_key_turned_off_never_looks_the_command_up() {
    let looked = std::cell::Cell::new(false);
    plan(&settings(Some(false)), |_| {
        looked.set(true);
        None
    });
    assert!(!looked.get());
}

#[test]
fn the_plan_looks_up_the_command_s_program() {
    let mut asked = String::new();
    let custom = Settings {
        key: None,
        command: vec!["my-reader".to_owned(), "--flag".to_owned()],
    };
    plan(&custom, |program| {
        asked = program.to_owned();
        None
    });
    assert_eq!(asked, "my-reader");
}

fn executable(path: &Path) {
    scoot_rt::test_support::write_executable(path, "#!/bin/sh\nexit 0\n").unwrap();
}

#[test]
fn find_takes_the_first_executable_file_on_path() {
    let scratch = Scratch::new();
    let (a, b, c) = (
        scratch.0.join("a"),
        scratch.0.join("b"),
        scratch.0.join("c"),
    );
    for dir in [&a, &b, &c] {
        std::fs::create_dir(dir).unwrap();
    }
    // In a: not executable. In b: a directory. In c: the program.
    std::fs::write(a.join("reader"), "plain").unwrap();
    std::fs::create_dir(b.join("reader")).unwrap();
    executable(&c.join("reader"));
    let path = std::env::join_paths([&a, &b, &c]).unwrap();
    assert_eq!(find("reader", Some(&path)), Some(c.join("reader")));
    assert_eq!(find("nowhere", Some(&path)), None);
    assert_eq!(find("reader", None), None);
    assert_eq!(find("", Some(&path)), None);
}

#[test]
fn find_skips_relative_and_empty_path_entries() {
    let scratch = Scratch::new();
    executable(&scratch.0.join("reader"));
    // "." would name the scratch only relative to the working directory.
    let path = std::ffi::OsString::from(":.:relative");
    assert_eq!(find("reader", Some(&path)), None);
}

#[test]
fn a_program_with_a_slash_is_taken_as_a_path() {
    let scratch = Scratch::new();
    let program = scratch.0.join("reader");
    executable(&program);
    let named = program.to_str().unwrap();
    assert_eq!(find(named, None), Some(program.clone()));
    let missing = scratch.0.join("missing");
    assert_eq!(find(missing.to_str().unwrap(), None), None);
}

#[test]
fn the_config_reads_back_through_its_struct() {
    let config: Config = toml::from_str("[screen-reader]\nkey = true\n").unwrap();
    assert_eq!(config.screen_reader.key, Some(true));
}
