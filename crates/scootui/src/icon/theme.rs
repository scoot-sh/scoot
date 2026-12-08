//! The freedesktop icon-theme lookup: where the file for an icon name is.
//!
//! A name resolves through the configured theme, its `Inherits` chain,
//! `hicolor`, then the base directories and `/usr/share/pixmaps`. An
//! absolute path is used directly. Shared by the launcher (PNG, else SVG)
//! and scootnotify (PNG only); each decodes what it finds itself. The
//! tray's lookup stays in scootbar: it contains every open under the
//! item's own `IconThemePath`, which these two never see.
//!
//! ## Bounds (a hostile name, theme or file never panics or stalls)
//!
//! A name is at most [`MAX_NAME_LEN`] bytes with no `/`, no NUL and no
//! leading dot (no traversal, no absolute path smuggled as a name). An
//! absolute path has no `..` component. Every file is opened
//! `O_NONBLOCK` and must be a regular file within its format's size cap;
//! `index.theme` is read up to 64 KiB.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

#[cfg(test)]
mod tests;

/// The longest icon name taken, in bytes.
pub const MAX_NAME_LEN: usize = 128;
/// PNG files past this are refused (as [`super::image`]'s).
pub const MAX_PNG_FILE: u64 = super::image::MAX_FILE;
/// SVG files past this are refused before parsing: icons are text-small.
pub const MAX_SVG_FILE: u64 = 512 * 1024;
/// The longest side looked up, in device pixels.
pub const MAX_LOOKUP_SIDE: u32 = 256;
/// The fallback theme when the chain names nothing usable.
pub const HICOLOR: &str = "hicolor";

/// What the caller can decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formats {
    Png,
    /// PNG first, then SVG.
    PngAndSvg,
}

impl Formats {
    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Png => &["png"],
            Self::PngAndSvg => &["png", "svg"],
        }
    }
}

/// Whether `name` is a usable theme name: 1 to 128 bytes, no `/`, no
/// NUL, not starting with a dot.
pub fn is_valid_name(name: &str) -> bool {
    if name.is_empty() || name.len() > MAX_NAME_LEN || name.starts_with('.') {
        return false;
    }
    !name
        .bytes()
        .any(|byte| byte == b'/' || byte == b'\\' || byte == 0)
}

/// Whether `path` is a usable absolute icon path: absolute, at most
/// 4096 bytes, no NUL, no `..`.
pub fn is_valid_path(path: &str) -> bool {
    if path.is_empty() || path.len() > 4096 || !path.starts_with('/') {
        return false;
    }
    if path.bytes().any(|byte| byte == 0) {
        return false;
    }
    Path::new(path)
        .components()
        .all(|c| !matches!(c, Component::ParentDir))
}

/// The search bases for theme directories: `$HOME/.icons` (legacy,
/// themes directly under it), `$XDG_DATA_HOME/icons`, each of
/// `$XDG_DATA_DIRS/icons`, in order.
pub fn theme_bases() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && home.is_absolute()
    {
        bases.push(home.join(".icons"));
    }
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    if let Some(home) = data_home {
        bases.push(home.join("icons"));
    }
    let dirs = std::env::var_os("XDG_DATA_DIRS")
        .map(|raw| {
            std::env::split_paths(&raw)
                .filter(|dir| dir.is_absolute())
                .collect::<Vec<_>>()
        })
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| {
            vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ]
        });
    for dir in dirs {
        bases.push(dir.join("icons"));
    }
    bases
}

/// One theme directory's size rule (Icon Theme §4).
#[derive(Debug, Clone, Copy)]
struct DirRule {
    kind: DirKind,
    size: u32,
    min: u32,
    max: u32,
    threshold: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DirKind {
    Fixed,
    Scalable,
    Threshold,
}

/// One parsed theme: its directories in file order with their rules,
/// and its `Inherits` chain in order.
#[derive(Debug, Clone, Default)]
struct Theme {
    dirs: Vec<(String, DirRule)>,
    inherits: Vec<String>,
}

/// Reads `<base>/<theme>/index.theme` if present: the `Directories`
/// list and each directory's type/size bounds, plus `Inherits`. Any
/// parse failure is an empty theme (no dirs, no parents): the lookup
/// falls through to the next theme, never an error.
fn read_theme(base: &Path, theme: &str) -> Theme {
    let path = base.join(theme).join("index.theme");
    let bytes = read_capped(&path, 64 * 1024);
    let Some(bytes) = bytes else {
        return Theme::default();
    };
    let text = String::from_utf8_lossy(&bytes);
    parse_index_theme(&text)
}

/// Reads at most `cap` bytes of a regular file, following symlinks
/// (a loop is the kernel's `ELOOP`): `None` on any refusal.
pub fn read_capped(path: &Path, cap: u64) -> Option<Vec<u8>> {
    use rustix::fs::{Mode, OFlags};
    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()?;
    let file = std::fs::File::from(fd);
    if !file.metadata().map(|meta| meta.is_file()).unwrap_or(false) {
        return None;
    }
    use std::io::Read as _;
    let mut bytes = Vec::new();
    file.take(cap + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= cap).then_some(bytes)
}

/// Parses an `index.theme` body: the `[Icon Theme]` section's
/// `Directories` and `Inherits`, and each directory's `Type`, `Size`,
/// `MinSize`, `MaxSize`, `Threshold` and `Scale`. Unknown keys are
/// ignored; malformed numbers fall back to the spec's defaults.
fn parse_index_theme(text: &str) -> Theme {
    let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut current = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            current = line[1..line.len() - 1].to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        sections
            .entry(current.clone())
            .or_default()
            .insert(key.trim().to_string(), value.trim().to_string());
    }
    let icon_theme = sections.get("Icon Theme");
    let dirs: Vec<String> = icon_theme
        .and_then(|table| table.get("Directories"))
        .map(|list| {
            list.split(',')
                .map(|dir| dir.trim().to_string())
                .filter(|dir| !dir.is_empty() && dir.len() <= 256 && !dir.contains(".."))
                .collect()
        })
        .unwrap_or_default();
    let inherits: Vec<String> = icon_theme
        .and_then(|table| table.get("Inherits"))
        .map(|list| {
            list.split(',')
                .map(|name| name.trim().to_string())
                .filter(|name| is_valid_name(name))
                .collect()
        })
        .unwrap_or_default();
    let mut out = Theme {
        dirs: Vec::new(),
        inherits,
    };
    for dir in dirs.into_iter().take(256) {
        let table = sections.get(&dir);
        let kind = match table
            .and_then(|table| table.get("Type"))
            .map(String::as_str)
        {
            Some("Scalable") => DirKind::Scalable,
            Some("Threshold") => DirKind::Threshold,
            _ => DirKind::Fixed,
        };
        let number = |key: &str, default: u32| {
            table
                .and_then(|table| table.get(key))
                .and_then(|raw| raw.parse::<i64>().ok())
                .filter(|value| (1..=1024).contains(value))
                .map(|value| value as u32)
                .unwrap_or(default)
        };
        let size = number("Size", 48);
        let rule = match kind {
            DirKind::Fixed => DirRule {
                kind,
                size,
                min: size,
                max: size,
                threshold: 2,
            },
            DirKind::Scalable => DirRule {
                kind,
                size,
                min: number("MinSize", 1),
                max: number("MaxSize", 512),
                threshold: 2,
            },
            DirKind::Threshold => DirRule {
                kind,
                size,
                min: size.saturating_sub(number("Threshold", 2)),
                max: size.saturating_add(number("Threshold", 2)),
                threshold: number("Threshold", 2),
            },
        };
        out.dirs.push((dir, rule));
    }
    out
}

/// Whether a directory of `rule` holds the requested device side:
/// Fixed matches within threshold 2 (the spec's desktop practice),
/// Scalable within its min/max, Threshold within its threshold.
fn dir_matches(rule: &DirRule, side: u32) -> bool {
    match rule.kind {
        DirKind::Fixed => side.abs_diff(rule.size) <= 2,
        DirKind::Scalable => (rule.min..=rule.max).contains(&side),
        DirKind::Threshold => side.abs_diff(rule.size) <= rule.threshold,
    }
}

/// The theme chain: the configured theme, its `Inherits` closure in
/// order, then `hicolor`. Loops cut by the visited set; at most 16
/// themes deep.
fn chain(configured: &str, bases: &[PathBuf]) -> Vec<String> {
    let mut order = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![configured.to_string()];
    while let Some(name) = stack.pop() {
        if order.len() >= 16 || !seen.insert(name.clone()) {
            continue;
        }
        // Parents resolve after the child: push inherits reversed so
        // the first parent pops first.
        let mut parents = Vec::new();
        for base in bases {
            let theme = read_theme(base, &name);
            if !theme.inherits.is_empty() {
                parents = theme.inherits.clone();
                break;
            }
        }
        order.push(name);
        for parent in parents.into_iter().rev() {
            stack.push(parent);
        }
    }
    if !order.iter().any(|name| name == HICOLOR) {
        order.push(HICOLOR.to_string());
    }
    order
}

/// Finds the icon file for `name` at `side` device pixels: the theme
/// chain's size-matching directories first (PNG before SVG), then any
/// size in the chain (closest wins), then the base directories and
/// `/usr/share/pixmaps`. An absolute path is used directly.
/// `None` when nothing usable is installed.
pub fn find_file(
    configured: &str,
    name: &str,
    side: u32,
    bases: &[PathBuf],
    formats: Formats,
) -> Option<PathBuf> {
    if name.contains('/') {
        if !is_valid_path(name) {
            return None;
        }
        let path = PathBuf::from(name);
        return is_usable_file(&path, formats).then_some(path);
    }
    if !is_valid_name(name) {
        return None;
    }
    let side = side.clamp(1, MAX_LOOKUP_SIDE);
    let themes = chain(configured, bases);
    // Pass one: a size-matching file, PNG before SVG.
    for extension in formats.extensions() {
        for theme in &themes {
            for base in bases {
                let parsed = read_theme(base, theme);
                for (dir, rule) in &parsed.dirs {
                    if !dir_matches(rule, side) {
                        continue;
                    }
                    let candidate = base
                        .join(theme)
                        .join(dir)
                        .join(format!("{name}.{extension}"));
                    if is_usable_file(&candidate, formats) {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    // Pass two: any size in the chain, closest fixed wins (ties prefer
    // the larger, which downscales sharper than the smaller stretches).
    let mut best: Option<(u32, u32, PathBuf)> = None;
    for extension in formats.extensions() {
        for theme in &themes {
            for base in bases {
                let parsed = read_theme(base, theme);
                for (dir, rule) in &parsed.dirs {
                    let candidate = base
                        .join(theme)
                        .join(dir)
                        .join(format!("{name}.{extension}"));
                    if !is_usable_file(&candidate, formats) {
                        continue;
                    }
                    let nominal = match rule.kind {
                        DirKind::Fixed | DirKind::Threshold => rule.size,
                        DirKind::Scalable => side.clamp(rule.min, rule.max),
                    };
                    let distance = nominal.abs_diff(side);
                    let larger = u32::MAX - nominal;
                    let key = (distance, larger);
                    if best
                        .as_ref()
                        .map(|(dist, larg, _)| (*dist, *larg))
                        .is_none_or(|(dist, larg)| key < (dist, larg))
                    {
                        best = Some((distance, larger, candidate));
                    }
                }
            }
        }
        if let Some((_, _, path)) = best.take() {
            return Some(path);
        }
    }
    // Pass three: the base directories themselves and pixmaps.
    for extension in formats.extensions() {
        for base in bases {
            let candidate = base.join(format!("{name}.{extension}"));
            if is_usable_file(&candidate, formats) {
                return Some(candidate);
            }
        }
        // `/usr/share/pixmaps` holds loose files with no theme: PNG
        // only, like the rest of the lookup (there is no XPM decoder,
        // so no `.xpm` candidate is ever searched).
        let candidate = PathBuf::from(format!("/usr/share/pixmaps/{name}.{extension}"));
        if is_usable_file(&candidate, formats) {
            return Some(candidate);
        }
    }
    None
}

/// Whether `path` names a readable regular file of one of `formats`
/// within the size caps (extension check only; decode validates the
/// bytes).
fn is_usable_file(path: &Path, formats: Formats) -> bool {
    let cap = match path.extension().and_then(|extension| extension.to_str()) {
        Some("png") => MAX_PNG_FILE,
        Some("svg") if formats == Formats::PngAndSvg => MAX_SVG_FILE,
        _ => return false,
    };
    use rustix::fs::{Mode, OFlags};
    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    );
    let Ok(fd) = fd else { return false };
    let file = std::fs::File::from(fd);
    file.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() > 0 && meta.len() <= cap)
}
