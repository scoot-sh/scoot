use super::*;

fn image(width: u32, height: u32, color: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.extend(color(x, y));
        }
    }
    Image {
        width,
        height,
        pixels,
    }
}

#[test]
fn a_flat_image_stays_its_color_at_the_outputs_shape() {
    for (w, h, out, small) in [
        (640, 400, (1920, 1080), (320, 180)),
        (400, 640, (1920, 1080), (320, 180)),
        (640, 400, (1080, 1920), (180, 320)),
        (3, 3, (1920, 1080), (3, 1)),
        (1, 1, (1, 4000), (1, 1)),
    ] {
        let picture = soften(&image(w, h, |_, _| [10, 20, 30, 255]), out).unwrap();
        assert_eq!((picture.width, picture.height), small, "{w}x{h} on {out:?}");
        assert!(picture.pixels.iter().all(|&p| p == 0xff1e_140a));
    }
}

#[test]
fn the_middle_is_kept_and_the_sides_are_cropped() {
    // Red, then green for the middle third, then red: a square output
    // sees only the middle.
    let wide = image(900, 300, |x, _| {
        if (300..600).contains(&x) {
            [0, 255, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    });
    let picture = soften(&wide, (500, 500)).unwrap();
    assert!(picture.pixels.iter().all(|&p| p == 0xff00_ff00));
}

#[test]
fn a_hard_edge_is_softened() {
    let halves = image(640, 360, |x, _| if x < 320 { [0; 4] } else { [255; 4] });
    let picture = soften(&halves, (1920, 1080)).unwrap();
    let row: Vec<u32> = picture.pixels[..320].iter().map(|p| p & 0xff).collect();
    assert_eq!((row[0], row[319]), (0, 255));
    assert!(row.windows(2).all(|w| w[0] <= w[1] && w[1] - w[0] < 24));
}

#[test]
fn nothing_to_show_is_none_not_a_panic() {
    let one = image(1, 1, |_, _| [0; 4]);
    assert!(soften(&one, (0, 10)).is_none());
    assert!(soften(&one, (10, 0)).is_none());
    let short = Image {
        width: 100,
        height: 100,
        pixels: vec![0; 16],
    };
    assert!(soften(&short, (10, 10)).is_none());
}
