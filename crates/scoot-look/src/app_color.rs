//! The color an app carries across the desktop: one stable hue per app
//! name, searched per look to a lightness that reads on that look's
//! surface.
//!
//! The one source of truth for app identity color. Everything that shows an
//! app draws from here (through `scootui::app_color`, which wraps these
//! byte triples in its `Color`): a notification's tile, halo and wash, the
//! notification center's groups, the launcher's letter tiles and selected
//! row. The design lab's `lab/src/tokens/app-color.ts` is the twin (same
//! hash, same table, same search, same gamut mapping), and
//! `lab/tests/signature.test.ts` reads this file to keep the two equal.
//!
//! Pure, like the rest of the crate, so the compositor and a future macOS
//! adapter can use it too. Colors are `[r, g, b]` sRGB bytes. Nothing here
//! allocates.

use crate::from_image::oklab::{
    hue_delta, linear_to_oklab, linear_to_srgb_byte, oklab_to_linear, srgb_to_linear, wrap_hue,
};

#[cfg(test)]
mod tests;

/// An sRGB color, red, green, blue.
pub type Rgb = [u8; 3];

/// The contrast the ink on an app's tile reaches (WCAG AA, normal text).
pub const ACCENT_CONTRAST: f64 = 4.5;
/// The contrast an app tile keeps against the surface it sits on (WCAG's
/// 3:1 for a graphical object).
pub const TILE_CONTRAST: f64 = 3.0;
/// The accent's OKLCH chroma: colorful enough to tell apps apart, quiet
/// enough to sit on any look.
pub const ACCENT_CHROMA: f64 = 0.14;

/// Hand-picked hues (OKLCH degrees) for apps a desktop shows most, so the
/// usual neighbors read apart at a glance (a hash put `foot`, `scoot` and
/// `claude` within 30° of each other). Matched on the [`app_key`],
/// ignoring ASCII case (`org.mozilla.firefox` is `firefox`). Every hue here is one of the [`HUE_STEPS`]
/// steps an unknown app can land on, so an unknown app either shares a
/// listed app's color exactly or sits at least 30° from every one, never a
/// near miss.
pub const KNOWN_HUES: [(&str, u32); 14] = [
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
    ("upower", 75),
    ("code", 165),
];

/// How many hue steps an app's hue lands in: 30° apart from
/// [`HUE_OFFSET`], so two apps either share a color or differ clearly,
/// never by a few degrees.
pub const HUE_STEPS: u32 = 12;
/// The first hue step, in degrees: 15, 45, ... 345.
pub const HUE_OFFSET: u32 = 15;

/// An app's tile color and the ink drawn on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppAccent {
    /// The tile, and the tint every app-colored element starts from.
    pub fill: Rgb,
    /// The ink on the tile: the look's foreground or its surface (a letter
    /// cut out of the tile), whichever reads better on `fill`.
    pub ink: Rgb,
}

impl AppAccent {
    /// `fill` with the better of `fg` and `surface` as its ink.
    pub fn on(fill: Rgb, fg: Rgb, surface: Rgb) -> Self {
        let ink = if ratio(fg, fill) >= ratio(surface, fill) {
            fg
        } else {
            surface
        };
        Self { fill, ink }
    }
}

/// The color an app carries on a look whose surface is `surface` and
/// foreground `fg`: `oklch(L, 0.14, hue)` with the hue from [`app_hue`],
/// stable across runs and machines and case-insensitive in ASCII. `L` is
/// the lightness nearest 0.60 (0.30 to 0.85 in 0.01 steps, nearer first,
/// the darker first on a tie) at which the tile reaches [`TILE_CONTRAST`]
/// on `surface` and the better of `fg` and `surface` reaches
/// [`ACCENT_CONTRAST`] on the tile. A look where no lightness meets both (a
/// mid-gray surface) gets the first candidate, with its better ink. `None`
/// for a name with nothing in it, which has no identity to color.
pub fn app_accent(app: &str, surface: Rgb, fg: Rgb) -> Option<AppAccent> {
    if app.trim().is_empty() {
        return None;
    }
    Some(accent_for_hue(app_hue(app), surface, fg))
}

/// The part of an app identity its color is keyed on. The trimmed name,
/// without a `.desktop` suffix, is read as a reverse-DNS id and keyed on its
/// last segment when it has no whitespace, at least three non-empty
/// dot-separated segments (what Flatpak requires of an app id) and a last
/// segment that starts with an ASCII letter: `org.gnome.Nautilus` and
/// `org.gnome.Nautilus.desktop` key on `Nautilus`, so they share a color
/// with `nautilus`. Anything else keys on the whole (stripped) name:
/// `Thunderbird 128.3` (whitespace), `Element.io`, `python3.12` and
/// `notes.txt` (two segments), `app.v2.10` (a numeric last segment).
/// Case is ignored by [`app_hue`], not changed here.
///
/// Callers pass the best identity they have: a launcher row its desktop
/// id, a window the desktop id its `app_id` maps to (else the `app_id`),
/// a notification its `desktop-entry` hint (else its app name), a run-mode
/// row its command name.
pub fn app_key(app: &str) -> &str {
    let name = app.trim();
    let stem = match name.len().checked_sub(".desktop".len()) {
        Some(cut)
            if cut > 0
                && name.is_char_boundary(cut)
                && name[cut..].eq_ignore_ascii_case(".desktop") =>
        {
            &name[..cut]
        }
        _ => name,
    };
    let reverse_dns = !stem.contains(char::is_whitespace)
        && stem.split('.').count() >= 3
        && stem.split('.').all(|segment| !segment.is_empty());
    match stem.rsplit('.').next() {
        Some(tail) if reverse_dns && tail.starts_with(|c: char| c.is_ascii_alphabetic()) => tail,
        _ => stem,
    }
}

/// An app's hue in OKLCH degrees, from its [`app_key`]: [`KNOWN_HUES`]
/// when the key is listed, else one of [`HUE_STEPS`] steps from
/// [`name_hash`] of the key. Always one of the steps
/// (`HUE_OFFSET + 30 k`), so [`hue_step`] indexes it.
pub fn app_hue(app: &str) -> u32 {
    let key = app_key(app);
    KNOWN_HUES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(key))
        .map_or_else(
            || (name_hash(key) % HUE_STEPS) * (360 / HUE_STEPS) + HUE_OFFSET,
            |(_, hue)| *hue,
        )
}

/// The step (0 to `HUE_STEPS - 1`) a hue from [`app_hue`] sits on: the
/// index a per-look table of the twelve accents is read at. A hue between
/// steps (none comes from [`app_hue`]) rounds down to the step below it.
pub fn hue_step(hue: u32) -> usize {
    let step = 360 / HUE_STEPS;
    ((hue % 360 + 360 - HUE_OFFSET) % 360 / step) as usize
}

/// The hue of step `index` (taken modulo [`HUE_STEPS`]), in degrees.
pub fn step_hue(index: usize) -> u32 {
    (index as u32 % HUE_STEPS) * (360 / HUE_STEPS) + HUE_OFFSET
}

/// [`app_accent`]'s search for one hue, any number of degrees (taken
/// modulo 360).
pub fn accent_for_hue(hue: u32, surface: Rgb, fg: Rgb) -> AppAccent {
    let hue = f64::from(hue % 360);
    let mut first = None;
    for step in 0..=60i32 {
        let k = (step + 1) / 2 * if step % 2 == 1 { -1 } else { 1 };
        let centi = 60 + k;
        if !(30..=85).contains(&centi) {
            continue;
        }
        let fill = oklch(f64::from(centi) / 100.0, ACCENT_CHROMA, hue);
        let accent = AppAccent::on(fill, fg, surface);
        if ratio(fill, surface) >= TILE_CONTRAST && ratio(accent.ink, fill) >= ACCENT_CONTRAST {
            return accent;
        }
        first.get_or_insert(accent);
    }
    // Step 0 is L 0.60, inside the range: `first` is always set.
    first.unwrap_or_else(|| AppAccent::on(oklch(0.6, ACCENT_CHROMA, hue), fg, surface))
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

/// OKLCH (`l` 0 to 1, `c` chroma, `h` degrees) as sRGB bytes, mapped
/// into gamut by lowering the chroma at fixed lightness and hue (24 steps
/// of bisection), as the lab's `oklchToHex` maps it.
pub fn oklch(l: f64, c: f64, h: f64) -> Rgb {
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
    rgb.map(linear_to_srgb_byte)
}

/// `accent` turned toward `hue` (OKLCH degrees) along the short arc by
/// `t` (0 the accent, 1 the hue itself), keeping the accent's own OKLCH
/// lightness and chroma: what a focused ring takes from its window's app
/// (`appearance.focus_ring_app_tint`). Rotating the hue rather than mixing
/// the two colors means the ring never passes through gray and keeps its
/// lightness, so its contrast against what it sits on hardly moves; only
/// where the turned hue cannot hold the accent's chroma at that lightness
/// does the gamut map ([`oklch`]) lower the chroma. `t` outside 0..=1 is
/// clamped and NaN is 0. A gray accent (no hue to turn) comes back gray,
/// and a hue that is not finite returns `accent` unchanged.
/// The lab's `rotateTowardHue` (`lab/src/tokens/app-color.ts`) is the twin.
pub fn rotate_toward_hue(accent: Rgb, hue: f64, t: f64) -> Rgb {
    if !hue.is_finite() {
        return accent;
    }
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let [l, a, b] = linear_to_oklab(
        srgb_to_linear(accent[0]),
        srgb_to_linear(accent[1]),
        srgb_to_linear(accent[2]),
    );
    let chroma = a.hypot(b);
    let from = wrap_hue(b.atan2(a).to_degrees());
    let turned = wrap_hue(from + hue_delta(from, wrap_hue(hue)) * t);
    oklch(l, chroma, turned)
}

/// `color` with its OKLCH chroma scaled by `k` (0 gray, 1 the color
/// itself), at its own lightness and hue: the focused ring's calmer color
/// (`shape.ring-chroma`). Lowering the chroma at fixed lightness keeps the
/// ring's contrast against what it sits on nearly where it was. `k` at or
/// above 1, or NaN, returns `color` unchanged (no round trip through
/// OKLCH); below 0 is 0. The lab's `scaleChroma`
/// (`lab/src/tokens/app-color.ts`) is the twin.
pub fn scale_chroma(color: Rgb, k: f64) -> Rgb {
    if k.is_nan() || k >= 1.0 {
        return color;
    }
    let [l, a, b] = linear_to_oklab(
        srgb_to_linear(color[0]),
        srgb_to_linear(color[1]),
        srgb_to_linear(color[2]),
    );
    let hue = wrap_hue(b.atan2(a).to_degrees());
    oklch(l, a.hypot(b) * k.max(0.0), hue)
}

/// WCAG relative luminance of sRGB bytes (0 black, 1 white).
pub fn luminance(rgb: Rgb) -> f64 {
    let channel = |byte: u8| {
        let c = f64::from(byte) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

/// WCAG contrast ratio of two sRGB colors (1 identical, 21 black on white).
pub fn ratio(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
