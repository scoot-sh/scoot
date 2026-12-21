//! `[power]` in `greet.toml`: a command for an action, run instead of
//! logind's call. For a system without logind, or one whose own tool
//! should do it (ReGreet's `[commands]`, scootbar's `*-command` keys).
//!
//! ```toml
//! [power]
//! suspend-command = ["/run/current-system/sw/bin/systemctl", "suspend"]
//! reboot-command = ["/sbin/reboot"]
//! poweroff-command = ["/sbin/poweroff"]
//! ```
//!
//! Each is an argv: run as it is, never through a shell, from a file only
//! root may write. A key that cannot be used is left out, with a note, and
//! that action goes to logind as if it were not set.

use scootui::entry::PowerAction;

#[cfg(test)]
mod tests;

/// The keys, in [`PowerAction::ALL`]'s order: scootbar's names.
pub const KEYS: [&str; 3] = ["suspend-command", "reboot-command", "poweroff-command"];
/// The most words a command has.
pub const MAX_ARGS: usize = 64;
/// The longest word, in bytes.
pub const MAX_ARG: usize = 4096;

/// The commands set, by [`PowerAction::index`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Commands {
    argv: [Option<Vec<String>>; 3],
}

impl Commands {
    /// `action`'s command, when one is set.
    pub fn get(&self, action: PowerAction) -> Option<&[String]> {
        self.argv.get(action.index())?.as_deref()
    }

    /// Sets `action`'s command (the tests').
    #[cfg(test)]
    pub fn with(mut self, action: PowerAction, argv: &[&str]) -> Self {
        if let Some(slot) = self.argv.get_mut(action.index()) {
            *slot = Some(argv.iter().map(|word| (*word).to_owned()).collect());
        }
        self
    }
}

/// Takes `[power]` out of `table`; what was wrong with it goes to `notes`.
pub fn take(table: &mut toml::Table, notes: &mut Vec<String>) -> Commands {
    let mut commands = Commands::default();
    let power = match table.remove("power") {
        None => return commands,
        Some(toml::Value::Table(power)) => power,
        Some(_) => {
            notes.push("`power` must be a table, [power]".to_owned());
            return commands;
        }
    };
    for (key, value) in &power {
        let Some(at) = KEYS.iter().position(|known| known == key) else {
            notes.push(format!("unknown setting `power.{}`", shown(key)));
            continue;
        };
        match argv(value) {
            Some(argv) => {
                if let Some(slot) = commands.argv.get_mut(at) {
                    *slot = Some(argv);
                }
            }
            None => notes.push(format!(
                "`power.{key}` must be a list of words, the program first, like \
                 [\"/sbin/poweroff\"]"
            )),
        }
    }
    commands
}

/// An argv: 1 to [`MAX_ARGS`] strings, the first not empty, none with a NUL
/// or past [`MAX_ARG`] bytes.
pub fn argv(value: &toml::Value) -> Option<Vec<String>> {
    let words = value.as_array()?;
    if words.is_empty() || words.len() > MAX_ARGS {
        return None;
    }
    let argv: Vec<String> = words
        .iter()
        .map(|word| {
            word.as_str()
                .filter(|word| word.len() <= MAX_ARG && !word.contains('\0'))
                .map(str::to_owned)
        })
        .collect::<Option<_>>()?;
    argv.first().filter(|program| !program.is_empty())?;
    Some(argv)
}

/// A key as a note quotes it.
fn shown(key: &str) -> String {
    key.chars()
        .take(40)
        .flat_map(char::escape_default)
        .collect()
}
