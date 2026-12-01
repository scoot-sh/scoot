use super::*;

fn solid(width: u32, height: u32, color: Color) -> Vec<u8> {
    let px = [color.b, color.g, color.r, 0xff];
    px.repeat(width as usize * height as usize)
}

const DARK: Color = Color {
    r: 0x14,
    g: 0x16,
    b: 0x15,
};
const LIGHT: Color = Color {
    r: 0xf1,
    g: 0xef,
    b: 0xea,
};

#[test]
fn the_base_scrim_follows_polarity_and_layout() {
    assert_eq!(
        base(true, Side::Left),
        Scrim {
            text: 0.55,
            subject: 0.25
        }
    );
    assert_eq!(
        base(false, Side::Right),
        Scrim {
            text: 0.30,
            subject: 0.10
        }
    );
    assert_eq!(
        base(true, Side::Center),
        Scrim {
            text: 0.55,
            subject: 0.55
        }
    );
    assert!(is_dark(DARK));
    assert!(!is_dark(LIGHT));
}

#[test]
fn the_gradient_holds_then_falls_through_its_stops() {
    let s = Scrim {
        text: 0.55,
        subject: 0.25,
    };
    assert_eq!(alpha_at(0.0, s), 0.55);
    assert_eq!(alpha_at(0.38, s), 0.55);
    assert!((alpha_at(0.55, s) - 0.37).abs() < 1e-4);
    assert!((alpha_at(0.72, s) - 0.25).abs() < 1e-4);
    assert_eq!(alpha_at(1.0, s), 0.25);
    assert_eq!(alpha_at(-3.0, s), 0.55);
    assert_eq!(alpha_at(f32::NAN.max(2.0), s), 0.25);
    let mut last = 1.0;
    for i in 0..=100 {
        let a = alpha_at(i as f32 / 100.0, s);
        assert!(a <= last + 1e-6, "monotone");
        last = a;
    }
}

#[test]
fn the_solver_keeps_the_base_over_a_calm_dark_picture() {
    let scene = solid(64, 64, DARK);
    let column = Rect {
        x: 0,
        y: 0,
        w: 64,
        h: 64,
    };
    let s = solve(&scene, 64, column, LIGHT, DARK, base(true, Side::Left));
    assert_eq!(s, base(true, Side::Left));
}

#[test]
fn the_solver_raises_the_scrim_over_a_bright_picture_and_caps_it() {
    let white = Color {
        r: 255,
        g: 255,
        b: 255,
    };
    let scene = solid(64, 64, white);
    let column = Rect {
        x: 0,
        y: 0,
        w: 64,
        h: 64,
    };
    let start = base(true, Side::Left);
    let s = solve(&scene, 64, column, LIGHT, DARK, start);
    assert!(s.text > start.text);
    assert!(s.text <= 0.8 + 1e-4);
    assert!((s.subject - start.subject - (s.text - start.text)).abs() < 1e-4);
    assert!(s.subject <= s.text);
    // White text over white can never reach 4.5:1: the cap holds.
    let s = solve(&scene, 64, column, white, white, start);
    assert!((s.text - 0.8).abs() < 1e-4);
}

#[test]
fn the_solver_reads_nothing_outside_the_scene() {
    let scene = solid(8, 8, DARK);
    let column = Rect {
        x: 4,
        y: 4,
        w: 1000,
        h: 1000,
    };
    let s = solve(&scene, 8, column, LIGHT, DARK, base(true, Side::Left));
    assert_eq!(s, base(true, Side::Left));
}

#[test]
fn the_scrim_darkens_toward_the_background_by_side() {
    let white = Color {
        r: 255,
        g: 255,
        b: 255,
    };
    let mut scene = solid(100, 2, white);
    apply_scrim(
        &mut scene,
        100,
        2,
        Side::Left,
        Scrim {
            text: 0.5,
            subject: 0.0,
        },
        Color { r: 0, g: 0, b: 0 },
    );
    // Left (text side) is darker than right.
    assert!(scene[0] < scene[99 * 4]);
    assert!((scene[0] as i32 - 128).abs() <= 1);
    assert_eq!(scene[99 * 4], 255);
    let mut mirrored = solid(100, 2, white);
    apply_scrim(
        &mut mirrored,
        100,
        2,
        Side::Right,
        Scrim {
            text: 0.5,
            subject: 0.0,
        },
        Color { r: 0, g: 0, b: 0 },
    );
    assert!(mirrored[0] > mirrored[99 * 4]);
    // Hero is flat.
    let mut flat = solid(100, 1, white);
    apply_scrim(
        &mut flat,
        100,
        1,
        Side::Center,
        Scrim {
            text: 0.5,
            subject: 0.5,
        },
        Color { r: 0, g: 0, b: 0 },
    );
    assert_eq!(flat[0], flat[99 * 4]);
    // Short buffers and zero widths do nothing rather than panic.
    apply_scrim(
        &mut [],
        0,
        10,
        Side::Left,
        Scrim {
            text: 0.5,
            subject: 0.0,
        },
        white,
    );
    apply_scrim(
        &mut [0u8; 3],
        10,
        10,
        Side::Left,
        Scrim {
            text: 0.5,
            subject: 0.0,
        },
        white,
    );
}

#[test]
fn the_glow_is_strongest_at_its_center_and_stays_in_bounds() {
    let mut scene = solid(50, 50, Color { r: 0, g: 0, b: 0 });
    let accent = Color { r: 255, g: 0, b: 0 };
    glow(&mut scene, 50, 50, (25, 25), 20, accent, 0.5);
    let red = |x: usize, y: usize| scene[(y * 50 + x) * 4 + 2];
    assert!(red(25, 25) > red(35, 25));
    assert_eq!(red(0, 0), 0);
    assert!(red(25, 25) <= 128);
    // At the edge of the buffer and with a huge radius: no panic.
    glow(&mut scene, 50, 50, (49, 49), 10_000, accent, 0.1);
    glow(&mut scene, 50, 50, (0, 0), 0, accent, 0.1);
}
