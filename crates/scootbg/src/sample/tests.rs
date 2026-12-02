//! `sample-image` tests: the target size for every shape, the box filter's
//! exact means, the orientation applied, the pixel-map bytes, and the
//! refusals it shares with `check-image`.

use std::path::PathBuf;

use super::{MAX_SIDE, downsample, ppm, sample, target_size};
use crate::image::decode::Decoded;
use crate::image::orientation::Orientation;
use crate::image::samples;

fn decoded(width: u32, height: u32, rgb: Vec<u8>, orientation: u16) -> Decoded {
    Decoded {
        rgb,
        width,
        height,
        orientation: Orientation::from_exif(orientation),
    }
}

fn scratch(name: &str, bytes: &[u8]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("scootbg-sample-{name}-"))
        .tempdir()
        .expect("a scratch dir");
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).expect("a scratch image");
    (dir, path)
}

#[test]
fn target_size_keeps_small_images_and_bounds_large_ones() {
    assert_eq!(target_size(1, 1, MAX_SIDE), (1, 1));
    assert_eq!(target_size(256, 10, MAX_SIDE), (256, 10));
    assert_eq!(target_size(1920, 1080, MAX_SIDE), (256, 144));
    assert_eq!(target_size(3840, 2160, MAX_SIDE), (256, 144));
    assert_eq!(target_size(1080, 1920, MAX_SIDE), (144, 256));
    // A long strip keeps one row, never zero.
    assert_eq!(target_size(1 << 20, 1, MAX_SIDE), (256, 1));
    assert_eq!(target_size(1, 1 << 20, MAX_SIDE), (1, 256));
    assert_eq!(target_size(16384, 16384, MAX_SIDE), (256, 256));
    assert_eq!(target_size(0, 0, MAX_SIDE), (0, 0));
}

#[test]
fn a_small_image_is_copied_pixel_for_pixel() {
    let rgb: Vec<u8> = (0..4 * 3 * 3).map(|i| i as u8 * 7).collect();
    let (w, h, out) = downsample(&decoded(4, 3, rgb.clone(), 1), MAX_SIDE);
    assert_eq!((w, h), (4, 3));
    assert_eq!(out, rgb);
}

#[test]
fn the_box_filter_takes_exact_rounded_means() {
    // 4x2 to 2x1: each output pixel is the mean of a 2x2 block.
    let rgb = vec![
        0, 0, 0, 10, 20, 30, 100, 100, 100, 200, 200, 200, //
        1, 1, 1, 11, 21, 31, 101, 101, 101, 201, 201, 201,
    ];
    let (w, h, out) = downsample(&decoded(4, 2, rgb, 1), 2);
    assert_eq!((w, h), (2, 1));
    // (0+10+1+11)/4 = 5.5 -> 6; (0+20+1+21)/4 = 10.5 -> 11; ...
    assert_eq!(out, vec![6, 11, 16, 151, 151, 151]);
}

#[test]
fn orientation_is_applied_before_sampling() {
    // A 2x1 stored image, red then blue; orientation 6 (rotate 90° CW)
    // displays it 1x2, red on top.
    let rgb = vec![255, 0, 0, 0, 0, 255];
    let (w, h, out) = downsample(&decoded(2, 1, rgb.clone(), 6), MAX_SIDE);
    assert_eq!((w, h), (1, 2));
    assert_eq!(out, vec![255, 0, 0, 0, 0, 255]);
    // Orientation 3 (180°) swaps them.
    let (w, h, out) = downsample(&decoded(2, 1, rgb, 3), MAX_SIDE);
    assert_eq!((w, h), (2, 1));
    assert_eq!(out, vec![0, 0, 255, 255, 0, 0]);
}

#[test]
fn a_large_image_comes_out_bounded_and_flat_colors_stay_exact() {
    let (w, h) = (1000, 600);
    let rgb: Vec<u8> = std::iter::repeat_n([12u8, 200, 99], w * h)
        .flatten()
        .collect();
    let (tw, th, out) = downsample(&decoded(w as u32, h as u32, rgb, 1), MAX_SIDE);
    assert_eq!((tw, th), (256, 154));
    assert_eq!(out.len(), 256 * 154 * 3);
    assert!(out.as_chunks::<3>().0.iter().all(|px| *px == [12, 200, 99]));
}

#[test]
fn a_short_buffer_samples_nothing_instead_of_panicking() {
    let (w, h, out) = downsample(&decoded(4, 4, vec![0; 5], 1), MAX_SIDE);
    assert_eq!((w, h, out.len()), (0, 0, 0));
}

#[test]
fn the_pixel_map_has_the_p6_header() {
    let bytes = ppm(2, 1, &[1, 2, 3, 4, 5, 6]);
    assert_eq!(bytes, b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06");
}

#[test]
fn sample_reads_a_png_and_orients_a_jpeg() {
    let png = samples::png(
        3,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[255, 0, 0, 0, 255, 0, 0, 0, 255],
        None,
    );
    let (_dir, path) = scratch("three.png", &png);
    let out = sample(&path, MAX_SIDE).expect("a PNG samples");
    assert_eq!(out, ppm(3, 1, &[255, 0, 0, 0, 255, 0, 0, 0, 255]));

    // The quadrants JPEG (32x16), rotated 90° CW: displayed 16x32, the
    // bottom-left quadrant (blue) now top-left.
    let jpeg = samples::jpeg_with_orientation(samples::QUADRANTS_JPEG, 6);
    let (_dir, path) = scratch("quadrants.jpg", &jpeg);
    let out = sample(&path, MAX_SIDE).expect("a JPEG samples");
    assert!(out.starts_with(b"P6\n16 32\n255\n"));
    let pixels = &out[b"P6\n16 32\n255\n".len()..];
    let top_left = &pixels[(16 * 4 + 4) * 3..(16 * 4 + 4) * 3 + 3];
    let blue = samples::QUADRANT_COLORS[2];
    for (got, want) in top_left.iter().zip(blue) {
        assert!(got.abs_diff(want) <= 8, "{top_left:?} is not {blue:?}");
    }
}

#[test]
fn sample_refuses_what_check_image_refuses() {
    let (_dir, path) = scratch("not-an-image.png", b"hello");
    let error = sample(&path, MAX_SIDE).expect_err("text is no image");
    assert!(error.contains("not an image"), "{error}");
    let missing = std::env::temp_dir().join("scootbg-sample-no-such-file.png");
    assert!(sample(&missing, MAX_SIDE).is_err());
    let dir = tempfile::tempdir().expect("a scratch dir");
    let error = sample(dir.path(), MAX_SIDE).expect_err("a directory is no image");
    assert!(error.contains("not a regular file"), "{error}");
}

#[test]
fn max_bounds_the_long_edge() {
    let png = samples::png(
        8,
        4,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &[128; 8 * 4 * 3],
        None,
    );
    let (_dir, path) = scratch("eight.png", &png);
    assert!(
        sample(&path, 2)
            .expect("samples")
            .starts_with(b"P6\n2 1\n255\n")
    );
    assert!(
        sample(&path, 4)
            .expect("samples")
            .starts_with(b"P6\n4 2\n255\n")
    );
    // Larger than the image: pixel for pixel.
    assert!(
        sample(&path, 1024)
            .expect("samples")
            .starts_with(b"P6\n8 4\n255\n")
    );
    // Past the bound: held to it, never an unbounded buffer.
    assert!(
        sample(&path, u32::MAX)
            .expect("samples")
            .starts_with(b"P6\n8 4\n255\n")
    );
}
