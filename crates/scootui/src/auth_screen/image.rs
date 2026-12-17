//! A PNG or a JPEG decoded to premultiplied `b, g, r, a` pixels, within
//! limits the caller sets: a user's avatar picture, the login screen's
//! wallpaper. The bytes are hostile until checked: the header must be
//! within the limits before a pixel is decoded, and every buffer is a
//! fallible allocation.

use std::io::Cursor;

use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;

#[cfg(test)]
mod tests;

/// The largest image decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The longest side, in pixels.
    pub side: u32,
    /// The pixels in all.
    pub pixels: u64,
}

impl Limits {
    /// Whether a `width` x `height` image is one this decodes.
    pub fn fits(self, width: u32, height: u32) -> bool {
        width > 0
            && height > 0
            && width <= self.side
            && height <= self.side
            && u64::from(width) * u64::from(height) <= self.pixels
    }
}

/// A decoded picture: `width` x `height` premultiplied `b, g, r, a`
/// pixels, rows packed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Decode a PNG or a JPEG (sniffed from its first bytes, the file has no
/// extension), refusing a header past `limits` before decoding a pixel.
pub fn decode(bytes: &[u8], limits: Limits) -> Result<Image, String> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(bytes, limits)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        jpeg(bytes, limits)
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

fn png(bytes: &[u8], limits: Limits) -> Result<Image, String> {
    let limit = (limits.pixels * 4) as usize;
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
    if !limits.fits(width, height) {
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
/// and [`Limits::pixels`] bounds what it costs.
fn jpeg_min_len(width: u32, height: u32) -> u64 {
    let blocks = u64::from(width.div_ceil(8)) * u64::from(height.div_ceil(8));
    blocks.div_ceil(8)
}

fn jpeg(bytes: &[u8], limits: Limits) -> Result<Image, String> {
    let options = DecoderOptions::default()
        .set_max_width(limits.side as usize)
        .set_max_height(limits.side as usize)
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
    if !limits.fits(width, height) {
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
