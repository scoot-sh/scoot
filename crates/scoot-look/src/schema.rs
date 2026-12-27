//! The `look.toml` schema v1 (design section 3.2): parse plus pure
//! validation of keys *and* values.
//!
//! Two types carry a look: [`RawLook`] is exactly what one `look.toml` file
//! says (every inheritable token optional, so a child with
//! `extends = "base"` only writes what it overrides), and
//! [`ResolvedLook`](crate::resolved::ResolvedLook) is the same look after
//! `extends` is followed and every default applied.
//!
//! [`parse_look_toml`] refuses anything malformed before anything downstream
//! reads it: the file cap, the schema version, unknown tables and keys, and
//! every value against the [`grammar`](crate::grammar) rules. What it cannot
//! check without the world (does the font resolve, do the wallpaper bytes
//! decode, does the rendered fragment pass the app's own strict parser)
//! belongs to the caller, never here.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::allowlist;

use crate::grammar::{
    GrammarError, MAX_FILE_BYTES, check_display_text, check_relative_path, check_wallpaper_url,
    is_cursor_accent, is_fraction_pair, is_hex_color, is_identifier, is_image_file_name, is_name,
    is_nix_attr_path, is_permitted_look_file, is_sha256_hex,
};

/// The only schema version this crate reads.
pub const SCHEMA_VERSION: u32 = 1;

/// How deep `extends` may chain (section 3.5).
pub const MAX_EXTENDS_DEPTH: u32 = 8;

/// Where a source look came from. The directory records the origin, and the
/// origin decides trust: installed looks (someone else's) can be applied but
/// never extended, and may not take the name of any look of the first kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// `looks/` in the repo, shipped with scoot.
    Shipped,
    /// A Nix-declared look (`programs.scoot.looks`): the user's own choice.
    Declared,
    /// `user-looks/`: made with `look new`, `import-base16` or `save`.
    User,
    /// `installed-looks/`: someone else's; applied but never extended.
    Installed,
}

impl Origin {
    /// Contrast shortfalls below the bar refuse shipped and installed looks
    /// and warn for looks the user's own configuration produced (a
    /// synthesized Stylix look, an `import-base16` result, a declared path).
    pub fn contrast_refuses(self) -> bool {
        matches!(self, Origin::Shipped | Origin::Installed)
    }

    /// `license` is required for shipped and installed looks.
    pub fn license_required(self) -> bool {
        matches!(self, Origin::Shipped | Origin::Installed)
    }

    /// Only the first kind may be a base for `extends` or `new --from`.
    pub fn extendable(self) -> bool {
        !matches!(self, Origin::Installed)
    }
}

/// A parsed, validated, unresolved source look: exactly what one `look.toml`
/// file says, before `extends` is followed. Every inheritable token is
/// optional so an extending child writes only its overrides; required-ness
/// is checked at resolution, when the chain is complete.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawLook {
    pub schema: u32,
    pub name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub polarity: Option<Polarity>,
    #[serde(default)]
    pub extends: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub credits: Vec<String>,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub palette: RawPalette,
    #[serde(default)]
    pub terminal: Option<Terminal>,
    #[serde(default)]
    pub fonts: RawFonts,
    #[serde(default)]
    pub opacity: Opacity,
    #[serde(default)]
    pub shape: RawShape,
    #[serde(default)]
    pub effects: Effects,
    /// The state ladder (`[state]`): absent unless the look opts in, so a
    /// look without it renders the fragments it always did.
    #[serde(default)]
    pub state: Option<crate::ladder::RawState>,
    #[serde(default)]
    pub cursor: RawCursor,
    #[serde(default)]
    pub wallpaper: Option<Wallpaper>,
    #[serde(default)]
    pub icons: Option<Icons>,
    #[serde(default)]
    pub night: Option<Night>,
    #[serde(default)]
    pub apps: BTreeMap<String, BTreeMap<String, toml::Value>>,
    /// Per-target token overrides, `[targets.<name>]`: color, font family
    /// and font size data for a user-owned look target of that name,
    /// applied only when the user has that target. Never a template,
    /// output or reload (see [`crate::targets::override_kind`]).
    #[serde(default)]
    pub targets: BTreeMap<String, BTreeMap<String, crate::targets::OverrideValue>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Polarity {
    Dark,
    Light,
}

impl Polarity {
    pub fn as_str(self) -> &'static str {
        match self {
            Polarity::Dark => "dark",
            Polarity::Light => "light",
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPalette {
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub foreground: Option<String>,
    #[serde(default)]
    pub dim: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub urgent: Option<String>,
    #[serde(default)]
    pub surface: Option<String>,
    #[serde(default)]
    pub hover: Option<String>,
    #[serde(default)]
    pub focus: Option<String>,
    #[serde(default)]
    pub border: Option<String>,
    #[serde(default, rename = "accent-fg")]
    pub accent_fg: Option<String>,
    #[serde(default)]
    pub selection: Option<String>,
    #[serde(default, rename = "selection-text")]
    pub selection_text: Option<String>,
    #[serde(default)]
    pub r#match: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terminal {
    pub colors: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawFonts {
    #[serde(default)]
    pub ui: Option<String>,
    #[serde(default)]
    pub sans: Option<String>,
    #[serde(default)]
    pub mono: Option<String>,
    /// The lock screen's clock family (scootlock's time); unset, the
    /// clock draws the UI face at its display optical size.
    #[serde(default)]
    pub display: Option<String>,
    #[serde(default)]
    pub size: Option<f64>,
    #[serde(default, rename = "popup-size")]
    pub popup_size: Option<f64>,
    #[serde(default, rename = "app-size")]
    pub app_size: Option<f64>,
    #[serde(default, rename = "terminal-size")]
    pub terminal_size: Option<f64>,
    /// The weight of the shell's UI text (the bar's and the launcher's),
    /// 100 to 900 ([`crate::allowlist::FONT_WEIGHT_RANGE`]); unset renders no
    /// key (regular).
    #[serde(default, rename = "ui-weight")]
    pub ui_weight: Option<i64>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub nix: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opacity {
    #[serde(default)]
    pub bar: Option<f64>,
    #[serde(default)]
    pub popups: Option<f64>,
    #[serde(default)]
    pub terminal: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawShape {
    #[serde(default)]
    pub radius: Option<i64>,
    #[serde(default, rename = "ring-width")]
    pub ring_width: Option<i64>,
    #[serde(default, rename = "ring-inactive-width")]
    pub ring_inactive_width: Option<i64>,
    /// How far the focused ring's hue turns toward its window's app hue, `0.0`
    /// to `1.0` (`app_color::rotate_toward_hue`); unset renders no key (the
    /// plain focus color).
    #[serde(default, rename = "ring-tint")]
    pub ring_tint: Option<f64>,
    /// The focused ring's glow, `0.0` (none) to `1.0`: a soft bloom of the
    /// ring color around the focused window. Unset renders no key (no glow).
    #[serde(default, rename = "ring-glow")]
    pub ring_glow: Option<f64>,
    /// The share of `focus`'s OKLCH chroma the focused ring keeps, `0.0`
    /// (gray) to `1.0`, at `focus`'s lightness and hue
    /// (`app_color::scale_chroma`): a calmer ring than the accent the
    /// rest of the desktop uses. Unset renders `focus` itself.
    #[serde(default, rename = "ring-chroma")]
    pub ring_chroma: Option<f64>,
    /// The inactive ring as a faint edge: `foreground` at this alpha,
    /// `0.0` to `1.0`, rendered as `#rrggbbaa`, so it reads over any
    /// wallpaper the way a hairline does. Unset renders `border`.
    #[serde(default, rename = "ring-edge")]
    pub ring_edge: Option<f64>,
}

/// The depth and motion tokens (`[effects]`): the shadow under the shell
/// apps and every window (scoot's `window_shadow`), card fill and motion. All are unset by default, which renders no key at all, so a look that
/// does not opt in produces the fragments it always did.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effects {
    /// `none`, `soft`, `deep` or `glow` ([`crate::allowlist::SHADOW_STYLES`]);
    /// the numbers are [`crate::shadow::preset`].
    #[serde(default)]
    pub shadow: Option<String>,
    /// `solid` or `gradient` ([`crate::allowlist::FILL_STYLES`]).
    #[serde(default)]
    pub fill: Option<String>,
    /// `none`, `ease-out` or `spring` ([`crate::allowlist::MOTION_CURVES`]).
    #[serde(default)]
    pub motion: Option<String>,
    /// How long one motion runs, 0 to 1000 ms.
    #[serde(default, rename = "motion-duration-ms")]
    pub motion_duration_ms: Option<i64>,
    /// The spring's overshoot, 0 (none) to 1 (the compositor's spring).
    #[serde(default, rename = "motion-bounce")]
    pub motion_bounce: Option<f64>,
    /// What floating surfaces show behind their fill: `none` or `frosted`
    /// ([`crate::allowlist::BACKDROP_STYLES`]): the blurred wallpaper
    /// scootbg publishes, under the fill at `backdrop-tint`.
    #[serde(default)]
    pub backdrop: Option<String>,
    /// The fill's alpha over the frosted backdrop, 0 to 1.
    #[serde(default, rename = "backdrop-tint")]
    pub backdrop_tint: Option<f64>,
    /// The backdrop's blur, in logical pixels, 0 to
    /// [`crate::allowlist::BACKDROP_BLUR_MAX`].
    #[serde(default, rename = "backdrop-blur")]
    pub backdrop_blur: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCursor {
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub size: Option<i64>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wallpaper {
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub mode: Option<WallpaperMode>,
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub transition: Option<WallpaperTransition>,
    /// How long the transition takes, in milliseconds (scootbg's
    /// `duration-ms`, at most [`MAX_TRANSITION_MS`]).
    #[serde(default, rename = "duration-ms")]
    pub duration_ms: Option<u32>,
    /// Where a bloom or grow opens, as `X,Y` fractions of the width and
    /// height: for a look's own wallpaper, its subject (the sun, the
    /// crescent, the peak), which scootbg cannot see in the pixels.
    #[serde(default)]
    pub position: Option<String>,
    /// A wipe's or grow's soft edge in pixels (0 is a hard edge, at most
    /// [`MAX_FEATHER_PX`]).
    #[serde(default)]
    pub feather: Option<u32>,
    /// The color glowing in the transition's soft front: the look's
    /// accent, by convention.
    #[serde(default)]
    pub glow: Option<String>,
    /// `[wallpaper.variant.<name>]`: the scene's variants as files beside
    /// the base image, each shown when its conditions hold (scootbg's
    /// selection, `crates/scootbg/src/variant.rs`). Only beside a file
    /// image; at most [`MAX_WALLPAPER_VARIANTS`].
    #[serde(default)]
    pub variant: Option<BTreeMap<String, WallpaperVariant>>,
    /// `aspects`: the aspects the scene was baked at, the image's own
    /// first (`"16:9,16:10,21:9,9:16"`); each other is a file beside the
    /// image and beside each variant's, `<stem>.<W>x<H>.<ext>`, and scootbg
    /// shows each output the nearest (`crates/scootbg/src/aspect.rs`, whose
    /// `wallpaper-aspects.json` this grammar is tested against). Only
    /// beside a file image.
    #[serde(default)]
    pub aspects: Option<String>,
}

/// The most aspects one wallpaper may list (scootbg's `MAX_ASPECTS`).
pub const MAX_WALLPAPER_ASPECTS: usize = 8;

/// Why `aspects` is not a list scootbg takes, or `None` when it is:
/// comma-separated `W:H` (each side 1 to 100, spaces around an entry
/// allowed), 2 to [`MAX_WALLPAPER_ASPECTS`], no two of one shape.
pub fn aspects_problem(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return Some("empty: list the image's own aspect first, then the others, as W:H".into());
    }
    let entries: Vec<&str> = text.split(',').collect();
    if entries.len() > MAX_WALLPAPER_ASPECTS {
        return Some(format!("at most {MAX_WALLPAPER_ASPECTS} aspects"));
    }
    let mut seen: Vec<(u32, u32)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let entry = entry.trim_matches(' ');
        let side = |digits: &str| -> Option<u32> {
            if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            digits.parse().ok()
        };
        let Some((w, h)) = entry
            .split_once(':')
            .and_then(|(w, h)| Some((side(w)?, side(h)?)))
        else {
            return Some(format!(
                "entry {} is {entry:?}, not W:H (such as 21:9)",
                index + 1
            ));
        };
        if !(1..=100).contains(&w) || !(1..=100).contains(&h) {
            return Some(format!(
                "entry {} is {entry:?}: each side is 1 to 100",
                index + 1
            ));
        }
        if seen
            .iter()
            .any(|&(sw, sh)| u64::from(sw) * u64::from(h) == u64::from(w) * u64::from(sh))
        {
            return Some(format!(
                "entry {} is the same shape as an earlier one; one of them would never show",
                index + 1
            ));
        }
        seen.push((w, h));
    }
    (seen.len() < 2).then(|| {
        "needs at least two: the image's own aspect first, then each other file's".to_owned()
    })
}

/// One `[wallpaper.variant.<name>]`: a file beside the base image and
/// when it shows. At least one condition: a variant with none would
/// always show, so it would be the base.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallpaperVariant {
    /// A bare file name in the base image's directory
    /// (`wallpaper.night.webp`).
    pub image: String,
    #[serde(default)]
    pub time: Option<VariantTime>,
    #[serde(default)]
    pub scheme: Option<VariantScheme>,
}

/// The most variants one wallpaper may name (the lab's `VARIANT_LIMITS`).
pub const MAX_WALLPAPER_VARIANTS: usize = 8;

/// The time of day a variant shows at (scootbg's local clock times).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VariantTime {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl VariantTime {
    pub fn as_str(self) -> &'static str {
        match self {
            VariantTime::Dawn => "dawn",
            VariantTime::Day => "day",
            VariantTime::Dusk => "dusk",
            VariantTime::Night => "night",
        }
    }
}

/// The scheme a variant shows in: the active look's polarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VariantScheme {
    Dark,
    Light,
}

impl VariantScheme {
    pub fn as_str(self) -> &'static str {
        match self {
            VariantScheme::Dark => "dark",
            VariantScheme::Light => "light",
        }
    }
}

/// The longest wallpaper transition a look may ask for, scootbg's cap.
pub const MAX_TRANSITION_MS: u32 = 60_000;

/// The widest wipe or grow feather a look may ask for, scootbg's cap.
pub const MAX_FEATHER_PX: u32 = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperMode {
    Fill,
    Fit,
    Stretch,
    Center,
    Tile,
}

impl WallpaperMode {
    pub fn as_str(self) -> &'static str {
        match self {
            WallpaperMode::Fill => "fill",
            WallpaperMode::Fit => "fit",
            WallpaperMode::Stretch => "stretch",
            WallpaperMode::Center => "center",
            WallpaperMode::Tile => "tile",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperTransition {
    None,
    Fade,
    Wipe,
    Grow,
    Bloom,
    Curtain,
    Dawn,
    Dusk,
}

impl WallpaperTransition {
    /// Every name, as scootbg takes them.
    pub const NAMES: &[&str] = &[
        "none", "fade", "wipe", "grow", "bloom", "curtain", "dawn", "dusk",
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            WallpaperTransition::None => "none",
            WallpaperTransition::Fade => "fade",
            WallpaperTransition::Wipe => "wipe",
            WallpaperTransition::Grow => "grow",
            WallpaperTransition::Bloom => "bloom",
            WallpaperTransition::Curtain => "curtain",
            WallpaperTransition::Dawn => "dawn",
            WallpaperTransition::Dusk => "dusk",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icons {
    pub theme: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Night {
    pub temperature: i64,
}

/// Parse and purely validate one `look.toml` file.
///
/// Refuses: an oversized file, malformed TOML, an unknown schema, unknown
/// tables or keys, and any value that breaks the section 3.5 grammar.
/// Everything it checks is in the bytes; required-ness of inherited tokens
/// is checked at resolution, and origin-dependent rules (the `license`
/// requirement, contrast refusal vs warning, installed never extended) are
/// the caller's, via [`validate_for_origin`].
pub fn parse_look_toml(bytes: &[u8]) -> Result<RawLook, Vec<GrammarError>> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(vec![GrammarError::new(
            "look.toml",
            format!("file larger than {MAX_FILE_BYTES} bytes"),
        )]);
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| vec![GrammarError::new("look.toml", "file is not valid UTF-8")])?;
    if text.chars().any(|c| c == '\0') {
        return Err(vec![GrammarError::new(
            "look.toml",
            "NUL is refused everywhere",
        )]);
    }
    let raw: RawLook =
        toml::from_str(text).map_err(|e| vec![GrammarError::new("look.toml", e.to_string())])?;
    let mut errors = Vec::new();
    validate_raw(&raw, &mut errors);
    if errors.is_empty() {
        Ok(raw)
    } else {
        Err(errors)
    }
}

fn validate_raw(raw: &RawLook, errors: &mut Vec<GrammarError>) {
    if raw.schema != SCHEMA_VERSION {
        errors.push(GrammarError::new(
            "schema",
            format!(
                "unknown schema {}; this crate reads schema {SCHEMA_VERSION}",
                raw.schema
            ),
        ));
    }
    if !is_name(&raw.name) {
        errors.push(GrammarError::new("name", "must match [a-z0-9-]{1,32}"));
    }
    if let Some(title) = &raw.title
        && let Some(e) = check_display_text("title", title, 64)
    {
        errors.push(e);
    }
    if let Some(description) = &raw.description
        && let Some(e) = check_display_text("description", description, 200)
    {
        errors.push(e);
    }
    if let Some(base) = &raw.extends
        && !is_name(base)
    {
        errors.push(GrammarError::new("extends", "must match [a-z0-9-]{1,32}"));
    }
    if raw.extends.as_deref() == Some(raw.name.as_str()) {
        errors.push(GrammarError::new("extends", "a look cannot extend itself"));
    }
    if let Some(license) = &raw.license
        && let Some(e) = check_display_text("license", license, 200)
    {
        errors.push(e);
    }
    for (i, credit) in raw.credits.iter().enumerate() {
        if let Some(e) = check_display_text(&format!("credits[{i}]"), credit, 200) {
            errors.push(e);
        }
    }
    if let Some(preview) = &raw.preview {
        // The design fixes the file name: `preview.png` beside `look.toml`.
        if preview != "preview.png" {
            errors.push(GrammarError::new(
                "preview",
                "must be exactly \"preview.png\"",
            ));
        } else if let Some(e) = check_relative_path("preview", preview) {
            errors.push(e);
        }
    }

    validate_palette(&raw.palette, errors);
    if let Some(terminal) = &raw.terminal {
        if terminal.colors.len() != 16 {
            errors.push(GrammarError::new(
                "terminal.colors",
                format!(
                    "must hold exactly 16 colors, found {}",
                    terminal.colors.len()
                ),
            ));
        }
        for (i, color) in terminal.colors.iter().enumerate() {
            if !is_hex_color(color) {
                errors.push(GrammarError::new(
                    format!("terminal.colors[{i}]"),
                    "must be exactly #rrggbb",
                ));
            }
        }
    }
    validate_fonts(&raw.fonts, errors);
    validate_opacity(&raw.opacity, errors);
    validate_shape(&raw.shape, errors);
    validate_effects(&raw.effects, errors);
    if let Some(state) = &raw.state {
        crate::ladder::validate(state, errors);
    }
    validate_cursor(&raw.cursor, errors);
    if let Some(wallpaper) = &raw.wallpaper {
        validate_wallpaper(wallpaper, errors);
    }
    if let Some(icons) = &raw.icons
        && !is_identifier(&icons.theme)
    {
        errors.push(GrammarError::new(
            "icons.theme",
            "must be an identifier: ASCII letters, digits, space and -_.+, 1 to 64 bytes, starting with a letter or digit",
        ));
    }
    if let Some(night) = &raw.night
        && !(1000..=10000).contains(&night.temperature)
    {
        errors.push(GrammarError::new(
            "night.temperature",
            "must be 1000 to 10000",
        ));
    }
    validate_apps(&raw.apps, errors);
    crate::targets::validate_overrides(&raw.targets, errors);
}

fn validate_palette(p: &RawPalette, errors: &mut Vec<GrammarError>) {
    for (field, value) in [
        ("palette.background", &p.background),
        ("palette.foreground", &p.foreground),
        ("palette.dim", &p.dim),
        ("palette.accent", &p.accent),
        ("palette.urgent", &p.urgent),
        ("palette.surface", &p.surface),
        ("palette.hover", &p.hover),
        ("palette.focus", &p.focus),
        ("palette.border", &p.border),
        ("palette.accent-fg", &p.accent_fg),
        ("palette.selection", &p.selection),
        ("palette.selection-text", &p.selection_text),
        ("palette.match", &p.r#match),
    ] {
        if let Some(v) = value
            && !is_hex_color(v)
        {
            errors.push(GrammarError::new(field, "must be exactly #rrggbb"));
        }
    }
}

fn validate_fonts(fonts: &RawFonts, errors: &mut Vec<GrammarError>) {
    for (field, value) in [
        ("fonts.ui", &fonts.ui),
        ("fonts.sans", &fonts.sans),
        ("fonts.mono", &fonts.mono),
        ("fonts.display", &fonts.display),
    ] {
        if let Some(v) = value
            && !is_identifier(v)
        {
            errors.push(GrammarError::new(
                field,
                "must be an identifier: ASCII letters, digits, space and -_.+, 1 to 64 bytes, starting with a letter or digit",
            ));
        }
    }
    for (field, size) in [
        ("fonts.size", &fonts.size),
        ("fonts.popup-size", &fonts.popup_size),
        ("fonts.app-size", &fonts.app_size),
        ("fonts.terminal-size", &fonts.terminal_size),
    ] {
        if let Some(pt) = size
            && !(4.0..=192.0).contains(pt)
        {
            errors.push(GrammarError::new(field, "must be 4 to 192 points"));
        }
    }
    if let Some(weight) = fonts.ui_weight
        && !(crate::allowlist::FONT_WEIGHT_RANGE.0..=crate::allowlist::FONT_WEIGHT_RANGE.1)
            .contains(&weight)
    {
        errors.push(GrammarError::new(
            "fonts.ui-weight",
            "must be a whole number from 100 to 900",
        ));
    }
    for (slot, path) in &fonts.files {
        if !matches!(slot.as_str(), "ui" | "sans" | "mono") {
            errors.push(GrammarError::new(
                format!("fonts.files.{slot}"),
                "carrier slot must be ui, sans or mono",
            ));
        }
        if let Some(e) = check_relative_path(&format!("fonts.files.{slot}"), path) {
            errors.push(e);
        } else if !is_permitted_look_file(path.rsplit('/').next().unwrap_or(path)) {
            errors.push(GrammarError::new(
                format!("fonts.files.{slot}"),
                "bundled fonts must be .ttf or .otf",
            ));
        }
    }
    for (slot, attr) in &fonts.nix {
        if !matches!(slot.as_str(), "ui" | "sans" | "mono") {
            errors.push(GrammarError::new(
                format!("fonts.nix.{slot}"),
                "carrier slot must be ui, sans or mono",
            ));
        }
        if !is_nix_attr_path(attr) {
            errors.push(GrammarError::new(
                format!("fonts.nix.{slot}"),
                "must be a Nix attribute path of one to eight [A-Za-z_][A-Za-z0-9_'-]{0,63} segments",
            ));
        }
    }
}

fn validate_opacity(opacity: &Opacity, errors: &mut Vec<GrammarError>) {
    for (field, value) in [
        ("opacity.bar", &opacity.bar),
        ("opacity.popups", &opacity.popups),
        ("opacity.terminal", &opacity.terminal),
    ] {
        if let Some(v) = value
            && !(0.0..=1.0).contains(v)
        {
            errors.push(GrammarError::new(field, "must be 0.0 to 1.0"));
        }
    }
}

fn validate_shape(shape: &RawShape, errors: &mut Vec<GrammarError>) {
    if let Some(radius) = shape.radius
        && !(0..=64).contains(&radius)
    {
        errors.push(GrammarError::new("shape.radius", "must be 0 to 64"));
    }
    for (field, width) in [
        ("shape.ring-width", &shape.ring_width),
        ("shape.ring-inactive-width", &shape.ring_inactive_width),
    ] {
        if let Some(w) = width
            && !(0..=64).contains(w)
        {
            errors.push(GrammarError::new(field, "must be 0 to 64"));
        }
    }
    if let Some(tint) = shape.ring_tint
        && !(0.0..=1.0).contains(&tint)
    {
        errors.push(GrammarError::new("shape.ring-tint", "must be 0.0 to 1.0"));
    }
    for (field, value) in [
        ("shape.ring-glow", shape.ring_glow),
        ("shape.ring-chroma", shape.ring_chroma),
        ("shape.ring-edge", shape.ring_edge),
    ] {
        if let Some(v) = value
            && !(0.0..=1.0).contains(&v)
        {
            errors.push(GrammarError::new(field, "must be 0.0 to 1.0"));
        }
    }
}

fn validate_effects(effects: &Effects, errors: &mut Vec<GrammarError>) {
    if let Some(ms) = effects.motion_duration_ms
        && !(0..=allowlist::MOTION_DURATION_MAX_MS).contains(&ms)
    {
        errors.push(GrammarError::new(
            "effects.motion-duration-ms",
            format!(
                "must be a whole number from 0 to {}",
                allowlist::MOTION_DURATION_MAX_MS
            ),
        ));
    }
    if let Some(bounce) = effects.motion_bounce
        && !(0.0..=1.0).contains(&bounce)
    {
        errors.push(GrammarError::new(
            "effects.motion-bounce",
            "must be a number from 0 (no overshoot) to 1 (the compositor's spring)",
        ));
    }
    if let Some(tint) = effects.backdrop_tint
        && !(0.0..=1.0).contains(&tint)
    {
        errors.push(GrammarError::new(
            "effects.backdrop-tint",
            "must be a number from 0 (the bare blur) to 1 (the opaque fill)",
        ));
    }
    if let Some(blur) = effects.backdrop_blur
        && !(0..=allowlist::BACKDROP_BLUR_MAX).contains(&blur)
    {
        errors.push(GrammarError::new(
            "effects.backdrop-blur",
            format!(
                "must be a whole number of pixels from 0 to {}",
                allowlist::BACKDROP_BLUR_MAX
            ),
        ));
    }
    for (field, value, options) in [
        ("effects.shadow", &effects.shadow, allowlist::SHADOW_STYLES),
        ("effects.fill", &effects.fill, allowlist::FILL_STYLES),
        ("effects.motion", &effects.motion, allowlist::MOTION_CURVES),
        (
            "effects.backdrop",
            &effects.backdrop,
            allowlist::BACKDROP_STYLES,
        ),
    ] {
        if let Some(value) = value
            && !options.contains(&value.as_str())
        {
            errors.push(GrammarError::new(
                field,
                format!("must be one of {}", options.join(", ")),
            ));
        }
    }
}

fn validate_cursor(cursor: &RawCursor, errors: &mut Vec<GrammarError>) {
    if let Some(theme) = &cursor.theme
        && !is_identifier(theme)
    {
        errors.push(GrammarError::new(
            "cursor.theme",
            "must be an identifier: ASCII letters, digits, space and -_.+, 1 to 64 bytes, starting with a letter or digit",
        ));
    }
    // scoot's `Appearance::MIN_CURSOR_SIZE..=MAX_CURSOR_SIZE`.
    if let Some(size) = cursor.size
        && !(4..=256).contains(&size)
    {
        errors.push(GrammarError::new("cursor.size", "must be 4 to 256"));
    }
    if let Some(accent) = &cursor.accent
        && !is_cursor_accent(accent)
    {
        errors.push(GrammarError::new(
            "cursor.accent",
            "must be exactly #rrggbb or \"none\"",
        ));
    }
    if let Some(body) = &cursor.body
        && !is_hex_color(body)
    {
        errors.push(GrammarError::new("cursor.body", "must be exactly #rrggbb"));
    }
}

fn validate_wallpaper(wallpaper: &Wallpaper, errors: &mut Vec<GrammarError>) {
    match (&wallpaper.image, &wallpaper.color) {
        (Some(_), Some(_)) => {
            errors.push(GrammarError::new(
                "wallpaper",
                "image and color are mutually exclusive: set one, never both",
            ));
        }
        (None, None) => {
            errors.push(GrammarError::new(
                "wallpaper",
                "one of image or color is required",
            ));
        }
        _ => {}
    }
    if let Some(image) = &wallpaper.image {
        if image.starts_with("https://") {
            if let Some(e) = check_wallpaper_url("wallpaper.image", image) {
                errors.push(e);
            }
            match &wallpaper.sha256 {
                Some(pin) if is_sha256_hex(pin) => {}
                _ => errors.push(GrammarError::new(
                    "wallpaper.sha256",
                    "a URL wallpaper requires a sha256 pin of exactly 64 hex digits",
                )),
            }
        } else if image.contains("://") {
            errors.push(GrammarError::new(
                "wallpaper.image",
                "URL wallpapers must use https://; anything else must be a path inside the look directory",
            ));
        } else if let Some(e) = check_relative_path("wallpaper.image", image) {
            errors.push(e);
        } else if !is_image_file_name(image.rsplit('/').next().unwrap_or(image)) {
            errors.push(GrammarError::new(
                "wallpaper.image",
                "file wallpapers must be .png, .jpg, .jpeg, .webp or .gif",
            ));
        }
        if wallpaper.sha256.is_some() && !image.starts_with("https://") {
            errors.push(GrammarError::new(
                "wallpaper.sha256",
                "sha256 pins only accompany URL wallpapers",
            ));
        }
    }
    if let Some(color) = &wallpaper.color
        && !is_hex_color(color)
    {
        errors.push(GrammarError::new(
            "wallpaper.color",
            "must be exactly #rrggbb",
        ));
    }
    if let Some(fill) = &wallpaper.fill
        && !is_hex_color(fill)
    {
        errors.push(GrammarError::new(
            "wallpaper.fill",
            "must be exactly #rrggbb",
        ));
    }
    validate_wallpaper_transition(wallpaper, errors);
    validate_wallpaper_variants(wallpaper, errors);
    validate_wallpaper_aspects(wallpaper, errors);
}

/// `aspects`: scootbg's grammar ([`aspects_problem`]), beside a file
/// image only (each aspect is a file beside it).
fn validate_wallpaper_aspects(wallpaper: &Wallpaper, errors: &mut Vec<GrammarError>) {
    let Some(aspects) = &wallpaper.aspects else {
        return;
    };
    let file_base = wallpaper
        .image
        .as_deref()
        .is_some_and(|image| !image.contains("://"))
        && wallpaper.color.is_none();
    if !file_base {
        errors.push(GrammarError::new(
            "wallpaper.aspects",
            "aspects need a file `image` (not a color or a URL): each is a file beside it",
        ));
    }
    if let Some(problem) = aspects_problem(aspects) {
        errors.push(GrammarError::new("wallpaper.aspects", problem));
    }
}

/// A variant name: what the selection and the file convention carry
/// (`^[a-z][a-z0-9-]{0,31}$`, the lab's `NAME`).
fn is_variant_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// `[wallpaper.variant.*]`: beside a file image only, at most
/// [`MAX_WALLPAPER_VARIANTS`], each a bare image file name with at least
/// one condition, and no two with the same conditions (only one of them
/// could ever show).
fn validate_wallpaper_variants(wallpaper: &Wallpaper, errors: &mut Vec<GrammarError>) {
    let Some(variants) = &wallpaper.variant else {
        return;
    };
    let file_base = wallpaper
        .image
        .as_deref()
        .is_some_and(|image| !image.contains("://"))
        && wallpaper.color.is_none();
    if !file_base {
        errors.push(GrammarError::new(
            "wallpaper.variant",
            "variants need a file `image` (not a color or a URL): each is a file beside it",
        ));
    }
    if variants.len() > MAX_WALLPAPER_VARIANTS {
        errors.push(GrammarError::new(
            "wallpaper.variant",
            format!("at most {MAX_WALLPAPER_VARIANTS} variants"),
        ));
    }
    let mut seen: Vec<(Option<VariantTime>, Option<VariantScheme>, &str)> = Vec::new();
    for (name, variant) in variants {
        let at = format!("wallpaper.variant.{name}");
        if !is_variant_name(name) {
            errors.push(GrammarError::new(
                at.clone(),
                "a variant name is 1 to 32 lowercase letters, digits and `-`, starting with a letter",
            ));
        }
        let image = variant.image.as_str();
        if image.contains('/') || image.contains("://") || !is_image_file_name(image) {
            errors.push(GrammarError::new(
                format!("{at}.image"),
                "a bare .png, .jpg, .jpeg, .webp or .gif file name beside the base image",
            ));
        }
        if variant.time.is_none() && variant.scheme.is_none() {
            errors.push(GrammarError::new(
                at.clone(),
                "needs `time`, `scheme` or both: a variant with neither would always show",
            ));
            continue;
        }
        if let Some((_, _, other)) = seen
            .iter()
            .find(|(time, scheme, _)| *time == variant.time && *scheme == variant.scheme)
        {
            errors.push(GrammarError::new(
                at.clone(),
                format!(
                    "the same `time` and `scheme` as `{other}`: only one of them could ever show"
                ),
            ));
        }
        seen.push((variant.time, variant.scheme, name));
    }
}

/// The transition's tunables: in range, well formed, and only beside a
/// transition that animates (scootbg refuses them without one).
fn validate_wallpaper_transition(wallpaper: &Wallpaper, errors: &mut Vec<GrammarError>) {
    let animates = !matches!(wallpaper.transition, None | Some(WallpaperTransition::None));
    for (key, given) in [
        ("wallpaper.duration-ms", wallpaper.duration_ms.is_some()),
        ("wallpaper.position", wallpaper.position.is_some()),
        ("wallpaper.feather", wallpaper.feather.is_some()),
        ("wallpaper.glow", wallpaper.glow.is_some()),
    ] {
        if given && !animates {
            errors.push(GrammarError::new(
                key,
                "applies to a wallpaper transition: set `transition` to one that animates",
            ));
        }
    }
    if let Some(ms) = wallpaper.duration_ms
        && ms > MAX_TRANSITION_MS
    {
        errors.push(GrammarError::new(
            "wallpaper.duration-ms",
            format!("must be at most {MAX_TRANSITION_MS} milliseconds"),
        ));
    }
    if let Some(px) = wallpaper.feather
        && px > MAX_FEATHER_PX
    {
        errors.push(GrammarError::new(
            "wallpaper.feather",
            format!("must be at most {MAX_FEATHER_PX} pixels"),
        ));
    }
    if let Some(position) = &wallpaper.position
        && !is_fraction_pair(position)
    {
        errors.push(GrammarError::new(
            "wallpaper.position",
            "must be two fractions of the width and height as `X,Y`, each 0 to 1",
        ));
    }
    if let Some(glow) = &wallpaper.glow
        && !is_hex_color(glow)
    {
        errors.push(GrammarError::new(
            "wallpaper.glow",
            "must be exactly #rrggbb",
        ));
    }
}

fn validate_apps(
    apps: &BTreeMap<String, BTreeMap<String, toml::Value>>,
    errors: &mut Vec<GrammarError>,
) {
    for (app, table) in apps {
        if !is_name(app) {
            errors.push(GrammarError::new(
                format!("apps.{app}"),
                "app name must match [a-z0-9-]{1,32}",
            ));
            continue;
        }
        for (key, value) in table {
            let field = format!("apps.{app}[{key}]");
            if key.is_empty() || key.len() > 128 {
                errors.push(GrammarError::new(&field, "key must be 1 to 128 bytes"));
                continue;
            }
            // The allowlist is enforced here, inside the parse pipeline, so
            // there is no unvalidated path: a library caller cannot parse
            // and forget the separate check.
            if let Some(e) = crate::allowlist::check_app_value(app, key, value) {
                errors.push(e);
                continue;
            }
            // Backstop for strings: the kind checks above subsume it, but a
            // value that passed its kind is still bounded here.
            if let toml::Value::String(s) = value {
                if s.contains('\0') || s.chars().any(|c| c.is_control()) {
                    errors.push(GrammarError::new(
                        &field,
                        "must not contain control characters",
                    ));
                } else if s.len() > 512 {
                    errors.push(GrammarError::new(&field, "must be at most 512 bytes"));
                }
            }
        }
    }
}

/// The site page says a look's `name` matches its directory name; the tool
/// enforces it at `validate`/`build` time, where the directory is known.
/// Pure over the already-read directory name, so it stays testable.
pub fn check_name_matches_dir(raw: &RawLook, dir_name: &str) -> Option<GrammarError> {
    if raw.name != dir_name {
        Some(GrammarError::new(
            "name",
            format!("must match the look directory name `{dir_name}`"),
        ))
    } else {
        None
    }
}

/// Origin-dependent rules: the `license` requirement for shipped and
/// installed looks, plus the bundled-fonts license for every origin
/// (design section D13: a look carrying files in `fonts/` names their
/// license). Contrast refusal-vs-warning and the installed-never-
/// extended rule live with their callers ([`contrast`](crate::contrast),
/// [`resolve`](crate::resolve)), beside the data they need.
pub fn validate_for_origin(raw: &RawLook, origin: Origin) -> Vec<GrammarError> {
    let mut errors = Vec::new();
    let licensed = matches!(&raw.license, Some(license) if !license.is_empty());
    if origin.license_required() && !licensed {
        errors.push(GrammarError::new(
            "license",
            "shipped and installed looks require a license",
        ));
    }
    if !raw.fonts.files.is_empty() && !licensed {
        errors.push(GrammarError::new(
            "license",
            "looks bundling font files require a license",
        ));
    }
    errors
}

#[cfg(test)]
pub(crate) mod tests;
