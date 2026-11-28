//! `scoot-look import-base16`: the one base16-to-token mapping.
//!
//! A plain-install source of palettes (design section 5.3): what Stylix
//! gives a Nix user, `import-base16` gives anyone with a scheme file. Pure
//! by contract: bytes in, `look.toml` text out. No Wayland, no fontconfig,
//! no image decoder, no process spawning, nothing that needs Nix.
//!
//! # Input
//!
//! A base16 scheme file or the base24 superset, as YAML, or the JSON form
//! the Nix side serializes Stylix into (what `look-stylix-source` feeds
//! this same function). A leading UTF-8 BOM strips first. JSON when the
//! first non-whitespace byte is `{`, otherwise YAML. The YAML read is the
//! flat subset scheme files use: `key: value` mappings with `#` comments,
//! single or double quotes, one nested-map level by indentation (the
//! spec-0.11 `palette:` map, the companion maps below). The input caps at
//! 64 KiB. Tabs for indent, lists, flow collections, aliases/anchors,
//! block scalars and tags refuse with a named error.
//!
//! Slot sources (design section 5.3):
//!
//! | Token | Slot |
//! |---|---|
//! | `background`, `surface` | `base00` |
//! | `foreground` | `base05` |
//! | `dim` | `base03` |
//! | `accent`, `hover`, `focus` | `base0D` |
//! | `border` | `base03` |
//! | `urgent` | `base08` |
//! | `accent-fg` | `base00` (the look default) |
//! | `selection`, `selection-text` | `base02`, `base05` |
//! | `match` | `base0A` |
//! | `[terminal]` | ANSI 0-15 as `base00, base08, base0B, base0A, base0D, base0E, base0C, base05, base03, base08, base0B, base0A, base0D, base0E, base0C, base07` (base16's terminal order: foot `regular0-7` then `bright0-7`), only without `extends` |
//!
//! Slots read with or without a leading `#`, any case; anything else
//! refuses naming the slot. `base10..base17` (base24) must be well-formed
//! when present and are otherwise ignored: the mapping above is the whole
//! palette either way. Slots live in a nested `palette:` map (spec-0.11
//! files) or at the top level (older flat files); when both spell a slot
//! the nested one wins.
//!
//! # Companion data, when given
//!
//! `polarity` (or the scheme's `variant`): `dark` or `light`, else derived
//! from `base00` against `base05` (whichever is darker decides; tied, the
//! `0.18` luminance bar). `fonts`: `sansSerif` (or `sans`) goes to `sans`
//! and to `ui`, `monospace` (or `mono`) to `mono`, `ui` to `ui`. `sizes`:
//! `desktop` to `size`, `popups` to `popup-size`, `applications` to
//! `app-size`, `terminal` to `terminal-size`. `opacity`: `popups` and
//! `terminal`; the bar's is left unset, as today. `cursor`: `name` and
//! `size`. `image` (a file name inside the look directory, with an image
//! extension) plus `imageScalingMode` (or `mode`): one of
//! `fill | fit | stretch | center | tile`. `title`, `description`,
//! `license`: overrides for the generated text. Unknown keys are ignored: scheme files vary, and the mapping only
//! reads what it knows.
//!
//! # Output
//!
//! `look.toml` text for a source look of `Origin::User`: a look the user
//! chose, so a contrast shortfall warns and never refuses (the caller
//! measures it, as `validate` does; with `--extends` the child alone does
//! not resolve, so no contrast check runs here and the base catalog owner
//! reports it). `--extends` names a base look but is never checked against
//! a catalog here: any `[a-z0-9-]{1,32}` name is accepted. With `--extends`
//! the output is a
//! child: palette, companion fonts/sizes/opacity/cursor when given, the
//! wallpaper image when given, and nothing else (terminal and shape
//! inherit the base, design section 5.4). Without it the output is
//! complete: title, polarity,
//! fonts, `ring-width`, cursor, a flat `background` wallpaper and the
//! sixteen terminal hues. The generated display text (`title`,
//! `description`, `license`, `credits`) is sanitized to the grammar
//! (never refused: the scheme author's punctuation must not fail
//! an import), and every name, identifier, size and color is checked, so
//! the output always re-parses.
//!
//! # Limits
//!
//! The input caps at 64 KiB (`MAX_FILE_BYTES`). The YAML read refuses
//! tabs for indent, lists, flow collections, aliases/anchors, block
//! scalars and tags; see `parse` for the exact errors.

use std::collections::BTreeMap;

use crate::contrast::luminance;
use crate::grammar::{GrammarError, MAX_FILE_BYTES, is_identifier, is_name};

mod parse;

use parse::{Node, parse_json, parse_yaml};

/// Options for [`import_base16`]: `--name` and `--extends` as the CLI
/// spells them, plus the input file's stem as the last-resort name.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Explicit look name. Wins over the scheme's slug.
    pub name: Option<String>,
    /// Base look to extend. When set the output omits terminal, shape
    /// and wallpaper and inherits them.
    pub extends: Option<String>,
    /// The input file's stem, used only when the scheme names no slug.
    pub file_stem: Option<String>,
}

/// Read a base16 or base24 scheme and emit a source look's `look.toml`.
///
/// Refuses (naming the field) on: an oversized or non-UTF-8 file, NUL, bad
/// JSON/YAML, a missing or malformed `base00..base0F` slot, a malformed
/// present `base10..base17`, a bad `polarity`/`variant`, companion values
/// outside the grammar, a name that is no `[a-z0-9-]{1,32}`, or a bad
/// `extends`. A leading UTF-8 BOM strips before dispatch, so BOM-prefixed
/// YAML and JSON both import. Display text (`title`, `description`,
/// `license`) never refuses: it sanitizes. Never panics on malformed
/// input: every index is checked.
///
/// The ANSI terminal order (`TERMINAL_ORDER`): `base00, base08, base0B,
/// base0A, base0D, base0E, base0C, base05, base03, base08, base0B, base0A,
/// base0D, base0E, base0C, base07`.
pub fn import_base16(bytes: &[u8], opts: &ImportOptions) -> Result<String, GrammarError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(GrammarError::new(
            "scheme",
            format!("file larger than {MAX_FILE_BYTES} bytes"),
        ));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| GrammarError::new("scheme", "file is not valid UTF-8"))?;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    if text.chars().any(|c| c == '\0') {
        return Err(GrammarError::new("scheme", "NUL is refused everywhere"));
    }
    let doc = if text.bytes().any(|b| !b.is_ascii_whitespace()) {
        let first = text.bytes().find(|b| !b.is_ascii_whitespace());
        if first == Some(b'{') {
            parse_json(text)?
        } else {
            parse_yaml(text)?
        }
    } else {
        return Err(GrammarError::new("scheme", "empty scheme file"));
    };
    let scheme = Scheme::read(&doc)?;
    let name = resolve_name(&scheme, opts)?;
    if let Some(base) = &opts.extends
        && !is_name(base)
    {
        return Err(GrammarError::new("extends", "must match [a-z0-9-]{1,32}"));
    }
    Ok(emit(&scheme, &name, opts.extends.as_deref()))
}

/// ANSI 0-15 in base16 slots: foot `regular0-7` then `bright0-7`.
/// This is base16's terminal order (the styling guide's shell/foot
/// templates): normal black/red/green/yellow/blue/magenta/cyan/white,
/// then bright black (base03) and the hues again, ending in base07.
const TERMINAL_ORDER: [u8; 16] = [
    0x00, 0x08, 0x0B, 0x0A, 0x0D, 0x0E, 0x0C, 0x05, 0x03, 0x08, 0x0B, 0x0A, 0x0D, 0x0E, 0x0C, 0x07,
];

fn is_hex6(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

struct Scheme {
    slots: BTreeMap<String, String>,
    display_name: Option<String>,
    slug_hint: Option<String>,
    author: Option<String>,
    polarity: Option<String>,
    fonts: BTreeMap<String, String>,
    sizes: BTreeMap<String, f64>,
    opacity: BTreeMap<String, f64>,
    cursor_name: Option<String>,
    cursor_size: Option<i64>,
    image: Option<String>,
    image_mode: Option<String>,
    title: Option<String>,
    description: Option<String>,
    license: Option<String>,
}

impl Scheme {
    fn get<'a>(doc: &'a BTreeMap<String, Node>, key: &str) -> Option<&'a Node> {
        doc.get(key)
    }

    /// A slot from the nested `palette:` map first, else the top level.
    fn slot(doc: &BTreeMap<String, Node>, slot: &str) -> Option<String> {
        let nested = doc
            .get("palette")
            .and_then(Node::as_map)
            .and_then(|m| m.get(slot))
            .and_then(Node::as_str);
        nested
            .or_else(|| doc.get(slot).and_then(Node::as_str))
            .map(str::trim)
            .map(str::to_string)
    }

    fn read(doc: &BTreeMap<String, Node>) -> Result<Scheme, GrammarError> {
        let mut slots = BTreeMap::new();
        for n in 0..16 {
            let slot = format!("base{n:02X}");
            let raw = Self::slot(doc, &slot).ok_or_else(|| {
                GrammarError::new(&slot, format!("required slot `{slot}` is missing"))
            })?;
            slots.insert(slot.clone(), normalize_hex(&slot, &raw)?);
        }
        // base10..base17 (the base24 superset) must be well-formed
        // when present and are otherwise ignored: the palette mapping
        // above is the whole palette either way.
        for n in 0x10..0x18 {
            let slot = format!("base{n:02X}");
            if let Some(raw) = Self::slot(doc, &slot) {
                normalize_hex(&slot, &raw)?;
            }
        }
        let str_key = |key: &str| {
            Self::get(doc, key)
                .and_then(Node::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let mut fonts = BTreeMap::new();
        if let Some(map) = Self::get(doc, "fonts").and_then(Node::as_map) {
            for (slot, keys) in [
                ("sans", &["sansSerif", "sans"][..]),
                ("mono", &["monospace", "mono"][..]),
                ("ui", &["ui", "sansSerif", "sans"][..]),
            ] {
                for key in keys {
                    if let Some(v) = map.get(*key).and_then(Node::as_str) {
                        let v = v.trim().to_string();
                        if !v.is_empty() {
                            if !is_identifier(&v) {
                                return Err(GrammarError::new(
                                    format!("fonts.{key}"),
                                    "must be an identifier: ASCII letters, digits, space and -_.+, 1 to 64 bytes, starting with a letter or digit",
                                ));
                            }
                            fonts.insert(slot.to_string(), v);
                            break;
                        }
                    }
                }
            }
        }
        let mut sizes = BTreeMap::new();
        if let Some(map) = Self::get(doc, "sizes").and_then(Node::as_map) {
            for (from, to) in [
                ("desktop", "size"),
                ("popups", "popup-size"),
                ("applications", "app-size"),
                ("terminal", "terminal-size"),
            ] {
                if let Some(node) = map.get(from) {
                    let v = node.as_num().ok_or_else(|| {
                        GrammarError::new(format!("sizes.{from}"), "must be a number")
                    })?;
                    if !(4.0..=192.0).contains(&v) {
                        return Err(GrammarError::new(
                            format!("sizes.{from}"),
                            "must be 4 to 192 points",
                        ));
                    }
                    sizes.insert(to.to_string(), v);
                }
            }
        }
        let mut opacity = BTreeMap::new();
        if let Some(map) = Self::get(doc, "opacity").and_then(Node::as_map) {
            for key in ["popups", "terminal"] {
                if let Some(node) = map.get(key) {
                    let v = node.as_num().ok_or_else(|| {
                        GrammarError::new(format!("opacity.{key}"), "must be a number")
                    })?;
                    if !(0.0..=1.0).contains(&v) {
                        return Err(GrammarError::new(
                            format!("opacity.{key}"),
                            "must be 0.0 to 1.0",
                        ));
                    }
                    opacity.insert(key.to_string(), v);
                }
            }
        }
        let (cursor_name, cursor_size) = match Self::get(doc, "cursor").and_then(Node::as_map) {
            Some(map) => {
                let name = match map.get("name").and_then(Node::as_str) {
                    Some(v) if !v.trim().is_empty() => {
                        let v = v.trim().to_string();
                        if !is_identifier(&v) {
                            return Err(GrammarError::new(
                                "cursor.name",
                                "must be an identifier: ASCII letters, digits, space and -_.+, 1 to 64 bytes, starting with a letter or digit",
                            ));
                        }
                        Some(v)
                    }
                    _ => None,
                };
                let size = match map.get("size") {
                    Some(node) => {
                        let v = node
                            .as_num()
                            .ok_or_else(|| GrammarError::new("cursor.size", "must be a number"))?;
                        if v.fract() != 0.0 || !(4.0..=256.0).contains(&v) {
                            return Err(GrammarError::new("cursor.size", "must be 4 to 256"));
                        }
                        Some(v as i64)
                    }
                    None => None,
                };
                (name, size)
            }
            None => (None, None),
        };
        // The wallpaper image, when given: a file name inside the look
        // directory (the caller places the file there; the Nix side
        // copies Stylix's image to it), with an image extension, plus
        // the scaling mode (`imageScalingMode`, Stylix's name, or
        // `mode`). Refused unless both halves are present and shaped:
        // an image without a mode (or the reverse) cannot render.
        let image = match str_key("image") {
            Some(v) => Some(check_image_file(&v)?),
            None => None,
        };
        let image_mode = match str_key("imageScalingMode").or_else(|| str_key("mode")) {
            Some(v) => Some(check_image_mode(&v)?),
            None => None,
        };
        match (&image, &image_mode) {
            (Some(_), None) => {
                return Err(GrammarError::new(
                    "imageScalingMode",
                    "needs `imageScalingMode` (or `mode`) beside `image`",
                ));
            }
            (None, Some(_)) => {
                return Err(GrammarError::new(
                    "image",
                    "needs `image` beside `imageScalingMode` (or `mode`)",
                ));
            }
            _ => {}
        }
        // Display text never refuses: `emit` sanitizes `title`,
        // `description` and `license` to the grammar (bidi controls,
        // separators, `=[]{}\` and overlong text included).
        Ok(Scheme {
            slots,
            display_name: str_key("name").or_else(|| str_key("scheme")),
            slug_hint: str_key("slug"),
            author: str_key("author"),
            polarity: match str_key("polarity").or_else(|| str_key("variant")) {
                Some(p) if p == "dark" || p == "light" => Some(p),
                Some(bad) => {
                    return Err(GrammarError::new(
                        "polarity",
                        format!("`{bad}`: must be `dark` or `light`"),
                    ));
                }
                None => None,
            },
            fonts,
            sizes,
            opacity,
            cursor_name,
            cursor_size,
            image,
            image_mode,
            title: str_key("title"),
            description: str_key("description"),
            license: str_key("license"),
        })
    }
}

fn normalize_hex(slot: &str, raw: &str) -> Result<String, GrammarError> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if !is_hex6(hex) {
        return Err(GrammarError::new(
            slot,
            "must be six hex digits, with or without a leading `#`",
        ));
    }
    Ok(format!("#{}", hex.to_ascii_lowercase()))
}

/// A wallpaper image file name inside the look directory: relative, no
/// directory, an image extension scootbg decodes. The caller places the
/// file there (the Nix side copies Stylix's image to it); `build`
/// resolves it the way it resolves any bundled wallpaper.
fn check_image_file(raw: &str) -> Result<String, GrammarError> {
    let name = raw.trim();
    let lower = name.to_ascii_lowercase();
    let ok_ext = ["png", "jpg", "jpeg", "webp", "gif"]
        .iter()
        .any(|ext| lower.ends_with(&format!(".{ext}")));
    if name.is_empty()
        || name.len() > 128
        || name.contains('/')
        || name.contains('\\')
        || name == "."
        || name == ".."
        || name.chars().any(|c| c.is_control())
        || !ok_ext
    {
        return Err(GrammarError::new(
            "image",
            "must be a file name inside the look directory ending in .png, .jpg, .jpeg, .webp or .gif",
        ));
    }
    Ok(name.to_string())
}

/// A wallpaper scaling mode: exactly scootbg's five.
fn check_image_mode(raw: &str) -> Result<String, GrammarError> {
    let mode = raw.trim();
    if !["fill", "fit", "stretch", "center", "tile"].contains(&mode) {
        return Err(GrammarError::new(
            "imageScalingMode",
            format!("`{mode}`: must be fill, fit, stretch, center or tile"),
        ));
    }
    Ok(mode.to_string())
}

fn resolve_name(scheme: &Scheme, opts: &ImportOptions) -> Result<String, GrammarError> {
    if let Some(name) = &opts.name {
        if !is_name(name) {
            return Err(GrammarError::new("name", "must match [a-z0-9-]{1,32}"));
        }
        return Ok(name.clone());
    }
    for hint in [&scheme.slug_hint, &scheme.display_name, &opts.file_stem] {
        if let Some(hint) = hint
            && !hint.trim().is_empty()
        {
            let slug = slugify(hint);
            if !slug.is_empty() {
                if slug.len() > 32 {
                    return Err(GrammarError::new(
                        "name",
                        format!("derived name `{slug}` is longer than 32 bytes: pass --name"),
                    ));
                }
                return Ok(slug);
            }
        }
    }
    Err(GrammarError::new(
        "name",
        "no scheme name found: pass --name",
    ))
}

/// Lowercase, anything outside `[a-z0-9-]` becomes `-`, squeezed and
/// trimmed. `"Solarized Dark"` becomes `solarized-dark`.
fn slugify(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_dash = true;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            last_dash = false;
        } else if c == '-' {
            if !last_dash {
                out.push('-');
                last_dash = true;
            }
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Display text the grammar refuses is sanitized, never refused: the
/// scheme author's punctuation must not fail an import. Forbidden
/// characters become `-`, controls, bidi controls and line/paragraph
/// separators become a space, truncated to the byte cap on a char
/// boundary.
pub(crate) fn sanitize_display(s: &str, max_bytes: usize) -> String {
    let mut out = String::with_capacity(s.len().min(max_bytes));
    for c in s.chars() {
        if c == '\0'
            || c.is_control()
            || c == '\u{7f}'
            || ('\u{80}'..='\u{9f}').contains(&c)
            || matches!(
                c,
                '\u{200b}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{feff}'
                    | '\u{061c}'
                    | '\u{2028}'
                    | '\u{2029}'
            )
        {
            out.push(' ');
        } else if matches!(c, '=' | '[' | ']' | '"' | '\\') {
            out.push('-');
        } else {
            out.push(c);
        }
        if out.len() >= max_bytes {
            break;
        }
    }
    while out.len() > max_bytes {
        out.pop();
    }
    out.trim().to_string()
}

fn toml_str(s: &str) -> String {
    // Every string reaching here is grammar-safe (names, identifiers,
    // hex) or sanitized display text: no `"`, no `\`, no controls.
    debug_assert!(!s.contains(['"', '\\']) && !s.chars().any(|c| c.is_control()));
    format!("\"{s}\"")
}

fn toml_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

#[allow(clippy::too_many_lines)]
fn emit(scheme: &Scheme, name: &str, extends: Option<&str>) -> String {
    let s = |slot: &str| scheme.slots[slot].clone();
    // Design section 5.3: the one mapping. `surface` stays `base00`
    // because Stylix's own mako and fuzzel targets draw their cards on
    // `base00`; `selection`/`selection-text`/`match` take the base16
    // selection meanings, as Stylix's fuzzel target draws.
    let background = s("base00");
    let foreground = s("base05");
    let dim = s("base03");
    let accent = s("base0D");
    let urgent = s("base08");
    let title = scheme
        .title
        .clone()
        .unwrap_or_else(|| sanitize_display(scheme.display_name.as_deref().unwrap_or(name), 64));
    let title = sanitize_display(&title, 64);
    let description = scheme.description.clone().unwrap_or_else(|| {
        match (&scheme.display_name, &scheme.author) {
            (Some(n), Some(a)) => format!("Base16 {n} by {a}, imported as a scoot look."),
            (Some(n), None) => format!("Base16 {n}, imported as a scoot look."),
            (None, Some(a)) => format!("Base16 scheme by {a}, imported as a scoot look."),
            (None, None) => "Imported from a base16 scheme.".to_string(),
        }
    });
    let description = sanitize_display(&description, 200);
    let polarity = match scheme.polarity.as_deref() {
        Some("dark") => "dark".to_string(),
        Some("light") => "light".to_string(),
        _ => {
            if luminance(&background) <= luminance(&foreground) {
                "dark".to_string()
            } else {
                "light".to_string()
            }
        }
    };
    let mut out = String::new();
    out.push_str("schema = 1\n");
    out.push_str(&format!("name = {}\n", toml_str(name)));
    out.push_str(&format!("title = {}\n", toml_str(&title)));
    out.push_str(&format!("description = {}\n", toml_str(&description)));
    out.push_str(&format!("polarity = \"{polarity}\"\n"));
    if let Some(base) = extends {
        out.push_str(&format!("extends = {}\n", toml_str(base)));
    }
    if let Some(license) = &scheme.license {
        out.push_str(&format!(
            "license = {}\n",
            toml_str(&sanitize_display(license, 200))
        ));
    }
    if let Some(author) = &scheme.author {
        let credit = sanitize_display(
            &format!(
                "Base16 {} by {}.",
                scheme.display_name.as_deref().unwrap_or(name),
                author
            ),
            200,
        );
        out.push_str(&format!("credits = [{}]\n", toml_str(&credit)));
    }
    out.push_str("\n[palette]\n");
    out.push_str(&format!("background = {}\n", toml_str(&background)));
    out.push_str(&format!("foreground = {}\n", toml_str(&foreground)));
    out.push_str(&format!("dim = {}\n", toml_str(&dim)));
    out.push_str(&format!("accent = {}\n", toml_str(&accent)));
    out.push_str(&format!("urgent = {}\n", toml_str(&urgent)));
    out.push_str(&format!("surface = {}\n", toml_str(&background)));
    out.push_str(&format!("hover = {}\n", toml_str(&accent)));
    out.push_str(&format!("focus = {}\n", toml_str(&accent)));
    out.push_str(&format!("border = {}\n", toml_str(&dim)));
    out.push_str(&format!("accent-fg = {}\n", toml_str(&background)));
    out.push_str(&format!("selection = {}\n", toml_str(&s("base02"))));
    out.push_str(&format!("selection-text = {}\n", toml_str(&foreground)));
    out.push_str(&format!("match = {}\n", toml_str(&s("base0A"))));
    if extends.is_none() {
        out.push_str("\n[terminal]\ncolors = [");
        for (i, n) in TERMINAL_ORDER.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&toml_str(&s(&format!("base{n:02X}"))));
        }
        out.push_str("]\n");
    }
    // Fonts: the companion's `sansSerif` feeds `sans` and `ui`
    // (as scootbar.nix does today), `monospace` feeds `mono`.
    let ui = scheme.fonts.get("ui").cloned();
    let sans = scheme.fonts.get("sans").cloned();
    let mono = scheme.fonts.get("mono").cloned();
    let size = scheme.sizes.get("size").copied();
    let has_fonts = ui.is_some() || sans.is_some() || mono.is_some() || size.is_some();
    if extends.is_none() || has_fonts {
        out.push_str("\n[fonts]\n");
        out.push_str(&format!(
            "ui = {}\n",
            toml_str(ui.as_deref().or(sans.as_deref()).unwrap_or("DejaVu Sans"))
        ));
        out.push_str(&format!(
            "sans = {}\n",
            toml_str(sans.as_deref().or(ui.as_deref()).unwrap_or("DejaVu Sans"))
        ));
        out.push_str(&format!(
            "mono = {}\n",
            toml_str(mono.as_deref().unwrap_or("DejaVu Sans Mono"))
        ));
        let size = size.unwrap_or(10.0);
        out.push_str(&format!("size = {}\n", toml_num(size)));
        for key in ["popup-size", "app-size", "terminal-size"] {
            if let Some(v) = scheme.sizes.get(key) {
                out.push_str(&format!("{key} = {}\n", toml_num(*v)));
            }
        }
    }
    if !scheme.opacity.is_empty() {
        out.push_str("\n[opacity]\n");
        for key in ["popups", "terminal"] {
            if let Some(v) = scheme.opacity.get(key) {
                out.push_str(&format!("{key} = {}\n", toml_num(*v)));
            }
        }
    }
    if extends.is_none() {
        out.push_str("\n[shape]\nring-width = 2\n");
        let theme = scheme.cursor_name.as_deref().unwrap_or("Mocu");
        out.push_str(&format!("\n[cursor]\ntheme = {}\n", toml_str(theme)));
        if let Some(size) = scheme.cursor_size {
            out.push_str(&format!("size = {size}\n"));
        }
        match (&scheme.image, &scheme.image_mode) {
            (Some(image), Some(mode)) => {
                out.push_str(&format!(
                    "\n[wallpaper]\nimage = {}\nmode = {}\n",
                    toml_str(image),
                    toml_str(mode)
                ));
            }
            _ => {
                out.push_str(&format!(
                    "\n[wallpaper]\ncolor = {}\n",
                    toml_str(&background)
                ));
            }
        }
    } else {
        if scheme.cursor_name.is_some() || scheme.cursor_size.is_some() {
            out.push_str("\n[cursor]\n");
            if let Some(cursor_name) = &scheme.cursor_name {
                out.push_str(&format!("theme = {}\n", toml_str(cursor_name)));
            }
            if let Some(size) = scheme.cursor_size {
                out.push_str(&format!("size = {size}\n"));
            }
        }
        // A child with an image carries its own wallpaper unit (which
        // swaps whole, replacing the base's); without one it inherits
        // the base's, whatever that is.
        if let (Some(image), Some(mode)) = (&scheme.image, &scheme.image_mode) {
            out.push_str(&format!(
                "\n[wallpaper]\nimage = {}\nmode = {}\n",
                toml_str(image),
                toml_str(mode)
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests;
