//! The user's avatar: their AccountsService picture, else scootui's
//! initials tile in their own color.
//!
//! AccountsService keeps each account's picture as
//! `/var/lib/AccountsService/icons/LOGIN` ([`ICONS_DIR`]): what GNOME
//! Settings, KDE's user manager and `accountsctl` set. scootlock reads that
//! file directly, once, after it has asked for the lock (so a slow or bad
//! file never delays it), and hands the decoded pixels to scootui's
//! [`AvatarPicture`], which crops, scales and masks them once per size.
//! No D-Bus: a file read needs no bus client in the locker.
//!
//! ## Threat model
//!
//! The directory is root's, written by `accounts-daemon`, but the bytes in
//! a user's file are whatever that user (or root) chose: a decoder input
//! shaped by the same user scootlock runs as. The worst such a file can do
//! is crash or stall this user's own locker, and a crashed locker leaves
//! the session locked (the compositor keeps it so). Even so the file is
//! hostile until checked:
//!
//! - the login becomes one path component, or nothing is read
//!   ([`icon_path`]: no `/`, no NUL, not empty, `.` or `..`);
//! - the file is opened without following a final symlink and without
//!   blocking (a FIFO or a device cannot stall the lock), must be a regular
//!   file of at most [`MAX_ICON_BYTES`], and is read up to that and no
//!   further;
//! - its PNG or JPEG header must give at most [`MAX_SIDE`] a side and
//!   [`MAX_PIXELS`] in all before a pixel is decoded, and every buffer is a
//!   fallible allocation. That pixel budget is what bounds the work: a
//!   JPEG whose header claims more than its scans hold still decodes
//!   (`zune-jpeg` fills the rest), so the cost of any file is at most one
//!   [`MAX_PIXELS`] decode (about 35 ms and 32 MiB peak, measured). A JPEG
//!   shorter than one bit per 8x8 block is refused outright, which only
//!   spares that decode for a tiny file; padding defeats it.
//!
//! The read and decode run once, after the lock is asked for and before
//! the first frame: a big picture delays the first frame (and the ready
//! line), never the lock request itself.
//!
//! Any refusal draws the initials tile; only a missing file is silent (no
//! picture set is the usual case). Neither stops or delays the lock.

use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags};
use rustix::io::Errno;
use scootui::entry::{Avatar, AvatarPicture};
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;

#[cfg(test)]
mod tests;

/// AccountsService's picture directory.
pub const ICONS_DIR: &str = "/var/lib/AccountsService/icons";
/// The largest picture file read (accounts-daemon itself refuses icons
/// over 1 MB; this leaves room for one written some other way).
pub const MAX_ICON_BYTES: u64 = 4 * 1024 * 1024;
/// The largest picture side decoded: [`AvatarPicture`]'s own bound.
pub const MAX_SIDE: u32 = 8192;
/// The most pixels decoded: 2048 x 2048, 16 MiB as BGRA while it is
/// cropped, then freed. [`AvatarPicture`] keeps at most 256 x 256, and the
/// pictures AccountsService tools write are far smaller (GNOME Settings
/// saves 512 x 512, and accounts-daemon refuses icon files over 1 MB), so
/// only a raw camera photo copied in by hand is refused (it draws the tile).
pub const MAX_PIXELS: u64 = 2048 * 2048;

/// Why there is no picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoPicture {
    /// No file (the user never set one): the usual case, and silent.
    Missing,
    /// A file that was refused, and why: said once on stderr.
    Refused(String),
}

/// A decoded picture: `width` x `height` premultiplied `b, g, r, a`
/// pixels, rows packed, as [`AvatarPicture::new`] takes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// `dir/LOGIN`, when `login` is one plain path component: not empty, not
/// `.` or `..`, no `/` and no NUL. `None` reads nothing.
pub fn icon_path(dir: &Path, login: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    if login.is_empty()
        || login == b"."
        || login == b".."
        || login.iter().any(|&b| b == b'/' || b == 0)
    {
        return None;
    }
    Some(dir.join(std::ffi::OsStr::from_bytes(login)))
}

/// Whether a `width` x `height` image is one this decodes.
pub fn fits(width: u32, height: u32) -> bool {
    width > 0
        && height > 0
        && width <= MAX_SIDE
        && height <= MAX_SIDE
        && u64::from(width) * u64::from(height) <= MAX_PIXELS
}

/// The avatar of `login` with full name `full_name`: its picture from
/// `dir` (AccountsService's [`ICONS_DIR`]) when one loads, else the
/// initials tile. A refused file is said once on stderr; a missing one is
/// not.
pub fn avatar(dir: &Path, login: &[u8], full_name: &str) -> Avatar {
    let shown = String::from_utf8_lossy(login);
    let avatar = Avatar::new(&shown, full_name);
    match load(dir, login) {
        Ok(picture) => avatar.with_picture(picture),
        Err(NoPicture::Missing) => avatar,
        Err(NoPicture::Refused(why)) => {
            scoot_rt::print::warn(format_args!(
                "scootlock: avatar: {why}; showing the initials"
            ));
            avatar
        }
    }
}

/// The picture of `login` in `dir` (checked as the module docs say).
pub fn load(dir: &Path, login: &[u8]) -> Result<AvatarPicture, NoPicture> {
    let path = icon_path(dir, login)
        .ok_or_else(|| NoPicture::Refused(String::from("the login is not a plain file name")))?;
    let refused = |why: String| NoPicture::Refused(format!("{}: {why}", path.display()));
    let bytes = read_icon(&path)?;
    let image = decode(&bytes).map_err(refused)?;
    drop(bytes);
    AvatarPicture::new(&image.pixels, image.width, image.height)
        .ok_or_else(|| refused(String::from("no memory for the picture")))
}

/// The bytes of the icon at `path`: opened without following a final
/// symlink or blocking, a regular file of at most [`MAX_ICON_BYTES`].
fn read_icon(path: &Path) -> Result<Vec<u8>, NoPicture> {
    let refused = |why: String| NoPicture::Refused(format!("{}: {why}", path.display()));
    let fd = match rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Err(NoPicture::Missing),
        Err(Errno::LOOP) => return Err(refused(String::from("a symlink, not followed"))),
        Err(error) => return Err(refused(error.to_string())),
    };
    let stat = rustix::fs::fstat(&fd).map_err(|e| refused(e.to_string()))?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(refused(String::from("not a regular file")));
    }
    let size = u64::try_from(stat.st_size).unwrap_or(u64::MAX);
    if size > MAX_ICON_BYTES {
        return Err(refused(format!(
            "{size} bytes, more than the {MAX_ICON_BYTES} allowed"
        )));
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size as usize)
        .map_err(|_| refused(format!("no memory for {size} bytes")))?;
    // Up to the cap whatever the size said: a file growing under the read
    // stops there.
    File::from(fd)
        .take(MAX_ICON_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|e| refused(e.to_string()))?;
    Ok(bytes)
}

/// Decode a PNG or a JPEG (sniffed from its first bytes, the file has no
/// extension), refusing a header past [`fits`] before decoding a pixel.
pub fn decode(bytes: &[u8]) -> Result<Image, String> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(bytes)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        jpeg(bytes)
    } else {
        Err(String::from("not a PNG or a JPEG"))
    }
}

fn too_large(width: impl std::fmt::Display, height: impl std::fmt::Display) -> String {
    format!("{width}x{height} is larger than a picture this reads")
}

/// A zeroed buffer of `len` bytes, or an error.
fn buffer(len: usize) -> Result<Vec<u8>, String> {
    scootbg_mem::zeroed_bytes(len).ok_or_else(|| format!("no memory for {len} bytes"))
}

fn png(bytes: &[u8]) -> Result<Image, String> {
    let limit = (MAX_PIXELS * 4) as usize;
    let mut decoder =
        png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: limit });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height) = {
        let info = reader.info();
        (info.width, info.height)
    };
    if !fits(width, height) {
        return Err(too_large(width, height));
    }
    let size = reader
        .output_buffer_size()
        .filter(|&size| size <= limit)
        .ok_or_else(|| too_large(width, height))?;
    let mut data = buffer(size)?;
    let frame = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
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
    to_bgra(&data, channels, width, height)
}

/// The fewest bytes a Huffman-coded JPEG of `width` x `height` can be: one
/// bit per 8x8 block (scootbg's `jpeg_min_len`). A cheap early refusal of
/// a tiny file claiming a large size, not a bound: a padded file passes,
/// and [`MAX_PIXELS`] bounds what it costs.
fn jpeg_min_len(width: u32, height: u32) -> u64 {
    let blocks = u64::from(width.div_ceil(8)) * u64::from(height.div_ceil(8));
    blocks.div_ceil(8)
}

fn jpeg(bytes: &[u8]) -> Result<Image, String> {
    let options = DecoderOptions::default()
        .set_max_width(MAX_SIDE as usize)
        .set_max_height(MAX_SIDE as usize)
        .set_strict_mode(true)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(Cursor::new(bytes), options);
    decoder.decode_headers().map_err(|e| e.to_string())?;
    let (width, height) = decoder
        .dimensions()
        .ok_or_else(|| String::from("no image size"))?;
    let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
        return Err(too_large(width, height));
    };
    if !fits(width, height) {
        return Err(too_large(width, height));
    }
    if (bytes.len() as u64) < jpeg_min_len(width, height) {
        return Err(format!(
            "it claims {width}x{height} pixels, more than {} bytes of JPEG can hold",
            bytes.len()
        ));
    }
    if decoder.output_colorspace() != Some(ColorSpace::RGB) {
        return Err(String::from("an unexpected color space"));
    }
    let len = width as usize * height as usize * 3;
    if decoder.output_buffer_size() != Some(len) {
        return Err(String::from("an unexpected pixel format"));
    }
    let mut rgb = buffer(len)?;
    decoder.decode_into(&mut rgb).map_err(|e| e.to_string())?;
    to_bgra(&rgb, 3, width, height)
}

/// `data` (`channels` 8-bit samples a pixel: gray, gray and alpha, RGB or
/// RGBA, straight alpha) as premultiplied `b, g, r, a`.
fn to_bgra(data: &[u8], channels: usize, width: u32, height: u32) -> Result<Image, String> {
    let count = width as usize * height as usize;
    let data = data
        .get(..count * channels)
        .ok_or_else(|| String::from("too little image data"))?;
    let mut pixels = buffer(count * 4)?;
    for (px, out) in data
        .chunks_exact(channels)
        .zip(pixels.as_chunks_mut::<4>().0)
    {
        let (r, g, b, a) = match *px {
            [v] => (v, v, v, 255),
            [v, a] => (v, v, v, a),
            [r, g, b] => (r, g, b, 255),
            [r, g, b, a] => (r, g, b, a),
            _ => (0, 0, 0, 0),
        };
        let pre = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
        out.copy_from_slice(&[pre(b), pre(g), pre(r), a]);
    }
    Ok(Image {
        width,
        height,
        pixels,
    })
}
