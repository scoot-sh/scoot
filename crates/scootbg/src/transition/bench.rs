//! Transition frame costs, per kind and size: an `#[ignore]`d test, run
//! by hand in a release build:
//!
//! ```sh
//! cargo test --release -p scootbg -- \
//!     --ignored --nocapture --test-threads 1 transition::bench
//! ```
//!
//! Each kind blends 30 frames at 1920×1080 and 3840×2160 between two
//! gradients (so every pixel moves), reporting the median milliseconds
//! per frame and the damage rects of a mid frame. The record these
//! numbers went into is `docs/scootbg/README.md` (the transition rows of
//! "Measured so far").
//!
//! The field kinds (bloom, curtain, dawn, dusk, feathered wipe and grow)
//! draw the same 30 frames the way the daemon does: two buffers in
//! rotation, each redrawing only the tiles that changed since it was last
//! drawn. Each also reports its worst frame drawn from nothing (`full`),
//! the field's build (once per change, on the loop) and the light's
//! (once per image, on the worker).

use std::time::Instant;

use super::field::{Field, Light, Src};
use super::{Easing, Kind, Spec, Sweep, blend_row, damage};

fn spec(kind: Kind) -> Spec {
    Spec {
        kind,
        duration_ms: 500,
        easing: Easing::Linear,
        angle_deg: 30.0,
        pos: Some((0.3, 0.7)),
        feather: None,
        glow: None,
    }
}

/// Old and new buffers of `dims`, distinct gradients, plus scratch.
fn buffers(dims: (u32, u32)) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let len = dims.0 as usize * dims.1 as usize * 4;
    let mut old = vec![0u8; len];
    let mut new = vec![0u8; len];
    for y in 0..dims.1 {
        for x in 0..dims.0 {
            let o = (y as usize * dims.0 as usize + x as usize) * 4;
            old[o] = (x % 256) as u8;
            old[o + 1] = (y % 256) as u8;
            old[o + 2] = ((x + y) % 256) as u8;
            old[o + 3] = 0xff;
            new[o] = (255 - x % 256) as u8;
            new[o + 1] = (255 - y % 256) as u8;
            new[o + 2] = ((x * y) % 256) as u8;
            new[o + 3] = 0xff;
        }
    }
    (old, new, vec![0u8; len])
}

fn ms_per_frame(kind: Kind, dims: (u32, u32)) -> f64 {
    let (old, new, mut out) = buffers(dims);
    let row_len = dims.0 as usize * 4;
    let mut times: Vec<f64> = Vec::with_capacity(30);
    // eased progresses across the transition, as the driver renders them.
    for frame in 0..30 {
        let eased = (f64::from(frame) + 1.0) / 31.0;
        let sweep = Sweep::new(&spec(kind), eased, dims);
        let start = Instant::now();
        for y in 0..dims.1 {
            let o = y as usize * row_len;
            blend_row(
                &sweep,
                y,
                &old[o..o + row_len],
                &new[o..o + row_len],
                &mut out[o..o + row_len],
            );
        }
        std::hint::black_box(&out);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn median(mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// The field kind's medians: per frame (two buffers in rotation), per
/// frame drawn from nothing, the field's build and the light's, and the
/// damage rects of a mid frame.
fn field_ms(
    spec: &Spec,
    dims: (u32, u32),
    old: &[u8],
    new: &[u8],
) -> (f64, f64, f64, f64, u8, u64) {
    let stride = dims.0 as usize * 4;
    let mut light_times = Vec::with_capacity(5);
    let mut light = None;
    for _ in 0..5 {
        let start = Instant::now();
        light = Light::of_xrgb(new, dims, stride);
        light_times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let mut build_times = Vec::with_capacity(5);
    let mut field = None;
    for _ in 0..5 {
        let start = Instant::now();
        field = Field::build(spec, dims, light.as_ref());
        build_times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let mut field = field.expect("a field kind");
    let mut outs = [vec![0u8; old.len()], vec![0u8; old.len()]];
    let mut since = [None, None];
    let mut times = Vec::with_capacity(30);
    let mut fulls = Vec::with_capacity(30);
    let mut scratch = vec![0u8; old.len()];
    let mut bands = Vec::with_capacity(30);
    // The frames as the daemon draws them, then (separately, so neither
    // evicts the other's cache) each frame drawn from nothing.
    for frame in 0..30_u32 {
        let eased = (f64::from(frame) + 1.0) / 31.0;
        let front = field.front(eased);
        let b = frame as usize % 2;
        let start = Instant::now();
        let band = field.render(
            front,
            since[b],
            Src::Full(old),
            Src::Full(new),
            &mut outs[b],
        );
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        bands.push(band);
        since[b] = Some(front);
        std::hint::black_box(&outs);
    }
    for frame in 0..30_u32 {
        let front = field.front((f64::from(frame) + 1.0) / 31.0);
        let start = Instant::now();
        field.render(front, None, Src::Full(old), Src::Full(new), &mut scratch);
        fulls.push(start.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(&scratch);
    }
    let rects = field.damage(field.front(0.4), field.front(0.5)).n;
    let worst = fulls.iter().copied().fold(0.0, f64::max);
    bands.sort_unstable();
    (
        median(times),
        worst,
        median(build_times),
        median(light_times),
        rects,
        bands[bands.len() / 2],
    )
}

/// A shipped look's wallpaper at `dims` (nearest, cover), as `XRGB8888`:
/// a real picture's light for the field kinds. `None` when the file is not
/// there.
fn wallpaper(look: &str, dims: (u32, u32)) -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../looks")
        .join(look)
        .join("wallpaper.webp");
    let decoded =
        crate::image::decode::decode_file(&path, crate::color::Color { r: 0, g: 0, b: 0 }).ok()?;
    let (sw, sh) = (decoded.width as f64, decoded.height as f64);
    let scale = (f64::from(dims.0) / sw).max(f64::from(dims.1) / sh);
    let (ox, oy) = (
        (sw * scale - f64::from(dims.0)) / 2.0,
        (sh * scale - f64::from(dims.1)) / 2.0,
    );
    let mut out = vec![0u8; dims.0 as usize * dims.1 as usize * 4];
    for y in 0..dims.1 {
        let sy = (((f64::from(y) + oy) / scale) as usize).min(decoded.height as usize - 1);
        for x in 0..dims.0 {
            let sx = (((f64::from(x) + ox) / scale) as usize).min(decoded.width as usize - 1);
            let i = (sy * decoded.width as usize + sx) * 3;
            let o = (y as usize * dims.0 as usize + x as usize) * 4;
            out[o..o + 4].copy_from_slice(&[
                decoded.rgb[i + 2],
                decoded.rgb[i + 1],
                decoded.rgb[i],
                0xff,
            ]);
        }
    }
    Some(out)
}

#[test]
#[ignore = "a benchmark: run by hand in a release build, see the module docs"]
fn field_frames() {
    let glow = crate::color::Color {
        r: 0xfd,
        g: 0x8c,
        b: 0x60,
    };
    for dims in [(1920, 1080), (3840, 2160)] {
        for kind in [
            Kind::Bloom,
            Kind::Curtain,
            Kind::Dawn,
            Kind::Dusk,
            Kind::Wipe,
            Kind::Grow,
        ] {
            let spec = Spec {
                feather: None,
                glow: Some(glow),
                pos: if kind == Kind::Bloom {
                    None
                } else {
                    Some((0.3, 0.7))
                },
                angle_deg: if kind == Kind::Curtain { 90.0 } else { 30.0 },
                ..spec(kind)
            };
            let (old, gradient, _) = buffers(dims);
            let real = wallpaper("afterglow", dims);
            for (picture, new) in [("gradient", Some(gradient)), ("afterglow", real)] {
                let Some(new) = new else {
                    continue;
                };
                let (frame, full, build, light, rects, band) = field_ms(&spec, dims, &old, &new);
                println!(
                    "{kind:?} (field, into {picture}) {}x{}: {frame:.2} ms/frame, {full:.2} ms \
                     worst full frame, {build:.2} ms field, {light:.2} ms light, {rects} damage \
                     rects, {band} px blended",
                    dims.0, dims.1,
                );
            }
        }
    }
}

#[test]
#[ignore = "a benchmark: run by hand in a release build, see the module docs"]
fn frames() {
    for dims in [(1920, 1080), (3840, 2160)] {
        // The sweep path: a fade, and a hard (feather 0) wipe and grow.
        for kind in [Kind::Fade, Kind::Wipe, Kind::Grow] {
            let ms = ms_per_frame(kind, dims);
            let rects = damage(kind, 0.4, 0.5, dims, 30.0, (0.3, 0.7));
            println!(
                "{kind:?} {}x{}: {ms:.2} ms/frame, {} damage rects",
                dims.0, dims.1, rects.n,
            );
        }
    }
}
