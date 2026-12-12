//! A job for an image with aspects (`crate::aspect`): each size draws
//! the file nearest its shape, each file decoded once; a missing or broken
//! aspect file draws the image itself, never failing the job.

use std::path::{Path, PathBuf};

use super::work;
use crate::aspect::{Candidates, parse_list};
use crate::color::Color;
use crate::image::render::Look;
use crate::image::{Filter, Mode, samples};
use crate::jobs::Target;
use crate::outputs::{OutputId, Outputs};
use crate::wallpaper::Image;

const RED: [u8; 3] = [220, 30, 30];
const BLUE: [u8; 3] = [30, 30, 220];
const GREEN: [u8; 3] = [30, 200, 30];

fn ids(n: usize) -> Vec<OutputId> {
    let mut outputs: Outputs<()> = Outputs::default();
    (0..n).map(|i| outputs.add(i as u32, |_| ())).collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sbg-aspect-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A solid PNG of `rgb`, `width` × `height`.
fn solid(path: &Path, width: u32, height: u32, rgb: [u8; 3]) {
    let data: Vec<u8> = (0..width * height).flat_map(|_| rgb).collect();
    std::fs::write(
        path,
        samples::png(
            width,
            height,
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            &data,
            None,
        ),
    )
    .unwrap();
}

fn image(path: &Path) -> Image {
    Image {
        path: path.to_str().unwrap().into(),
        look: Look {
            mode: Mode::Fill,
            fill: Color { r: 0, g: 0, b: 0 },
            filter: Filter::Lanczos3,
        },
        animate: true,
        serial: 1,
        fetch: None,
    }
}

/// What a job drew: each size, with its buffer or why not.
type Drawn = [((u32, u32), Result<super::Drawn, String>)];

/// The middle pixel of the buffer drawn at `dims`, as RGB.
fn middle(done: &Drawn, dims: (u32, u32)) -> [u8; 3] {
    let (_, drawn) = done
        .iter()
        .find(|(d, _)| *d == dims)
        .unwrap_or_else(|| panic!("no buffer at {dims:?}"));
    let buffer = &drawn.as_ref().expect("drawn").buffer;
    let stride = buffer.geometry().stride as usize;
    let at = (dims.1 as usize / 2) * stride + (dims.0 as usize / 2) * 4;
    let px = &buffer.pixels()[at..at + 4];
    // XRGB8888, little-endian: B, G, R, X.
    [px[2], px[1], px[0]]
}

fn near(got: [u8; 3], want: [u8; 3]) -> bool {
    got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 4)
}

fn targets(dims: &[(u32, u32)]) -> Vec<Target> {
    ids(dims.len())
        .into_iter()
        .zip(dims)
        .map(|(output, &dims)| Target { output, dims })
        .collect()
}

#[test]
fn each_output_draws_the_file_nearest_its_shape() {
    let dir = scratch("nearest");
    let base = dir.join("wallpaper.png");
    solid(&base, 32, 18, RED);
    solid(&dir.join("wallpaper.21x9.png"), 42, 18, BLUE);
    solid(&dir.join("wallpaper.9x16.png"), 18, 32, GREEN);
    let list = parse_list("16:9,21:9,9:16").unwrap();
    let candidates = Candidates::new(base.to_str().unwrap(), &list);
    let done = work(
        &image(&base),
        &targets(&[(160, 90), (210, 90), (90, 160), (160, 90)]),
        Some(&candidates),
    )
    .unwrap();
    assert_eq!(done.len(), 3, "one buffer per size");
    assert!(
        near(middle(&done, (160, 90)), RED),
        "16:9: the image itself"
    );
    assert!(near(middle(&done, (210, 90)), BLUE), "21:9: its file");
    assert!(near(middle(&done, (90, 160)), GREEN), "9:16: its file");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_or_broken_aspect_file_draws_the_image_itself() {
    let dir = scratch("fallback");
    let base = dir.join("wallpaper.png");
    solid(&base, 32, 18, RED);
    // No 21x9 file at all; a 9x16 one that is not an image.
    std::fs::write(dir.join("wallpaper.9x16.png"), "not a picture").unwrap();
    let list = parse_list("16:9,21:9,9:16").unwrap();
    let candidates = Candidates::new(base.to_str().unwrap(), &list);
    let done = work(
        &image(&base),
        &targets(&[(210, 90), (90, 160)]),
        Some(&candidates),
    )
    .expect("never an error while the image itself draws");
    assert!(near(middle(&done, (210, 90)), RED), "missing: the image");
    assert!(near(middle(&done, (90, 160)), RED), "broken: the image");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_aspect_file_draws_without_decoding_the_image_itself() {
    // Every target takes the 21:9 file: the image itself is never opened
    // (here it is not even there), so each file is decoded only when a
    // size needs it.
    let dir = scratch("only");
    let base = dir.join("wallpaper.png");
    solid(&dir.join("wallpaper.21x9.png"), 42, 18, BLUE);
    let list = parse_list("16:9,21:9").unwrap();
    let candidates = Candidates::new(base.to_str().unwrap(), &list);
    let done = work(
        &image(&base),
        &targets(&[(210, 90), (420, 180)]),
        Some(&candidates),
    )
    .unwrap();
    assert!(near(middle(&done, (210, 90)), BLUE));
    assert!(near(middle(&done, (420, 180)), BLUE));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn with_no_targets_the_image_itself_is_still_checked() {
    // A `set` before any output is configured decodes to know whether it
    // can be shown: the image itself, as without aspects.
    let dir = scratch("none");
    let base = dir.join("wallpaper.png");
    solid(&dir.join("wallpaper.21x9.png"), 42, 18, BLUE);
    let list = parse_list("16:9,21:9").unwrap();
    let candidates = Candidates::new(base.to_str().unwrap(), &list);
    assert!(work(&image(&base), &[], Some(&candidates)).is_err());
    solid(&base, 32, 18, RED);
    assert!(
        work(&image(&base), &[], Some(&candidates))
            .unwrap()
            .is_empty()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
