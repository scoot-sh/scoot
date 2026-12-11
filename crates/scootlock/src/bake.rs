//! The bake: what is folded into an output's backdrop once, when its frame
//! is built, so no frame after pays for it. The scrim (the look's
//! `background` laid over the picture, a horizontal gradient for the
//! editorial layout, flat for hero), the contrast solver that raises it
//! where a busy picture would swallow the text, and the accent glow behind
//! the clock. Every number is the auth kit's (`scootui::surface::auth`,
//! twin of the lab's `lab/src/tokens/auth.ts`), so the lock screen and the
//! greeter share one backdrop.
//!
//! The solver judges what is actually drawn: each sample of the text
//! column is composited exactly as [`bake`] composites it (the scrim's
//! 8-bit blend, then the glow with its dither), and every ink of the
//! column is measured over it: the foreground (the time, the kicker, the
//! date, the name and the message) and the colon, mixed over the clock's
//! average the way `view::Inks` mixes it.
//!
//! When even [`SCRIM_CAP`] does not read (matte-ink's foreground over a
//! white picture reads 4.1:1 there), the text side takes high contrast's
//! alpha, [`SCRIM_HIGH_CONTRAST`], which every shipped look reads at over
//! any picture (pinned in the tests): legibility wins over the gradient.
//!
//! Pure over pixels: every function takes the scene as bytes.

use scootui::color::Color;
use scootui::surface::auth::{
    self, GLOW_DARK, GLOW_LIGHT, SCRIM_CAP, SCRIM_DARK, SCRIM_HIGH_CONTRAST, SCRIM_LIGHT,
    SCRIM_STEP, Scrim,
};

use crate::layout::{Glow, Layout, Rect, Side};

#[cfg(test)]
mod tests;

/// Small text needs this contrast over every pixel under it ...
pub const MIN_CONTRAST: f64 = 4.5;
/// ... and the clock's colon, large text, this.
pub const MIN_CONTRAST_LARGE: f64 = 3.0;
/// The solver asks this much more than the rule: it reads one pixel in
/// [`SAMPLE_STRIDE`] squared, and the glow's dither moves a pixel by one
/// step, so a pixel between samples may read a little lower.
const MARGIN: f64 = 0.05;
/// The colon's share of `foreground` over the backdrop.
pub const COLON_ALPHA: f32 = 0.7;
/// Device pixels between solver samples, each way.
const SAMPLE_STRIDE: u32 = 8;

/// The look's colors the bake uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub background: Color,
    pub foreground: Color,
    pub accent: Color,
}

/// Whether the look is dark: its background is darker than mid-grey.
pub fn is_dark(background: Color) -> bool {
    background.luminance() < 0.5
}

/// The scrim before the solver: editorial 140 → 64 (dark) or 77 → 26
/// (light) out of 255; hero flat at the text alpha.
pub fn base(dark: bool, side: Side) -> Scrim {
    let scrim = if dark { SCRIM_DARK } else { SCRIM_LIGHT };
    match side {
        Side::Center => Scrim {
            text: scrim.text,
            subject: scrim.text,
        },
        _ => scrim,
    }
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

/// How one scene is baked.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Plan {
    width: u32,
    side: Side,
    scrim: Scrim,
    high_contrast: bool,
    /// `None` under high contrast, with no clock, or a zero radius.
    glow: Option<Glow>,
    /// The glow's alpha at its center, 0 to 1.
    glow_alpha: f32,
    colors: Colors,
}

impl Plan {
    /// The scrim's weight (0..=256) over column `x`.
    fn weight(&self, x: u32) -> u32 {
        let alpha = if self.high_contrast {
            f32::from(SCRIM_HIGH_CONTRAST)
        } else if self.side == Side::Center || self.width == 0 {
            f32::from(self.scrim.text)
        } else {
            let fraction = (x as f32 + 0.5) / self.width as f32;
            let from_text = match self.side {
                Side::Right => 1.0 - fraction,
                _ => fraction,
            };
            auth::scrim_at(from_text * 1000.0, self.scrim)
        };
        (alpha.clamp(0.0, 255.0) / 255.0 * 256.0).round() as u32
    }

    /// The glow's alpha (0 to 1) at pixel `(x, y)`: 0 past its radius or
    /// with no glow. From [`falloff_table`] by the squared distance, so a
    /// pixel costs no square root.
    fn glow_at(&self, x: u32, y: u32) -> f32 {
        let Some(glow) = self.glow else {
            return 0.0;
        };
        let dx = x as f32 - glow.x as f32;
        let dy = y as f32 - glow.y as f32;
        let r = glow.radius as f32;
        let t = (dx * dx + dy * dy) / (r * r);
        // Past the radius, or NaN (a zero radius at the centre): no glow.
        if t.is_nan() || t >= 1.0 {
            return 0.0;
        }
        let at = (t * FALLOFF_STEPS as f32) as usize;
        self.glow_alpha * falloff_table().get(at).copied().unwrap_or(0.0)
    }

    /// What pixel `(x, y)` over `under` becomes with the scrim's `weight`
    /// for its column: the same arithmetic [`apply`] writes.
    fn composite(&self, under: Color, weight: u32, x: u32, y: u32) -> Color {
        let keep = 256 - weight.min(256);
        let bg = self.colors.background;
        let blend = |u: u8, o: u8| ((u32::from(u) * keep + u32::from(o) * (256 - keep)) >> 8) as u8;
        let scrimmed = Color {
            r: blend(under.r, bg.r),
            g: blend(under.g, bg.g),
            b: blend(under.b, bg.b),
        };
        let a = self.glow_at(x, y);
        if a <= 0.0 {
            return scrimmed;
        }
        // A few percent of accent over a flat backdrop is only a handful
        // of 8-bit steps: dithered, or it draws rings.
        let dither = bayer(x, y);
        let accent = self.colors.accent;
        let mix = |u: u8, o: u8| {
            let v = f32::from(u) * (1.0 - a) + f32::from(o) * a + dither;
            v.round().clamp(0.0, 255.0) as u8
        };
        Color {
            r: mix(scrimmed.r, accent.r),
            g: mix(scrimmed.g, accent.g),
            b: mix(scrimmed.b, accent.b),
        }
    }
}

/// Steps of [`falloff_table`] across the squared radius.
const FALLOFF_STEPS: usize = 4096;

/// The glow's falloff (`auth::glow_falloff`) at the start of each of
/// [`FALLOFF_STEPS`] even steps of the squared distance, 0 to the squared
/// radius: built once per process. One step near the center is 1/64 of
/// the radius, a change of under 1 % of the glow's alpha.
fn falloff_table() -> &'static [f32; FALLOFF_STEPS] {
    static TABLE: std::sync::OnceLock<[f32; FALLOFF_STEPS]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| auth::glow_falloff((i as f32 / FALLOFF_STEPS as f32).sqrt()))
    })
}

/// The pixel at `(x, y)` of a `width`-wide `XRGB8888` scene.
fn pixel(scene: &[u8], width: u32, (x, y): (u32, u32)) -> Option<Color> {
    let at = (y as usize)
        .checked_mul(width as usize)?
        .checked_add(x as usize)?
        .checked_mul(4)?;
    let px = scene.get(at..at.checked_add(4)?)?;
    Some(Color {
        r: px[2],
        g: px[1],
        b: px[0],
    })
}

/// The sample points of `rect` within a `width` x `height` scene: every
/// [`SAMPLE_STRIDE`] px from its corner (the grid `view::average` reads),
/// and with `edges` its last column and row too (the gradient brightens
/// toward the column's far edge).
fn grid(rect: Rect, (width, height): (u32, u32), edges: bool) -> impl Iterator<Item = (u32, u32)> {
    let rect = rect.clip(width, height);
    let steps = move |from: u32, to: u32| {
        let last = (edges && to > from).then(|| to - 1);
        (from..to)
            .step_by(SAMPLE_STRIDE as usize)
            .chain(last.filter(|l| !(l - from).is_multiple_of(SAMPLE_STRIDE)))
    };
    steps(rect.y, rect.bottom()).flat_map(move |y| steps(rect.x, rect.right()).map(move |x| (x, y)))
}

fn inside(rect: Rect, (x, y): (u32, u32)) -> bool {
    x >= rect.x && x < rect.right() && y >= rect.y && y < rect.bottom()
}

/// Bake `layout`'s backdrop into `scene` (`XRGB8888`, `width` x `height`,
/// rows packed): solve the scrim over the scene, lay it, then the glow.
/// Under `high_contrast`, a flat [`SCRIM_HIGH_CONTRAST`] scrim and no
/// glow. Returns the scrim the solver settled (the gradient's alphas; the
/// flat alpha under high contrast is [`SCRIM_HIGH_CONTRAST`]). Allocates
/// the solver's samples and one weight a column: once per bake, never per
/// frame.
pub fn bake(
    scene: &mut [u8],
    (width, height): (u32, u32),
    layout: &Layout,
    colors: Colors,
    high_contrast: bool,
) -> Scrim {
    let dark = is_dark(colors.background);
    let mut plan = Plan {
        width,
        side: layout.side,
        scrim: base(dark, layout.side),
        high_contrast,
        glow: layout.glow().filter(|g| g.radius > 0 && !high_contrast),
        glow_alpha: f32::from(if dark { GLOW_DARK } else { GLOW_LIGHT }) / 255.0,
        colors,
    };
    if width == 0 || height == 0 {
        return plan.scrim;
    }
    if !high_contrast {
        plan.scrim.text = solve(scene, (width, height), layout, &plan);
    }
    apply(scene, (width, height), &plan);
    plan.scrim
}

/// The text alpha: the base raised in [`SCRIM_STEP`]s until every ink of
/// the column reads its ratio (plus [`MARGIN`]) over every sample, up to
/// [`SCRIM_CAP`]; past it, [`SCRIM_HIGH_CONTRAST`]. The subject's alpha is
/// never raised.
fn solve(scene: &[u8], (width, height): (u32, u32), layout: &Layout, plan: &Plan) -> u8 {
    let sample = |at: (u32, u32)| Some((at, pixel(scene, width, at)?));
    // The glow's center is read too: the glow is strongest there, and the
    // grid can step over it.
    let center = plan
        .glow
        .map(|g| (g.x, g.y))
        .filter(|&at| inside(layout.column.clip(width, height), at));
    let column: Vec<((u32, u32), Color)> = grid(layout.column, (width, height), true)
        .chain(grid(layout.time_ink(), (width, height), true))
        .chain(center)
        .filter_map(sample)
        .collect();
    let clock: Vec<((u32, u32), Color)> = grid(layout.clock, (width, height), false)
        .filter_map(sample)
        .collect();
    let mut trial = *plan;
    let mut text = plan.scrim.text;
    loop {
        trial.scrim.text = text;
        if reads(&trial, layout, &column, &clock) {
            return text;
        }
        if text >= SCRIM_CAP {
            return SCRIM_HIGH_CONTRAST;
        }
        text = text.saturating_add(SCRIM_STEP).min(SCRIM_CAP);
    }
}

/// Whether every ink reads over every column sample under `plan`.
fn reads(
    plan: &Plan,
    layout: &Layout,
    column: &[((u32, u32), Color)],
    clock: &[((u32, u32), Color)],
) -> bool {
    let composite =
        |&((x, y), under): &((u32, u32), Color)| plan.composite(under, plan.weight(x), x, y);
    let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
    for c in clock.iter().map(composite) {
        r += u64::from(c.r);
        g += u64::from(c.g);
        b += u64::from(c.b);
    }
    let n = clock.len().max(1) as u64;
    let average = Color {
        r: (r / n) as u8,
        g: (g / n) as u8,
        b: (b / n) as u8,
    };
    let fg = plan.colors.foreground;
    let colon = over(average, fg, COLON_ALPHA);
    let colon_at = layout.time_ink();
    column.iter().all(|sample| {
        let under = composite(sample);
        let ok = |ink: Color, need: f64| ink.contrast_ratio(under) >= need + MARGIN;
        ok(fg, MIN_CONTRAST) && (!inside(colon_at, sample.0) || ok(colon, MIN_CONTRAST_LARGE))
    })
}

/// Lay `plan`'s scrim, then its glow, over the scene.
fn apply(scene: &mut [u8], (width, height): (u32, u32), plan: &Plan) {
    let stride = width as usize * 4;
    // One weight per column: the gradient is horizontal, so every row
    // reuses the table.
    let weights: Vec<u32> = (0..width).map(|x| plan.weight(x)).collect();
    let bg = plan.colors.background;
    let (br, bgg, bb) = (u32::from(bg.r), u32::from(bg.g), u32::from(bg.b));
    for row in scene.chunks_exact_mut(stride).take(height as usize) {
        for (px, &w) in row.as_chunks_mut::<4>().0.iter_mut().zip(&weights) {
            let keep = 256 - w;
            px[0] = ((u32::from(px[0]) * keep + bb * w) >> 8) as u8;
            px[1] = ((u32::from(px[1]) * keep + bgg * w) >> 8) as u8;
            px[2] = ((u32::from(px[2]) * keep + br * w) >> 8) as u8;
            px[3] = 0xff;
        }
    }
    let Some(glow) = plan.glow else {
        return;
    };
    // Only the glow's square is visited; the scrim is already in each
    // pixel, so it composites with weight 0.
    let y0 = glow.y.saturating_sub(glow.radius).min(height);
    let y1 = glow.y.saturating_add(glow.radius).min(height);
    let r = f64::from(glow.radius);
    for y in y0..y1 {
        // The circle's span on this row, a pixel wider each way.
        let dy = f64::from(y) - f64::from(glow.y);
        let half = (r * r - dy * dy).max(0.0).sqrt().ceil() as u32 + 1;
        let x0 = glow.x.saturating_sub(half).min(width);
        let x1 = glow.x.saturating_add(half).min(width);
        let row = y as usize * stride;
        let Some(pixels) = scene.get_mut(row + x0 as usize * 4..row + x1 as usize * 4) else {
            continue;
        };
        for (x, px) in (x0..x1).zip(pixels.as_chunks_mut::<4>().0) {
            let under = Color {
                r: px[2],
                g: px[1],
                b: px[0],
            };
            let c = plan.composite(under, 0, x, y);
            px[..3].copy_from_slice(&[c.b, c.g, c.r]);
        }
    }
}

/// A 4x4 ordered-dither offset for pixel `(x, y)`, in `[-0.5, 0.5)`.
fn bayer(x: u32, y: u32) -> f32 {
    const M: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    f32::from(M[(y & 3) as usize][(x & 3) as usize]) / 16.0 - 0.5
}
