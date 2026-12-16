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
use std::io::Read;
use std::path::{Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags};
use rustix::io::Errno;
pub use scootui::auth_screen::image::{self, Image, Limits};
use scootui::entry::{Avatar, AvatarPicture};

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

/// What a picture may be before a pixel of it is decoded.
pub const LIMITS: Limits = Limits {
    side: MAX_SIDE,
    pixels: MAX_PIXELS,
};

/// Whether a `width` x `height` image is one this decodes.
pub fn fits(width: u32, height: u32) -> bool {
    LIMITS.fits(width, height)
}

/// Decode a PNG or a JPEG within [`LIMITS`].
pub fn decode(bytes: &[u8]) -> Result<Image, String> {
    image::decode(bytes, LIMITS)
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
