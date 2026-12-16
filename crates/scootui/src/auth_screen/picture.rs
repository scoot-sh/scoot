//! The picture behind the screen: read, decoded and scaled to cover an
//! output. Every file is hostile until checked: opened without following a
//! symlink or blocking, a regular file of bounded size, its header refused
//! past a bound before a pixel is decoded, every buffer a fallible
//! allocation. A picture that does not load is never a reason not to draw.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use rustix::fs::{FileType, Mode, OFlags};

use super::image::Image;
use crate::blur;

#[cfg(test)]
mod tests;

/// The largest picture file opened.
pub const MAX_PICTURE_BYTES: u64 = 64 * 1024 * 1024;
/// The largest picture side decoded (an 8K output).
pub const MAX_SIDE: u32 = 8192;
/// The most pixels decoded (8K by 5K, about 40 megapixels).
pub const MAX_PIXELS: u64 = 8192 * 5120;
/// The most bytes the PNG decoder may use for its output.
const MAX_DECODE: usize = 4 * MAX_PIXELS as usize;

/// Open `path` read-only without following a final symlink, refusing
/// anything but a regular file of at most `cap` bytes.
pub fn open_regular(path: &Path, cap: u64) -> Result<File, String> {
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

/// The softened copy's longer side, and its blur in thousandths of its
/// width: scootbg's lock picture (`scootbg/src/lockblur.rs`), so a login
/// screen's wallpaper and a lock screen's look the same.
const SOFT_SIDE: u32 = 320;
const SOFT_PERMILLE: u32 = 31;
/// Rows of a box read, at most: the blur erases what the rest would add.
const SAMPLE_ROWS: usize = 4;

/// The small blurred picture a `width` x `height` output shows of
/// `image`: the part that covers the output, centered, averaged down and
/// blurred. [`cover`] scales it back up. `None` for an empty image or
/// output. A transparent pixel counts as over black.
pub fn soften(image: &Image, (width, height): (u32, u32)) -> Option<Picture> {
    let (iw, ih) = (u64::from(image.width), u64::from(image.height));
    let (w, h) = (u64::from(width), u64::from(height));
    if iw == 0 || ih == 0 || w == 0 || h == 0 || image.pixels.len() as u64 / 4 < iw * ih {
        return None;
    }
    // The part shown, and the small picture at its shape.
    let (cw, ch) = if iw * h > ih * w {
        ((ih * w / h).max(1), ih)
    } else {
        (iw, (iw * h / w).max(1))
    };
    let long = cw.max(ch);
    let small = u64::from(SOFT_SIDE).min(long);
    let scaled = |side: u64| ((side * small + long / 2) / long).clamp(1, side) as usize;
    let (sw, sh) = (scaled(cw), scaled(ch));
    let (cw, ch) = (cw as usize, ch as usize);
    let (x0, y0) = ((iw as usize - cw) / 2, (ih as usize - ch) / 2);
    let stride = iw as usize * 4;
    let mut out = Vec::with_capacity(sw * sh * 4);
    for sy in 0..sh {
        let (top, bottom) = (y0 + sy * ch / sh, y0 + (sy + 1) * ch / sh);
        let step = ((bottom - top) / SAMPLE_ROWS).max(1);
        for sx in 0..sw {
            let (left, right) = (x0 + sx * cw / sw, x0 + (sx + 1) * cw / sw);
            let (mut sum, mut count) = ([0_u64; 3], 0_u64);
            for y in (top..bottom).step_by(step) {
                let row = image
                    .pixels
                    .get(y * stride + left * 4..y * stride + right * 4)?;
                for px in row.as_chunks::<4>().0 {
                    for (sum, &value) in sum.iter_mut().zip(px) {
                        *sum += u64::from(value);
                    }
                }
                count += (right - left) as u64;
            }
            let count = count.max(1);
            out.extend(sum.map(|sum| ((sum + count / 2) / count) as u8));
            out.push(255);
        }
    }
    let radius = (sw * SOFT_PERMILLE as usize / 1000).max(1);
    blur::boxes(&mut out, (sw as u32, sh as u32), radius);
    Some(Picture {
        width: sw as u32,
        height: sh as u32,
        pixels: out
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| u32::from_le_bytes(*px))
            .collect(),
    })
}
