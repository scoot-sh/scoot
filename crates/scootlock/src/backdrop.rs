//! The backdrop: scootbg's pre-blurred picture of each output's
//! wallpaper, or the look's background color.
//!
//! scootbg keeps `$XDG_RUNTIME_DIR/scootbg-NAME.lockscreen/` (`NAME` from
//! `$WAYLAND_DISPLAY`, as for its control socket) with one blurred PNG per
//! output and an `index` of `OUTPUT<TAB>FILE` lines
//! (`crates/scootbg/src/lockscreen.rs`). This module reads that, and only
//! that: never a screenshot, never a window, so nothing of the session
//! can reach the lock screen. A picture of the *wallpaper* is the only
//! pixel source besides the look's colors.
//!
//! Everything read is hostile until checked:
//!
//! - the index is opened without following a symlink, must be a regular
//!   file, and is read up to [`MAX_INDEX_BYTES`]; at most
//!   [`MAX_INDEX_LINES`] lines are taken;
//! - a listed file must sit directly in the lockscreen directory (an
//!   absolute path whose parent *is* that directory, a plain `*.png` file
//!   name with no `..` and no leading dot), so a line cannot point the
//!   locker anywhere else;
//! - a picture is opened without following a symlink, must be a regular
//!   file of at most [`MAX_PICTURE_BYTES`], and its PNG header must give a
//!   size of at most [`MAX_SIDE`] on a side and [`MAX_PIXELS`] in all
//!   before a pixel is decoded.
//!
//! Any refusal leaves that output on the look's color: a missing picture
//! is never a reason not to lock.

use std::ffi::OsStr;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

pub use scootui::auth_screen::picture::{
    MAX_PICTURE_BYTES, MAX_PIXELS, MAX_SIDE, Picture, cover, decode, load_picture, open_regular,
};

#[cfg(test)]
mod tests;

/// The largest index read.
pub const MAX_INDEX_BYTES: u64 = 64 * 1024;
/// The most index lines taken (one per output).
pub const MAX_INDEX_LINES: usize = 64;
/// libwayland's default display when `WAYLAND_DISPLAY` is unset.
const DEFAULT_DISPLAY: &str = "wayland-0";

/// scootbg's lockscreen directory for this display: `runtime` joined with
/// `scootbg-NAME.lockscreen`, `NAME` the final component of
/// `wayland_display` with any byte outside `[A-Za-z0-9._-]` replaced by
/// `_` (scootbg's own rule, `crates/scootbg/src/paths.rs`). `None` when
/// the display names nothing.
pub fn lockscreen_dir(runtime: &Path, wayland_display: Option<&OsStr>) -> Option<PathBuf> {
    let display = wayland_display
        .filter(|d| !d.is_empty())
        .unwrap_or(OsStr::new(DEFAULT_DISPLAY));
    let last = display
        .as_bytes()
        .rsplit(|&b| b == b'/')
        .next()
        .unwrap_or(&[]);
    if last.is_empty() {
        return None;
    }
    let name: String = last
        .iter()
        .map(|&b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-') {
                char::from(b)
            } else {
                '_'
            }
        })
        .collect();
    Some(runtime.join(format!("scootbg-{name}.lockscreen")))
}

/// One usable index line: the output's name and its picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub output: String,
    pub file: PathBuf,
}

/// The index's usable lines, each checked against `dir` (see the module
/// docs); anything else is skipped.
pub fn parse_index(text: &str, dir: &Path) -> Vec<Entry> {
    text.lines()
        .take(MAX_INDEX_LINES)
        .filter_map(|line| {
            let (output, file) = line.split_once('\t')?;
            if output.is_empty() || output.chars().any(char::is_control) {
                return None;
            }
            let file = Path::new(file);
            inside(file, dir).then(|| Entry {
                output: output.to_owned(),
                file: file.to_path_buf(),
            })
        })
        .collect()
}

/// Whether `file` is a plain `*.png` directly inside `dir`.
fn inside(file: &Path, dir: &Path) -> bool {
    if !file.is_absolute() || file.parent() != Some(dir) {
        return false;
    }
    // `parent()` normalizes a trailing `.`/`..` away in ways that matter:
    // check the components ourselves.
    if file
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return false;
    }
    let Some(name) = file.file_name() else {
        return false;
    };
    // Byte for byte `dir/NAME`: no `/./`, no doubled slash, nothing that
    // only normalizes to the directory.
    if file.as_os_str() != dir.join(name).as_os_str() {
        return false;
    }
    let name = name.as_bytes();
    !name.starts_with(b".")
        && name.ends_with(b".png")
        && name.len() > 4
        && !name.iter().any(|&b| b == b'/' || b.is_ascii_control())
}

/// Read and check `dir/index`. Missing (scootbg not running) is an
/// empty list, not an error.
pub fn read_index(dir: &Path) -> Result<Vec<Entry>, String> {
    let path = dir.join("index");
    let file = match open_regular(&path, MAX_INDEX_BYTES) {
        Ok(file) => file,
        Err(_) if !path.exists() => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut text = String::new();
    file.take(MAX_INDEX_BYTES)
        .read_to_string(&mut text)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(parse_index(&text, dir))
}
