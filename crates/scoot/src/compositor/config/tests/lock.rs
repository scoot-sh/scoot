//! `[lock]`: the command and the idle timeout as a file spells them, the
//! fallbacks for values that cannot be used, the default bind, and the
//! default-config emission.

use std::time::Duration;

use super::*;
use crate::compositor::lock_command::{DEFAULT_COMMAND, LockSettings, MAX_IDLE_TIMEOUT_SECS};

fn load(text: &str) -> LoadedConfig {
    let (_dir, path) = write_temp(text);
    load_from(&path, true).expect("the file loads").0
}

#[test]
fn no_lock_table_is_scootlock_with_idle_locking_off() {
    let loaded = load("");
    assert_eq!(loaded.lock, LockSettings::default());
    assert_eq!(loaded.lock.command, vec![DEFAULT_COMMAND.to_owned()]);
    assert_eq!(loaded.lock.idle_timeout, Duration::ZERO);
}

#[test]
fn the_command_splits_on_whitespace_and_the_timeout_is_seconds() {
    let loaded = load("[lock]\ncommand = \"swaylock  -f -c 000000\"\nidle_timeout = 300\n");
    assert_eq!(
        loaded.lock.command,
        ["swaylock", "-f", "-c", "000000"].map(str::to_owned)
    );
    assert_eq!(loaded.lock.idle_timeout, Duration::from_secs(300));
}

/// The `[switcher] command` spelling: each element one argument, spaces
/// kept.
#[test]
fn the_command_also_takes_an_argv_array() {
    let loaded = load("[lock]\ncommand = [\"my locker\", \"-f\", \"--image\", \"/a b.png\"]\n");
    assert_eq!(
        loaded.lock.command,
        ["my locker", "-f", "--image", "/a b.png"].map(str::to_owned)
    );
}

#[test]
fn an_empty_command_falls_back_to_scootlock() {
    let loaded = load("[lock]\ncommand = \"   \"\n");
    assert_eq!(loaded.lock.command, vec![DEFAULT_COMMAND.to_owned()]);
    for empty in ["[]", "[\"\"]", "[\" \", \"-f\"]"] {
        let loaded = load(&format!("[lock]\ncommand = {empty}\n"));
        assert_eq!(
            loaded.lock.command,
            vec![DEFAULT_COMMAND.to_owned()],
            "command = {empty}"
        );
    }
}

/// Neither spelling: the file is refused with a message naming both.
#[test]
fn a_command_of_another_type_names_both_spellings() {
    let error =
        toml::from_str::<FileConfig>("[lock]\ncommand = 7\n").expect_err("a number is no command");
    let text = error.to_string();
    assert!(
        text.contains("a command string or an array of strings"),
        "{text}"
    );
}

/// A timeout that cannot be used leaves idle locking off for that key alone;
/// the rest of the file still applies.
#[test]
fn an_unusable_timeout_leaves_idle_locking_off_and_keeps_the_file() {
    for value in ["-5", "1.5", "\"300\"", "true"] {
        let loaded = load(&format!(
            "[lock]\ncommand = \"mylocker\"\nidle_timeout = {value}\n[layout]\ngap = 3\n"
        ));
        assert_eq!(loaded.lock.idle_timeout, Duration::ZERO, "{value}");
        assert_eq!(loaded.lock.command, vec!["mylocker".to_owned()], "{value}");
        assert_eq!(
            loaded.config.gap, 3,
            "{value}: the rest of the file applies"
        );
    }
}

/// Past a day the timeout is clamped, so no deadline can overflow.
#[test]
fn a_huge_timeout_is_clamped_to_a_day() {
    let loaded = load(&format!("[lock]\nidle_timeout = {}\n", i64::MAX));
    assert_eq!(
        loaded.lock.idle_timeout,
        Duration::from_secs(MAX_IDLE_TIMEOUT_SECS)
    );
}

#[test]
fn an_unknown_lock_key_is_refused_like_any_table() {
    let loaded = load("[lock]\nidle_timout = 300\n");
    assert_eq!(loaded.lock, LockSettings::default());
}

#[test]
fn super_escape_locks_by_default() {
    let loaded = load("");
    let mods = Modifiers {
        super_: true,
        shift: false,
        ctrl: false,
        alt: false,
    };
    assert_eq!(
        loaded
            .keybindings
            .match_key(smithay::input::keyboard::Keysym::Escape, mods)
            .map(|(bound, _)| bound),
        Some(Bound::Shell(scoot_ipc::ShellAction::Lock))
    );
}

#[test]
fn a_lock_bind_parses_and_refuses_a_scroll() {
    let loaded = load("[binds]\n\"super+l\" = \"lock\"\n\"super+scroll-down\" = \"lock\"\n");
    let mods = Modifiers {
        super_: true,
        shift: false,
        ctrl: false,
        alt: false,
    };
    assert_eq!(
        loaded
            .keybindings
            .match_key(smithay::input::keyboard::Keysym::l, mods)
            .map(|(bound, _)| bound),
        Some(Bound::Shell(scoot_ipc::ShellAction::Lock))
    );
    assert!(
        loaded
            .skipped_binds
            .iter()
            .any(|skipped| skipped.bind.contains("scroll-down")),
        "a scroll-bound lock is skipped with a reason: {:?}",
        loaded.skipped_binds
    );
}

#[test]
fn the_default_config_emission_names_the_lock_table_and_loads_back() {
    let emitted = default_config_toml();
    assert!(emitted.contains("\n[lock]\n"));
    assert!(emitted.contains(&format!("# command = \"{DEFAULT_COMMAND}\"")));
    assert!(emitted.contains("# idle_timeout = 0"));
    let loaded = load(&emitted);
    assert_eq!(loaded.lock, LockSettings::default());
}
