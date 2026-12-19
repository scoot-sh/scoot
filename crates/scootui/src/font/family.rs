//! Finding a look's font family as files, without fontconfig.
//!
//! A look names a family (`DejaVu Sans`, `DroidSansM Nerd Font Propo`); the
//! shell apps draw from files. This walks the usual font directories once,
//! at load or reload, for a file whose name is the family's: the regular
//! face and, from the same font directory root, the bold. It is a match on file names, not a
//! reading of font tables, so it opens nothing it does not use.
//!
//! A name matches when, with case, spaces, hyphens and underscores dropped,
//! the file stem is the family (`DejaVuSans.ttf`), the family and
//! `regular` (`NotoSans-Regular.ttf`) or `variable` (`InterVariable.ttf`)
//! for the regular face, or the family and `bold` (`DejaVuSans-Bold.ttf`)
//! for the bold one; a variable font's axes in brackets
//! (`Inter[opsz,wght].ttf`) are not part of the name. Only `.ttf` and
//! `.otf` files are taken; collections (`.ttc`) are not. The other weights
//! and the italic are found beside the regular file, by name
//! ([`weight_siblings`], [`italic_siblings`]).
//!
//! The walk is bounded ([`MAX_DEPTH`], [`MAX_ENTRIES`]), so a symlink loop
//! or an enormous tree costs a bounded start-up, never a hang. Symlinks are
//! followed, since a Nix profile's font directory is made of them.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

/// The deepest directory descended into, below each font directory.
pub const MAX_DEPTH: usize = 6;
/// The most directory entries looked at in one search, across every
/// directory.
pub const MAX_ENTRIES: usize = 100_000;

/// The files of one family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    pub regular: PathBuf,
    /// The bold file found with the regular one: in the same font directory
    /// root, not necessarily the same folder; if one was asked for and
    /// exists.
    pub bold: Option<PathBuf>,
}

/// `name` for matching: lowercase letters and digits only.
fn squash(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The directories a family is looked for in, most specific first: the
/// user's, then the system's, then what the distributions and Nix profiles
/// link in. Only those that exist are returned, each once. What
/// fontconfig's configuration names is [`fontconfig_dirs`], read only when
/// these do not have what is looked for.
pub fn font_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    let data_dirs = std::env::var_os("XDG_DATA_DIRS")
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs: Vec<PathBuf> = Vec::new();
    dirs.extend(data_home.map(|d| d.join("fonts")));
    dirs.extend(home.iter().map(|h| h.join(".fonts")));
    dirs.extend(std::env::split_paths(&data_dirs).map(|d| d.join("fonts")));
    dirs.extend(home.iter().map(|h| h.join(".nix-profile/share/fonts")));
    if let Some(user) = std::env::var_os("USER").filter(|u| !u.is_empty()) {
        dirs.push(
            Path::new("/etc/profiles/per-user")
                .join(user)
                .join("share/fonts"),
        );
    }
    dirs.extend(
        [
            "/usr/share/fonts",
            "/usr/local/share/fonts",
            "/run/current-system/sw/share/X11/fonts",
            "/run/current-system/sw/share/fonts",
        ]
        .map(PathBuf::from),
    );
    existing(dirs)
}

/// The directories fontconfig's configuration names
/// ([`super::fontconfig`]: NixOS's `fonts.packages`), those that exist,
/// each once. Read only after [`font_dirs`] has not got what is looked for.
pub fn fontconfig_dirs() -> Vec<PathBuf> {
    existing(super::fontconfig::dirs())
}

/// `dirs` less what is relative, repeated or not a directory.
fn existing(mut dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen: Vec<PathBuf> = Vec::new();
    dirs.retain(|dir| {
        let fresh = dir.is_absolute() && !seen.contains(dir) && dir.is_dir();
        if fresh {
            seen.push(dir.clone());
        }
        fresh
    });
    dirs
}

/// Which face a file name is, for the squashed `family`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Regular,
    Bold,
}

/// The face `file` is of `family` (squashed), by its name alone.
fn style_of(file: &OsStr, family: &str) -> Option<Style> {
    let path = Path::new(file);
    let ext = path.extension()?.to_str()?;
    if !(ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf")) {
        return None;
    }
    let (stem, _) = split_axes(path.file_stem()?.to_str()?);
    let stem = squash(stem);
    let rest = stem.strip_prefix(family)?;
    match rest {
        "" | "regular" | "variable" => Some(Style::Regular),
        "bold" => Some(Style::Bold),
        _ => None,
    }
}

/// What a search is looking at, and how much of its budget is left.
struct Search {
    family: String,
    want_bold: bool,
    budget: usize,
}

/// The files of `family` in `dirs` (in priority order): the regular face
/// from the first font directory (root) that has one, the bold from that
/// same root when `want_bold`, in whatever folder below it. `None` when no directory has a regular
/// face. An unreadable directory, entry or symlink is skipped, never an
/// error.
pub fn find_family(family: &str, dirs: &[PathBuf], want_bold: bool) -> Option<Family> {
    let squashed = squash(family);
    if squashed.is_empty() {
        return None;
    }
    let mut search = Search {
        family: squashed,
        want_bold,
        budget: MAX_ENTRIES,
    };
    dirs.iter().find_map(|dir| {
        let mut regular = None;
        let mut bold = None;
        walk(dir, 0, &mut search, &mut regular, &mut bold);
        regular.map(|regular| Family { regular, bold })
    })
}

/// Whether the search under one directory has what it needs.
fn done(search: &Search, regular: &Option<PathBuf>, bold: &Option<PathBuf>) -> bool {
    regular.is_some() && (bold.is_some() || !search.want_bold)
}

/// Walks `dir`, remembering the first regular and bold file of the family.
/// Within a directory, the lexically first of several candidates wins, so
/// the answer does not depend on the filesystem's listing order.
fn walk(
    dir: &Path,
    depth: usize,
    search: &mut Search,
    regular: &mut Option<PathBuf>,
    bold: &mut Option<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut subdirs: Vec<PathBuf> = Vec::new();
    let (mut here_regular, mut here_bold): (Option<PathBuf>, Option<PathBuf>) = (None, None);
    for entry in entries {
        if search.budget == 0 {
            break;
        }
        search.budget -= 1;
        let Ok(entry) = entry else { continue };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // The listing says what an entry is without a `stat`; only a
        // symlink (a Nix profile's fonts are links into the store) is
        // followed to learn what it points at.
        let (is_dir, is_file) = if kind.is_symlink() {
            match fs::metadata(entry.path()) {
                Ok(meta) => (meta.is_dir(), meta.is_file()),
                Err(_) => continue,
            }
        } else {
            (kind.is_dir(), kind.is_file())
        };
        if is_dir {
            if depth < MAX_DEPTH {
                subdirs.push(entry.path());
            }
        } else if is_file {
            let slot = match style_of(&entry.file_name(), &search.family) {
                Some(Style::Regular) => &mut here_regular,
                Some(Style::Bold) => &mut here_bold,
                None => continue,
            };
            let path = entry.path();
            if slot.as_ref().is_none_or(|old| path < *old) {
                *slot = Some(path);
            }
        }
    }
    if regular.is_none() {
        *regular = here_regular;
    }
    if search.want_bold && bold.is_none() {
        *bold = here_bold;
    }
    if done(search, regular, bold) {
        return;
    }
    // Subdirectories in name order, for the same stability.
    subdirs.sort_unstable();
    for sub in subdirs {
        if search.budget == 0 || done(search, regular, bold) {
            return;
        }
        walk(&sub, depth + 1, search, regular, bold);
    }
}

/// What a static family calls each weight in its file names, by weight
/// (400, regular, is the file with none).
pub const WEIGHT_NAMES: &[(u16, &[&str])] = &[
    (100, &["Thin", "Hairline"]),
    (200, &["ExtraLight", "UltraLight"]),
    (300, &["Light"]),
    (500, &["Medium"]),
    (600, &["SemiBold", "DemiBold"]),
    (700, &["Bold"]),
    (800, &["ExtraBold", "UltraBold"]),
    (900, &["Black", "Heavy"]),
];

/// A stem and the variable font's axes after it, if it names them in
/// brackets: `Inter[opsz,wght]` is `Inter` and `[opsz,wght]`.
fn split_axes(stem: &str) -> (&str, &str) {
    match stem.rfind('[') {
        Some(at) if stem.ends_with(']') => stem.split_at(at),
        _ => (stem, ""),
    }
}

/// A regular face's file, by name: the family's base name (`Inter` of
/// `Inter-Regular.otf`, `InterVariable` of `InterVariable.ttf`), its axes
/// in brackets if any, and the extension. `None` for a name that is
/// already a weight's or an italic's (`Inter-Bold.otf`), or not UTF-8.
fn base_of(regular: &Path) -> Option<(&str, &str, &str)> {
    let (stem, axes) = split_axes(regular.file_stem()?.to_str()?);
    let ext = regular.extension()?.to_str()?;
    let base = ["-Regular", "_Regular", "Regular"]
        .iter()
        .find_map(|suffix| stem.strip_suffix(suffix))
        .unwrap_or(stem);
    let weighted = WEIGHT_NAMES
        .iter()
        .flat_map(|(_, names)| names.iter())
        .chain(&["Italic", "Oblique"])
        .any(|name| stem.ends_with(name));
    if base.is_empty() || weighted {
        return None;
    }
    Some((base.trim_end_matches(['-', '_']), axes, ext))
}

/// The static weights beside `regular`, by name, lightest first:
/// `Inter-Regular.otf` gives `Inter-Medium.otf` (500), `Inter-SemiBold.otf`
/// (600), `Inter-Bold.otf` (700) and so on, those that are there; and
/// `DejaVuSans.ttf` gives `DejaVuSans-Bold.ttf`. Empty if the name is not a
/// regular face's. One `stat` per name tried, at load only.
pub fn weight_siblings(regular: &Path) -> Vec<(u16, PathBuf)> {
    let Some((base, axes, ext)) = base_of(regular) else {
        return Vec::new();
    };
    WEIGHT_NAMES
        .iter()
        .filter_map(|(weight, names)| {
            names
                .iter()
                .map(|name| regular.with_file_name(format!("{base}-{name}{axes}.{ext}")))
                .find(|path| path.is_file())
                .map(|path| (*weight, path))
        })
        .collect()
}

/// The italic files beside `regular`, by name, lightest first:
/// `Inter-Regular.otf` gives `Inter-Italic.otf` (400) and
/// `Inter-MediumItalic.otf` (500) and so on; `InterVariable.ttf` gives
/// `InterVariable-Italic.ttf` and `Inter[opsz,wght].ttf` gives
/// `Inter-Italic[opsz,wght].ttf` (a variable italic, instanced by the
/// caller). Empty if the name is not a regular face's.
pub fn italic_siblings(regular: &Path) -> Vec<(u16, PathBuf)> {
    let Some((base, axes, ext)) = base_of(regular) else {
        return Vec::new();
    };
    let named = |name: &str| {
        let path = regular.with_file_name(format!("{base}-{name}{axes}.{ext}"));
        path.is_file().then_some(path)
    };
    let mut found: Vec<(u16, PathBuf)> = WEIGHT_NAMES
        .iter()
        .filter(|(weight, _)| *weight < 400)
        .filter_map(|(weight, names)| {
            let path = names
                .iter()
                .find_map(|name| named(&format!("{name}Italic")))?;
            Some((*weight, path))
        })
        .collect();
    found.extend(named("Italic").map(|path| (400, path)));
    found.extend(
        WEIGHT_NAMES
            .iter()
            .filter(|(weight, _)| *weight > 400)
            .filter_map(|(weight, names)| {
                let path = names
                    .iter()
                    .find_map(|name| named(&format!("{name}Italic")))?;
                Some((*weight, path))
            }),
    );
    found
}

#[cfg(test)]
mod tests;
