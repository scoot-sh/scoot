//! `[switcher]`: which windows a cycle covers, and which program draws it.
//!
//! ```toml
//! [switcher]
//! scope = "all"                             # or "workspace", "output"
//! command = ["scootlaunch", "--switcher"]   # [] draws nothing
//! ```
//!
//! Both keys apply live on `scoot msg reload`, from the next cycle on: a
//! cycle already open keeps the windows it opened with, and a UI already
//! running keeps running (scoot only starts one when none of its own is
//! alive).

use serde::Deserialize;

/// The program scoot starts to draw the switcher when none it started is
/// running: the switcher mode of the launcher, so the switcher shares its
/// look, fonts and icons. It stays running, idle in `poll`, between cycles.
pub(crate) const DEFAULT_COMMAND: [&str; 2] = ["scootlaunch", "--switcher"];

/// Which windows one cycle covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Every window on every workspace and output (the default, as on
    /// macOS and Windows).
    #[default]
    All,
    /// The focused output's active workspace only.
    Workspace,
    /// Every workspace of the focused output.
    Output,
}

impl Scope {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Workspace => "workspace",
            Self::Output => "output",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        [Self::All, Self::Workspace, Self::Output]
            .into_iter()
            .find(|scope| scope.name() == name)
    }
}

/// The live `[switcher]` settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SwitcherSettings {
    pub scope: Scope,
    /// The UI's argv; empty means scoot starts none (an agent or another
    /// UI can still follow the `switcher` event).
    pub command: Vec<String>,
}

impl Default for SwitcherSettings {
    fn default() -> Self {
        Self {
            scope: Scope::default(),
            command: DEFAULT_COMMAND.iter().map(|&arg| arg.to_owned()).collect(),
        }
    }
}

/// The `[switcher]` table as the file spells it.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SwitcherFile {
    scope: Option<String>,
    command: Option<Vec<String>>,
}

/// The settings a file resolves to, plus the `scope` value that named no
/// scope (startup warned and uses `all`; a reload refuses it by name and
/// keeps the session's).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ResolvedSwitcher {
    pub settings: SwitcherSettings,
    pub invalid_scope: Option<String>,
}

impl SwitcherFile {
    pub(crate) fn resolve(self) -> ResolvedSwitcher {
        let defaults = SwitcherSettings::default();
        let (scope, invalid_scope) = match self.scope {
            None => (defaults.scope, None),
            Some(name) => match Scope::parse(&name) {
                Some(scope) => (scope, None),
                None => {
                    tracing::warn!(
                        scope = %name,
                        "[switcher] scope is not one of all, workspace or output; using all"
                    );
                    (defaults.scope, Some(name))
                }
            },
        };
        ResolvedSwitcher {
            settings: SwitcherSettings {
                scope,
                command: self.command.unwrap_or(defaults.command),
            },
            invalid_scope,
        }
    }
}
