//! The bake: what is folded into an output's backdrop once, when its scene
//! is built, so no frame after pays for it. The scrim (the look's
//! `background` laid over the picture, a horizontal gradient for the
//! editorial layout, flat for hero), the contrast solver that raises it
//! where a busy picture would swallow the text, and the accent glow behind
//! the text column (spec: "Colors", "Scrim", "Cost").
//!
//! Pure over pixels: every function takes the scene as bytes.

use scootui::color::Color;

use crate::layout::{Rect, Side};

#[cfg(test)]
mod tests;

/// The text needs this contrast over every sampled pixel.
pub const MIN_CONTRAST: f64 = 4.5;
/// The solver's step and ceiling.
const STEP: f32 = 0.05;
const MAX_TEXT_ALPHA: f32 = 0.8;
/// Device pixels between solver samples, each way.
const SAMPLE_STRIDE: u32 = 8;

/// The scrim's two alphas: on the text side and on the subject side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scrim {
    pub text: f32,
    pub subject: f32,
}

/// Whether the look is dark: its background is darker than mid-grey.
pub fn is_dark(background: Color) -> bool {
    background.luminance() < 0.5
}

/// The scrim before the solver: editorial 0.55 → 0.25 (dark) or
/// 0.30 → 0.10 (light); hero flat at the text alpha.
pub fn base(dark: bool, side: Side) -> Scrim {
    let (text, subject) = if dark { (0.55, 0.25) } else { (0.30, 0.10) };
    match side {
        Side::Center => Scrim {
            text,
            subject: text,
        },
        _ => Scrim { text, subject },
    }
}

/// The scrim's alpha at `fraction` of the width from the text side:
/// the text alpha to 0.38, 60 % of the way at 0.55, the subject alpha
/// from 0.72, linear between.
pub fn alpha_at(fraction: f32, scrim: Scrim) -> f32 {
    let mid = scrim.text + 0.6 * (scrim.subject - scrim.text);
    let f = fraction.clamp(0.0, 1.0);
    if f <= 0.38 {
        scrim.text
    } else if f <= 0.55 {
        lerp(scrim.text, mid, (f - 0.38) / 0.17)
    } else if f <= 0.72 {
        lerp(mid, scrim.subject, (f - 0.55) / 0.17)
    } else {
        scrim.subject
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The pixel at byte offset `at` of an `XRGB8888` scene.
fn pixel(scene: &[u8], at: usize) -> Option<Color> {
    let px = scene.get(at..at + 4)?;
    Some(Color {
        r: px[2],
        g: px[1],
        b: px[0],
    })
}

/// `under` with `over` laid on it at `alpha` (0 to 1).
pub fn over(under: Color, over: Color, alpha: f32) -> Color {
    let a = alpha.clamp(0.0, 1.0);
    let mix = |u: u8, o: u8| (f32::from(u) * (1.0 - a) + f32::from(o) * a).round() as u8;
    Color {
        r: mix(under.r, over.r),
        g: mix(under.g, over.g),
        b: mix(under.b, over.b),
    }
}

/// Raise `scrim` until `foreground` reaches [`MIN_CONTRAST`] over every
/// sampled pixel of `column` (in a `width`-wide scene, before the scrim),
/// in 0.05 steps, capped at 0.8; the subject side rises by the same
/// amount and never above the text side.
pub fn solve(
    scene: &[u8],
    width: u32,
    column: Rect,
    foreground: Color,
    background: Color,
    scrim: Scrim,
) -> Scrim {
    let stride = width as usize * 4;
    let reads = |alpha: f32| {
        let mut y = column.y;
        while y < column.bottom() {
            let mut x = column.x;
            while x < column.right() {
                let at = y as usize * stride + x as usize * 4;
                if let Some(under) = pixel(scene, at)
                    && foreground.contrast_ratio(over(under, background, alpha)) < MIN_CONTRAST
                {
                    return false;
                }
                x = x.saturating_add(SAMPLE_STRIDE);
            }
            y = y.saturating_add(SAMPLE_STRIDE);
        }
        true
    };
    let mut text = scrim.text;
    while text < MAX_TEXT_ALPHA - 1e-4 && !reads(text) {
        text = (text + STEP).min(MAX_TEXT_ALPHA);
    }
    let raised = text - scrim.text;
    Scrim {
        text,
        subject: (scrim.subject + raised).min(text),
    }
}

/// Lay the scrim over a `width` x `height` scene: `background` at the
/// gradient's alpha per column (`side` is where the text is; hero is
/// flat).
pub fn apply_scrim(
    scene: &mut [u8],
    width: u32,
    height: u32,
    side: Side,
    scrim: Scrim,
    background: Color,
) {
    if width == 0 {
        return;
    }
    let stride = width as usize * 4;
    // One weight per column (0..=256), computed once per bake: the
    // gradient is horizontal, so every row reuses the table. A bake-time
    // allocation (one weight a column), never a frame-time one.
    let weights: Vec<u32> = (0..width)
        .map(|x| {
            let fraction = (x as f32 + 0.5) / width as f32;
            let from_text = match side {
                Side::Right => 1.0 - fraction,
                _ => fraction,
            };
            let alpha = match side {
                Side::Center => scrim.text,
                _ => alpha_at(from_text, scrim),
            };
            (alpha.clamp(0.0, 1.0) * 256.0).round() as u32
        })
        .collect();
    let (br, bg, bb) = (
        u32::from(background.r),
        u32::from(background.g),
        u32::from(background.b),
    );
    for row in scene.chunks_exact_mut(stride).take(height as usize) {
        for (px, &w) in row.as_chunks_mut::<4>().0.iter_mut().zip(&weights) {
            let keep = 256 - w;
            px[0] = ((u32::from(px[0]) * keep + bb * w) >> 8) as u8;
            px[1] = ((u32::from(px[1]) * keep + bg * w) >> 8) as u8;
            px[2] = ((u32::from(px[2]) * keep + br * w) >> 8) as u8;
            px[3] = 0xff;
        }
    }
}

/// A soft radial glow of `color` at up to `alpha` (0 to 1), centered on
/// `center` with `radius` device px, falling off smoothly to nothing.
pub fn glow(
    scene: &mut [u8],
    width: u32,
    height: u32,
    center: (u32, u32),
    radius: u32,
    color: Color,
    alpha: f32,
) {
    if radius == 0 || width == 0 {
        return;
    }
    let stride = width as usize * 4;
    let x0 = center.0.saturating_sub(radius);
    let x1 = center.0.saturating_add(radius).min(width);
    let y0 = center.1.saturating_sub(radius);
    let y1 = center.1.saturating_add(radius).min(height);
    let r = radius as f32;
    for y in y0..y1 {
        let dy = y as f32 - center.1 as f32;
        for x in x0..x1 {
            let dx = x as f32 - center.0 as f32;
            let d = (dx * dx + dy * dy).sqrt() / r;
            if d >= 1.0 {
                continue;
            }
            // Smooth: 1 at the center, 0 at the edge, flat-shouldered.
            let t = 1.0 - d;
            let a = alpha * t * t * (3.0 - 2.0 * t);
            let at = y as usize * stride + x as usize * 4;
            // A few percent of accent over a flat backdrop is only a
            // handful of 8-bit steps: dithered, or it draws rings.
            let dither = bayer(x, y);
            if let Some(px) = scene.get_mut(at..at + 4) {
                let mix = |under: u8, over: u8| {
                    let v = f32::from(under) * (1.0 - a) + f32::from(over) * a + dither;
                    v.round().clamp(0.0, 255.0) as u8
                };
                px[0] = mix(px[0], color.b);
                px[1] = mix(px[1], color.g);
                px[2] = mix(px[2], color.r);
                px[3] = 0xff;
            }
        }
    }
}

/// A 4x4 ordered-dither offset for pixel `(x, y)`, in `[-0.5, 0.5)`.
fn bayer(x: u32, y: u32) -> f32 {
    const M: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    f32::from(M[(y & 3) as usize][(x & 3) as usize]) / 16.0 - 0.5
}
