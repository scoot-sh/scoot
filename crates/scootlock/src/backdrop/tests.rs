use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::*;

fn scratch(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("scootlock-bd-{}-{tag}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png_bytes(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let data: Vec<u8> = rgb.repeat(width as usize * height as usize);
        writer.write_image_data(&data).unwrap();
    }
    out
}

#[test]
fn the_directory_follows_scootbgs_name_rule() {
    let run = Path::new("/run/user/1000");
    assert_eq!(
        lockscreen_dir(run, Some(OsStr::new("wayland-1"))),
        Some(run.join("scootbg-wayland-1.lockscreen"))
    );
    assert_eq!(
        lockscreen_dir(run, None),
        Some(run.join("scootbg-wayland-0.lockscreen"))
    );
    assert_eq!(
        lockscreen_dir(run, Some(OsStr::new("/tmp/x/way land:1"))),
        Some(run.join("scootbg-way_land_1.lockscreen"))
    );
    assert_eq!(
        lockscreen_dir(run, Some(OsStr::new("../../etc"))),
        Some(run.join("scootbg-etc.lockscreen"))
    );
    assert_eq!(lockscreen_dir(run, Some(OsStr::new("x/"))), None);
}

#[test]
fn hostile_index_lines_are_skipped() {
    let dir = Path::new("/run/user/1/scootbg-wayland-1.lockscreen");
    let text = format!(
        "DP-1\t{d}/output-1.png\n\
         DP-2\t{d}/../output-2.png\n\
         DP-3\t/etc/passwd.png\n\
         DP-4\t{d}/sub/output-4.png\n\
         DP-5\toutput-5.png\n\
         DP-6\t{d}/.hidden.png\n\
         DP-7\t{d}/output-7.jpg\n\
         \t{d}/output-8.png\n\
         DP\x1b9\t{d}/output-9.png\n\
         no tab here\n\
         DP-10\t{d}/./output-10.png\n\
         DP-11\t{d}/.png\n\
         HDMI-A-1\t{d}/output-12.png\n",
        d = dir.display()
    );
    let entries = parse_index(&text, dir);
    let names: Vec<&str> = entries.iter().map(|e| e.output.as_str()).collect();
    assert_eq!(names, vec!["DP-1", "HDMI-A-1"]);
}

#[test]
fn the_index_takes_at_most_its_line_cap() {
    let dir = Path::new("/r/scootbg-w.lockscreen");
    let text: String = (0..1000)
        .map(|i| format!("O{i}\t{}/output-{i}.png\n", dir.display()))
        .collect();
    assert_eq!(parse_index(&text, dir).len(), MAX_INDEX_LINES);
}

#[test]
fn a_missing_index_is_no_pictures_and_a_symlinked_one_is_refused() {
    let dir = scratch("index");
    assert_eq!(read_index(&dir).unwrap(), Vec::new());
    let target = dir.join("real");
    std::fs::write(&target, "DP-1\tx\n").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("index")).unwrap();
    assert!(read_index(&dir).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_oversized_index_is_refused() {
    let dir = scratch("big");
    std::fs::write(dir.join("index"), vec![b'a'; MAX_INDEX_BYTES as usize + 1]).unwrap();
    assert!(read_index(&dir).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_picture_decodes_and_a_fifo_or_symlink_is_refused() {
    let dir = scratch("pic");
    let file = dir.join("output-1.png");
    std::fs::write(&file, png_bytes(4, 3, [10, 20, 30])).unwrap();
    let picture = load_picture(&file).unwrap();
    assert_eq!((picture.width, picture.height), (4, 3));
    assert_eq!(picture.pixels[0], 0xff0a_141e);
    let link = dir.join("output-2.png");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    assert!(load_picture(&link).is_err());
    let fifo = dir.join("output-3.png");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    // Refused without blocking on the open.
    assert!(load_picture(&fifo).is_err());
    assert!(load_picture(&dir.join("missing.png")).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_huge_header_is_refused_before_decoding() {
    // A valid 1x1 PNG whose IHDR claims 9000 x 9000 (the CRC fixed up).
    let mut bytes = png_bytes(1, 1, [0, 0, 0]);
    let ihdr = 8 + 8; // signature, length, "IHDR"
    bytes[ihdr..ihdr + 4].copy_from_slice(&9000u32.to_be_bytes());
    bytes[ihdr + 4..ihdr + 8].copy_from_slice(&9000u32.to_be_bytes());
    let crc = crc32(&bytes[12..12 + 4 + 13]);
    bytes[12 + 4 + 13..12 + 4 + 13 + 4].copy_from_slice(&crc.to_be_bytes());
    let error = decode(std::io::Cursor::new(bytes)).unwrap_err();
    assert!(error.contains("9000x9000"), "{error}");
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn garbage_is_an_error_not_a_panic() {
    for bytes in [&b""[..], b"\x89PNG\r\n\x1a\n", b"not a png at all"] {
        assert!(decode(std::io::Cursor::new(bytes.to_vec())).is_err());
    }
}

#[test]
fn cover_fills_the_buffer_and_keeps_a_flat_color() {
    let picture = Picture {
        width: 3,
        height: 2,
        pixels: vec![0xff11_2233; 6],
    };
    for (w, h) in [(1, 1), (16, 9), (9, 16), (100, 3)] {
        let mut out = vec![0u8; w * h * 4];
        cover(&picture, w as u32, h as u32, &mut out);
        assert!(
            out.as_chunks::<4>()
                .0
                .iter()
                .all(|px| *px == [0x33, 0x22, 0x11, 0xff]),
            "{w}x{h}"
        );
    }
}

#[test]
fn cover_crops_the_center_of_a_wider_picture() {
    // Left half black, right half white, 4x1 into 1x1: the center sample
    // sits between them.
    let picture = Picture {
        width: 4,
        height: 1,
        pixels: vec![0xff00_0000, 0xff00_0000, 0xffff_ffff, 0xffff_ffff],
    };
    let mut out = vec![0u8; 4];
    cover(&picture, 1, 1, &mut out);
    assert!((100..=160).contains(&out[0]), "{out:?}");
}

#[test]
fn cover_ignores_short_buffers_and_empty_pictures() {
    let picture = Picture {
        width: 2,
        height: 2,
        pixels: vec![0xffff_ffff; 4],
    };
    let mut short = vec![0u8; 10];
    cover(&picture, 10, 10, &mut short);
    assert!(short.iter().all(|&b| b == 0));
    let empty = Picture {
        width: 0,
        height: 0,
        pixels: Vec::new(),
    };
    let mut out = vec![0u8; 16];
    cover(&empty, 2, 2, &mut out);
    let lying = Picture {
        width: 100,
        height: 100,
        pixels: vec![0; 3],
    };
    cover(&lying, 2, 2, &mut out);
    assert!(out.iter().all(|&b| b == 0));
}
