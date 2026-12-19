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
//! `index.theme` is read up to 256 KiB and 1024 directories.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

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
/// The largest `index.theme` read, and the most directories taken from it:
/// the real `hicolor` is 55 KB and lists 649.
const MAX_INDEX_FILE: u64 = 256 * 1024;
const MAX_THEME_DIRS: usize = 1024;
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

/// The XDG data directories, in order: `$XDG_DATA_HOME` (default
/// `~/.local/share`), then each of `$XDG_DATA_DIRS` (default
/// `/usr/local/share` and `/usr/share`). Relative entries are skipped.
pub fn data_dirs() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    found.extend(data_home);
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
    found.extend(dirs);
    found
}

/// The search bases for theme directories: `$HOME/.icons` (legacy,
/// themes directly under it), then `icons` under each of [`data_dirs`].
pub fn theme_bases() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && home.is_absolute()
    {
        bases.push(home.join(".icons"));
    }
    bases.extend(data_dirs().into_iter().map(|dir| dir.join("icons")));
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

/// The largest desktop file read for its `Icon=` (as the launcher's).
const MAX_ENTRY_FILE: u64 = 64 * 1024;

/// The `Icon=` of the desktop entry `id` names (a notification's
/// `desktop-entry` hint).
///
/// `<data dir>/applications/<id>.desktop`, the first data dir that has the
/// file winning, so a user's entry shadows the system's. A hint that
/// carries the `.desktop` suffix is also tried as the file name. `None`
/// when there is no such file, it has no `Icon=`, or `id` is no plain
/// name (never a path). Ids that come from a subdirectory of
/// `applications/` are not resolved.
pub fn entry_icon(id: &str, data_dirs: &[PathBuf]) -> Option<String> {
    if !is_valid_name(id) {
        return None;
    }
    let suffixed = format!("{id}.desktop");
    let files = [suffixed.as_str(), id];
    let files = &files[..if id.ends_with(".desktop") { 2 } else { 1 }];
    for file in files {
        for dir in data_dirs {
            let path = dir.join("applications").join(file);
            // A symlink counts: what it points at is the entry.
            if path.symlink_metadata().is_err() {
                continue;
            }
            let bytes = read_capped(&path, MAX_ENTRY_FILE)?;
            let parsed = scoot_xdg::desktop_entry::parse(&bytes).ok()?;
            let icon = parsed.groups.first()?.get("Icon")?;
            return (!icon.is_empty()).then(|| icon.to_owned());
        }
    }
    None
}

/// One theme of the chain: what its `index.theme` says, and the bases
/// that hold a directory of its name. The first `index.theme` found
/// describes the theme in all of them (Icon Theme §2): an installer that
/// drops icons under `~/.local/share/icons/hicolor` writes none.
struct Installed {
    name: String,
    theme: Theme,
    roots: Vec<Root>,
}

/// A base's directory for one theme, and which of the theme's directories
/// hold anything there (indices into [`Theme::dirs`]): `hicolor` lists
/// hundreds and an install fills a handful, so the rest are never probed.
struct Root {
    path: PathBuf,
    filled: Vec<usize>,
}

fn filled(root: &Path, dirs: &[(String, DirRule)]) -> Vec<usize> {
    (0..dirs.len())
        .filter(|&at| has_entries(&root.join(&dirs[at].0)))
        .collect()
}

/// Whether `dir` holds anything. `getdents` into a stack buffer: libc's
/// `opendir` allocates a block per directory, which over hundreds of them
/// is most of the read.
fn has_entries(dir: &Path) -> bool {
    use rustix::fs::{Mode, OFlags, RawDir};
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let Ok(fd) = rustix::fs::open(dir, flags, Mode::empty()) else {
        return false;
    };
    let mut buffer = [std::mem::MaybeUninit::uninit(); 1024];
    let mut entries = RawDir::new(fd, &mut buffer);
    while let Some(Ok(entry)) = entries.next() {
        if !matches!(entry.file_name().to_bytes(), b"." | b"..") {
            return true;
        }
    }
    false
}

/// Reads `name` from `bases`. A missing or unreadable `index.theme` is an
/// empty theme (no dirs, no parents): the lookup falls through to the
/// next theme, never an error.
fn read_theme(name: String, bases: &[PathBuf]) -> Installed {
    let paths: Vec<PathBuf> = bases
        .iter()
        .map(|base| base.join(&name))
        .filter(|root| root.is_dir())
        .collect();
    let theme = paths
        .iter()
        .find_map(|root| read_capped(&root.join("index.theme"), MAX_INDEX_FILE))
        .map(|bytes| parse_index_theme(&String::from_utf8_lossy(&bytes)))
        .unwrap_or_default();
    let roots = paths
        .into_iter()
        .map(|path| Root {
            filled: filled(&path, &theme.dirs),
            path,
        })
        .collect();
    Installed { name, theme, roots }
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
    for dir in dirs.into_iter().take(MAX_THEME_DIRS) {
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
/// order, then `hicolor`, each read once. Loops cut by the visited set; at
/// most 16 themes deep.
fn chain(configured: &str, bases: &[PathBuf]) -> Vec<Installed> {
    let mut order: Vec<Installed> = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![configured.to_string()];
    while let Some(name) = stack.pop() {
        if order.len() >= 16 || !seen.insert(name.clone()) {
            continue;
        }
        let installed = read_theme(name, bases);
        // Parents resolve after the child: push inherits reversed so
        // the first parent pops first.
        stack.extend(installed.theme.inherits.iter().rev().cloned());
        order.push(installed);
    }
    if !order.iter().any(|installed| installed.name == HICOLOR) {
        order.push(read_theme(HICOLOR.to_string(), bases));
    }
    order
}

/// How old a read of the installed themes may be before a miss reads them
/// again, so an icon installed while a daemon runs is found.
pub const FRESH: Duration = Duration::from_secs(60);

/// One read of the installed themes: the chain under a configured theme
/// and the bases it was read from. Reading costs a probe of every
/// directory the themes list (the real `hicolor` has 649: 3 ms on tmpfs,
/// 175 to 350 ms on virtiofs); a search of what was read costs only the
/// filled ones. Owned, so a thread can read one and hand it over.
pub struct Themes {
    configured: String,
    bases: Vec<PathBuf>,
    chain: Vec<Installed>,
}

impl Themes {
    /// Reads the chain under `configured` from `bases`: the slow part of a
    /// lookup, to run where waiting is free.
    pub fn read(configured: &str, bases: &[PathBuf]) -> Self {
        Self {
            configured: configured.to_owned(),
            bases: bases.to_vec(),
            chain: chain(configured, bases),
        }
    }

    /// The theme this was read for.
    pub fn configured(&self) -> &str {
        &self.configured
    }

    fn matches(&self, configured: &str, bases: &[PathBuf]) -> bool {
        self.configured == configured && self.bases == bases
    }

    /// Finds the icon file for the theme name `name` at `side` device
    /// pixels: [`Lookup::find`] over this read, without ever reading
    /// again. `None` for a name that is no plain name (an absolute path is
    /// [`direct`]'s).
    pub fn search(&self, name: &str, side: u32, formats: Formats) -> Option<PathBuf> {
        if !is_valid_name(name) {
            return None;
        }
        let side = side.clamp(1, MAX_LOOKUP_SIDE);
        search(&self.chain, name, side, &self.bases, formats)
    }
}

impl std::fmt::Debug for Themes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Themes")
            .field("theme", &self.configured)
            .finish()
    }
}

/// An absolute icon path, used as it is when it is a usable file of
/// `formats`: no theme is read.
pub fn direct(path: &str, formats: Formats) -> Option<PathBuf> {
    if !is_valid_path(path) {
        return None;
    }
    let path = PathBuf::from(path);
    is_usable_file(&path, formats).then_some(path)
}

/// The icon lookup, holding the last read of the installed themes.
#[derive(Default)]
pub struct Lookup {
    read: Option<Read>,
}

struct Read {
    at: Instant,
    themes: Themes,
}

impl std::fmt::Debug for Lookup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let theme = self.read.as_ref().map(|read| read.themes.configured());
        f.debug_struct("Lookup").field("theme", &theme).finish()
    }
}

impl Lookup {
    /// Finds the icon file for `name` at `side` device pixels under the
    /// theme `configured`: the theme chain's size-matching directories
    /// first (PNG before SVG), then any size in the chain (closest wins),
    /// then the base directories and `/usr/share/pixmaps`. An absolute
    /// path is used directly. `None` when nothing usable is installed.
    pub fn find(
        &mut self,
        configured: &str,
        name: &str,
        side: u32,
        bases: &[PathBuf],
        formats: Formats,
    ) -> Option<PathBuf> {
        self.find_at(Instant::now(), configured, name, side, bases, formats)
    }

    fn find_at(
        &mut self,
        now: Instant,
        configured: &str,
        name: &str,
        side: u32,
        bases: &[PathBuf],
        formats: Formats,
    ) -> Option<PathBuf> {
        if name.contains('/') {
            return direct(name, formats);
        }
        if !is_valid_name(name) {
            return None;
        }
        if let Some(read) = &self.read
            && read.themes.matches(configured, bases)
        {
            let found = read.themes.search(name, side, formats);
            // Only a miss pays for a stale read: what was found is there.
            if found.is_some() || now.saturating_duration_since(read.at) < FRESH {
                return found;
            }
        }
        let read = self.read.insert(Read {
            at: now,
            themes: Themes::read(configured, bases),
        });
        read.themes.search(name, side, formats)
    }
}

/// One search with nothing kept: [`Lookup::find`].
pub fn find_file(
    configured: &str,
    name: &str,
    side: u32,
    bases: &[PathBuf],
    formats: Formats,
) -> Option<PathBuf> {
    Lookup::default().find(configured, name, side, bases, formats)
}

/// The search of one read chain: see [`Lookup::find`].
fn search(
    themes: &[Installed],
    name: &str,
    side: u32,
    bases: &[PathBuf],
    formats: Formats,
) -> Option<PathBuf> {
    // Pass one: a size-matching file, PNG before SVG.
    for extension in formats.extensions() {
        for installed in themes {
            for root in &installed.roots {
                for (dir, rule) in root.filled.iter().map(|&at| &installed.theme.dirs[at]) {
                    if !dir_matches(rule, side) {
                        continue;
                    }
                    let candidate = root.path.join(dir).join(format!("{name}.{extension}"));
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
        for installed in themes {
            for root in &installed.roots {
                for (dir, rule) in root.filled.iter().map(|&at| &installed.theme.dirs[at]) {
                    let candidate = root.path.join(dir).join(format!("{name}.{extension}"));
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
