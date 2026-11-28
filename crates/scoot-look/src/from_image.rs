//! A whole look from a wallpaper's pixels: `scoot look new NAME
//! --from-image PATH`.
//!
//! Pure by contract, like the rest of this crate: the caller decodes the
//! image and downsamples it (`scootbg sample-image` does both, EXIF
//! orientation applied, to at most [`MAX_SIDE`] pixels on the long edge),
//! and hands over the pixels; this module never sees a file format other
//! than the raw `P6` pixel map ([`parse_ppm`]). The same pixels always give
//! the same look, byte for byte: the clustering is integer arithmetic, and
//! every choice after it breaks ties by a fixed order.
//!
//! The steps:
//!
//! 1. Every pixel to quantized OKLab ([`oklab::quantize`]), weighted by
//!    where the wallpaper shows on a scoot desktop ([`cluster::weight`]:
//!    the bar band most, the edges next, the center that windows cover
//!    least).
//! 2. At most [`cluster::K`] clusters: median cut, then k-means.
//! 3. Polarity from the weighted mean lightness ([`LIGHT_MEAN`]), unless
//!    the caller forces it.
//! 4. The roles ([`palette::roles`]), each walked in OKLCH lightness until
//!    every pair `contrast::check` refuses a shipped look on passes, the
//!    `[state]` ladder's included; the accent is the cluster with the best
//!    chroma × weight that can be made to pass while keeping its hue and
//!    at least [`palette::ACCENT_MIN_CHROMA`].
//! 5. Sixteen terminal colors ([`terminal::colors`]).
//! 6. The bar band's local lightness spread ([`BarBand`]): a busy band
//!    warns.
//!
//! [`build`] runs all of it, writes `look.toml`, and re-checks the text it
//! wrote through the real pipeline (parse, resolve, `contrast::check` as a
//! shipped look): a look that would not validate is an error, never
//! output.

use std::collections::BTreeMap;

use crate::schema::{Origin, Polarity};

pub mod cluster;
pub mod oklab;
pub mod palette;
pub mod terminal;

pub use palette::{AccentSource, Roles};

/// The longest edge, in pixels, of the pixels handed in.
pub const MAX_SIDE: u32 = 256;
/// The largest pixel map [`parse_ppm`] is handed: 256 × 256 pixels plus
/// a header.
pub const MAX_PPM_BYTES: usize = (MAX_SIDE as usize) * (MAX_SIDE as usize) * 3 + 32;
/// The bar opacity a complete look (no `--base`) is written with.
pub const BAR_OPACITY: f64 = 0.9;
/// The bar's opacity as scootbar draws it: an `[apps.scootbar]
/// "bar.opacity"` override wins over `[opacity] bar` (as the rendered bar
/// fragment merges them).
pub fn effective_bar_opacity(look: &crate::ResolvedLook) -> f64 {
    let over = look
        .apps
        .get("scootbar")
        .and_then(|keys| keys.get("bar.opacity"))
        .and_then(|value| match value {
            toml::Value::Float(f) => Some(*f),
            toml::Value::Integer(i) => Some(*i as f64),
            _ => None,
        });
    over.unwrap_or(look.opacity.bar)
}

/// A light look when the weighted mean OKLab lightness is at least this
/// (out of [`oklab::SCALE`]): 0.66, a little lighter than mid gray, since
/// a dark desktop is the safer default for a mixed image.
pub const LIGHT_MEAN: i64 = 6600;
/// The bar band is measured in windows this many columns wide (3 % of a
/// 256-wide sample, about 60 px of a 1920 px screen).
pub const BAR_WINDOW: u32 = 8;
/// The bar band is busy past this local spread of OKLab lightness (the
/// root mean variance inside each window): text on a translucent bar over
/// it stops reading evenly. Detail (rays, foliage, window frames) raises
/// it; one broad edge (a silhouette against the sky) or a smooth gradient
/// barely does. Among real wallpapers, the retired moonrise look's night sky
/// measures 0.03 and radial-burst's rays 0.18.
pub const BUSY_LOCAL: f64 = 0.06;

/// Downsampled pixels: `width × height`, 3 bytes each, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

impl Image {
    /// Refuses a zero side, a side past [`MAX_SIDE`], or a buffer that is
    /// not exactly `width × height × 3` bytes.
    pub fn new(width: u32, height: u32, rgb: Vec<u8>) -> Result<Self, String> {
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(format!(
                "a {width}x{height} image: each side must be 1 to {MAX_SIDE} pixels (downsample it first)"
            ));
        }
        let want = width as usize * height as usize * 3;
        if rgb.len() != want {
            return Err(format!(
                "a {width}x{height} image needs {want} bytes of RGB, not {}",
                rgb.len()
            ));
        }
        Ok(Self { width, height, rgb })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn rgb(&self) -> &[u8] {
        &self.rgb
    }
}

/// Reads a binary pixel map: `P6`, the width, the height and `255`, each
/// after whitespace, then exactly one whitespace byte and the pixels.
/// Comments, other maxvals and trailing bytes refuse (this is an
/// interchange format between two of scoot's own tools, not a general
/// reader).
pub fn parse_ppm(bytes: &[u8]) -> Result<Image, String> {
    let rest = bytes
        .strip_prefix(b"P6")
        .ok_or("not a binary pixel map (no `P6` header)")?;
    let mut pos = 0;
    let mut field = |what: &str| -> Result<u32, String> {
        let start = pos;
        while rest.get(pos).is_some_and(u8::is_ascii_whitespace) {
            pos += 1;
        }
        if pos == start {
            return Err(format!("pixel map: no whitespace before the {what}"));
        }
        let digits = pos;
        while rest.get(pos).is_some_and(u8::is_ascii_digit) && pos - digits < 6 {
            pos += 1;
        }
        std::str::from_utf8(&rest[digits..pos])
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| format!("pixel map: the {what} is not a number"))
    };
    let width = field("width")?;
    let height = field("height")?;
    let maxval = field("maximum value")?;
    if maxval != 255 {
        return Err(format!("pixel map: maximum value {maxval}, not 255"));
    }
    if !rest.get(pos).is_some_and(u8::is_ascii_whitespace) {
        return Err("pixel map: no whitespace after the header".to_owned());
    }
    Image::new(width, height, rest[pos + 1..].to_vec())
}

/// The bar band's lightness spread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarBand {
    /// Rows measured (the top [`cluster::BAR_PERCENT`] %).
    pub rows: u32,
    /// Standard deviation of OKLab `L` over the whole band, 0 to 0.5.
    pub stdev: f64,
    /// The local spread: the root of the mean variance of `L` inside each
    /// [`BAR_WINDOW`]-column window of the band.
    pub local: f64,
    /// `local` past [`BUSY_LOCAL`].
    pub busy: bool,
}

/// Exact `n·Σl² − (Σl)²` over integer lightness, then the variance as a
/// float. For at most 256 × 11 pixels of `L` ≤ 10000 every product stays
/// under 2^53, so both ports compute the same float from it.
fn variance(n: i64, sum: i64, sum_sq: i64) -> f64 {
    if n == 0 {
        return 0.0;
    }
    (n * sum_sq - sum * sum) as f64 / (n * n) as f64
}

/// Measures the top [`cluster::BAR_PERCENT`] % of `labs` (row by row,
/// `w` wide).
fn bar_band(labs: &[[i32; 3]], w: u32, h: u32) -> BarBand {
    let rows = cluster::band(h, cluster::BAR_PERCENT);
    let windows = w.div_ceil(BAR_WINDOW) as usize;
    let mut stats = vec![(0i64, 0i64, 0i64); windows];
    let (mut n, mut s, mut sq) = (0i64, 0i64, 0i64);
    for y in 0..rows.min(h) {
        for x in 0..w {
            let Some(lab) = labs.get(y as usize * w as usize + x as usize) else {
                continue;
            };
            let l = i64::from(lab[0]);
            n += 1;
            s += l;
            sq += l * l;
            if let Some(win) = stats.get_mut((x / BAR_WINDOW) as usize) {
                win.0 += 1;
                win.1 += l;
                win.2 += l * l;
            }
        }
    }
    let mut mean_var = 0.0;
    for &(wn, ws, wsq) in &stats {
        mean_var += variance(wn, ws, wsq);
    }
    if windows > 0 {
        mean_var /= windows as f64;
    }
    let local = mean_var.sqrt() / oklab::SCALE;
    BarBand {
        rows,
        stdev: variance(n, s, sq).sqrt() / oklab::SCALE,
        local,
        busy: local > BUSY_LOCAL,
    }
}

/// Everything generated from one image.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub polarity: Polarity,
    /// Whether the polarity came from the image (not forced).
    pub polarity_from_image: bool,
    /// The weighted mean OKLab lightness, 0 to 1.
    pub mean_lightness: f64,
    pub roles: Roles,
    pub terminal: [String; 16],
    pub bar: BarBand,
    /// The clusters as `#rrggbb` and their share of the weight, heaviest
    /// first.
    pub clusters: Vec<(String, f64)>,
}

/// Generates the palette from `image`; `polarity` forces dark or light.
pub fn generate(image: &Image, polarity: Option<Polarity>) -> Generated {
    let (w, h) = (image.width, image.height);
    let n = w as usize * h as usize;
    let mut labs = Vec::with_capacity(n);
    let mut weights = Vec::with_capacity(n);
    let (mut sum_wl, mut sum_w) = (0i64, 0i64);
    for (i, px) in image.rgb.as_chunks::<3>().0.iter().enumerate() {
        let (x, y) = ((i % w as usize) as u32, (i / w as usize) as u32);
        let lab = oklab::quantize(px[0], px[1], px[2]);
        let weight = cluster::weight(x, y, w, h);
        sum_wl += i64::from(weight) * i64::from(lab[0]);
        sum_w += i64::from(weight);
        labs.push(lab);
        weights.push(weight);
    }
    let clusters = cluster::cluster(&labs, &weights);
    let from_image = if sum_wl >= sum_w * LIGHT_MEAN {
        Polarity::Light
    } else {
        Polarity::Dark
    };
    let polarity_from_image = polarity.is_none();
    let polarity = polarity.unwrap_or(from_image);
    let dark = polarity == Polarity::Dark;
    let roles = palette::roles(&clusters, dark);
    let terminal = terminal::colors(&clusters, &roles, dark);
    let bar = bar_band(&labs, w, h);
    let total: u64 = clusters.iter().map(|c| c.weight).sum::<u64>().max(1);
    Generated {
        polarity,
        polarity_from_image,
        mean_lightness: if sum_w > 0 {
            sum_wl as f64 / sum_w as f64 / oklab::SCALE
        } else {
            0.0
        },
        terminal,
        bar,
        clusters: clusters
            .iter()
            .map(|c| {
                (
                    oklab::to_hex(oklab::Lch::from_quantized(c.lab)).0,
                    c.weight as f64 / total as f64,
                )
            })
            .collect(),
        roles,
    }
}

/// A designed look the generated one extends (`--base`): its name, the
/// base resolved, and the catalog's sources to resolve the child against.
#[derive(Debug, Clone, Copy)]
pub struct Base<'a> {
    pub name: &'a str,
    pub look: &'a crate::ResolvedLook,
    pub sources: &'a Sources,
}

/// The catalog's source looks by name, as [`crate::resolve`] takes them.
pub type Sources = BTreeMap<String, (crate::RawLook, Origin)>;

/// What `look.toml` carries besides the palette.
#[derive(Debug, Clone)]
pub struct Emit<'a> {
    /// The look's name (`[a-z0-9-]{1,32}`).
    pub name: &'a str,
    /// The wallpaper's file name inside the look directory, if any.
    pub image: Option<&'a str>,
    /// The source image's file name, for the description.
    pub source: &'a str,
    /// The look to extend, if any; without one the look is complete.
    pub base: Option<Base<'a>>,
}

/// The thirteen palette roles a generated look writes, in the format's
/// order. The five a base can leave derived (`hover`, `focus`,
/// `selection`, `selection-text`, `match`) take scoot's defaults (the
/// accent, and the text on it), written out so a base's own values for
/// them, chosen for its old palette, never show through.
fn palette_roles(r: &Roles) -> [(&'static str, &str); 13] {
    [
        ("background", &r.background),
        ("foreground", &r.foreground),
        ("dim", &r.dim),
        ("accent", &r.accent),
        ("urgent", &r.urgent),
        ("surface", &r.surface),
        ("hover", &r.accent),
        ("focus", &r.accent),
        ("border", &r.border),
        ("accent-fg", &r.accent_fg),
        ("selection", &r.accent),
        ("selection-text", &r.accent_fg),
        ("match", &r.accent),
    ]
}

/// The new color for a base's per-app color key: `colors.<role>` takes
/// that role; the workspaces' active and inactive colors take the accent
/// and `dim`; any other color takes the role the base's own palette gave
/// that same value, else `dim`.
fn repoint(key: &str, value: &str, base: &crate::resolved::Palette, roles: &Roles) -> String {
    let new = palette_roles(roles);
    let role = key.rsplit('.').next().unwrap_or(key);
    let named = key
        .strip_prefix("colors.")
        .and_then(|r| new.iter().find(|(name, _)| *name == r));
    if let Some((_, hex)) = named {
        return (*hex).to_owned();
    }
    if role == "active-color" {
        return roles.accent.clone();
    }
    if role == "inactive-color" {
        return roles.dim.clone();
    }
    let old = [
        ("background", &base.background),
        ("foreground", &base.foreground),
        ("dim", &base.dim),
        ("accent", &base.accent),
        ("urgent", &base.urgent),
        ("surface", &base.surface),
        ("hover", &base.hover),
        ("focus", &base.focus),
        ("border", &base.border),
        ("accent-fg", &base.accent_fg),
        ("selection", &base.selection),
        ("selection-text", &base.selection_text),
        ("match", &base.r#match),
    ];
    old.iter()
        .find(|(_, hex)| hex.eq_ignore_ascii_case(value))
        .and_then(|(name, _)| new.iter().find(|(n, _)| n == name))
        .map_or_else(|| roles.dim.clone(), |(_, hex)| (*hex).to_owned())
}

/// `#rrggbb` (not a tint with alpha, not anything else).
fn is_hex6(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// `look.toml` for a generated look, with the image as its wallpaper.
/// Without a base it is complete, with `[state]` on (every default). With
/// one it `extends` the base and writes only what the image decides:
/// polarity, every palette role, the terminal colors, the wallpaper, and
/// the base's per-app colors repointed at the new palette ([`repoint`]);
/// fonts, shape, opacity, effects, the cursor, `[state]` and every other
/// per-app key come from the base.
pub fn look_toml(generated: &Generated, emit: &Emit<'_>) -> String {
    let r = &generated.roles;
    let quote = |s: &str| format!("\"{s}\"");
    let source = crate::import::sanitize_display(emit.source, 120);
    let description = crate::import::sanitize_display(
        &format!(
            "Made from {}: {}, its colors from the image.",
            if source.is_empty() {
                "an image"
            } else {
                &source
            },
            generated.polarity.as_str()
        ),
        200,
    );
    let mut out = String::with_capacity(2048);
    out.push_str("# Generated by `scoot look new --from-image`. Edit freely: the contrast\n");
    out.push_str("# bars still apply (`scoot look validate` checks them).\n");
    out.push_str("schema = 1\n");
    out.push_str(&format!("name = {}\n", quote(emit.name)));
    out.push_str(&format!("title = {}\n", quote(emit.name)));
    out.push_str(&format!("description = {}\n", quote(&description)));
    out.push_str(&format!(
        "polarity = {}\n",
        quote(generated.polarity.as_str())
    ));
    if let Some(base) = &emit.base {
        out.push_str(&format!("extends = {}\n", quote(base.name)));
    }
    out.push_str("\n[palette]\n");
    let roles = palette_roles(r);
    let written = if emit.base.is_some() {
        &roles[..]
    } else {
        &roles[..6]
    };
    for (key, value) in written {
        out.push_str(&format!("{key} = {}\n", quote(value)));
    }
    if emit.base.is_none() {
        for key in ["border", "accent-fg"] {
            if let Some((_, value)) = roles.iter().find(|(k, _)| *k == key) {
                out.push_str(&format!("{key} = {}\n", quote(value)));
            }
        }
    }
    out.push_str("\n[terminal]\ncolors = [");
    for (i, c) in generated.terminal.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&quote(c));
    }
    out.push_str("]\n");
    if let Some(base) = &emit.base {
        for (app, table) in &base.look.apps {
            let colors: Vec<(&String, String)> = table
                .iter()
                .filter_map(|(key, value)| match value {
                    toml::Value::String(hex) if is_hex6(hex) => {
                        Some((key, repoint(key, hex, &base.look.palette, r)))
                    }
                    _ => None,
                })
                .collect();
            if colors.is_empty() {
                continue;
            }
            out.push_str(&format!("\n[apps.{app}]\n"));
            for (key, hex) in colors {
                out.push_str(&format!("{} = {}\n", quote(key), quote(&hex)));
            }
        }
        push_wallpaper(&mut out, emit, r);
        return out;
    }
    out.push_str(
        "\n[fonts]\nui = \"DejaVu Sans\"\nsans = \"DejaVu Sans\"\nmono = \"DejaVu Sans Mono\"\nsize = 10\n",
    );
    out.push_str(&format!("\n[opacity]\nbar = {BAR_OPACITY}\n"));
    out.push_str("\n[shape]\nradius = 10\nring-width = 2\n");
    out.push_str("\n# The interactive-state ladder, every default.\n[state]\n");
    out.push_str("\n[cursor]\ntheme = \"Mocu\"\n");
    push_wallpaper(&mut out, emit, r);
    out
}

/// The `[wallpaper]` unit: the image filling the screen, else the
/// background as a color. A whole unit, so a base's letterbox `fill`,
/// chosen for its old background, is replaced too.
fn push_wallpaper(out: &mut String, emit: &Emit<'_>, r: &Roles) {
    match emit.image {
        Some(image) => out.push_str(&format!(
            "\n[wallpaper]\nimage = \"{image}\"\nmode = \"fill\"\n"
        )),
        None => out.push_str(&format!("\n[wallpaper]\ncolor = \"{}\"\n", r.background)),
    }
}

/// Re-checks generated `look.toml` text through the real pipeline: it
/// parses, its apps keys are allowlisted, it resolves (alone, or over
/// `sources` when it extends a base: a base's gradient fill or its own
/// `[state]` alphas count here), and no pair
/// `contrast::check` refuses a shipped look on falls under its bar. The
/// pairs it only reports come back as warnings (the generator walks them
/// to their bars too, so for a real image there are none).
pub fn verify(text: &str, sources: Option<&Sources>) -> Result<Vec<String>, String> {
    let raw = crate::parse_look_toml(text.as_bytes()).map_err(|errors| {
        errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    if let Some(error) = crate::validate_apps_allowlist(&raw.apps).into_iter().next() {
        return Err(error.to_string());
    }
    let name = raw.name.clone();
    let mut map = sources.cloned().unwrap_or_default();
    map.insert(name.clone(), (raw, Origin::Shipped));
    let look = crate::resolve(&map, &name).map_err(|error| error.to_string())?;
    let report = crate::check_contrast(&look, Origin::Shipped);
    let describe = |p: &crate::ContrastPair| {
        format!(
            "{} is {} (needs {})",
            p.name,
            crate::format_ratio(p.ratio),
            p.threshold
        )
    };
    let refusals: Vec<String> = report.refusals().into_iter().map(describe).collect();
    if !refusals.is_empty() {
        return Err(refusals.join("; "));
    }
    Ok(report.warnings().into_iter().map(describe).collect())
}

/// [`generate`], [`look_toml`] and [`verify`] in one: the look, its text
/// and the reported-pair warnings, or why the text would not validate (a
/// generator bug, never an image's fault).
pub fn build(
    image: &Image,
    polarity: Option<Polarity>,
    emit: &Emit<'_>,
) -> Result<(Generated, String, Vec<String>), String> {
    build_from(generate(image, polarity), emit)
}

/// [`build`] over a generation already made, for a caller that picks the
/// base from the generated polarity ([`default_base`]).
pub fn build_from(
    generated: Generated,
    emit: &Emit<'_>,
) -> Result<(Generated, String, Vec<String>), String> {
    let text = look_toml(&generated, emit);
    let sources = emit.base.as_ref().map(|base| base.sources);
    let warnings = verify(&text, sources).map_err(|error| match &emit.base {
        Some(base) => format!(
            "the generated look does not validate over `{}`: {error} (try another --base, or --no-base)",
            base.name
        ),
        None => format!("the generated look does not validate: {error}"),
    })?;
    Ok((generated, text, warnings))
}

/// The shipped look a generated look extends when the caller names no base:
/// Hearth for a dark image, Linen for a light one. They are the two
/// flagships designed as a pair, so either polarity gets a finished bar,
/// type and shape and only its colors come from the image.
pub fn default_base(polarity: Polarity) -> &'static str {
    match polarity {
        Polarity::Dark => "hearth",
        Polarity::Light => "linen",
    }
}

/// The generation as JSON: what `scoot look new --from-image --json` and
/// `scoot-look from-pixels` print, and what the design lab's parity
/// fixtures pin.
pub fn to_json(generated: &Generated) -> serde_json::Value {
    let r = &generated.roles;
    let accent_source = match r.accent_source {
        AccentSource::Cluster(i) => serde_json::json!({ "cluster": i }),
        AccentSource::Hue(h) => serde_json::json!({ "hue": h }),
        AccentSource::Foreground => serde_json::json!("foreground"),
    };
    serde_json::json!({
        "polarity": generated.polarity.as_str(),
        "polarity_from_image": generated.polarity_from_image,
        "mean_lightness": generated.mean_lightness,
        "palette": {
            "background": r.background,
            "surface": r.surface,
            "foreground": r.foreground,
            "dim": r.dim,
            "border": r.border,
            "accent": r.accent,
            "accent-fg": r.accent_fg,
            "urgent": r.urgent,
        },
        "accent_source": accent_source,
        "terminal": generated.terminal,
        "bar": {
            "rows": generated.bar.rows,
            "stdev": generated.bar.stdev,
            "local": generated.bar.local,
            "busy": generated.bar.busy,
        },
        "clusters": generated
            .clusters
            .iter()
            .map(|(hex, share)| serde_json::json!({ "color": hex, "share": share }))
            .collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests;
