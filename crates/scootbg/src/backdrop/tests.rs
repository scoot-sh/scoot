use super::*;

/// An `XRGB8888` buffer (B, G, R, unused) from a per-pixel function.
fn xrgb(width: u32, height: u32, stride: usize, pixel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut buffer = vec![0xEE; stride * height as usize];
    for y in 0..height {
        for x in 0..width {
            let [r, g, b] = pixel(x, y);
            let at = y as usize * stride + x as usize * 4;
            buffer[at..at + 4].copy_from_slice(&[b, g, r, 0]);
        }
    }
    buffer
}

#[test]
fn a_1080p_buffer_is_a_quarter_and_4k_an_eighth() {
    let buffer = xrgb(1920, 1080, 1920 * 4, |_, _| [10, 20, 30]);
    let picture = small(&buffer, 1920, 1080, 1920 * 4).unwrap();
    assert_eq!(picture.dims, (480, 270));
    assert_eq!(picture.pixels.len(), 480 * 270 * 4);
    assert!(
        picture
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [30, 20, 10, 255]),
        "B, G, R, opaque; a flat buffer stays exactly its color"
    );
    let buffer = xrgb(3840, 2160, 3840 * 4, |_, _| [0, 0, 0]);
    assert_eq!(
        small(&buffer, 3840, 2160, 3840 * 4).unwrap().dims,
        (480, 270)
    );
}

#[test]
fn a_small_buffer_keeps_its_size_and_its_pixels() {
    let buffer = xrgb(3, 2, 16, |x, y| [x as u8 * 50, y as u8 * 100, 7]);
    let picture = small(&buffer, 3, 2, 16).unwrap();
    assert_eq!(picture.dims, (3, 2));
    assert_eq!(&picture.pixels[..4], &[7, 0, 0, 255]);
    assert_eq!(&picture.pixels[20..24], &[7, 100, 100, 255]);
}

#[test]
fn a_bad_buffer_is_an_error_not_a_panic() {
    assert_eq!(small(&[], 0, 0, 0), Err(BlurError::Size(0, 0)));
    assert_eq!(small(&[0; 16], 100, 100, 400), Err(BlurError::Short));
    assert_eq!(
        small(&[], u32::MAX, 1, usize::MAX),
        Err(BlurError::Size(u32::MAX, 1))
    );
}

#[test]
fn the_header_is_the_documented_little_endian_layout() {
    let bytes = header((1920, 1080), (480, 270));
    assert_eq!(&bytes[..4], b"SCBD");
    assert_eq!(&bytes[4..8], &1_u32.to_le_bytes());
    assert_eq!(&bytes[8..12], &1920_u32.to_le_bytes());
    assert_eq!(&bytes[12..16], &1080_u32.to_le_bytes());
    assert_eq!(&bytes[16..20], &480_u32.to_le_bytes());
    assert_eq!(&bytes[20..24], &270_u32.to_le_bytes());
}

#[test]
fn the_shell_apps_read_what_this_writes() {
    // The consumer is scootui's: one format, two crates, pinned here.
    let buffer = xrgb(64, 32, 64 * 4, |x, _| [x as u8 * 4, 0, 255]);
    let picture = small(&buffer, 64, 32, 64 * 4).unwrap();
    let mut file = header((32, 16), picture.dims).to_vec();
    file.extend_from_slice(&picture.pixels);
    let read = scootui::backdrop::Picture::parse(&file).expect("scootui reads it");
    assert_eq!(read.logical(), (32, 16));
    assert_eq!(read.dims(), (64, 32));
    // A solid wallpaper's one pixel reads as that color everywhere.
    let mut file = header((1920, 1080), (1, 1)).to_vec();
    file.extend_from_slice(&solid(Color { r: 1, g: 2, b: 3 }));
    let read = scootui::backdrop::Picture::parse(&file).expect("a 1x1 picture");
    assert_eq!(read.dims(), (1, 1));
    // One byte short is refused whole.
    assert!(scootui::backdrop::Picture::parse(&file[..file.len() - 1]).is_none());
}
