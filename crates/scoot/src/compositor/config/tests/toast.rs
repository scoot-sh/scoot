//! `[toast]`: parsing, defaults, clamps and the emitted default file.

use super::*;
use crate::compositor::toast::ToastSettings;
use scoot_ipc::ToastPosition;

fn load(text: &str) -> LoadedConfig {
    let (_dir, path) = write_temp(text);
    load_from(&path, true).expect("the file loads").0
}

#[test]
fn the_defaults_turn_every_source_on() {
    let settings = ToastSettings::default();
    assert!(settings.enable);
    assert_eq!(settings.position, ToastPosition::TopRight);
    assert_eq!(settings.duration_ms, 2200);
    for source in [
        "screenshot",
        "clipboard",
        "reload",
        "look",
        "volume",
        "brightness",
        "microphone",
    ] {
        assert!(settings.allows(source), "{source}");
    }
}

#[test]
fn the_table_overrides_each_key() {
    let loaded = load(
        r#"
[toast]
enable = true
duration = 900
position = "bottom-left"
screenshot = false
clipboard = false
reload = false
look = false
volume = false
brightness = false
microphone = false
"#,
    );
    let toast = loaded.toast;
    assert_eq!(toast.duration_ms, 900);
    assert_eq!(toast.position, ToastPosition::BottomLeft);
    for source in [
        "screenshot",
        "clipboard",
        "reload",
        "look",
        "volume",
        "brightness",
        "microphone",
    ] {
        assert!(!toast.allows(source), "{source}");
    }
}

#[test]
fn an_absent_table_is_the_defaults_even_beside_other_sections() {
    let loaded = load(
        r#"
[layout]
gap = 8
"#,
    );
    assert_eq!(loaded.toast, ToastSettings::default());
}

#[test]
fn the_duration_clamps_and_a_negative_one_takes_the_default() {
    for (value, expected) in [
        (500, TOAST_DURATION_MIN_MS),
        (1500, 1500),
        (10000, TOAST_DURATION_MAX_MS),
        (1, TOAST_DURATION_MIN_MS),
        (u32::MAX as i64, TOAST_DURATION_MAX_MS),
        (-1, 2200),
    ] {
        let loaded = load(&format!("[toast]\nduration = {value}\n"));
        assert_eq!(loaded.toast.duration_ms, expected, "duration {value}");
    }
}

#[test]
fn an_unknown_position_falls_back_to_the_default() {
    let loaded = load("[toast]\nposition = \"middle\"\n");
    assert_eq!(loaded.toast.position, ToastPosition::TopRight);
}

#[test]
fn the_master_switch_is_read() {
    let loaded = load("[toast]\nenable = false\n");
    assert!(!loaded.toast.enable);
    for source in ["screenshot", "clipboard", "reload", "look", "volume"] {
        assert!(!loaded.toast.allows(source));
    }
}

#[test]
fn the_emitted_default_config_carries_the_section_and_reloads() {
    let emitted = default_config_toml();
    assert!(emitted.contains("\n[toast]\n"), "{emitted}");
    for line in [
        "# enable = true",
        "# position = \"top-right\"",
        "# screenshot = true",
        "# microphone = true",
    ] {
        assert!(emitted.contains(line), "missing {line}");
    }
    // Every emitted key is a key the parser accepts: take the section,
    // uncomment its key lines and load it.
    let start = emitted.find("\n[toast]\n").expect("the section");
    let rest = &emitted[start + 1..];
    let end = rest.find("\n[").map_or(rest.len(), |at| at + 1);
    let section: String = rest[..end]
        .lines()
        .map(|line| {
            let trimmed = line.trim_start_matches("# ");
            if line.starts_with("# ") && trimmed.contains('=') {
                trimmed
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let (_dir, path) = write_temp(&section);
    let loaded = load_from(&path, true)
        .expect("the emitted [toast] section loads")
        .0;
    assert_eq!(loaded.toast, ToastSettings::default());
}
