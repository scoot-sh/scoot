//! The lock screen's look: `<state>/look/greet.toml`, the login screen's
//! fragment, read once at start (after the lock request went out).
//!
//! The lock screen and the login screen are one family (opaque, full
//! screen, the same card), so the lock reads the fragment `scoot look
//! apply` already renders for the greeter rather than adding a new one;
//! an `[apps.scootgreet]` override in a look therefore restyles both.
//! A lock-specific fragment can split off later without changing what
//! this module hands the drawing code.
//!
//! **Never a reason not to lock.** A missing, unreadable or refused
//! fragment, or any refused key, keeps the built-in default for what it
//! could not read; the defaults are the flagship look's (afterglow), so a
//! desktop with no look state at all still gets the product's lock screen.
//!
//! | Element | Key |
//! |---|---|
//! | Backdrop without a picture | `colors.background` |
//! | Clock, name, typed dots | `colors.foreground` |
//! | Date, hints, idle field label | `colors.dim` |
//! | Field ring while focused, caret | `colors.accent` |
//! | Wrong-password and error line | `colors.urgent` |
//! | The card behind the field | `colors.surface` |
//! | The field's resting outline | `colors.border` |
//! | Text family and size | `font`, `font-file`, `font-size` |
//! | Card corner radius | `radius` |
//! | Text column's side | `text-side` (`left`, `right`, `center`: hero) |
//! | Clock's family | `display-font` |
//!
//! `text-side` and `display-font` are the look tool's (`scoot look
//! apply` resolves them from `[apps.scootlock] text-side`, the worn
//! wallpaper's scene and `fonts.display`), not `[apps.scootgreet]`
//! overrides, so they are checked by their own rules.

use std::path::{Path, PathBuf};

use scootui::color::Color;

use crate::layout::Side;

#[cfg(test)]
mod tests;

/// The app name the fragment's allowlist is checked under.
const APP: &str = "scootgreet";

/// The resolved look.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub background: Color,
    pub foreground: Color,
    pub dim: Color,
    pub accent: Color,
    pub urgent: Color,
    pub surface: Color,
    pub border: Color,
    /// Ink on an `accent` fill: the avatar's initial.
    pub accent_fg: Color,
    /// Body text size in logical pixels; the clock and the name scale
    /// from it (see `layout`).
    pub font_size_px: f32,
    /// The card's corner radius in logical pixels.
    pub radius: u32,
    pub font_family: String,
    pub font_file: Option<PathBuf>,
    /// The side the text column takes on every output.
    pub side: Side,
    /// The clock's family; empty: the text family at its display
    /// optical size.
    pub display_family: String,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b }
}

impl Default for Look {
    /// The afterglow palette (`looks/afterglow/look.toml`): what a desktop
    /// with no look state is themed in everywhere else.
    fn default() -> Self {
        Self {
            background: rgb(0x14, 0x16, 0x15),
            foreground: rgb(0xf1, 0xef, 0xea),
            dim: rgb(0x8e, 0x91, 0x8d),
            accent: rgb(0xfd, 0x8c, 0x60),
            urgent: rgb(0xff, 0x5f, 0x6d),
            surface: rgb(0x1b, 0x1d, 0x1c),
            border: rgb(0x2a, 0x2d, 0x2b),
            accent_fg: rgb(0x14, 0x16, 0x15),
            font_size_px: 14.0,
            radius: 16,
            font_family: String::new(),
            font_file: None,
            side: Side::Left,
            display_family: String::new(),
        }
    }
}

/// Reads `<state>/look/greet.toml` (`<state>` per `scoot-look`'s rule:
/// `explicit`, `$SCOOT_LOOK_STATE`, `$XDG_STATE_HOME/scoot`,
/// `~/.local/state/scoot`). Never fails: returns the look and one note per
/// fallback taken, for the startup warning.
pub fn load(explicit: Option<&Path>) -> (Look, Vec<String>) {
    let mut notes = Vec::new();
    let Some(dir) = scoot_look::state::state_dir_from_env(explicit) else {
        notes.push(String::from("no look state dir: built-in look"));
        return (Look::default(), notes);
    };
    let path = dir.join("look").join("greet.toml");
    let text = match scoot_look::state::read_capped(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Look::default(), notes);
        }
        Err(error) => {
            notes.push(format!(
                "cannot read {} ({error}): built-in look",
                path.display()
            ));
            return (Look::default(), notes);
        }
    };
    let (look, refused) = parse(&text);
    notes.extend(
        refused
            .into_iter()
            .map(|note| format!("{}: {note}", path.display())),
    );
    (look, notes)
}

/// Parses a fragment over the defaults; every refused or unknown key is a
/// note and keeps its default. Pure, for the tests.
pub fn parse(text: &str) -> (Look, Vec<String>) {
    let mut look = Look::default();
    let mut notes = Vec::new();
    let table: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(error) => {
            notes.push(format!("does not parse ({error}): built-in look"));
            return (look, notes);
        }
    };
    for (key, value) in &table {
        if key == "colors" {
            let Some(colors) = value.as_table() else {
                notes.push(String::from("`colors` is not a table: skipped"));
                continue;
            };
            for (name, color) in colors {
                set_color(&mut look, name, color, &mut notes);
            }
            continue;
        }
        if key == "icons" || key == "opacity" {
            // Allowlisted for the greeter, drawn by neither screen
            // (both are opaque and show no icons).
            continue;
        }
        set_dotless(&mut look, key, value, &mut notes);
    }
    (look, notes)
}

fn set_color(look: &mut Look, name: &str, value: &toml::Value, notes: &mut Vec<String>) {
    let dotted = format!("colors.{name}");
    if let Some(refused) = scoot_look::allowlist::check_app_value(APP, &dotted, value) {
        notes.push(format!("`{dotted}` refused ({refused}): default kept"));
        return;
    }
    let slot = match name {
        "background" => &mut look.background,
        "foreground" => &mut look.foreground,
        "dim" => &mut look.dim,
        "accent" => &mut look.accent,
        "urgent" => &mut look.urgent,
        "surface" => &mut look.surface,
        "border" => &mut look.border,
        "accent-fg" => &mut look.accent_fg,
        // Allowlisted roles the lock screen draws nothing with.
        _ => return,
    };
    match value.as_str().map(Color::parse) {
        Some(Ok(color)) => *slot = color,
        _ => notes.push(format!("`{dotted}` is not a color: default kept")),
    }
}

fn set_dotless(look: &mut Look, key: &str, value: &toml::Value, notes: &mut Vec<String>) {
    if key == scoot_look::allowlist::FONT_FILE_KEY {
        if let Some(refused) = scoot_look::allowlist::check_font_file(value) {
            notes.push(format!("`{key}` refused ({refused}): default kept"));
        } else if let Some(path) = value.as_str() {
            look.font_file = Some(PathBuf::from(path));
        }
        return;
    }
    if key == scoot_look::allowlist::TEXT_SIDE_KEY {
        if let Some(refused) = scoot_look::allowlist::check_text_side(value) {
            notes.push(format!("`{key}` refused ({refused}): default kept"));
        } else {
            look.side = match value.as_str() {
                Some("right") => Side::Right,
                Some("center") => Side::Center,
                _ => Side::Left,
            };
        }
        return;
    }
    if key == scoot_look::allowlist::DISPLAY_FONT_KEY {
        if let Some(refused) = scoot_look::allowlist::check_display_font(value) {
            notes.push(format!("`{key}` refused ({refused}): default kept"));
        } else if let Some(family) = value.as_str() {
            look.display_family = family.to_owned();
        }
        return;
    }
    if let Some(refused) = scoot_look::allowlist::check_app_value(APP, key, value) {
        notes.push(format!("`{key}` refused ({refused}): default kept"));
        return;
    }
    match key {
        "font" => {
            if let Some(family) = value.as_str() {
                look.font_family = family.to_owned();
            }
        }
        "font-size" => match value.as_integer() {
            Some(size) => look.font_size_px = (size as f32).clamp(6.0, 64.0),
            None => notes.push(String::from("`font-size` is not a size: default kept")),
        },
        "radius" => match value.as_integer().and_then(|r| u32::try_from(r).ok()) {
            Some(radius) => look.radius = radius.min(64),
            None => notes.push(String::from("`radius` is not a radius: default kept")),
        },
        _ => {}
    }
}
