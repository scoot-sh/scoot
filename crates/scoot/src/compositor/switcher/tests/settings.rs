//! `[switcher]` parsing: defaults, every scope, a bad scope, the command.

use super::super::settings::{DEFAULT_COMMAND, ResolvedSwitcher};
use super::super::{Scope, SwitcherFile};

fn resolve(text: &str) -> ResolvedSwitcher {
    toml::from_str::<SwitcherFile>(text)
        .expect("a [switcher] table")
        .resolve()
}

#[test]
fn an_empty_table_is_every_window_and_the_launcher() {
    let resolved = resolve("");
    assert_eq!(resolved.settings.scope, Scope::All);
    assert_eq!(resolved.settings.command, DEFAULT_COMMAND);
    assert_eq!(resolved.invalid_scope, None);
}

#[test]
fn every_scope_parses_by_name() {
    for scope in [Scope::All, Scope::Workspace, Scope::Output] {
        let resolved = resolve(&format!("scope = \"{}\"", scope.name()));
        assert_eq!(resolved.settings.scope, scope);
    }
}

#[test]
fn an_unknown_scope_falls_back_and_is_named() {
    let resolved = resolve("scope = \"desk\"");
    assert_eq!(resolved.settings.scope, Scope::All);
    assert_eq!(resolved.invalid_scope.as_deref(), Some("desk"));
}

#[test]
fn an_empty_command_starts_no_ui() {
    let resolved = resolve("command = []");
    assert!(resolved.settings.command.is_empty());
    let resolved = resolve("command = [\"my-switcher\", \"--dark\"]");
    assert_eq!(resolved.settings.command, ["my-switcher", "--dark"]);
}

#[test]
fn an_unknown_key_is_refused() {
    assert!(toml::from_str::<SwitcherFile>("delay = 3").is_err());
}
