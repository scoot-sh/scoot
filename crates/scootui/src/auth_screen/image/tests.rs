use super::*;

fn png_bytes(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![7; (width * height * 3) as usize])
        .unwrap();
    drop(writer);
    out
}

#[test]
fn the_callers_limits_are_held_at_their_edges() {
    let limits = Limits {
        side: 8,
        pixels: 40,
    };
    for (w, h, fits) in [
        (8, 5, true),
        (5, 8, true),
        (9, 1, false),
        (1, 9, false),
        (7, 6, false),
        (0, 4, false),
        (4, 0, false),
    ] {
        assert_eq!(limits.fits(w, h), fits, "{w}x{h}");
        if w > 0 && h > 0 {
            assert_eq!(decode(&png_bytes(w, h), limits).is_ok(), fits, "{w}x{h}");
        }
    }
    let huge = Limits {
        side: u32::MAX,
        pixels: 10,
    };
    assert!(!huge.fits(u32::MAX, u32::MAX), "no overflow");
}

#[test]
fn neither_format_is_an_error() {
    let limits = Limits {
        side: 8,
        pixels: 64,
    };
    for junk in [&b""[..], b"GIF89a", b"\x89PNG", b"\xff\xd8\xff"] {
        assert!(decode(junk, limits).is_err(), "{junk:?}");
    }
}
