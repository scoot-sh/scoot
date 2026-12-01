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
use std::fs::File;
use std::io::{BufReader, Read};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags};

#[cfg(test)]
mod tests;

/// The largest index read.
pub const MAX_INDEX_BYTES: u64 = 64 * 1024;
/// The most index lines taken (one per output).
pub const MAX_INDEX_LINES: usize = 64;
/// The largest picture file opened.
pub const MAX_PICTURE_BYTES: u64 = 64 * 1024 * 1024;
/// The largest picture side decoded (an 8K output).
pub const MAX_SIDE: u32 = 8192;
/// The most pixels decoded (8K by 5K, about 40 megapixels).
pub const MAX_PIXELS: u64 = 8192 * 5120;
/// The most bytes the PNG decoder may use for its output.
const MAX_DECODE: usize = 4 * MAX_PIXELS as usize;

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

/// Open `path` read-only without following a final symlink, refusing
/// anything but a regular file of at most `cap` bytes.
fn open_regular(path: &Path, cap: u64) -> Result<File, String> {
    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let stat = rustix::fs::fstat(&fd).map_err(|e| format!("{}: {e}", path.display()))?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(format!("{}: not a regular file", path.display()));
    }
    let size = u64::try_from(stat.st_size).unwrap_or(u64::MAX);
    if size > cap {
        return Err(format!(
            "{}: {size} bytes, more than the {cap} allowed",
            path.display()
        ));
    }
    Ok(File::from(fd))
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

/// A decoded picture, `XRGB8888` pixels row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

/// Decode the picture at `path` (checked as the module docs say).
pub fn load_picture(path: &Path) -> Result<Picture, String> {
    let file = open_regular(path, MAX_PICTURE_BYTES)?;
    decode(BufReader::new(file)).map_err(|e| format!("{}: {e}", path.display()))
}

/// Decode a PNG stream into a [`Picture`], refusing oversized headers
/// before decoding a pixel.
pub fn decode<R: std::io::BufRead + std::io::Seek>(reader: R) -> Result<Picture, String> {
    let mut decoder = png::Decoder::new_with_limits(reader, png::Limits { bytes: MAX_DECODE });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height) = {
        let info = reader.info();
        (info.width, info.height)
    };
    if width == 0
        || height == 0
        || width > MAX_SIDE
        || height > MAX_SIDE
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return Err(format!("{width}x{height} is not a picture size this reads"));
    }
    let size = reader
        .output_buffer_size()
        .filter(|&size| size <= MAX_DECODE)
        .ok_or_else(|| String::from("the decoded picture would be too large"))?;
    let mut buffer = scootbg_mem::zeroed_bytes(size)
        .ok_or_else(|| format!("no memory for {size} bytes of picture"))?;
    let frame = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    let channels = match frame.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err(String::from("an unexpanded palette")),
    };
    if frame.bit_depth != png::BitDepth::Eight || frame.width != width || frame.height != height {
        return Err(String::from("an unexpected pixel format"));
    }
    let count = width as usize * height as usize;
    let data = buffer
        .get(..count * channels)
        .ok_or("too little image data")?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(count)
        .map_err(|_| format!("no memory for {count} pixels"))?;
    pixels.extend(data.chunks_exact(channels).map(|px| {
        let (r, g, b) = match *px {
            [v] | [v, _] => (v, v, v),
            [r, g, b] | [r, g, b, _] => (r, g, b),
            _ => (0, 0, 0),
        };
        // Alpha is dropped: the lock screen is opaque, and scootbg's
        // pictures are too.
        0xff00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
    }));
    Ok(Picture {
        width,
        height,
        pixels,
    })
}

/// Scale `picture` to cover a `width` x `height` `XRGB8888` buffer
/// (`out`, little-endian rows), centered and cropped, with bilinear
/// filtering (the picture is already blurred: nothing sharper is needed).
/// Does nothing when `out` is too short.
pub fn cover(picture: &Picture, width: u32, height: u32, out: &mut [u8]) {
    let (pw, ph) = (picture.width, picture.height);
    let needed = width as usize * height as usize * 4;
    if pw == 0 || ph == 0 || width == 0 || height == 0 || out.len() < needed {
        return;
    }
    if picture.pixels.len() < pw as usize * ph as usize {
        return;
    }
    // Source pixels per destination pixel, in 16.16 fixed point: the
    // smaller ratio, so the picture covers both axes.
    let sx = (u64::from(pw) << 16) / u64::from(width);
    let sy = (u64::from(ph) << 16) / u64::from(height);
    let step = sx.min(sy).max(1);
    // Center the crop.
    let used_w = (step * u64::from(width)) >> 16;
    let used_h = (step * u64::from(height)) >> 16;
    let off_x = (u64::from(pw).saturating_sub(used_w) << 16) / 2;
    let off_y = (u64::from(ph).saturating_sub(used_h) << 16) / 2;
    let max_x = u64::from(pw - 1);
    let max_y = u64::from(ph - 1);
    let at = |x: u64, y: u64| picture.pixels[(y * u64::from(pw) + x) as usize];
    for (row_index, row) in out
        .chunks_exact_mut(width as usize * 4)
        .take(height as usize)
        .enumerate()
    {
        // The source position of this row's pixel centers, minus half a
        // source pixel (bilinear sampling between neighbors).
        let fy = (off_y + step * row_index as u64 + step / 2).saturating_sub(1 << 15);
        let y0 = (fy >> 16).min(max_y);
        let y1 = (y0 + 1).min(max_y);
        let wy = (fy & 0xffff) >> 8;
        for (col, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let fx = (off_x + step * col as u64 + step / 2).saturating_sub(1 << 15);
            let x0 = (fx >> 16).min(max_x);
            let x1 = (x0 + 1).min(max_x);
            let wx = (fx & 0xffff) >> 8;
            let top = lerp(at(x0, y0), at(x1, y0), wx);
            let bottom = lerp(at(x0, y1), at(x1, y1), wx);
            *px = lerp(top, bottom, wy).to_le_bytes();
        }
    }
}

/// Mix two `XRGB8888` pixels, `t` out of 256 toward `b`.
fn lerp(a: u32, b: u32, t: u64) -> u32 {
    let t = t as u32;
    let mix = |shift: u32| {
        let ca = (a >> shift) & 0xff;
        let cb = (b >> shift) & 0xff;
        ((ca * (256 - t) + cb * t) >> 8) << shift
    };
    0xff00_0000 | mix(16) | mix(8) | mix(0)
}
