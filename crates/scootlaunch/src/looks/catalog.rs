//! The looks the picker lists: the catalog `scoot look list` shows, read
//! the same way (`scoot_look::catalog`), each resolved through its
//! `extends` chain into what a thumbnail and the picker's text need.
//!
//! The shipped looks are found where `scoot look` finds them, plus beside
//! the `scoot` binary on `PATH`: scootlaunch is often installed apart from
//! scoot (a separate package or store path), so the directory beside this
//! binary alone could miss the catalog.
//!
//! A look that does not resolve is left out with a note, never a refusal:
//! one broken user look must not cost the picker.

use std::path::{Path, PathBuf};

use scoot_look::catalog::{Catalog, Entry};
use scootui::color::Color;

#[cfg(test)]
mod tests;

/// How deep an `extends` chain is followed for the wallpaper file: the
/// grammar's own bound (`resolve` refuses deeper chains).
const MAX_CHAIN: usize = 8;

/// One look, as the picker draws and names it.
#[derive(Debug, Clone, PartialEq)]
pub struct PickLook {
    pub name: String,
    pub title: String,
    pub description: String,
    pub dark: bool,
    pub palette: Palette,
    /// The corner radius windows take, logical pixels.
    pub radius: u32,
    /// The focused window ring's width, logical pixels.
    pub ring_width: u32,
    /// The terminal's opacity, 0 to 1.
    pub terminal_opacity: f32,
    /// The bar's opacity, 0 to 1.
    pub bar_opacity: f32,
    /// The wallpaper image, when the look names a local one that resolves.
    pub wallpaper: Option<PathBuf>,
    /// The color behind (and, with no image, instead of) the wallpaper.
    pub fill: Color,
}

/// The colors a thumbnail is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color,
    pub surface: Color,
    pub foreground: Color,
    pub dim: Color,
    pub accent: Color,
    pub hover: Color,
    pub focus: Color,
    pub urgent: Color,
    /// Terminal colors 2, 3, 4, 6 and 7: the lines a thumbnail's terminal
    /// shows (green, yellow, blue, cyan, white).
    pub term: [Color; 5],
}

/// The live catalog: the shipped dirs `scoot look` uses, plus the one
/// beside `scoot` on `PATH`.
pub fn discover() -> Catalog {
    let mut shipped = scoot_look::catalog::shipped_dirs();
    if let Some(dir) = beside_scoot(std::env::var_os("PATH").as_deref())
        && !shipped.contains(&dir)
    {
        shipped.push(dir);
    }
    scoot_look::catalog::discover_with(&shipped)
}

/// `<prefix>/share/scoot/looks` for the `scoot` binary on `path`.
fn beside_scoot(path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let path = path?;
    let found = std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("scoot"))
        .find(|candidate| candidate.is_file())?;
    let real = std::fs::canonicalize(found).ok()?;
    Some(real.parent()?.parent()?.join("share/scoot/looks"))
}

/// Every look in `catalog` in search order, with a note per look left out.
pub fn load(catalog: &Catalog) -> (Vec<PickLook>, Vec<String>) {
    let sources = catalog.sources();
    let mut looks = Vec::with_capacity(catalog.entries.len());
    let mut notes = Vec::new();
    for entry in &catalog.entries {
        match scoot_look::resolve(&sources, &entry.name) {
            Ok(resolved) => match pick_look(catalog, entry, &resolved) {
                Ok(look) => looks.push(look),
                Err(error) => notes.push(format!("look `{}` left out: {error}", entry.name)),
            },
            Err(error) => notes.push(format!("look `{}` left out: {error}", entry.name)),
        }
    }
    (looks, notes)
}

fn color(text: &str) -> Result<Color, String> {
    Color::parse(text).map_err(|_| format!("`{text}` is not a color"))
}

fn pick_look(
    catalog: &Catalog,
    entry: &Entry,
    look: &scoot_look::ResolvedLook,
) -> Result<PickLook, String> {
    let p = &look.palette;
    let term_at = |index: usize, fallback: &str| -> Result<Color, String> {
        color(
            look.terminal
                .as_ref()
                .and_then(|colors| colors.get(index))
                .map(String::as_str)
                .unwrap_or(fallback),
        )
    };
    let palette = Palette {
        background: color(&p.background)?,
        surface: color(&p.surface)?,
        foreground: color(&p.foreground)?,
        dim: color(&p.dim)?,
        accent: color(&p.accent)?,
        hover: color(&p.hover)?,
        focus: color(&p.focus)?,
        urgent: color(&p.urgent)?,
        term: [
            term_at(2, &p.foreground)?,
            term_at(3, &p.foreground)?,
            term_at(4, &p.foreground)?,
            term_at(6, &p.foreground)?,
            term_at(7, &p.foreground)?,
        ],
    };
    let wallpaper = look.wallpaper.as_ref();
    // An image's letterbox fill, else a color wallpaper's color.
    let fill = wallpaper
        .and_then(|w| {
            if w.image.is_some() {
                w.fill.as_deref()
            } else {
                w.color.as_deref().or(w.fill.as_deref())
            }
        })
        .map(color)
        .transpose()?
        .unwrap_or(palette.background);
    let bar_opacity = scoot_look::contrast::wallpaper::effective_bar_opacity(look);
    Ok(PickLook {
        name: entry.name.clone(),
        title: if look.title.is_empty() {
            entry.name.clone()
        } else {
            look.title.clone()
        },
        description: look.description.clone(),
        dark: matches!(look.polarity, scoot_look::schema::Polarity::Dark),
        palette,
        radius: u32::try_from(look.shape.radius).unwrap_or(0).min(64),
        ring_width: u32::try_from(look.shape.ring_width).unwrap_or(0).min(16),
        terminal_opacity: (look.opacity.terminal as f32).clamp(0.0, 1.0),
        bar_opacity: (bar_opacity as f32).clamp(0.0, 1.0),
        wallpaper: wallpaper_file(catalog, &entry.name),
        fill,
    })
}

/// The wallpaper image file `name` resolves to: the chain's last look
/// that names one, resolved inside that look's own directory (as `scoot
/// look apply` resolves it). A URL wallpaper, a path leaving the look's
/// directory, a chain past [`MAX_CHAIN`] and a missing file are `None`:
/// the thumbnail then shows the look's fill.
pub fn wallpaper_file(catalog: &Catalog, name: &str) -> Option<PathBuf> {
    let mut found: Option<(&Path, &str)> = None;
    let mut chain: Vec<&Entry> = Vec::new();
    let mut at = catalog.find(name)?;
    loop {
        if chain.len() >= MAX_CHAIN || chain.iter().any(|seen| seen.name == at.name) {
            return None;
        }
        chain.push(at);
        match at.raw.extends.as_deref() {
            Some(base) => at = catalog.find(base)?,
            None => break,
        }
    }
    // The base first, the child last: the last one naming an image wins.
    for entry in chain.iter().rev() {
        if let Some(image) = entry
            .raw
            .wallpaper
            .as_ref()
            .and_then(|w| w.image.as_deref())
        {
            found = Some((entry.manifest_dir.as_path(), image));
        }
    }
    let (dir, image) = found?;
    if image.starts_with("https://") {
        return None;
    }
    contained(dir, image)
}

/// `dir/rel` when it stays inside `dir` once symlinks resolve and is a
/// regular file.
fn contained(dir: &Path, rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    if rel.is_absolute() {
        return None;
    }
    let base = std::fs::canonicalize(dir).ok()?;
    let file = std::fs::canonicalize(base.join(rel)).ok()?;
    (file.starts_with(&base) && file.is_file()).then_some(file)
}
