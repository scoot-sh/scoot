//! Card styles and typography: the accent marker, the pill outline, the
//! per-app accent color, and the summary's weight and spacing.
//!
//! Sizes are logical pixels, like every other length in the stack. The popup
//! draws them at the compositor's scale (`view::dev`): a 3 px stripe is 3
//! device pixels at 1x and 6 at 2x.
//!
//! Everything here is read once with the look and applied at layout, never
//! per frame.

use scootui::color::Color;

/// The pill's corner radius, in logical pixels, before the card cuts it
/// back to half its own height (`effective_radius`). A card at most
/// twice this tall is a true pill; a taller one keeps these round ends
/// rather than growing a corner so wide the text runs out of the shape.
pub const PILL_RADIUS: u32 = 36;
/// The extra room, in logical pixels, a pill keeps between its curved
/// ends and the content (text, progress bar, buttons) on each side.
pub const PILL_INSET: u32 = 8;
/// The default summary weight: medium (550), drawn in the family's medium
/// face, else its bold face (what a summary drew before the medium face).
pub const DEFAULT_TITLE_WEIGHT: u16 = 550;
/// The accent marker's stripe, in logical pixels.
pub const STRIPE_PX: u32 = 3;
/// The dot's diameter, in logical pixels.
pub const DOT_PX: u32 = 8;
/// The gap between the dot and the app name, in logical pixels.
pub const DOT_GAP: u32 = 6;
/// The contrast text on an app accent reaches (WCAG AA, normal text).
pub const ACCENT_CONTRAST: f64 = 4.5;

/// The accent marker on a card (`card.mark`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardMark {
    /// No marker: the default.
    #[default]
    None,
    /// A [`STRIPE_PX`] bar down the leading edge, inside the border.
    Stripe,
    /// A dot before the app name on the meta line.
    Dot,
    /// The tile every card's header already has: accepted so older looks
    /// keep validating, and draws nothing more.
    Badge,
}

impl CardMark {
    /// The marker a `card.mark` value names, if it names one.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "stripe" => Some(Self::Stripe),
            "dot" => Some(Self::Dot),
            "badge" => Some(Self::Badge),
            _ => None,
        }
    }
}

/// The card's outline (`card.shape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardShape {
    /// The config file's `radius`, else the look's: the default.
    #[default]
    Rounded,
    /// Ends rounded to half the card's height ([`PILL_RADIUS`] at most).
    Pill,
}

impl CardShape {
    /// The shape a `card.shape` value names, if it names one.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "rounded" => Some(Self::Rounded),
            "pill" => Some(Self::Pill),
            _ => None,
        }
    }
}

/// How many times the summary's bold runs are struck, 1 px apart, when the
/// text has no bold face: `title.weight` 100 to 500 is one (regular), 501 to
/// 700 two (bold: what a summary always was), 701 to 900 three. With a bold
/// face the face is the second strike: 501 to 700 draw the bold face once,
/// 701 to 900 draw it twice, 1 px apart.
/// The face the summary draws in at `title.weight`: 501 to 650 the medium
/// face ([`Face::Medium`], which is the bold face when the family has no
/// medium one), 651 and up the bold face. At 500 and under the summary has
/// no weight to draw ([`title_strikes`] is 1 and no run is bold).
pub fn title_face(weight: u16) -> scootui::text::Face {
    match weight {
        0..=650 => scootui::text::Face::Medium,
        _ => scootui::text::Face::Bold,
    }
}

pub fn title_strikes(weight: u16) -> u8 {
    match weight {
        0..=500 => 1,
        501..=700 => 2,
        _ => 3,
    }
}

/// An app's tile color and the ink its letter is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accent {
    /// The tile, the stripe or dot, and the first button's tint.
    pub fill: Color,
    /// The letter on the tile: the look's foreground, or the card surface
    /// (a letter cut out of the tile), whichever reads better on `fill`.
    pub ink: Color,
}

impl Accent {
    /// `fill` with the better of `fg` and `surface` as its ink.
    pub fn on(fill: Color, fg: Color, surface: Color) -> Self {
        let ink = if fg.contrast_ratio(fill) >= surface.contrast_ratio(fill) {
            fg
        } else {
            surface
        };
        Self { fill, ink }
    }
}

/// The accent's OKLCH chroma: colorful enough to tell apps apart, quiet
/// enough to sit on any look.
pub const ACCENT_CHROMA: f64 = 0.14;
/// The contrast an app tile keeps against the card surface (WCAG's 3:1
/// for a graphical object).
pub const TILE_CONTRAST: f64 = 3.0;

/// The color an app's cards carry, from its name: `oklch(L, 0.14, hue)`
/// with the hue from [`app_hue`], stable across runs and machines and
/// case-insensitive in ASCII. `L` is the lightness nearest 0.60 (0.30 to
/// 0.85 in 0.01 steps, nearer first, the darker first on a tie) at which
/// the tile reaches [`TILE_CONTRAST`] on `surface` and the better of `fg`
/// and `surface` reaches [`ACCENT_CONTRAST`] on the tile. A look where no
/// lightness meets both (a mid-gray card) gets the first candidate, with
/// its better ink. `None` for a name with nothing in it, which has no
/// identity to color.
///
/// Computed once per card at layout, never per frame. The design lab's
/// `cardAccent` (`lab/src/tokens/notify.ts`) is the twin: same hash,
/// same search, same gamut mapping (`scoot_look`'s OKLab).
pub fn app_accent(app: &str, surface: Color, fg: Color) -> Option<Accent> {
    if app.trim().is_empty() {
        return None;
    }
    Some(accent_for_hue(app_hue(app), surface, fg))
}

/// Hand-picked hues (OKLCH degrees) for apps a desktop shows most, so the
/// usual neighbors in a stack read apart at a glance (a hash put `foot`,
/// `scoot` and `claude` within 30° of each other). Matched on the trimmed,
/// ASCII-lowercased name, or its last dot-separated part
/// (`org.mozilla.firefox`). Every hue here is one of the [`HUE_STEPS`]
/// steps an unknown app can land on, so an unknown app either shares a
/// listed app's color exactly or sits at least 30° from every one, never a
/// near miss.
pub const KNOWN_HUES: [(&str, u32); 16] = [
    ("foot", 345),
    ("kitty", 345),
    ("alacritty", 345),
    ("wezterm", 345),
    ("scoot", 285),
    ("scootnotify", 285),
    ("claude", 45),
    ("firefox", 15),
    ("thunderbird", 255),
    ("slack", 315),
    ("discord", 225),
    ("spotify", 135),
    ("signal", 195),
    ("upower", 75),
    ("notify-send", 165),
    ("code", 225),
];

/// How many hue steps an unknown app's hash lands in: 30° apart from
/// [`HUE_OFFSET`], so two apps either share a color or differ clearly,
/// never by a few degrees.
pub const HUE_STEPS: u32 = 12;
/// The first hue step, in degrees: 15, 45, ... 345.
pub const HUE_OFFSET: u32 = 15;

/// An app's hue in OKLCH degrees: [`KNOWN_HUES`] when it is listed, else
/// one of [`HUE_STEPS`] steps from [`name_hash`].
pub fn app_hue(app: &str) -> u32 {
    let name = app.trim();
    let tail = name.rsplit('.').next().unwrap_or(name);
    KNOWN_HUES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name) || known.eq_ignore_ascii_case(tail))
        .map_or_else(
            || (name_hash(app) % HUE_STEPS) * (360 / HUE_STEPS) + HUE_OFFSET,
            |(_, hue)| *hue,
        )
}

/// [`app_accent`]'s search for one hue, 0 to 359 degrees.
pub fn accent_for_hue(hue: u32, surface: Color, fg: Color) -> Accent {
    let hue = f64::from(hue % 360);
    let mut first = None;
    for step in 0..=60i32 {
        let k = (step + 1) / 2 * if step % 2 == 1 { -1 } else { 1 };
        let centi = 60 + k;
        if !(30..=85).contains(&centi) {
            continue;
        }
        let fill = oklch(f64::from(centi) / 100.0, ACCENT_CHROMA, hue);
        let accent = Accent::on(fill, fg, surface);
        if fill.contrast_ratio(surface) >= TILE_CONTRAST
            && accent.ink.contrast_ratio(fill) >= ACCENT_CONTRAST
        {
            return accent;
        }
        first.get_or_insert(accent);
    }
    // Step 0 is L 0.60, inside the range: `first` is always set.
    first.unwrap_or_else(|| Accent::on(oklch(0.6, ACCENT_CHROMA, hue), fg, surface))
}

/// FNV-1a (32-bit) over the name's trimmed, ASCII-lowercased bytes, then
/// murmur3's `fmix32` finalizer: FNV alone leaves short, similar names
/// (`app1`, `app2`) in neighboring low bits, and the hue is read from
/// those. 32-bit so the lab's twin needs only `Math.imul`.
pub fn name_hash(name: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.trim().bytes() {
        hash ^= u32::from(byte.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x85eb_ca6b);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0xc2b2_ae35);
    hash ^ (hash >> 16)
}

/// OKLCH (`l` 0 to 1, `c` chroma, `h` degrees) as an sRGB color, mapped
/// into gamut by lowering the chroma at fixed lightness and hue (24 steps
/// of bisection), as the lab's `oklchToHex` maps it.
pub fn oklch(l: f64, c: f64, h: f64) -> Color {
    use scoot_look::from_image::oklab::{linear_to_srgb_byte, oklab_to_linear};
    let l = l.clamp(0.0, 1.0);
    let rad = h * std::f64::consts::PI / 180.0;
    let at = |chroma: f64| oklab_to_linear(l, chroma * rad.cos(), chroma * rad.sin());
    let inside = |rgb: [f64; 3]| rgb.iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v));
    let mut rgb = at(c);
    if !inside(rgb) {
        let (mut lo, mut hi) = (0.0, c);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if inside(at(mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        rgb = at(lo);
    }
    Color {
        r: linear_to_srgb_byte(rgb[0]),
        g: linear_to_srgb_byte(rgb[1]),
        b: linear_to_srgb_byte(rgb[2]),
    }
}

#[cfg(test)]
mod tests;
