//! One captured frame as a binary PPM (`P6`) image: what `scoot record`
//! writes, once per slot. Self-describing (the header carries the size), so
//! `ffmpeg -f image2pipe -c:v ppm -framerate 60 -i -` reads the stream with
//! no size given.

#[cfg(test)]
mod tests;

/// Bytes per pixel of the `Xrgb8888`/`Argb8888` buffers scoot fills: the
/// little-endian `B, G, R, X` order `wl_shm` defines.
pub const BYTES_PER_PIXEL: usize = 4;

/// Rewrites `out` as the PPM of `pixels`, a `width` x `height` image in
/// `wl_shm` `Xrgb8888` order with a stride of `width * 4`. `out` keeps its
/// capacity, so a recording that reuses one buffer allocates only once.
/// Returns `false`, leaving `out` empty, when `pixels` is too short for the
/// size.
pub fn encode(pixels: &[u8], width: u32, height: u32, out: &mut Vec<u8>) -> bool {
    out.clear();
    let count = width as usize * height as usize;
    let Some(source) = pixels.get(..count * BYTES_PER_PIXEL) else {
        return false;
    };
    write_header(width, height, out);
    for pixel in source.as_chunks::<BYTES_PER_PIXEL>().0 {
        out.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
    }
    true
}

/// The size of the PPM [`encode`] writes for a `width` x `height` frame.
pub fn encoded_len(width: u32, height: u32) -> usize {
    let mut header = Vec::new();
    write_header(width, height, &mut header);
    header.len() + width as usize * height as usize * 3
}

fn write_header(width: u32, height: u32, out: &mut Vec<u8>) {
    use std::io::Write as _;
    // Writing to a Vec cannot fail.
    let _ = write!(out, "P6\n{width} {height}\n255\n");
}
