//! The frosted backdrop: a small copy of what each output shows, which the
//! shell apps (scootnotify's cards and center, scootlaunch's panel,
//! scootbar's popups) blur and paint under their translucent fill.
//!
//! **What and why.** A compositor would blur live content behind a
//! surface every frame; on the CPU tier that is far too slow, and the
//! design rule is to blur once per wallpaper change, never per frame
//! (`https://linear.app/yackey-labs/issue/YAC-410`). So the backdrop is the
//! *wallpaper*: the buffer an output was rendered at (after fit, crop and
//! the wallpaper's look), area-averaged down to at most [`LONG_SIDE`]
//! pixels on its longer side (¼ resolution at 1080p, ⅛ at 4K). A surface
//! floating over windows shows the frosted wallpaper, not the windows.
//!
//! **Not blurred here.** Each app blurs the small image itself, once per
//! change, at its own blur radius (`scootui::backdrop`): the radius is a
//! per-look, per-app setting a user can override, and blurring a few
//! hundred kilobytes costs about a millisecond, so one shared unblurred
//! product serves every radius without scootbg learning any app's config.
//! The averaging is the expensive half (it reads the whole buffer); it
//! runs here, once, on the decode worker beside the lock picture
//! (`crate::lockblur`).
//!
//! **The file** (`output-N.bgra` in `$XDG_RUNTIME_DIR/scootbg-NAME.backdrop/`,
//! kept and indexed by [`crate::lockscreen::PictureDir`] with the lock
//! directory's atomic-replace contract) is a [`HEADER`]-byte header, every
//! field a little-endian `u32`:
//!
//! | Bytes | Field |
//! |---|---|
//! | 0..4 | magic `SCBD` |
//! | 4..8 | format version, [`VERSION`] |
//! | 8..12, 12..16 | the output's logical width and height: what the picture covers |
//! | 16..20, 20..24 | the picture's width and height, in pixels |
//!
//! then `width × height` pixels, `B, G, R, 255` (premultiplied BGRA,
//! opaque), rows packed. A solid-color wallpaper is a 1×1 picture of that
//! color. The reader (`scootui::backdrop`) refuses anything else whole.

use crate::color::Color;
use crate::lockblur::{BlurError, average, small_dims_within};

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;

/// The longer side of the picture, at most: 480 keeps a 1080p output at a
/// quarter of its size (480×270, 506 KiB) and a 4K one at an eighth (the
/// same 480×270). Every app reads the picture into its heap, so it is
/// kept small; a blur of tens of logical pixels erases the detail a larger
/// one would hold.
pub const LONG_SIDE: u32 = 480;

/// The file's first four bytes.
pub const MAGIC: [u8; 4] = *b"SCBD";
/// The format version. A reader refuses any other.
pub const VERSION: u32 = 1;
/// The header's length in bytes.
pub const HEADER: usize = 24;

/// A small picture: its size and its `B, G, R, 255` pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Small {
    pub dims: (u32, u32),
    pub pixels: Box<[u8]>,
}

/// The picture of `xrgb`, an `XRGB8888` buffer (little endian: B, G, R,
/// unused) of `width` by `height` pixels with `stride` bytes per row.
pub fn small(xrgb: &[u8], width: u32, height: u32, stride: usize) -> Result<Small, BlurError> {
    let dims = small_dims_within(width, height, LONG_SIDE).ok_or(BlurError::Size(width, height))?;
    let rgb = average(xrgb, (width, height), stride, dims)?;
    let mut pixels = Vec::with_capacity(rgb.len() / 3 * 4);
    for &[r, g, b] in rgb.as_chunks::<3>().0 {
        pixels.extend_from_slice(&[b, g, r, 255]);
    }
    Ok(Small {
        dims,
        pixels: pixels.into_boxed_slice(),
    })
}

/// The picture of a solid `color`: one pixel.
pub fn solid(color: Color) -> [u8; 4] {
    [color.b, color.g, color.r, 255]
}

/// The header of a picture `dims` in size covering an output `logical`
/// pixels in size.
pub fn header(logical: (u32, u32), dims: (u32, u32)) -> [u8; HEADER] {
    let mut out = [0; HEADER];
    let fields = [
        u32::from_le_bytes(MAGIC),
        VERSION,
        logical.0,
        logical.1,
        dims.0,
        dims.1,
    ];
    for (slot, field) in out.as_chunks_mut::<4>().0.iter_mut().zip(fields) {
        *slot = field.to_le_bytes();
    }
    out
}
