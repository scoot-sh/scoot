use std::ffi::OsStr;
use std::path::Path;

use super::*;

#[test]
fn the_display_name_follows_scootbg() {
    assert_eq!(display_name(None).as_deref(), Some("wayland-0"));
    assert_eq!(
        display_name(Some(OsStr::new("wayland-1"))).as_deref(),
        Some("wayland-1")
    );
    assert_eq!(
        display_name(Some(OsStr::new("/run/x/wayland 2"))).as_deref(),
        Some("wayland_2")
    );
    assert_eq!(display_name(Some(OsStr::new("/run/x/"))), None);
}

#[test]
fn the_index_names_only_files_in_its_directory() {
    let dir = Path::new("/run/user/1/scootbg-w.lockscreen");
    let index = "DP-1\t/run/user/1/scootbg-w.lockscreen/output-3.png\nHDMI-A-1\t/etc/passwd\n\tnameless\nbroken line\n";
    assert_eq!(
        picture_for(dir, index, Some("DP-1")).as_deref(),
        Some(Path::new("/run/user/1/scootbg-w.lockscreen/output-3.png"))
    );
    assert_eq!(
        picture_for(dir, index, Some("HDMI-A-1")),
        None,
        "outside the dir"
    );
    assert_eq!(picture_for(dir, index, Some("eDP-1")), None);
    // No output name: only an index with one picture answers.
    assert_eq!(picture_for(dir, index, None), None);
    let one = "DP-1\t/run/user/1/scootbg-w.lockscreen/output-3.png\n";
    assert!(picture_for(dir, one, None).is_some());
    assert_eq!(picture_for(dir, "", None), None);
}

#[test]
fn no_picture_is_the_fill_at_full_strength() {
    let fill = Color {
        r: 10,
        g: 20,
        b: 30,
    };
    let mut px = vec![0u8; 4 * 4 * 4];
    let at = Placement {
        output: (100.0, 100.0),
        x: 0.0,
        y: 0.0,
    };
    compose(None, at, fill, 200, &mut px, 4, 4);
    assert!(px.chunks(4).all(|p| p == [30, 20, 10, 255]));
    // A buffer too short is left alone, not a panic.
    let mut short = vec![7u8; 3];
    compose(None, at, fill, 200, &mut short, 4, 4);
    assert_eq!(short, [7, 7, 7]);
}

#[test]
fn a_picture_is_upscaled_under_the_tint() {
    // A 2×1 picture: black left, white right.
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0, 0, 0, 255, 255, 255]).unwrap();
    }
    let picture = scootui::icon::image::decode(&png).expect("decodes");
    let fill = Color { r: 0, g: 0, b: 0 };
    let mut px = vec![0u8; 8 * 4];
    let at = Placement {
        output: (8.0, 1.0),
        x: 0.0,
        y: 0.0,
    };
    compose(Some(&picture), at, fill, 0, &mut px, 8, 1);
    assert_eq!(&px[..4], &[0, 0, 0, 255]);
    assert_eq!(&px[28..], &[255, 255, 255, 255]);
    // Fully tinted: the fill alone.
    compose(Some(&picture), at, fill, 255, &mut px, 8, 1);
    assert!(px.chunks(4).all(|p| p == [0, 0, 0, 255]));
}

/// The backdrop's cost, once per open, size or look: `cargo test --release
/// -p scootlaunch -- --ignored --nocapture the_backdrop_compose_costs`.
#[test]
#[ignore = "a benchmark: run it in release with --nocapture"]
fn the_backdrop_compose_costs() {
    let (w, h) = (1024u32, 576u32);
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let data: Vec<u8> = (0..w * h * 3).map(|i| (i % 251) as u8).collect();
        writer.write_image_data(&data).unwrap();
    }
    let picture = scootui::icon::image::decode(&png).expect("a picture");
    let fill = Color {
        r: 10,
        g: 20,
        b: 30,
    };
    for (out, pane) in [
        ((1920.0, 1080.0), (1896u32, 413u32)),
        ((3840.0, 2160.0), (3792, 826)),
    ] {
        let at = Placement {
            output: out,
            x: 12.0,
            y: 50.0,
        };
        let mut px = vec![0u8; pane.0 as usize * pane.1 as usize * 4];
        let start = std::time::Instant::now();
        for _ in 0..10 {
            compose(Some(&picture), at, fill, 200, &mut px, pane.0, pane.1);
        }
        println!(
            "compose {}x{}: {:?} each",
            pane.0,
            pane.1,
            start.elapsed() / 10
        );
    }
}

#[test]
fn the_fixed_point_upscale_matches_a_float_bilinear() {
    // A 7×5 picture of unrelated values, placed off the origin, against
    // the textbook float bilinear: within a level or two everywhere.
    let (w, h) = (7u32, 5u32);
    let rgb: Vec<u8> = (0..w * h * 3)
        .map(|i| ((i * 97 + 13) % 256) as u8)
        .collect();
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&rgb).unwrap();
    }
    let picture = scootui::icon::image::decode(&png).expect("a picture");
    let at = Placement {
        output: (61.0, 37.0),
        x: 3.0,
        y: 4.0,
    };
    let fill = Color {
        r: 200,
        g: 40,
        b: 90,
    };
    let (pw, ph) = (50u32, 30u32);
    let mut px = vec![0u8; (pw * ph * 4) as usize];
    let tint = 77u8;
    compose(Some(&picture), at, fill, tint, &mut px, pw, ph);
    let src = picture.pixels();
    let (sx, sy) = (f64::from(w) / at.output.0, f64::from(h) / at.output.1);
    let get = |x: usize, y: usize, k: usize| f64::from(src[(y * w as usize + x) * 4 + k]);
    let t = f64::from(tint) / 255.0;
    for y in 0..ph as usize {
        let fy = ((at.y + y as f64 + 0.5) * sy - 0.5).clamp(0.0, f64::from(h - 1));
        let (y0, ty) = (fy.floor() as usize, fy.fract());
        let y1 = (y0 + 1).min(h as usize - 1);
        for x in 0..pw as usize {
            let fx = ((at.x + x as f64 + 0.5) * sx - 0.5).clamp(0.0, f64::from(w - 1));
            let (x0, tx) = (fx.floor() as usize, fx.fract());
            let x1 = (x0 + 1).min(w as usize - 1);
            for (k, ink) in [(0, fill.b), (1, fill.g), (2, fill.r)] {
                let top = get(x0, y0, k) * (1.0 - tx) + get(x1, y0, k) * tx;
                let bottom = get(x0, y1, k) * (1.0 - tx) + get(x1, y1, k) * tx;
                let under = top * (1.0 - ty) + bottom * ty;
                let want = f64::from(ink) * t + under * (1.0 - t);
                let got = f64::from(px[(y * pw as usize + x) * 4 + k]);
                assert!(
                    (got - want).abs() <= 2.0,
                    "({x},{y}) channel {k}: {got} vs {want}"
                );
            }
            assert_eq!(px[(y * pw as usize + x) * 4 + 3], 255);
        }
    }
}
