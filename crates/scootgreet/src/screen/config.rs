//! `greet.toml`: the login screen's settings, and the look's keys over the
//! look the admin installed beside it (`look/greet.toml` in the same
//! directory, what `scoot look` writes).
//!
//! Nothing here can fail. A file or a key that cannot be used leaves its
//! default and a note; the notes go to the system log, the first one on the
//! screen as well.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use scootui::auth_screen::look::{self, Look};
use scootui::auth_screen::picture::open_regular;

use crate::session;

#[cfg(test)]
mod tests;

const MAX_FILE: u64 = 64 * 1024;
const MAX_OUTPUT: usize = 128;
/// The longest `fallback-session`, in bytes: a long Exec line.
const MAX_COMMAND: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub look: Look,
    /// The output that shows the card, while it is there.
    pub output: Option<String>,
    /// The session to start, by its file's name.
    pub session: Option<String>,
    /// The command to start when no session is installed: a session's
    /// `Exec` line, which greetd hands `sh`.
    pub fallback_session: Option<String>,
    /// Everything this much larger, 1 to 2.
    pub text_scale: f32,
    /// A picture behind the card.
    pub wallpaper: Option<PathBuf>,
    /// `[power]`: commands run instead of logind's calls.
    pub power: super::power::settings::Commands,
    /// `user-list`: whether the screen lists the machine's people. Off,
    /// the name is always typed and nobody is named or remembered on
    /// screen, so nothing shows which accounts exist.
    pub user_list: bool,
    /// `[screen-reader]`: what Super+Alt+S starts, and whether it starts
    /// with the screen.
    pub screen_reader: super::reader::Settings,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            look: Look::default(),
            output: None,
            session: None,
            fallback_session: None,
            text_scale: 1.0,
            wallpaper: None,
            power: super::power::settings::Commands::default(),
            user_list: true,
            screen_reader: super::reader::Settings::default(),
        }
    }
}

/// The settings at `path`, and what is wrong with them. Neither file has to
/// be there.
pub fn load(path: &Path) -> (Config, Vec<String>) {
    let directory = path.parent().unwrap_or(Path::new("/"));
    let (look, mut notes) = look::load(Some(directory));
    let text = match read(path) {
        Ok(text) => text,
        Err(why) => {
            notes.push(why);
            None
        }
    };
    let config = parse(text.as_deref().unwrap_or(""), look, &mut notes);
    (config, notes)
}

fn read(path: &Path) -> Result<Option<String>, String> {
    // A link is followed, as `startup-timeout`'s reader does: NixOS makes
    // everything under /etc one.
    let path = match std::fs::canonicalize(path) {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let mut text = String::new();
    open_regular(&path, MAX_FILE)?
        .take(MAX_FILE)
        .read_to_string(&mut text)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Some(text))
}

fn parse(text: &str, look: Look, notes: &mut Vec<String>) -> Config {
    let mut config = Config {
        look,
        ..Config::default()
    };
    let mut table: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(error) => {
            let error: toml::de::Error = error;
            notes.push(format!("greet.toml is not TOML: {}", error.message()));
            return config;
        }
    };
    // The supervisor's, which reads it for itself and says what is wrong.
    table.remove("startup-timeout");
    if let Some(value) = table.remove("output") {
        match value.as_str().filter(|name| fits(name, MAX_OUTPUT)) {
            Some(name) => config.output = Some(name.to_owned()),
            None => notes.push("`output` must be an output's name".to_owned()),
        }
    }
    if let Some(value) = table.remove("session") {
        match value.as_str().filter(|name| session::valid_name(name)) {
            Some(name) => config.session = Some(name.to_owned()),
            None => notes.push("`session` must be a session's name, like \"scoot\"".to_owned()),
        }
    }
    if let Some(value) = table.remove("fallback-session") {
        match value
            .as_str()
            .filter(|command| fits(command, MAX_COMMAND) && !command.trim().is_empty())
        {
            Some(command) => config.fallback_session = Some(command.trim().to_owned()),
            None => notes
                .push("`fallback-session` must be a command, like \"scoot-session\"".to_owned()),
        }
    }
    if let Some(value) = table.remove("text-scale") {
        let scale = value
            .as_float()
            .or_else(|| value.as_integer().map(|n| n as f64));
        match scale {
            Some(scale) if (1.0..=2.0).contains(&scale) => config.text_scale = scale as f32,
            _ => notes.push("`text-scale` must be a number from 1 to 2".to_owned()),
        }
    }
    if let Some(value) = table.remove("user-list") {
        match value.as_bool() {
            Some(on) => config.user_list = on,
            None => notes.push("`user-list` must be true or false".to_owned()),
        }
    }
    let mut high_contrast = false;
    if let Some(value) = table.remove("high-contrast") {
        match value.as_bool() {
            Some(on) => high_contrast = on,
            None => notes.push("`high-contrast` must be true or false".to_owned()),
        }
    }
    match table.remove("wallpaper") {
        None => {}
        Some(toml::Value::Table(mut wallpaper)) => {
            match wallpaper.remove("image").as_ref().map(toml::Value::as_str) {
                None => {}
                Some(Some(path)) if Path::new(path).is_absolute() => {
                    config.wallpaper = Some(path.into());
                }
                Some(_) => notes.push("`wallpaper.image` must be an absolute path".to_owned()),
            }
            for key in wallpaper.keys() {
                notes.push(format!("unknown setting `wallpaper.{}`", shown(key)));
            }
        }
        Some(_) => notes.push("`wallpaper` must be a table, [wallpaper]".to_owned()),
    }
    config.power = super::power::settings::take(&mut table, notes);
    config.screen_reader = super::reader::take(&mut table, notes);
    look::overlay(&mut config.look, &table, notes);
    if high_contrast {
        config.look = config.look.contrasted();
    }
    config
}

fn fits(name: &str, most: usize) -> bool {
    !name.is_empty() && name.len() <= most && !name.chars().any(char::is_control)
}

/// A key as a note quotes it.
fn shown(key: &str) -> String {
    key.chars()
        .take(40)
        .flat_map(char::escape_default)
        .collect()
}
