use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use super::{key_paths, render_key_paths};

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    layout: Option<Layout>,
    #[serde(default)]
    outputs: Vec<Output>,
    #[serde(default)]
    binds: HashMap<String, toml::Value>,
    #[serde(default, rename = "window-title")]
    window_title: Option<String>,
    #[serde(default)]
    exec: BTreeMap<String, Exec>,
    #[serde(default)]
    picky: Option<Picky>,
    #[serde(default)]
    mode: Option<Mode>,
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    gap: u32,
    #[serde(default)]
    center: bool,
}

#[allow(dead_code)]
#[derive(Deserialize)]
struct Output {
    name: String,
    #[serde(default)]
    scale: Option<f64>,
}

#[allow(dead_code)]
#[derive(Deserialize)]
struct Exec {
    command: String,
    #[serde(default)]
    interval: u64,
}

/// Refuses every placeholder: its own subtree is lost, the rest is not.
#[allow(dead_code)]
#[derive(Deserialize)]
struct Picky {
    #[serde(deserialize_with = "never")]
    first: String,
    second: String,
}

fn never<'de, D: serde::Deserializer<'de>>(_: D) -> Result<String, D::Error> {
    Err(serde::de::Error::custom("never"))
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Mode {
    Fill,
    Fit,
}

fn paths() -> Vec<String> {
    key_paths::<File>()
}

#[test]
fn every_declared_field_is_a_key_path_under_its_serialized_name() {
    let paths = paths();
    for expected in [
        "layout",
        "layout.gap",
        "layout.center",
        "window-title",
        "mode",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "{expected} in {paths:?}"
        );
    }
    assert!(!paths.iter().any(|path| path == "window_title"));
}

#[test]
fn an_array_of_tables_adds_no_segment() {
    let paths = paths();
    assert!(paths.iter().any(|path| path == "outputs.name"));
    assert!(paths.iter().any(|path| path == "outputs.scale"));
}

#[test]
fn a_map_key_is_a_star_and_an_undeclared_value_is_a_double_star() {
    let paths = paths();
    assert!(paths.iter().any(|path| path == "binds.*"));
    assert!(paths.iter().any(|path| path == "binds.*.**"));
    assert!(paths.iter().any(|path| path == "exec.*.command"));
    assert!(paths.iter().any(|path| path == "exec.*.interval"));
}

#[test]
fn a_leaf_that_refuses_the_placeholder_keeps_its_name_and_its_siblings() {
    let paths = paths();
    assert!(paths.iter().any(|path| path == "picky.first"));
    assert!(paths.iter().any(|path| path == "picky.second"));
}

#[test]
fn an_enum_value_is_a_leaf_not_a_key() {
    let paths = paths();
    assert!(
        !paths.iter().any(|path| path.starts_with("mode.")),
        "{paths:?}"
    );
}

#[test]
fn rendering_writes_one_sorted_path_per_line() {
    let text = render_key_paths(&paths());
    let lines: Vec<&str> = text.lines().collect();
    let mut sorted = lines.clone();
    sorted.sort_unstable();
    assert_eq!(lines, sorted);
    assert!(text.ends_with('\n'));
}

/// `pin` against a scratch tree: `manifest` stands where a crate's
/// manifest dir would, two levels under the "repository".
fn scratch_pin(committed: Option<&str>, content: &str) -> std::thread::Result<()> {
    let dir = tempfile::tempdir().expect("a scratch dir");
    let manifest = dir.path().join("crates/app");
    std::fs::create_dir_all(&manifest).expect("the manifest dir");
    if let Some(committed) = committed {
        std::fs::write(dir.path().join("copy.txt"), committed).expect("the copy");
    }
    let manifest = manifest.to_str().expect("a UTF-8 path").to_owned();
    let content = content.to_owned();
    std::panic::catch_unwind(move || super::pin(&manifest, "copy.txt", &content))
}

#[test]
fn a_current_site_copy_passes_and_a_stale_or_missing_one_fails() {
    if std::env::var_os(super::UPDATE_VAR).is_some() {
        // Refreshing: `pin` writes instead of comparing.
        return;
    }
    assert!(scratch_pin(Some("same\n"), "same\n").is_ok());
    assert!(scratch_pin(Some("old\n"), "new\n").is_err());
    assert!(scratch_pin(None, "new\n").is_err());
}

#[test]
fn rendered_pages_each_open_with_their_command_and_end_a_line() {
    use std::borrow::Cow;
    let text = super::render_pages([
        ("app", Cow::Borrowed("USAGE: app msg\n")),
        ("app msg", Cow::Borrowed("    windows")),
    ]);
    assert_eq!(
        text,
        "@@ page: app\nUSAGE: app msg\n@@ page: app msg\n    windows\n"
    );
}

#[test]
fn a_command_tree_renders_one_line_per_command() {
    let text = super::render_commands(&[("app", vec!["daemon", "msg"]), ("app msg", vec![])]);
    assert_eq!(
        text,
        "@@ commands: app: daemon msg\n@@ commands: app msg:\n"
    );
}
