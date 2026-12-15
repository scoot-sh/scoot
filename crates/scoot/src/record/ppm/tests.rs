use super::*;

#[test]
fn a_frame_becomes_a_ppm_with_its_size_in_the_header_and_rgb_pixels() {
    // Two pixels in wl_shm Xrgb8888 byte order (B, G, R, X): red, then blue.
    let pixels = [0x00, 0x00, 0xff, 0x00, 0xff, 0x00, 0x00, 0x00];
    let mut out = Vec::new();
    assert!(encode(&pixels, 2, 1, &mut out));
    assert_eq!(&out[..], b"P6\n2 1\n255\n\xff\x00\x00\x00\x00\xff");
    assert_eq!(out.len(), encoded_len(2, 1));
}

#[test]
fn the_alpha_or_padding_byte_never_reaches_the_image() {
    let pixels = [0x10, 0x20, 0x30, 0x7f];
    let mut out = Vec::new();
    assert!(encode(&pixels, 1, 1, &mut out));
    assert_eq!(&out[out.len() - 3..], &[0x30, 0x20, 0x10]);
}

#[test]
fn reencoding_into_the_same_buffer_does_not_reallocate() {
    let pixels = vec![0u8; 64 * 32 * BYTES_PER_PIXEL];
    let mut out = Vec::new();
    assert!(encode(&pixels, 64, 32, &mut out));
    let capacity = out.capacity();
    let ptr = out.as_ptr();
    assert!(encode(&pixels, 64, 32, &mut out));
    assert_eq!(out.capacity(), capacity);
    assert_eq!(out.as_ptr(), ptr);
}

#[test]
fn a_buffer_too_short_for_its_size_is_refused_not_read_past() {
    let pixels = [0u8; 7];
    let mut out = vec![1, 2, 3];
    assert!(!encode(&pixels, 2, 1, &mut out));
    assert!(out.is_empty());
}
