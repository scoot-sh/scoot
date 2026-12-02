use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::*;

/// A version-1 file of a `dims` picture over a `logical` output, each
/// pixel from `pixel(x, y)` as `[b, g, r]`.
fn file(
    logical: (u32, u32),
    dims: (u32, u32),
    mut pixel: impl FnMut(u32, u32) -> [u8; 3],
) -> Vec<u8> {
    let mut out = Vec::new();
    for field in [
        u32::from_le_bytes(MAGIC),
        VERSION,
        logical.0,
        logical.1,
        dims.0,
        dims.1,
    ] {
        out.extend_from_slice(&field.to_le_bytes());
    }
    for y in 0..dims.1 {
        for x in 0..dims.0 {
            let [b, g, r] = pixel(x, y);
            out.extend_from_slice(&[b, g, r, 255]);
        }
    }
    out
}

fn flat(color: [u8; 3]) -> Picture {
    Picture::parse(&file((400, 200), (40, 20), |_, _| color)).unwrap()
}

/// A premultiplied canvas of `w × h`, every pixel transparent.
fn pixels(w: u32, h: u32) -> Vec<u8> {
    vec![0; (w * h * 4) as usize]
}

fn at(buffer: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [buffer[i], buffer[i + 1], buffer[i + 2], buffer[i + 3]]
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("scootui-backdrop-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_well_formed_file_parses_and_anything_else_is_refused_whole() {
    let good = file((1920, 1080), (480, 270), |_, _| [1, 2, 3]);
    let picture = Picture::parse(&good).unwrap();
    assert_eq!(picture.logical(), (1920, 1080));
    assert_eq!(picture.dims(), (480, 270));
    // Short and long by a byte, and a header alone.
    assert!(Picture::parse(&good[..good.len() - 1]).is_none());
    let mut long = good.clone();
    long.push(0);
    assert!(Picture::parse(&long).is_none());
    assert!(Picture::parse(&good[..HEADER]).is_none());
    assert!(Picture::parse(&[]).is_none());
    // Wrong magic, wrong version.
    let mut bad = good.clone();
    bad[0] = b'X';
    assert!(Picture::parse(&bad).is_none());
    let mut bad = good.clone();
    bad[4] = 2;
    assert!(Picture::parse(&bad).is_none());
    // Zero and absurd sizes, before any arithmetic that depends on them.
    let cases: [((u32, u32), (u32, u32)); 5] = [
        ((0, 1), (1, 1)),
        ((1, 1), (0, 1)),
        ((1, 1), (MAX_SIDE + 1, 1)),
        ((MAX_LOGICAL + 1, 1), (1, 1)),
        ((1, 1), (u32::MAX, u32::MAX)),
    ];
    for (logical, dims) in cases {
        let mut header = file((1, 1), (1, 1), |_, _| [0; 3]);
        header[8..12].copy_from_slice(&logical.0.to_le_bytes());
        header[12..16].copy_from_slice(&logical.1.to_le_bytes());
        header[16..20].copy_from_slice(&dims.0.to_le_bytes());
        header[20..24].copy_from_slice(&dims.1.to_le_bytes());
        assert!(Picture::parse(&header).is_none(), "{logical:?} {dims:?}");
    }
}

#[test]
fn a_blur_keeps_a_flat_picture_exact_and_softens_an_edge() {
    let mut picture = flat([10, 20, 30]);
    picture.blur(30);
    assert!(
        picture
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [10, 20, 30, 255])
    );
    let mut edge = Picture::parse(&file((400, 200), (40, 20), |x, _| {
        if x < 20 { [0; 3] } else { [255; 3] }
    }))
    .unwrap();
    // 30 logical pixels over a 400-wide output on 40 pixels: radius 3.
    edge.blur(30);
    let row: Vec<u8> = (0..40).map(|x| edge.pixels[x * 4]).collect();
    assert!(row.windows(2).all(|p| p[0] <= p[1]), "{row:?}");
    assert!(row[19] > 0 && row[20] < 255, "the step is a ramp: {row:?}");
    assert_eq!(
        (row[0], row[39]),
        (0, 255),
        "the far edges keep their color"
    );
    // Opaque throughout.
    assert!(edge.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    // No blur at 0.
    let mut sharp = edge.clone();
    let before = sharp.pixels.clone();
    sharp.blur(0);
    assert_eq!(sharp.pixels, before);
}

#[test]
fn the_paint_fills_the_shape_and_rounds_its_corners_only() {
    let picture = flat([40, 80, 120]);
    let (w, h) = (60, 40);
    let mut buffer = pixels(w, h);
    let mut canvas = Canvas::new(&mut buffer, w, h).unwrap();
    let rect = Rect {
        x: 10,
        y: 5,
        width: 40,
        height: 30,
    };
    let place = Place {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    picture.paint_rounded(&mut canvas, rect, 8, place, None, &mut Scratch::default());
    assert_eq!(at(&buffer, w, 30, 20), [40, 80, 120, 255], "the middle");
    assert_eq!(
        at(&buffer, w, 10, 20),
        [40, 80, 120, 255],
        "a straight edge"
    );
    assert_eq!(at(&buffer, w, 10, 5), [0; 4], "outside the corner arc");
    let edge = at(&buffer, w, 12, 7);
    assert!(
        edge[3] > 0 && edge[3] < 255,
        "an anti-aliased corner pixel: {edge:?}"
    );
    assert_eq!(at(&buffer, w, 9, 20), [0; 4], "left of the rectangle");
    assert_eq!(at(&buffer, w, 50, 20), [0; 4], "right of the rectangle");
    assert_eq!(at(&buffer, w, 30, 35), [0; 4], "below it");
}

#[test]
fn the_paint_samples_where_the_canvas_sits_on_the_output() {
    // The output's left half dark, its right half light.
    let picture = Picture::parse(&file((400, 200), (40, 20), |x, _| {
        if x < 20 { [0; 3] } else { [200; 3] }
    }))
    .unwrap();
    let (w, h) = (20, 10);
    let rect = Rect {
        x: 0,
        y: 0,
        width: w,
        height: h,
    };
    let paint = |x: f32, scale: f32| {
        let mut buffer = pixels(w, h);
        let mut canvas = Canvas::new(&mut buffer, w, h).unwrap();
        picture.paint_rounded(
            &mut canvas,
            rect,
            0,
            Place { x, y: 50.0, scale },
            None,
            &mut Scratch::default(),
        );
        at(&buffer, w, 10, 5)
    };
    assert_eq!(paint(20.0, 1.0), [0, 0, 0, 255], "over the left half");
    assert_eq!(
        paint(300.0, 1.0),
        [200, 200, 200, 255],
        "over the right half"
    );
    // Off the output (a card sliding in): the nearest edge's color.
    assert_eq!(paint(-500.0, 1.0), [0, 0, 0, 255]);
    assert_eq!(paint(5000.0, 1.0), [200, 200, 200, 255]);
    // At scale 2 the 20 device pixels are 10 logical: still the right half.
    assert_eq!(paint(300.0, 2.0), [200, 200, 200, 255]);
    // A bad scale paints nothing rather than dividing by zero.
    assert_eq!(paint(300.0, 0.0), [0; 4]);
}

#[test]
fn a_warm_paint_allocates_nothing() {
    let picture = flat([1, 2, 3]);
    let (w, h) = (200, 100);
    let mut buffer = pixels(w, h);
    let mut scratch = Scratch::default();
    let rect = Rect {
        x: 4,
        y: 4,
        width: 180,
        height: 80,
    };
    let place = Place {
        x: 12.5,
        y: 30.0,
        scale: 1.5,
    };
    {
        let mut canvas = Canvas::new(&mut buffer, w, h).unwrap();
        picture.paint_rounded(&mut canvas, rect, 12, place, None, &mut scratch);
    }
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        let mut canvas = Canvas::new(&mut buffer, w, h).unwrap();
        picture.paint_rounded(&mut canvas, rect, 12, place, None, &mut scratch);
    });
    assert_eq!(allocations, 0);
}

#[test]
fn a_rectangle_past_the_canvas_is_clipped_not_a_panic() {
    let picture = flat([9, 9, 9]);
    let (w, h) = (10, 10);
    let mut buffer = pixels(w, h);
    let mut canvas = Canvas::new(&mut buffer, w, h).unwrap();
    let place = Place {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    for rect in [
        Rect {
            x: 5,
            y: 5,
            width: 100,
            height: 100,
        },
        Rect {
            x: u32::MAX - 1,
            y: 0,
            width: 10,
            height: 10,
        },
        Rect {
            x: 0,
            y: u32::MAX - 1,
            width: 10,
            height: 10,
        },
        Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 10,
        },
        Rect {
            x: 0,
            y: 0,
            width: u32::MAX,
            height: u32::MAX,
        },
    ] {
        for radius in [0, 64, u32::MAX] {
            picture.paint_rounded(
                &mut canvas,
                rect,
                radius,
                place,
                None,
                &mut Scratch::default(),
            );
        }
    }
    assert_eq!(
        at(&buffer, w, 9, 9),
        [9, 9, 9, 255],
        "the square paint reached the corner"
    );
}

/// A backdrop directory as scootbg leaves it: `index` and one file.
fn publish(dir: &Path, output: &str, bytes: &[u8]) {
    fs::create_dir_all(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    let file = dir.join("output-1.bgra");
    fs::write(&file, bytes).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let index = dir.join("index.tmp");
    fs::write(&index, format!("{output}\t{}\n", file.display())).unwrap();
    fs::set_permissions(&index, fs::Permissions::from_mode(0o600)).unwrap();
    fs::rename(index, dir.join("index")).unwrap();
}

#[test]
fn an_output_s_picture_is_read_once_and_blurred_when_asked_for() {
    let parent = scratch_dir("read");
    let name = OsString::from("scootbg-test.backdrop");
    publish(
        &parent.join(&name),
        "DP-1",
        &file((400, 200), (40, 20), |_, _| [5, 6, 7]),
    );
    let mut backdrops = Backdrops::at(parent.clone(), name, 30);
    assert!(!backdrops.holds(), "nothing is read before it is asked for");
    assert!(backdrops.picture("HDMI-A-1").is_none());
    assert_eq!(backdrops.picture("DP-1").unwrap().center(), [5, 6, 7, 255]);
    assert!(backdrops.holds());
    backdrops.release();
    assert!(!backdrops.holds());
    assert!(
        backdrops.picture("DP-1").is_some(),
        "read again after a release"
    );
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_file_others_could_write_or_one_outside_the_directory_is_refused() {
    let parent = scratch_dir("refuse");
    let name = OsString::from("scootbg-test.backdrop");
    let dir = parent.join(&name);
    publish(&dir, "DP-1", &file((400, 200), (40, 20), |_, _| [5, 6, 7]));
    fs::set_permissions(dir.join("output-1.bgra"), fs::Permissions::from_mode(0o666)).unwrap();
    let mut backdrops = Backdrops::at(parent.clone(), name.clone(), 0);
    assert!(backdrops.picture("DP-1").is_none(), "world-writable");
    // A directory others can write.
    fs::set_permissions(dir.join("output-1.bgra"), fs::Permissions::from_mode(0o600)).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
    backdrops.release();
    assert!(backdrops.picture("DP-1").is_none(), "an open directory");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    backdrops.release();
    assert!(backdrops.picture("DP-1").is_some());
    // An index line naming a file elsewhere, or not a plain picture name.
    let elsewhere = parent.join("elsewhere.bgra");
    fs::write(&elsewhere, file((4, 4), (1, 1), |_, _| [0; 3])).unwrap();
    fs::write(
        dir.join("index"),
        format!(
            "A\t{}\nB\t{}/../elsewhere.bgra\nC\t{}/index\n\t{}/output-1.bgra\nno tab\n",
            elsewhere.display(),
            dir.display(),
            dir.display(),
            dir.display()
        ),
    )
    .unwrap();
    backdrops.release();
    for output in ["A", "B", "C", ""] {
        assert!(backdrops.picture(output).is_none(), "{output}");
    }
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_fifo_is_never_opened_for_reading_a_wait() {
    let parent = scratch_dir("fifo");
    let fifo = parent.join("pipe");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo,
        FileType::Fifo,
        Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    assert!(read_checked(&fifo, 1024).is_none());
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn the_watch_wakes_for_a_new_index_and_not_otherwise() {
    let parent = scratch_dir("watch");
    let name = OsString::from("scootbg-test.backdrop");
    let dir = parent.join(&name);
    let mut backdrops = Backdrops::at(parent.clone(), name.clone(), 0);
    assert!(backdrops.fd().is_some(), "inotify is available here");
    assert!(!backdrops.service(), "nothing happened");
    // scootbg starts: the directory appears, then its index.
    publish(&dir, "DP-1", &file((400, 200), (40, 20), |_, _| [1, 1, 1]));
    assert!(backdrops.service());
    assert_eq!(backdrops.picture("DP-1").unwrap().center(), [1, 1, 1, 255]);
    // An unrelated file in the runtime directory says nothing.
    fs::write(parent.join("other.sock"), b"").unwrap();
    assert!(!backdrops.service());
    // A new wallpaper: the picture and then the index are renamed in.
    publish(&dir, "DP-1", &file((400, 200), (40, 20), |_, _| [2, 2, 2]));
    assert!(backdrops.service());
    assert_eq!(backdrops.picture("DP-1").unwrap().center(), [2, 2, 2, 255]);
    // scootbg restarts: the directory goes and comes back.
    fs::remove_dir_all(&dir).unwrap();
    assert!(backdrops.service());
    assert!(backdrops.picture("DP-1").is_none());
    publish(&dir, "DP-1", &file((400, 200), (40, 20), |_, _| [3, 3, 3]));
    assert!(backdrops.service());
    assert_eq!(backdrops.picture("DP-1").unwrap().center(), [3, 3, 3, 255]);
    assert!(!backdrops.service(), "and quiet again");
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn the_directory_name_follows_scootbg_s() {
    assert_eq!(
        dir_name(Some(OsStr::new("wayland-1"))).unwrap(),
        "scootbg-wayland-1.backdrop"
    );
    assert_eq!(
        dir_name(Some(OsStr::new("/run/user/1/way land"))).unwrap(),
        "scootbg-way_land.backdrop"
    );
    assert_eq!(dir_name(None).unwrap(), "scootbg-wayland-0.backdrop");
}

#[test]
fn a_blur_softens_a_horizontal_edge_too() {
    let mut edge = Picture::parse(&file((400, 200), (40, 20), |_, y| {
        if y < 10 { [0; 3] } else { [255; 3] }
    }))
    .unwrap();
    // 30 logical px over 400 on 40 px: radius 3, on both axes.
    edge.blur(30);
    let column: Vec<u8> = (0..20).map(|y| edge.pixels[(y * 40 + 7) * 4 + 1]).collect();
    assert!(column.windows(2).all(|p| p[0] <= p[1]), "{column:?}");
    assert!(column[9] > 0 && column[10] < 255, "a ramp: {column:?}");
    assert_eq!((column[0], column[19]), (0, 255));
}

/// The bilinear sample of `picture` at picture coordinates `(u, v)` (the
/// first pixel's center at 0.5), the slow, direct way.
fn reference(picture: &Picture, u: f32, v: f32) -> [u8; 3] {
    let (w, h) = picture.dims();
    let at = |x: u32, y: u32, c: usize| f32::from(picture.pixels[((y * w + x) * 4) as usize + c]);
    let u = (u - 0.5).clamp(0.0, (w - 1) as f32);
    let v = (v - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (u.floor() as u32, v.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (u - x0 as f32, v - y0 as f32);
    let mut out = [0; 3];
    for (c, slot) in out.iter_mut().enumerate() {
        let top = at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx;
        let bottom = at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx;
        *slot = (top * (1.0 - fy) + bottom * fy).round() as u8;
    }
    out
}

#[test]
fn the_separable_paint_is_the_bilinear_sample() {
    let mut noise = 0x2545_f491_u32;
    let mut next = move || {
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (noise >> 24) as u8
    };
    let picture =
        Picture::parse(&file((400, 200), (40, 20), |_, _| [next(), next(), next()])).unwrap();
    let (w, h) = (90, 50);
    let mut buffer = pixels(w, h);
    let mut canvas = Canvas::new(&mut buffer, w, h).unwrap();
    let place = Place {
        x: 37.5,
        y: 12.25,
        scale: 1.5,
    };
    let rect = Rect {
        x: 3,
        y: 2,
        width: 80,
        height: 44,
    };
    picture.paint_rounded(&mut canvas, rect, 0, place, None, &mut Scratch::default());
    let mut worst = 0;
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            // Device pixel centers to picture coordinates: 40 / 400 picture
            // pixels per logical pixel on both axes.
            let u = (place.x + (x as f32 + 0.5) / place.scale) * 40.0 / 400.0;
            let v = (place.y + (y as f32 + 0.5) / place.scale) * 20.0 / 200.0;
            let want = reference(&picture, u, v);
            let got = at(&buffer, w, x, y);
            assert_eq!(got[3], 255);
            for c in 0..3 {
                worst = worst.max(want[c].abs_diff(got[c]));
            }
        }
    }
    // 8-bit weights against float: a level, rarely two.
    assert!(worst <= 2, "off by {worst}");
}
