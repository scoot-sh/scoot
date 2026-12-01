use scootui::color::Color;

use super::super::model::tests::look;
use super::*;

fn ppm(w: u32, h: u32) -> Vec<u8> {
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.extend(std::iter::repeat_n([200u8, 100, 50], (w * h) as usize).flatten());
    out
}

#[test]
fn a_pixel_map_parses_and_garbage_does_not() {
    let s = parse_ppm(&ppm(3, 2), 16).expect("parses");
    assert_eq!((s.width, s.height, s.rgb.len()), (3, 2, 18));
    assert_eq!(parse_ppm(&ppm(17, 2), 16), None, "past the edge");
    assert_eq!(parse_ppm(b"P5\n1 1\n255\n\0", 16), None);
    assert_eq!(parse_ppm(b"P6\n1 1\n65535\n\0\0\0\0\0\0", 16), None);
    assert_eq!(parse_ppm(b"P6\n0 1\n255\n", 16), None);
    let mut cut = ppm(3, 2);
    cut.pop();
    assert_eq!(parse_ppm(&cut, 16), None, "too few bytes");
    assert_eq!(parse_ppm(b"P6\n99999999999 1\n255\n", u32::MAX), None);
    assert_eq!(parse_ppm(b"", 16), None);
}

#[test]
fn cover_fills_and_crops_to_the_center() {
    // 4×1: red, green, green, blue; covering 2×2 crops the middle.
    let src = Sampled {
        width: 4,
        height: 1,
        rgb: vec![255, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0, 255],
    };
    let mut px = vec![0u8; 2 * 2 * 4];
    cover(Some(&src), Color { r: 0, g: 0, b: 0 }, &mut px, 2, 2);
    for p in px.chunks(4) {
        assert_eq!(p[3], 255);
        assert!(p[1] > p[0] && p[1] > p[2], "green from the middle: {p:?}");
    }
    let fill = Color { r: 1, g: 2, b: 3 };
    cover(None, fill, &mut px, 2, 2);
    assert!(px.chunks(4).all(|p| p == [3, 2, 1, 255]));
    // A broken source is the fill too, and a short buffer is left alone.
    let broken = Sampled {
        width: 9,
        height: 9,
        rgb: vec![0; 3],
    };
    cover(Some(&broken), fill, &mut px, 2, 2);
    assert!(px.chunks(4).all(|p| p == [3, 2, 1, 255]));
    let mut short = vec![9u8; 5];
    cover(Some(&src), fill, &mut short, 2, 2);
    assert_eq!(short, [9; 5]);
}

#[test]
fn the_miniature_fits_any_size() {
    let l = look("afterglow", "Afterglow");
    for (w, h) in [(244, 137), (488, 274), (40, 22), (2, 2), (1, 1)] {
        let s = shapes(&l, w, h);
        for r in [s.bar, s.term, s.music, s.browser] {
            assert!(
                r.x + r.width <= w.max(r.x + r.width) && r.width <= w,
                "{w}x{h}: {r:?}"
            );
        }
        let mut px = vec![0u8; (w * h * 4) as usize];
        chrome(&l, &mut px, w, h);
    }
    let s = shapes(&l, 244, 137);
    assert!(
        s.browser.x + s.browser.width < 244 * 3 / 4,
        "the right part shows the wallpaper"
    );
    assert!(s.term.y > s.bar.y + s.bar.height);
}

#[test]
fn the_cache_key_moves_with_the_file_and_the_size() {
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("w.webp");
    std::fs::write(&file, b"one").unwrap();
    let a = cache_file(dir.path(), &file, 256).expect("a key");
    assert_eq!(cache_file(dir.path(), &file, 256), Some(a.clone()));
    assert_ne!(cache_file(dir.path(), &file, 512), Some(a.clone()));
    std::fs::write(&file, b"longer now").unwrap();
    assert_ne!(cache_file(dir.path(), &file, 256), Some(a));
    assert_eq!(cache_file(dir.path(), &dir.path().join("gone"), 256), None);
}

#[test]
fn the_sampler_reads_its_cache_and_survives_no_scootbg() {
    let dir = tempfile::tempdir().expect("tmp");
    let cache = dir.path().join("cache");
    let file = dir.path().join("w.webp");
    std::fs::write(&file, b"x").unwrap();
    // No scootbg: an uncached file answers None, never hangs.
    let sampler = Sampler::spawn(None, Some(cache.clone())).expect("spawns");
    sampler.request(0, file.clone(), 16);
    let done = sampler
        .done
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("answers");
    assert_eq!((done.look, done.sampled.is_none()), (0, true));
    // A cached map is read without scootbg.
    let key = cache_file(&cache, &file, 16).expect("key");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(&key, ppm(4, 2)).unwrap();
    sampler.request(3, file, 16);
    let done = sampler
        .done
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("answers");
    assert_eq!(done.look, 3);
    assert_eq!(done.sampled.map(|s| (s.width, s.height)), Some((4, 2)));
    sampler.drain_wake();
}

#[test]
fn the_cache_is_pruned_to_its_bound() {
    let dir = tempfile::tempdir().expect("tmp");
    for i in 0..CACHE_KEEP + 5 {
        std::fs::write(dir.path().join(format!("{i:04}.ppm")), b"x").unwrap();
    }
    std::fs::write(dir.path().join("other.txt"), b"x").unwrap();
    prune(dir.path());
    let left = std::fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(left, CACHE_KEEP + 1, "the ppm files pruned, nothing else");
}
