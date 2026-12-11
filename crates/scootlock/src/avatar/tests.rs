use std::path::{Path, PathBuf};

use super::*;

const QUADRANTS_JPEG: &[u8] = include_bytes!("../../tests/fixtures/quadrants.jpg");
const GRAY_JPEG: &[u8] = include_bytes!("../../tests/fixtures/gray.jpg");

fn scratch(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("scootlock-av-{}-{tag}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png_bytes(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
    }
    out
}

fn solid_png(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    png_bytes(
        width,
        height,
        png::ColorType::Rgb,
        &rgb.repeat(width as usize * height as usize),
    )
}

fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width + x) * 4) as usize;
    image.pixels[i..i + 4].try_into().unwrap()
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 3)
}

#[test]
fn a_png_picture_decodes_to_premultiplied_bgra() {
    let png = png_bytes(
        2,
        1,
        png::ColorType::Rgba,
        &[255, 0, 0, 255, 0, 0, 255, 128],
    );
    let image = decode(&png).unwrap();
    assert_eq!((image.width, image.height), (2, 1));
    assert_eq!(pixel(&image, 0, 0), [0, 0, 255, 255]);
    assert_eq!(pixel(&image, 1, 0), [128, 0, 0, 128], "premultiplied");
    let gray = png_bytes(1, 1, png::ColorType::GrayscaleAlpha, &[200, 255]);
    assert_eq!(pixel(&decode(&gray).unwrap(), 0, 0), [200, 200, 200, 255]);
}

#[test]
fn a_jpeg_picture_decodes() {
    // 32x16: red, green / blue, white.
    let image = decode(QUADRANTS_JPEG).unwrap();
    assert_eq!((image.width, image.height), (32, 16));
    assert!(near(pixel(&image, 4, 4), [0, 0, 255, 255]), "red");
    assert!(near(pixel(&image, 28, 4), [0, 255, 0, 255]), "green");
    assert!(near(pixel(&image, 4, 12), [255, 0, 0, 255]), "blue");
    let gray = decode(GRAY_JPEG).unwrap();
    assert!(near(pixel(&gray, 4, 4), [128, 128, 128, 255]));
}

#[test]
fn the_picture_is_read_from_the_icon_directory_under_the_login() {
    let dir = scratch("read");
    std::fs::write(dir.join("alex"), solid_png(40, 30, [0, 0, 255])).unwrap();
    let picture = load(&dir, b"alex").unwrap();
    // Cropped to the centred square.
    assert!(format!("{picture:?}").contains("side: 30"), "{picture:?}");
    std::fs::write(dir.join("kenji"), QUADRANTS_JPEG).unwrap();
    assert!(load(&dir, b"kenji").is_ok());
    let avatar = avatar(&dir, b"alex", "Alex Rivera");
    assert!(avatar.picture().is_some());
    assert_eq!(avatar.initials(), "AR");
}

#[test]
fn no_picture_file_is_the_initials_tile_in_the_logins_own_color() {
    let dir = scratch("missing");
    assert_eq!(load(&dir, b"alex"), Err(NoPicture::Missing));
    let avatar = avatar(&dir, b"alex", "");
    assert!(avatar.picture().is_none());
    assert_eq!(avatar.initials(), "A", "the login's, with no full name");
    assert_eq!(
        avatar.hue(),
        scoot_look::avatar_color::avatar_hue("alex"),
        "the login keys the color, not the full name"
    );
    assert_eq!(self::avatar(&dir, b"alex", "Zed Zulu").hue(), avatar.hue());
}

fn refused(result: Result<AvatarPicture, NoPicture>) -> String {
    match result {
        Err(NoPicture::Refused(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_symlinked_picture_is_refused_not_followed() {
    let dir = scratch("link");
    std::fs::write(dir.join("real"), solid_png(4, 4, [1, 2, 3])).unwrap();
    std::os::unix::fs::symlink(dir.join("real"), dir.join("alex")).unwrap();
    assert!(refused(load(&dir, b"alex")).contains("symlink"));
}

#[test]
fn anything_but_a_regular_file_is_refused_without_blocking() {
    let dir = scratch("kind");
    std::fs::create_dir(dir.join("alex")).unwrap();
    assert!(refused(load(&dir, b"alex")).contains("not a regular file"));
    // A character device opens (non-blocking) and is refused unread.
    assert!(refused(load(Path::new("/dev"), b"null")).contains("not a regular file"));
    // A FIFO with no writer would block a plain open.
    let fifo = dir.join("ada");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    assert!(refused(load(&dir, b"ada")).contains("not a regular file"));
}

#[test]
fn a_picture_file_over_four_mib_is_refused_before_it_is_read() {
    let dir = scratch("big");
    let file = std::fs::File::create(dir.join("alex")).unwrap();
    file.set_len(MAX_ICON_BYTES + 1).unwrap();
    assert!(refused(load(&dir, b"alex")).contains("more than the"));
    // Exactly the cap is read (and then refused as no picture).
    file.set_len(MAX_ICON_BYTES).unwrap();
    assert!(refused(load(&dir, b"alex")).contains("not a PNG or a JPEG"));
}

#[test]
fn a_header_past_the_bounds_is_refused_before_decoding() {
    assert!(fits(1, 1));
    assert!(fits(MAX_SIDE, 512));
    assert!(fits(2048, 2048));
    assert!(!fits(0, 10));
    assert!(!fits(10, 0));
    assert!(!fits(MAX_SIDE + 1, 1), "past AvatarPicture's side");
    assert!(!fits(1, MAX_SIDE + 1));
    assert!(!fits(2048, 2049), "past the pixel budget");
    assert!(!fits(4096, 4096), "a raw camera-sized picture");
    let wide = solid_png(MAX_SIDE + 1, 1, [9, 9, 9]);
    assert!(decode(&wide).unwrap_err().contains("8193x1"));
    // A JPEG frame header claiming 8000x8000: refused at the header.
    let mut jpeg = QUADRANTS_JPEG.to_vec();
    let sof = jpeg
        .windows(2)
        .position(|w| w == [0xff, 0xc0])
        .expect("a baseline frame");
    jpeg[sof + 5..sof + 9].copy_from_slice(&[0x1f, 0x40, 0x1f, 0x40]);
    assert!(decode(&jpeg).unwrap_err().contains("8000x8000"));
}

#[test]
fn a_jpeg_claiming_more_pixels_than_its_bytes_hold_is_refused() {
    let mut jpeg = QUADRANTS_JPEG.to_vec();
    let sof = jpeg.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    // 2000x2000 needs at least 7,813 bytes; the file is 312.
    jpeg[sof + 5..sof + 9].copy_from_slice(&[0x07, 0xd0, 0x07, 0xd0]);
    assert!(decode(&jpeg).unwrap_err().contains("more than"));
}

#[test]
fn a_corrupt_picture_is_refused() {
    let dir = scratch("corrupt");
    let png = solid_png(16, 16, [10, 20, 30]);
    let cases: [(&str, Vec<u8>); 5] = [
        ("text", b"hello, not a picture".to_vec()),
        ("empty", Vec::new()),
        ("png-cut", png[..png.len() / 2].to_vec()),
        (
            "png-garbage",
            [&png[..8], &[0xde, 0xad, 0xbe, 0xef][..]].concat(),
        ),
        ("jpeg-cut", QUADRANTS_JPEG[..40].to_vec()),
    ];
    for (login, bytes) in cases {
        std::fs::write(dir.join(login), bytes).unwrap();
        let why = refused(load(&dir, login.as_bytes()));
        assert!(why.contains(login), "the path is named: {why}");
    }
}

#[test]
fn a_login_that_could_leave_the_icon_directory_reads_nothing() {
    let dir = Path::new("/var/lib/AccountsService/icons");
    for login in [&b""[..], b".", b"..", b"../etc/shadow", b"a/b", b"a\0b"] {
        assert_eq!(icon_path(dir, login), None, "{login:?}");
        assert!(matches!(load(dir, login), Err(NoPicture::Refused(_))));
    }
    assert_eq!(icon_path(dir, b"alex"), Some(dir.join("alex")));
    assert_eq!(icon_path(dir, b".alex"), Some(dir.join(".alex")));
}
