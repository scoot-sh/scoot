//! Pure renderers for the first-party fragments (design section 3.3):
//! `scoot.toml` and `bar.toml` from a resolved look plus the environment's
//! resolved inputs (font files, the wallpaper's absolute path, the target
//! binary's feature set).
//!
//! The rendered fragments must pass the apps' own strict parsers, so the
//! renderers only emit keys those parsers accept today. One known naming
//! divergence: the design calls the cursor fill `cursor_accent` ("after
//! #572"), but the compositor still reads `cursor_color`
//! (`crates/scoot/src/compositor/config.rs:176`), so the renderer emits
//! `cursor_color`. `look-layer-scoot` renames it if it adds the field.

use std::collections::BTreeMap;

use crate::allowlist::{
    BACKDROP_BLUR_MAX, BACKDROP_STYLES, FILL_STYLES, FONT_FILE_KEY, MOTION_CURVES,
    MOTION_DURATION_MAX_MS, SHADOW_STYLES, check_app_value,
};
use crate::grammar::{GrammarError, is_hex_color};
use crate::resolved::{ResolvedLook, pt_to_px};
use crate::schema::Polarity;

/// The largest `bar.radius` the renderer emits: half scootbar's default
/// height (`DEFAULT_HEIGHT = 28` in `crates/scootbar/src/bar.rs:28-30`;
/// the `radius <= height / 2` refusal in `config.rs:1069-1081`). A look
/// never sets the bar height, so the height in effect is the default.
/// Overrides parse to 512 (valid under a taller user bar) and clamp
/// here, so the fragment passes scootbar's own parser as rendered.
pub const BAR_RADIUS_LIMIT: i64 = 14;

/// What the environment resolved: the tool (or the Nix build) fills these
/// in; the pure crate never touches the filesystem, fontconfig or the
/// network to find them.
#[derive(Debug, Clone, Default)]
pub struct RenderInputs {
    /// The look whose `[wallpaper]` unit this render wears instead of its
    /// own (`apply --wallpaper LOOK`), with a hash of that look's sources
    /// (`NAME:HASH`): the tool swaps the unit into the resolved look
    /// before rendering, and the cache key carries this so the two
    /// renders of one look never share a directory. `None`: its own.
    pub wallpaper_from: Option<String>,
    /// Absolute path of the wallpaper image. Required when the look names an
    /// image wallpaper; unused for a color wallpaper.
    pub wallpaper_abs: Option<String>,
    /// Absolute path of the look's `[apps.scoot] "wallpaper.image"`
    /// override: the file inside the directory of the look that declares
    /// it, the one `validate` checks. A relative value in the rendered
    /// fragment would resolve against the user's scoot config directory
    /// (`~/.config/scoot`: the look layer has no path of its own), so the
    /// override renders only through this; `None` leaves the key out and
    /// the look's own `[wallpaper] image` stands.
    pub scoot_image_abs: Option<String>,
    /// Where the worn wallpaper's subject sits: the composition of the
    /// scene beside its image ([`crate::scene::composition_beside`]),
    /// which the tool reads. `None`: no scene (a color, a URL wallpaper,
    /// a photo), and the lock screen's text keeps the left unless the
    /// look's `[apps.scootlock] text-side` says otherwise.
    pub wallpaper_composition: Option<crate::scene::Composition>,
    /// Resolved UI font file for the bar (`--ui-font-file`). When absent
    /// the fragment carries no `font` key and the bar falls back to its
    /// well-known font paths: scootbar reads a file path here, never a
    /// family name (`crates/scootbar/src/config.rs:87-90`).
    pub ui_font_file: Option<String>,
    /// Whether the target scootbar binary has the `popup` feature
    /// (`crates/scootbar/src/config.rs:396-401`): `popup-radius` is only
    /// emitted then, because the file denies unknown keys.
    pub bar_popup: bool,
    /// Override sections (the first dotted segment of an `[apps.scootbar]`
    /// key: `workspaces`, `clock`, ...) the target scootbar binary lacks:
    /// a build without that module's feature denies the whole table
    /// (`unknown field inactive-color, there are no fields` on a minimal
    /// bar), so those tokens are not rendered at all. Sorted, deduplicated
    /// by the tool; the renderer skips them defensively.
    pub bar_drop_sections: Vec<String>,
    /// Leave the cursor out of the scoot fragment: no `cursor_theme`,
    /// `cursor_size` or `cursor_color` keys. The Nix theme target
    /// `targets.cursor.enable = false` ("leave the cursor alone
    /// entirely") reaches the runtime this way: `scoot look sync`
    /// re-renders without the triple, so the look layer carries no
    /// cursor and the compositor keeps its own. Absent (false) renders
    /// exactly what it always has.
    pub omit_cursor: bool,
    /// Render the foot fragment in its pre-1.26 shape: one `[colors]`
    /// section, no `[main]` `initial-color-theme` key. foot 1.26.0 added
    /// the `[colors-dark]`/`[colors-light]` sections and the
    /// `initial-color-theme` values (as `1`/`2`, renamed to
    /// `dark`/`light` in the same release); older foots refuse the
    /// modern fragment under `foot --check-config`, so the tool renders
    /// this shape against them instead, with a note. Absent (false)
    /// renders the modern fragment.
    pub foot_legacy: bool,
    /// Whether the look's `fonts.mono` family is installed where foot can
    /// find it (the tool's font check found it by name). foot's session
    /// default names it only then, else fontconfig's `monospace`: a
    /// missing family would fall back to a proportional face and foot's
    /// warning banner. Absent (false) names `monospace`.
    pub mono_installed: bool,
}

/// Quote one TOML string value. Every input is already grammar-checked, so
/// this is the renderer's own quoting on top, never the only defense.
/// The focused ring's color: `focus`, its OKLCH chroma scaled by
/// `shape.ring-chroma` when the look sets one (`app_color::scale_chroma`).
/// The lab's `ringActiveColor` (`lab/src/tokens/resolve.ts`) is the twin.
pub fn ring_active_color(look: &ResolvedLook) -> String {
    let focus = &look.palette.focus;
    match (look.shape.ring_chroma, rgb_of(focus)) {
        (Some(k), Some(rgb)) => match crate::app_color::scale_chroma(rgb, k) {
            // Unchanged (a share of 1): the look's own spelling, case kept.
            same if same == rgb => focus.clone(),
            [r, g, b] => format!("#{r:02x}{g:02x}{b:02x}"),
        },
        _ => focus.clone(),
    }
}

/// The inactive ring's color: with `shape.ring-edge`, `foreground` at that
/// alpha as `#rrggbbaa` (a faint edge that reads over any wallpaper, the
/// compositor's ring colors take an alpha byte); else `border`. The lab's
/// `ringInactiveColor` (`lab/src/tokens/resolve.ts`) is the twin.
pub fn ring_inactive_color(look: &ResolvedLook) -> String {
    let p = &look.palette;
    match look.shape.ring_edge {
        Some(alpha) if is_hex_color(&p.foreground) => {
            let byte = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            format!("{}{byte:02x}", p.foreground)
        }
        _ => p.border.clone(),
    }
}

/// `#rrggbb` as bytes; `None` for anything else.
fn rgb_of(hex: &str) -> Option<[u8; 3]> {
    if !is_hex_color(hex) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[1 + 2 * i..3 + 2 * i], 16).ok();
    Some([byte(0)?, byte(1)?, byte(2)?])
}

fn toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn toml_value(v: &toml::Value) -> Result<String, GrammarError> {
    match v {
        toml::Value::String(s) => Ok(toml_str(s)),
        toml::Value::Integer(i) => Ok(i.to_string()),
        toml::Value::Float(f) => {
            if f.is_finite() {
                Ok(format!("{f:?}"))
            } else {
                Ok("0.0".to_string())
            }
        }
        toml::Value::Boolean(b) => Ok(b.to_string()),
        toml::Value::Array(items) => {
            let mut rendered = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    toml::Value::Array(_) | toml::Value::Table(_) => {
                        return Err(GrammarError::new(
                            "apps",
                            "per-app overrides must be strings, integers, floats, booleans or flat arrays of those",
                        ));
                    }
                    _ => rendered.push(toml_value(item)?),
                }
            }
            Ok(format!("[{}]", rendered.join(", ")))
        }
        _ => Err(GrammarError::new(
            "apps",
            "per-app overrides must be strings, integers, floats, booleans or flat arrays of those",
        )),
    }
}

/// One TOML key: bare when it is already bare, quoted otherwise. The
/// renderer never trusts the grammar alone: even a key that slipped past
/// validation renders quoted, so a newline, `=`, `[` or quote in it can
/// never open a new table or key.
fn toml_key(key: &str) -> String {
    if !key.is_empty()
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        key.to_string()
    } else {
        toml_str(key)
    }
}

/// A dotted key path: each segment quoted on its own, so `output.My
/// Monitor.image` renders as `output."My Monitor".image`.
fn toml_dotted(path: &str) -> String {
    path.split('.').map(toml_key).collect::<Vec<_>>().join(".")
}

/// Split `[apps.<app>]` overrides by their first dotted segment, checking
/// each key's name and value against the allowlist's kinds. The loader
/// re-checks; the renderer never trusts the tool, not even itself: the
/// parse gate refuses bad values, but a library caller can hand-build a
/// `ResolvedLook` past it, so this path checks values too, not only
/// names. Values render through [`toml_value`]; sections map each key
/// once, so a repeated key is one entry, never two.
fn override_sections(
    app: &str,
    apps: &BTreeMap<String, BTreeMap<String, toml::Value>>,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, GrammarError> {
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    if let Some(table) = apps.get(app) {
        for (key, value) in table {
            if let Some(e) = check_app_value(app, key, value) {
                return Err(e);
            }
            let (section, rest) = key.split_once('.').unwrap_or(("", key));
            sections
                .entry(section.to_string())
                .or_default()
                .insert(rest.to_string(), toml_value(value)?);
        }
    }
    Ok(sections)
}

/// Render the scoot fragment (`scoot.toml`): `[appearance]` colors and
/// widths, the cursor triple, `corner_radius`, and `[wallpaper]` as one
/// unit. Never autostart, binds, window rules, `[tty]`, `[renderer]`,
/// `[xwayland]` or `[virtual_input]`.
///
/// Overrides merge into the base tables: each section is emitted once, so
/// an override of `appearance.background_color` replaces the derived value
/// instead of opening a duplicate `[appearance]` table.
pub fn render_scoot(look: &ResolvedLook, inputs: &RenderInputs) -> Result<String, GrammarError> {
    let p = &look.palette;
    // A hand-built `ResolvedLook` skips the name grammar, so the comment
    // quotes rather than interpolates: a newline in the name stays one line.
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n",
        toml_str(&look.name)
    );
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let appearance = sections.entry("appearance".to_string()).or_default();
    appearance.insert(
        "focus_ring_width".to_string(),
        look.shape.ring_width.to_string(),
    );
    appearance.insert(
        "focus_ring_inactive_width".to_string(),
        look.shape.ring_inactive_width.to_string(),
    );
    appearance.insert(
        "focus_ring_active_color".to_string(),
        toml_str(&ring_active_color(look)),
    );
    appearance.insert(
        "focus_ring_inactive_color".to_string(),
        toml_str(&ring_inactive_color(look)),
    );
    appearance.insert("background_color".to_string(), toml_str(&p.background));
    appearance.insert("corner_radius".to_string(), look.shape.radius.to_string());
    // Only a look that opts in: one without a tint renders the fragment it
    // always did.
    if let Some(tint) = look.shape.ring_tint {
        appearance.insert("focus_ring_app_tint".to_string(), format!("{tint:?}"));
    }
    if let Some(glow) = look.shape.ring_glow {
        appearance.insert("focus_ring_glow".to_string(), format!("{glow:?}"));
    }
    // The windows cast the look's shared shadow preset, as the bar, the
    // launcher and the cards do; a look without one renders no key.
    if let Some(shadow) = &look.effects.shadow {
        appearance.insert("window_shadow".to_string(), toml_str(shadow));
    }
    // An opted-out cursor (`RenderInputs::omit_cursor`) leaves no cursor
    // keys at all: the layer then carries no cursor and whatever the
    // compositor already has (its own config, its built-in fallback)
    // stands.
    if !inputs.omit_cursor {
        appearance.insert("cursor_theme".to_string(), toml_str(&look.cursor.theme));
        appearance.insert("cursor_size".to_string(), look.cursor.size.to_string());
        if look.cursor.accent != "none" {
            appearance.insert("cursor_color".to_string(), toml_str(&look.cursor.accent));
        }
    }
    if let Some(wallpaper) = &look.wallpaper {
        let table = sections.entry("wallpaper".to_string()).or_default();
        if let Some(color) = &wallpaper.color {
            table.insert("color".to_string(), toml_str(color));
        } else {
            let abs = inputs.wallpaper_abs.as_ref().ok_or_else(|| {
                GrammarError::new(
                    "wallpaper.image",
                    "an image wallpaper needs its resolved absolute path",
                )
            })?;
            table.insert("image".to_string(), toml_str(abs));
            // `mode` and `fill` apply to an image only: scootbg refuses
            // them beside a color (`ImageOnly`), so a color wallpaper
            // carries neither, only `color` and `transition`.
            table.insert(
                "mode".to_string(),
                toml_str(wallpaper.mode.map(|m| m.as_str()).unwrap_or("fill")),
            );
            table.insert(
                "fill".to_string(),
                toml_str(
                    &wallpaper
                        .fill
                        .clone()
                        .unwrap_or_else(|| p.background.clone()),
                ),
            );
        }
        table.insert(
            "transition".to_string(),
            toml_str(wallpaper.transition.map(|t| t.as_str()).unwrap_or("none")),
        );
        // The tunables, as scoot's `[wallpaper]` takes them (strings);
        // validation refused them beside a transition that does not
        // animate, so they never reach scootbg as orphans.
        if let Some(ms) = wallpaper.duration_ms {
            table.insert("duration-ms".to_string(), toml_str(&ms.to_string()));
        }
        if let Some(position) = &wallpaper.position {
            table.insert("position".to_string(), toml_str(position));
        }
        if let Some(px) = wallpaper.feather {
            table.insert("feather".to_string(), toml_str(&px.to_string()));
        }
        if let Some(glow) = &wallpaper.glow {
            table.insert("glow".to_string(), toml_str(glow));
        }
        // Aspects, only when the look lists some (so no other look's
        // section, nor its fingerprint, changes), as given: scootbg finds
        // each file beside the image and beside each variant's.
        if let Some(aspects) = &wallpaper.aspects
            && wallpaper.color.is_none()
            && inputs.wallpaper_abs.is_some()
        {
            table.insert("aspects".to_string(), toml_str(aspects));
        }
        // Variants, only when the look has some: a `scheme` on every
        // look would change every section's fingerprint, and scootbg
        // would put each look's wallpaper back over a user's `set`.
        // Each file sits beside the base image (validation took bare
        // names only); the scheme is the look's polarity, the one
        // light/dark switch scoot has (`scoot look auto` swaps looks).
        if let Some(variants) = wallpaper.variant.as_ref().filter(|v| !v.is_empty())
            && wallpaper.color.is_none()
            && let Some(abs) = inputs.wallpaper_abs.as_deref()
        {
            let dir = std::path::Path::new(abs)
                .parent()
                .unwrap_or(std::path::Path::new("/"));
            table.insert("scheme".to_string(), toml_str(look.polarity.as_str()));
            for (name, variant) in variants {
                let file = dir.join(&variant.image);
                table.insert(
                    format!("variant.{name}.image"),
                    toml_str(&file.to_string_lossy()),
                );
                if let Some(time) = variant.time {
                    table.insert(format!("variant.{name}.time"), toml_str(time.as_str()));
                }
                if let Some(scheme) = variant.scheme {
                    table.insert(format!("variant.{name}.scheme"), toml_str(scheme.as_str()));
                }
            }
        }
    }
    for (section, mut keys) in override_sections("scoot", &look.apps)? {
        // The `wallpaper.image` override names a file in the look that
        // declares it; scoot would resolve the relative value against the
        // user's config directory instead (the layer has no path). It
        // renders only as the absolute path the tool resolved, and with
        // none the look's own image stands.
        if section == "wallpaper"
            && keys.remove("image").is_some()
            && let Some(abs) = &inputs.scoot_image_abs
        {
            keys.insert("image".to_string(), toml_str(abs));
        }
        sections.entry(section).or_default().extend(keys);
    }
    for (section, keys) in &sections {
        out.push_str(&format!("\n[{}]\n", toml_key(section)));
        for (key, value) in keys {
            out.push_str(&format!("{} = {value}\n", toml_dotted(key)));
        }
    }
    Ok(out)
}

/// Render the scootbar fragment (`bar.toml`): `[colors]`, the bar's style,
/// and allowlisted per-module visual keys. Never geometry, placement,
/// module lists or actions.
///
/// Like [`render_scoot`], overrides merge into the base tables: an override
/// of `colors.accent` replaces the derived value in `[colors]` instead of
/// appending a second entry, and `bar.*` overrides land in `[bar]`, never
/// as `bar.bar.*`.
pub fn render_bar(look: &ResolvedLook, inputs: &RenderInputs) -> Result<String, GrammarError> {
    let p = &look.palette;
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n",
        toml_str(&look.name)
    );
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let colors = sections.entry("colors".to_string()).or_default();
    for (key, color) in [
        ("background", &p.background),
        ("foreground", &p.foreground),
        ("accent", &p.accent),
        ("hover", &p.hover),
        ("dim", &p.dim),
        ("urgent", &p.urgent),
    ] {
        colors.insert(key.to_string(), toml_str(color));
    }
    // The state ladder, only for a bar with popups (the only part that
    // reads it; without `popup` the keys do not parse) and only when the
    // look opts in: five tints the bar blends over its popups.
    if inputs.bar_popup
        && let Some(state) = &look.state
    {
        for (key, color) in bar_state_colors(look, state)? {
            colors.insert(key.to_string(), toml_str(&color));
        }
    }
    let bar = sections.entry("bar".to_string()).or_default();
    bar.insert("radius".to_string(), look.shape.radius.to_string());
    if inputs.bar_popup {
        bar.insert("popup-radius".to_string(), look.shape.radius.to_string());
    }
    bar.insert("opacity".to_string(), format!("{:?}", look.opacity.bar));
    // The depth tokens, only when the look sets them: a look that does not
    // opt in renders the fragment it always did. A hand-built `ResolvedLook`
    // skips the schema, so the values are checked here too.
    for (key, value, options) in [
        ("shadow", &look.effects.shadow, SHADOW_STYLES),
        ("fill", &look.effects.fill, FILL_STYLES),
        ("motion", &look.effects.motion, MOTION_CURVES),
    ] {
        if let Some(value) = value {
            if !options.contains(&value.as_str()) {
                return Err(GrammarError::new(
                    format!("effects.{key}"),
                    format!("must be one of {}", options.join(", ")),
                ));
            }
            bar.insert(key.to_string(), toml_str(value));
        }
    }
    if let Some(ms) = look.effects.motion_duration_ms {
        if !(0..=MOTION_DURATION_MAX_MS).contains(&ms) {
            return Err(GrammarError::new(
                "effects.motion-duration-ms",
                format!("must be a whole number from 0 to {MOTION_DURATION_MAX_MS}"),
            ));
        }
        bar.insert("motion-duration-ms".to_string(), ms.to_string());
    }
    if let Some(bounce) = look.effects.motion_bounce {
        if !(0.0..=1.0).contains(&bounce) {
            return Err(GrammarError::new(
                "effects.motion-bounce",
                "must be a number from 0 to 1",
            ));
        }
        bar.insert("motion-bounce".to_string(), format!("{bounce:?}"));
    }
    // scootbar's `font` is a file path, never the family name `fonts.ui`
    // holds: emit it only with a resolved path, so a default `build` never
    // writes a `bar.toml` the font load refuses. Without one the bar falls
    // back to its well-known font paths.
    if let Some(font) = &inputs.ui_font_file {
        bar.insert("font".to_string(), toml_str(font));
    }
    bar.insert(
        "font-size".to_string(),
        pt_to_px(look.fonts.size).to_string(),
    );
    if let Some(weight) = look.fonts.ui_weight {
        bar.insert("font-weight".to_string(), checked_weight(weight)?);
    }
    for (section, keys) in override_sections("scootbar", &look.apps)? {
        // Tokens for modules the installed bar lacks never render: the
        // tool drops those sections against the binary's own parser (the
        // way `popup-radius` is dropped for a bar without `popup`), so a
        // shipped look still applies on the lightest bar.
        if inputs
            .bar_drop_sections
            .iter()
            .any(|dropped| dropped.as_str() == section)
        {
            continue;
        }
        sections.entry(section).or_default().extend(keys);
    }
    // Clamp `bar.radius` — derived and override alike — to what scootbar
    // accepts under the height in effect (see [`BAR_RADIUS_LIMIT`]).
    if let Some(bar) = sections.get_mut("bar")
        && let Some(radius) = bar.get("radius")
        && let Ok(n) = radius.parse::<i64>()
        && n > BAR_RADIUS_LIMIT
    {
        bar.insert("radius".to_string(), BAR_RADIUS_LIMIT.to_string());
    }
    for (section, keys) in &sections {
        out.push_str(&format!("\n[{}]\n", toml_key(section)));
        for (key, value) in keys {
            out.push_str(&format!("{} = {value}\n", toml_dotted(key)));
        }
    }
    Ok(out)
}

/// The bar fragment's `[colors]` keys for `state`: each step as a
/// `#rrggbbaa` tint, its role color taken from the colors the bar ends up
/// with ([`crate::ladder::bar_colors`]). A hand-built look with a
/// malformed color or alpha is refused here, as the schema refuses it on
/// parse.
fn bar_state_colors(
    look: &ResolvedLook,
    state: &crate::ladder::State,
) -> Result<[(&'static str, String); 5], GrammarError> {
    let (palette, _) = crate::ladder::bar_colors(look);
    state.tints(&palette).ok_or_else(|| {
        GrammarError::new(
            "state",
            "every color must be #rrggbb and every alpha 0.0 to 1.0",
        )
    })
}

/// The notification fragment's `[colors]` keys for `state`: the three
/// steps the cards read, as `#rrggbbaa` tints. The role colors are the
/// colors the fragment ends up with, so an `[apps.scootnotify]` override of
/// `colors.foreground` or `colors.accent` moves the tint with it, as the
/// bar's does. A hand-built look with a malformed color or alpha is
/// refused here, as the schema refuses it on parse.
fn notify_state_colors(
    look: &ResolvedLook,
    state: &crate::ladder::State,
) -> Result<[(&'static str, String); 3], GrammarError> {
    let mut palette = look.palette.clone();
    if let Some(overrides) = look.apps.get("scootnotify") {
        for (key, role) in [
            ("colors.foreground", &mut palette.foreground),
            ("colors.accent", &mut palette.accent),
        ] {
            if let Some(toml::Value::String(color)) = overrides.get(key) {
                color.clone_into(role);
            }
        }
    }
    let tint = |step: crate::ladder::Step| {
        step.tint(&palette).ok_or_else(|| {
            GrammarError::new(
                "state",
                "every color must be #rrggbb and every alpha 0.0 to 1.0",
            )
        })
    };
    // The `[colors]` key names, without the look's `colors.` prefix.
    Ok([
        ("hairline", tint(state.hairline)?),
        ("state-hover", tint(state.hover)?),
        ("state-selected", tint(state.selected)?),
    ])
}

/// Render the greeter fragment (`greet.toml`): the thirteen color roles
/// of the shell-app contract (design section 9), the look's UI sans at
/// its app size, opaque, with the look's radius. scootgreet reads this at
/// system build time only, never live; ReGreet's CSS beside it stays a
/// static leaf. Like [`render_scoot`], overrides merge into the base
/// tables: an `[apps.scootgreet]` `colors.*` key replaces the derived
/// role, and a dotless key (`font`, `font-size`, `opacity`, `radius`)
/// replaces the top-level value, so each is emitted once.
///
/// The lock screen reads this fragment too, and four keys are its own,
/// all the tool's (no `[apps.scootgreet]` override sets them):
/// `text-side`, the side its text column takes
/// ([`crate::scene::text_side`]: the look's `[apps.scootlock] text-side`,
/// else opposite the worn scene's subject; absent, the left), and
/// `display-font`, the clock's family (`fonts.display`; absent, the UI
/// face at its display optical size), and `motion` and `motion-bounce`,
/// the password field's curve (`[effects]`, each only when the look sets
/// it; no `motion` is reduced motion).
pub fn render_greet(look: &ResolvedLook, inputs: &RenderInputs) -> Result<String, GrammarError> {
    let p = &look.palette;
    // A hand-built `ResolvedLook` skips the name grammar, so the comment
    // quotes rather than interpolates: a newline in the name stays one line.
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n",
        toml_str(&look.name)
    );
    let mut top: BTreeMap<String, String> = BTreeMap::new();
    top.insert("font".to_string(), toml_str(&look.fonts.sans));
    top.insert(
        "font-size".to_string(),
        pt_to_px(look.fonts.app_size).to_string(),
    );
    // The greeter is opaque: no translucency token reaches it (design
    // section 9). The allowlist still holds `opacity`, so an override
    // may set it — but the derived value is always 1.0.
    top.insert("opacity".to_string(), "1.0".to_string());
    top.insert("radius".to_string(), look.shape.radius.to_string());
    if let Some(side) = crate::scene::text_side(look, inputs) {
        top.insert(crate::allowlist::TEXT_SIDE_KEY.to_string(), toml_str(side));
    }
    if let Some(family) = &look.fonts.display {
        top.insert(
            crate::allowlist::DISPLAY_FONT_KEY.to_string(),
            toml_str(family),
        );
    }
    // The field's motion, only when the look sets it (a fragment without
    // `motion` is the lock's reduced motion, as `none` is). A hand-built
    // `ResolvedLook` skips the schema, so the values are checked here too.
    if let Some(curve) = &look.effects.motion {
        if !MOTION_CURVES.contains(&curve.as_str()) {
            return Err(GrammarError::new(
                "effects.motion",
                format!("must be one of {}", MOTION_CURVES.join(", ")),
            ));
        }
        top.insert(crate::allowlist::MOTION_KEY.to_string(), toml_str(curve));
    }
    if let Some(bounce) = look.effects.motion_bounce {
        if !(0.0..=1.0).contains(&bounce) {
            return Err(GrammarError::new(
                "effects.motion-bounce",
                "must be a number from 0 to 1",
            ));
        }
        top.insert(
            crate::allowlist::MOTION_BOUNCE_KEY.to_string(),
            format!("{bounce:?}"),
        );
    }
    let mut colors: BTreeMap<String, String> = BTreeMap::new();
    for (key, color) in [
        ("background", &p.background),
        ("foreground", &p.foreground),
        ("dim", &p.dim),
        ("accent", &p.accent),
        ("urgent", &p.urgent),
        ("surface", &p.surface),
        ("hover", &p.hover),
        ("focus", &p.focus),
        ("border", &p.border),
        ("accent-fg", &p.accent_fg),
        ("selection", &p.selection),
        ("selection-text", &p.selection_text),
        ("match", &p.r#match),
    ] {
        colors.insert(key.to_string(), toml_str(color));
    }
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (section, keys) in override_sections("scootgreet", &look.apps)? {
        if section.is_empty() {
            top.extend(keys);
        } else if section == "colors" {
            colors.extend(keys);
        } else {
            // Unreachable today: the allowlist holds only `colors.*` and
            // the four dotless keys. Emit rather than drop, so a future
            // key is visible instead of silently lost.
            sections.entry(section).or_default().extend(keys);
        }
    }
    // Top-level keys first: TOML reads keys before the first table as
    // the root table, so these must precede `[colors]`.
    for (key, value) in &top {
        out.push_str(&format!("{} = {value}\n", toml_key(key)));
    }
    out.push_str("\n[colors]\n");
    for (key, value) in &colors {
        out.push_str(&format!("{} = {value}\n", toml_dotted(key)));
    }
    for (section, keys) in &sections {
        out.push_str(&format!("\n[{}]\n", toml_key(section)));
        for (key, value) in keys {
            out.push_str(&format!("{} = {value}\n", toml_dotted(key)));
        }
    }
    Ok(out)
}

/// Render the notification fragment (`notify.toml`): the thirteen color
/// roles of the shell-app contract (design section 9), the look's UI
/// font at its popup size, translucent at the popups opacity, with the
/// look's radius. scootnotify reads this at start and on re-theme; it
/// never reads Stylix. Like [`render_launch`], overrides merge into the
/// base tables: an `[apps.scootnotify]` `colors.*` key replaces the
/// derived role, and a dotless key (`font`, `font-size`, `opacity`,
/// `radius`) replaces the top-level value, so each is emitted once.
///
/// With `inputs.ui_font_file` the fragment also carries `font-file`, the
/// file the tool resolved the `fonts.ui` family to (fontconfig, or the
/// look's own `[fonts.files]` entry). It is left out when the look's
/// `[apps.<app>]` overrides `font`: that names another family, which the
/// resolved file is not.
pub fn render_notify(look: &ResolvedLook, inputs: &RenderInputs) -> Result<String, GrammarError> {
    render_shell_fragment(look, "scootnotify", inputs)
}

/// Render the launcher fragment (`launch.toml`): the thirteen color
/// roles of the shell-app contract (design section 9), the look's UI
/// font at its popup size, translucent at the popups opacity, with the
/// look's radius. scootlaunch reads this at every open; it never reads
/// Stylix. Like [`render_greet`], overrides merge into the base tables:
/// an `[apps.scootlaunch]` `colors.*` key replaces the derived role, and
/// a dotless key (`font`, `font-size`, `opacity`, `radius`) replaces the
/// top-level value, so each is emitted once.
///
/// With `inputs.ui_font_file` (the file the tool resolved `fonts.ui` to) the
/// fragment also carries `font-file`, so the app reads a path and walks no
/// font directory; see [`render_notify`].
pub fn render_launch(look: &ResolvedLook, inputs: &RenderInputs) -> Result<String, GrammarError> {
    render_shell_fragment(look, "scootlaunch", inputs)
}

/// The shared shell-app fragment renderer behind [`render_notify`] and
/// [`render_launch`]: the same thirteen roles, the same dotless keys,
/// the same `[icons] theme`, differing only in whose `[apps.<app>]`
/// overrides merge in. One function so the two fragments cannot drift
/// apart key by key.
fn render_shell_fragment(
    look: &ResolvedLook,
    app: &str,
    inputs: &RenderInputs,
) -> Result<String, GrammarError> {
    let p = &look.palette;
    // A hand-built `ResolvedLook` skips the name grammar, so the comment
    // quotes rather than interpolates: a newline in the name stays one line.
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n",
        toml_str(&look.name)
    );
    let mut top: BTreeMap<String, String> = BTreeMap::new();
    top.insert("font".to_string(), toml_str(&look.fonts.ui));
    top.insert(
        "font-size".to_string(),
        pt_to_px(look.fonts.popup_size).to_string(),
    );
    top.insert("opacity".to_string(), format!("{:?}", look.opacity.popups));
    top.insert("radius".to_string(), look.shape.radius.to_string());
    // The UI weight, for the app that draws its text at it (the launcher;
    // the notifier keeps a regular body under its heavier title), and only
    // when the look sets it.
    if crate::allowlist::reads_ui_weight(app)
        && let Some(weight) = look.fonts.ui_weight
    {
        top.insert("font-weight".to_string(), checked_weight(weight)?);
    }
    // The depth tokens, only for an app that reads them and only when the
    // look sets them: a look that does not opt in renders the fragment it
    // always did. A hand-built `ResolvedLook` skips the schema, so the
    // values are checked here too.
    if crate::allowlist::reads_depth(app) {
        for (key, value, options) in [
            ("shadow", &look.effects.shadow, SHADOW_STYLES),
            ("fill", &look.effects.fill, FILL_STYLES),
            ("motion", &look.effects.motion, MOTION_CURVES),
        ] {
            if let Some(value) = value {
                if !options.contains(&value.as_str()) {
                    return Err(GrammarError::new(
                        format!("effects.{key}"),
                        format!("must be one of {}", options.join(", ")),
                    ));
                }
                top.insert(key.to_string(), toml_str(value));
            }
        }
        if let Some(ms) = look.effects.motion_duration_ms {
            if !(0..=MOTION_DURATION_MAX_MS).contains(&ms) {
                return Err(GrammarError::new(
                    "effects.motion-duration-ms",
                    format!("must be a whole number from 0 to {MOTION_DURATION_MAX_MS}"),
                ));
            }
            top.insert("motion-duration-ms".to_string(), ms.to_string());
        }
        if let Some(bounce) = look.effects.motion_bounce {
            if !(0.0..=1.0).contains(&bounce) {
                return Err(GrammarError::new(
                    "effects.motion-bounce",
                    "must be a number from 0 to 1",
                ));
            }
            top.insert("motion-bounce".to_string(), format!("{bounce:?}"));
        }
    }
    // The frosted backdrop, only for an app that paints one and only when
    // the look sets it, checked here too for a hand-built `ResolvedLook`.
    if crate::allowlist::reads_backdrop(app) {
        if let Some(backdrop) = &look.effects.backdrop {
            if !BACKDROP_STYLES.contains(&backdrop.as_str()) {
                return Err(GrammarError::new(
                    "effects.backdrop",
                    format!("must be one of {}", BACKDROP_STYLES.join(", ")),
                ));
            }
            top.insert("backdrop".to_string(), toml_str(backdrop));
        }
        if let Some(tint) = look.effects.backdrop_tint {
            if !(0.0..=1.0).contains(&tint) {
                return Err(GrammarError::new(
                    "effects.backdrop-tint",
                    "must be a number from 0 to 1",
                ));
            }
            top.insert("backdrop-tint".to_string(), format!("{tint:?}"));
        }
        if let Some(blur) = look.effects.backdrop_blur {
            if !(0..=BACKDROP_BLUR_MAX).contains(&blur) {
                return Err(GrammarError::new(
                    "effects.backdrop-blur",
                    format!("must be a whole number from 0 to {BACKDROP_BLUR_MAX}"),
                ));
            }
            top.insert("backdrop-blur".to_string(), blur.to_string());
        }
    }
    let mut colors: BTreeMap<String, String> = BTreeMap::new();
    for (key, color) in [
        ("background", &p.background),
        ("foreground", &p.foreground),
        ("dim", &p.dim),
        ("accent", &p.accent),
        ("urgent", &p.urgent),
        ("surface", &p.surface),
        ("hover", &p.hover),
        ("focus", &p.focus),
        ("border", &p.border),
        ("accent-fg", &p.accent_fg),
        ("selection", &p.selection),
        ("selection-text", &p.selection_text),
        ("match", &p.r#match),
    ] {
        colors.insert(key.to_string(), toml_str(color));
    }
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    // The icon theme the app looks up names in: the look's `icons`
    // theme (Adwaita by default), overridable per app as
    // `[apps.<app>] "icons.theme"`.
    let mut icons: BTreeMap<String, String> = BTreeMap::new();
    icons.insert("theme".to_string(), toml_str(&look.icons_theme));
    let overrides = override_sections(app, &look.apps)?;
    let font_overridden = overrides
        .get("")
        .is_some_and(|keys| keys.contains_key("font"));
    for (section, keys) in overrides {
        if section.is_empty() {
            top.extend(keys);
        } else if section == "colors" {
            colors.extend(keys);
        } else if section == "icons" {
            icons.extend(keys);
        } else {
            // The notifier's `card.*` keys land here (`[card]`). Emit any
            // other section rather than drop it, so a future key is
            // visible instead of silently lost.
            sections.entry(section).or_default().extend(keys);
        }
    }
    // The notification cards' state ladder: the three steps the card reads,
    // when the look opts into `[state]`. A look without it renders exactly
    // the fragment it always did, and the daemon falls back to the ladder
    // of the foreground. The role colors come after the overrides above, so
    // an app's own `colors.foreground` or `colors.accent` moves the tint
    // with it.
    if app == "scootnotify"
        && let Some(state) = &look.state
    {
        for (key, tint) in notify_state_colors(look, state)? {
            colors.insert(key.to_string(), toml_str(&tint));
        }
    }
    // The resolved file for the family above: only while the family is the
    // look's, so an app that overrides `font` still names what it draws.
    if let Some(file) = inputs.ui_font_file.as_deref().filter(|_| !font_overridden) {
        top.insert(FONT_FILE_KEY.to_string(), toml_str(file));
    }
    // Top-level keys first: TOML reads keys before the first table as
    // the root table, so these must precede `[colors]`.
    for (key, value) in &top {
        out.push_str(&format!("{} = {value}\n", toml_key(key)));
    }
    out.push_str("\n[colors]\n");
    for (key, value) in &colors {
        out.push_str(&format!("{} = {value}\n", toml_dotted(key)));
    }
    out.push_str("\n[icons]\n");
    for (key, value) in &icons {
        out.push_str(&format!("{} = {value}\n", toml_dotted(key)));
    }
    for (section, keys) in &sections {
        out.push_str(&format!("\n[{}]\n", toml_key(section)));
        for (key, value) in keys {
            out.push_str(&format!("{} = {value}\n", toml_dotted(key)));
        }
    }
    Ok(out)
}

/// A `fonts.ui-weight` as a fragment value: a hand-built look skips the
/// schema, so the range is checked here too.
fn checked_weight(weight: u16) -> Result<String, GrammarError> {
    let (min, max) = crate::allowlist::FONT_WEIGHT_RANGE;
    if !(min..=max).contains(&i64::from(weight)) {
        return Err(GrammarError::new(
            "fonts.ui-weight",
            "must be a whole number from 100 to 900",
        ));
    }
    Ok(weight.to_string())
}

/// The GTK theme name from the look's polarity (Adwaita ships inside
/// GTK itself: no extra theme package, nothing invented). Matches the
/// home-manager profile's `gtkTheme` (`nix/modules/theme-home.nix`), so a
/// look renders the same theme name with and without Nix.
pub fn gtk_theme_name(dark: bool) -> &'static str {
    if dark { "Adwaita-dark" } else { "Adwaita" }
}

/// The Qt style from the look's polarity (the Adwaita-Qt style in the
/// look's variant, capitalized exactly as the plugin registers it).
/// Matches the profile's `qtStyle`.
pub fn qt_style_name(dark: bool) -> &'static str {
    if dark { "Adwaita-Dark" } else { "Adwaita" }
}

/// A `#rrggbb` token as opaque `#AARRGGBB` (what qt6ct color scheme
/// entries spell, lowercase like its shipped schemes).
pub fn qt_argb(color: &str) -> String {
    format!("ff{}", color.trim_start_matches('#').to_lowercase())
}

/// The same token translucent (placeholder text, the stock-scheme shape:
/// `#80ffffff` on dark schemes, `#80000000` on light ones).
pub fn qt_argb_soft(color: &str) -> String {
    format!("80{}", color.trim_start_matches('#').to_lowercase())
}

/// A font description for GTK and dconf (`Family 11`): the family plus
/// the app size, without a trailing `.0`.
pub fn font_desc(family: &str, size: f64) -> String {
    if size.fract() == 0.0 {
        format!("{family} {}", size as i64)
    } else {
        format!("{family} {size}")
    }
}

/// Render the GTK 3 `gtk.css`: the look's selection as direct rules.
/// GTK 3's parser dies on a `:root` block (`Theme parsing error:
/// gtk.css:18:1: Invalid name of pseudo-class`, measured live against
/// 3.24.52), and user `@define-color theme_*` overrides have no visible
/// effect on its embedded Adwaita (three stock roles sampled against the
/// look's tokens), so this file carries neither: just the selection
/// rules, with literal hexes, proven amber live on `gtk3-widget-factory`.
/// New GTK 3 apps take the look's selection; running ones keep theirs.
pub fn render_gtk3_css(look: &ResolvedLook) -> String {
    let p = &look.palette;
    let mut out = format!(
        "/* Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply. */\n",
        toml_str(&look.name)
    );
    out.push_str("entry selection,\n.view selection,\ntextview selection,\nrow:selected {\n");
    out.push_str(&format!("  background-color: {};\n", p.accent));
    out.push_str(&format!("  color: {};\n", p.accent_fg));
    out.push_str("}\n");
    out
}

/// Render the GTK 4 `gtk.css`: the look's accent and surfaces as
/// `@define-color` names plus the `:root` vars libadwaita widgets
/// actually paint with. The `:root` defaults live in libadwaita's own
/// stylesheet at THEME priority, so names alone never reach them; the
/// literal hexes (never `@`-references, which resolve per provider) make
/// the win unconditional. Measured live: libadwaita paints the look's
/// accent and surfaces from this file, while plain GTK 4 widgets keep
/// the stock accent (their theme does not read these names). Semantic
/// colors (destructive, success, warning, error) stay the toolkit
/// defaults: the look names no hues for them.
pub fn render_gtk4_css(look: &ResolvedLook) -> String {
    let p = &look.palette;
    let mut out = format!(
        "/* Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply. */\n",
        toml_str(&look.name)
    );
    for (name, color) in [
        ("accent_bg_color", &p.accent),
        ("accent_fg_color", &p.accent_fg),
        ("accent_color", &p.accent),
        ("window_bg_color", &p.background),
        ("window_fg_color", &p.foreground),
        ("view_bg_color", &p.background),
        ("view_fg_color", &p.foreground),
        ("headerbar_bg_color", &p.background),
        ("headerbar_fg_color", &p.foreground),
        ("headerbar_border_color", &p.dim),
        ("popover_bg_color", &p.background),
        ("popover_fg_color", &p.foreground),
        ("card_bg_color", &p.background),
        ("card_fg_color", &p.foreground),
        ("sidebar_bg_color", &p.background),
        ("sidebar_fg_color", &p.foreground),
    ] {
        out.push_str(&format!("@define-color {name} {color};\n"));
    }
    out.push_str(":root {\n");
    for (name, color) in [
        ("--accent-bg-color", &p.accent),
        ("--accent-fg-color", &p.accent_fg),
        ("--accent-color", &p.accent),
        ("--window-bg-color", &p.background),
        ("--window-fg-color", &p.foreground),
        ("--view-bg-color", &p.background),
        ("--view-fg-color", &p.foreground),
        ("--headerbar-bg-color", &p.background),
        ("--headerbar-fg-color", &p.foreground),
        ("--headerbar-border-color", &p.dim),
        ("--headerbar-backdrop-color", &p.background),
        ("--popover-bg-color", &p.background),
        ("--popover-fg-color", &p.foreground),
        ("--card-bg-color", &p.background),
        ("--card-fg-color", &p.foreground),
        ("--sidebar-bg-color", &p.background),
        ("--sidebar-fg-color", &p.foreground),
        ("--sidebar-backdrop-color", &p.background),
        ("--dialog-bg-color", &p.background),
        ("--dialog-fg-color", &p.foreground),
    ] {
        out.push_str(&format!("  {name}: {color};\n"));
    }
    out.push_str("}\n");
    out
}

/// Render the Qt color scheme (`qt/scoot-look.conf`): the look's palette
/// in qt6ct's own `[ColorScheme]` file shape (pinned qt6ct 0.11
/// `loadColorScheme`: `active_colors`, `inactive_colors`,
/// `disabled_colors`, each 21 entries in `QPalette::ColorRole` order).
/// Moved from the home-manager profile (`nix/modules/theme-home.nix`)
/// unchanged, so a look renders the same scheme with and without Nix.
///
/// Text roles carry the look's foreground, surfaces its background,
/// Highlight and Link its accent with the background on top (the AA
/// pairing the contrast checks measure); inactive mirrors active the way
/// the stock schemes do, and disabled drops the text roles to the look's
/// dim. No `[Fonts]` group: absent keys fall back to the application
/// font, which follows fontconfig.
///
/// One measured limit, not a rendering gap: under the Adwaita style the
/// look's palette never reaches QWidget apps (adwaita-qt's `polish`
/// replaces it with its fixed one, proven live against qtbase 6.11.2,
/// qt6ct 0.11 and adwaita-qt 1.4.2). The scheme still ships: a style that
/// honors `custom_palette` (Fusion does) paints it, and new processes read
/// it either way.
pub fn render_qt_scheme(look: &ResolvedLook) -> String {
    let p = &look.palette;
    let fg = qt_argb(&p.foreground);
    let bg = qt_argb(&p.background);
    let accent = qt_argb(&p.accent);
    let accent_fg = qt_argb(&p.background);
    let dim = qt_argb(&p.dim);
    let soft_fg = qt_argb_soft(&p.foreground);
    let soft_dim = qt_argb_soft(&p.dim);
    // Role order 0-20: WindowText Button Light Midlight Dark Mid Text
    // BrightText ButtonText Base Window Shadow Highlight
    // HighlightedText Link LinkVisited AlternateBase NoRole
    // ToolTipBase ToolTipText PlaceholderText.
    let active = [
        &fg, &bg, &fg, &dim, &bg, &dim, &fg, &accent, &fg, &bg, &bg, &dim, &accent, &accent_fg,
        &accent, &accent, &bg, &fg, &bg, &fg, &soft_fg,
    ];
    let disabled = [
        &dim, &bg, &fg, &dim, &bg, &dim, &dim, &dim, &dim, &bg, &bg, &dim, &dim, &dim, &accent,
        &accent, &bg, &fg, &bg, &dim, &soft_dim,
    ];
    let row = |colors: &[&String]| {
        colors
            .iter()
            .map(|c| format!("#{c}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let active_row = row(&active);
    let disabled_row = row(&disabled);
    format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n\
         [ColorScheme]\n\
         active_colors={active_row}\n\
         inactive_colors={active_row}\n\
         disabled_colors={disabled_row}\n",
        toml_str(&look.name),
    )
}

/// Render the qt6ct config: the Adwaita Qt style in the look's polarity
/// plus the Adwaita icon theme, with `custom_palette` pointing at the
/// scheme. `scheme_path` is the absolute path the entry carries (on a
/// plain install, through the state link, so a swap needs no rewrite).
/// Moved from the profile's `qtConf`, minus its `~` (qt6ct's own
/// `resolvePath` expands `~`; an absolute path needs no expansion).
/// Without both keys the platform theme keeps its default light palette.
pub fn render_qt6ct_conf(look: &ResolvedLook, scheme_path: &str) -> Result<String, GrammarError> {
    if scheme_path.is_empty()
        || scheme_path.len() > 4096
        || scheme_path.contains('\0')
        || scheme_path.chars().any(|c| c.is_control() || c == '"')
    {
        return Err(GrammarError::new(
            "color_scheme_path",
            "the Qt scheme path must be 1 to 4096 bytes with no control characters or quotes",
        ));
    }
    let dark = look.polarity == Polarity::Dark;
    Ok(format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n\
         [Appearance]\n\
         style={}\n\
         icon_theme={}\n\
         standard_dialogs=default\n\
         custom_palette=true\n\
         color_scheme_path={scheme_path}\n",
        toml_str(&look.name),
        qt_style_name(dark),
        look.icons_theme,
    ))
}

/// Render the GTK `settings.ini` (both versions, same content): the
/// theme, the icon theme, the look's sans, cursor and dark preference.
/// Moved from the profile's `gtkIni`, except the font size: the profile
/// hardcodes 11 pt, while the renderer uses the look's `fonts.app-size`
/// token (default 12), so a look controls its app text on both paths.
/// Newly started apps read it; running GTK 3 apps follow the same values
/// live through dconf instead.
pub fn render_gtk_ini(look: &ResolvedLook) -> String {
    let dark = look.polarity == Polarity::Dark;
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n\
         [Settings]\n",
        toml_str(&look.name)
    );
    for (key, value) in [
        ("gtk-theme-name", gtk_theme_name(dark).to_string()),
        ("gtk-icon-theme-name", look.icons_theme.clone()),
        (
            "gtk-font-name",
            font_desc(&look.fonts.sans, look.fonts.app_size),
        ),
        ("gtk-cursor-theme-name", look.cursor.theme.clone()),
        ("gtk-cursor-theme-size", look.cursor.size.to_string()),
        (
            "gtk-application-prefer-dark-theme",
            if dark { "true" } else { "false" }.to_string(),
        ),
        ("gtk-xft-antialias", "1".to_string()),
        ("gtk-xft-hinting", "1".to_string()),
    ] {
        out.push_str(&format!("{key}={value}\n"));
    }
    out
}

/// Render the fontconfig default (`10-scoot-look.conf`): the proportional
/// sans for sans-serif and system-ui (GTK/Qt apps, the greeter) and the terminal face
/// for monospace. Written as `match` rules with strong bindings, not
/// `<alias>` blocks. Family names pass the identifier grammar (no
/// `<>&"'` possible), so no XML escaping is needed on top.
///
/// Each rule tests `qual="first"`: it applies only when the generic is the
/// client's first choice, which is what a UI toolkit or terminal asks for.
/// fontconfig appends `sans-serif` behind every named sans face, so a rule
/// matching the generic anywhere would also replace an explicit "Arial" or
/// "Helvetica" with the look's face. `system-ui` takes the proportional
/// sans too: web pages name it first for native-looking text.
pub fn render_fontconfig(look: &ResolvedLook) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"fonts.dtd\">\n<fontconfig>\n",
    );
    out.push_str(&format!(
        "  <!-- Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply. -->\n",
        toml_str(&look.name)
    ));
    for (generic, family) in [
        ("sans-serif", &look.fonts.sans),
        ("system-ui", &look.fonts.sans),
        ("monospace", &look.fonts.mono),
    ] {
        out.push_str("  <match target=\"pattern\">\n");
        out.push_str(&format!(
            "    <test name=\"family\" qual=\"first\"><string>{generic}</string></test>\n"
        ));
        out.push_str(&format!(
            "    <edit name=\"family\" mode=\"prepend\" binding=\"strong\"><string>{family}</string></edit>\n"
        ));
        out.push_str("  </match>\n");
    }
    out.push_str("</fontconfig>\n");
    out
}

/// Render the foot fragment (`foot.ini`): `[main]` selects the look's
/// polarity as foot's initial theme (`initial-color-theme`: foot starts on
/// `colors-dark` unless it is set to `light`), and both `[colors-dark]`
/// and `[colors-light]` carry the look's 16 ANSI hues as `regular0-7`
/// then `bright0-7`, each with `alpha` from `opacity.terminal` (foot 1.28
/// has no `[colors]`). Both palettes hold the same hues on purpose:
/// whatever theme is in effect when a new terminal starts — the
/// fragment's own `initial-color-theme`, or the user's own `foot.ini`
/// setting when it comes after the include — the look's hues show.
/// `None` when the look has no `[terminal]` table: no fragment is ever
/// synthesized from the palette.
///
/// Needs foot 1.26 or newer (the release that added the themed sections;
/// see [`RenderInputs::foot_legacy`] for what older foots render).
/// Every hue is re-checked here, not only at parse: a library caller can
/// hand-build a `ResolvedLook` past the gate, and a newline in a hue would
/// otherwise open a new foot section (foot's `shell` key runs commands, so
/// a section break is a code-execution shape, not a color typo).
pub fn render_foot(look: &ResolvedLook) -> Result<Option<String>, GrammarError> {
    let Some(parts) = foot_parts(look)? else {
        return Ok(None);
    };
    let (theme, alpha) = (parts.theme, parts.alpha);
    // A hand-built `ResolvedLook` skips the name grammar, so the comment
    // quotes rather than interpolates: a newline in the name stays one line.
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n# Both themes carry the look's hues, so new terminals match whatever theme is in effect.\n",
        toml_str(&look.name)
    );
    out.push_str(&format!("\n[main]\ninitial-color-theme={theme}\n"));
    for section in ["colors-dark", "colors-light"] {
        out.push_str(&format!("\n[{section}]\nalpha={alpha:.2}\n"));
        out.push_str(&foot_color_lines(&parts));
    }
    Ok(Some(out))
}

/// foot's default config inside a scoot session (`look/xdg/foot/foot.ini`,
/// found through `XDG_CONFIG_DIRS` when the user has no `foot.ini` of
/// their own): `fragment` (the rendered [`render_foot`] or
/// [`render_foot_legacy`] text) with the look's terminal font and a
/// padding added to `[main]`. A user's own `foot.ini` replaces this file
/// whole, as foot reads only the first config it finds. The font is the
/// look's `fonts.mono` when `mono_installed` (the tool found the family),
/// else fontconfig's `monospace`: a family foot cannot find falls back to
/// a proportional face. A family name foot could misread (a control
/// character, `:`, `,`) also takes `monospace`.
pub fn render_foot_default(fragment: &str, look: &ResolvedLook, mono_installed: bool) -> String {
    let mono = look.fonts.mono.trim();
    let family = if mono_installed
        && !mono.is_empty()
        && !mono.chars().any(|c| c.is_control() || c == ':' || c == ',')
    {
        mono
    } else {
        "monospace"
    };
    let size = look.fonts.terminal_size;
    let mut main = String::new();
    if size.is_finite() && size > 0.0 {
        main.push_str(&format!("font={family}:size={size}\n"));
    } else {
        main.push_str(&format!("font={family}\n"));
    }
    main.push_str(&format!("pad={FOOT_PAD}x{FOOT_PAD}\n"));
    let mut out = String::from(
        "# foot's default config in a scoot session: the look's terminal colors, font and padding.\n# A foot.ini of your own replaces this file whole.\n",
    );
    match fragment.find("\n[main]\n") {
        Some(at) => {
            let split = at + "\n[main]\n".len();
            out.push_str(&fragment[..split]);
            out.push_str(&main);
            out.push_str(&fragment[split..]);
        }
        None => {
            out.push_str("\n[main]\n");
            out.push_str(&main);
            out.push_str(fragment);
        }
    }
    out
}

/// The padding [`render_foot_default`] gives the terminal, in pixels per
/// side.
pub const FOOT_PAD: u32 = 12;

/// Render the foot fragment in its pre-1.26 shape (`foot.ini`): one
/// `[colors]` section carrying the look's 16 ANSI hues as `regular0-7`
/// then `bright0-7`, with `alpha` from `opacity.terminal`. No `[main]`
/// section: foot before 1.23 has no `initial-color-theme` key at all
/// (and 1.23-1.25 spell its values `1`/`2`, not `dark`/`light`), and
/// before 1.26 it has no `[colors-dark]`/`[colors-light]` sections —
/// either refuses the modern fragment under `foot --check-config`, so
/// the tool renders this shape against those foots instead, with a
/// note. The single section holds the look's hues, which is what an old
/// foot starts new terminals on. `None` when the look has no
/// `[terminal]` table, like [`render_foot`].
pub fn render_foot_legacy(look: &ResolvedLook) -> Result<Option<String>, GrammarError> {
    let Some(parts) = foot_parts(look)? else {
        return Ok(None);
    };
    let alpha = parts.alpha;
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n# Legacy foot shape ([colors], foot before 1.26): new terminals start on the look's hues.\n",
        toml_str(&look.name)
    );
    out.push_str(&format!("\n[colors]\nalpha={alpha:.2}\n"));
    out.push_str(&foot_color_lines(&parts));
    Ok(Some(out))
}

/// The checked foot inputs both shapes share: the 16 hues, the theme name
/// for the look's polarity, and the terminal opacity. `None` when the
/// look has no `[terminal]` table.
struct FootParts<'a> {
    colors: &'a Vec<String>,
    /// The look's `background` and `foreground`: the terminal's own field
    /// and text, so a light look's terminal is light under any foot default.
    background: &'a str,
    foreground: &'a str,
    theme: &'a str,
    alpha: f64,
}

fn foot_parts(look: &ResolvedLook) -> Result<Option<FootParts<'_>>, GrammarError> {
    let Some(colors) = &look.terminal else {
        return Ok(None);
    };
    if colors.len() != 16 {
        return Err(GrammarError::new(
            "terminal.colors",
            format!("must hold exactly 16 colors, found {}", colors.len()),
        ));
    }
    for (i, color) in colors.iter().enumerate() {
        if !is_hex_color(color) {
            return Err(GrammarError::new(
                format!("terminal.colors[{i}]"),
                "must be exactly #rrggbb",
            ));
        }
    }
    for (field, color) in [
        ("palette.background", &look.palette.background),
        ("palette.foreground", &look.palette.foreground),
    ] {
        if !is_hex_color(color) {
            return Err(GrammarError::new(field, "must be exactly #rrggbb"));
        }
    }
    if !look.opacity.terminal.is_finite() || !(0.0..=1.0).contains(&look.opacity.terminal) {
        return Err(GrammarError::new("opacity.terminal", "must be 0.0 to 1.0"));
    }
    let theme = if look.polarity == Polarity::Dark {
        "dark"
    } else {
        "light"
    };
    Ok(Some(FootParts {
        colors,
        background: &look.palette.background,
        foreground: &look.palette.foreground,
        theme,
        alpha: look.opacity.terminal,
    }))
}

/// The look's field and text as foot's `background` and `foreground`, then
/// the 16 hues as `regular0-7` and `bright0-7`, hex without `#` (checked
/// by [`foot_parts`], so the slices are safe).
fn foot_color_lines(parts: &FootParts<'_>) -> String {
    let colors = parts.colors;
    let mut out = format!(
        "background={}\nforeground={}\n",
        &parts.background[1..],
        &parts.foreground[1..]
    );
    for (i, color) in colors.iter().enumerate() {
        // Foot's hex carries no `#`; the check above makes the slice safe.
        let key = if i < 8 {
            format!("regular{i}")
        } else {
            format!("bright{}", i - 8)
        };
        out.push_str(&format!("{key}={}\n", &color[1..]));
    }
    out
}
/// One `key=value` line for the line-based leaf formats (`fuzzel.ini`,
/// swaylock). Those formats have no string quoting, so the writer is the
/// quoting: a value that would open a new line (or smuggle NUL) is
/// refused, and every other byte renders literally. Keys are the
/// renderer's own fixed spellings, never interpolated, so only values
/// pass through here.
fn kv_line(key: &str, value: &str) -> Result<String, GrammarError> {
    if value.contains(['\n', '\r', '\0']) {
        return Err(GrammarError::new(
            "leaf",
            format!("value for `{key}` must stay on one line"),
        ));
    }
    Ok(format!("{key}={value}\n"))
}

/// A `#rrggbb` token as fuzzel's opaque `rrggbbaa` (its CLI and its
/// config spell colors without the `#`). The grammar guarantees the
/// shape on validated looks; a hand-built look carrying anything else
/// is refused here, so a broken config never reaches the app.
fn fuzzel_color(field: &str, color: &str) -> Result<String, GrammarError> {
    if !is_hex_color(color) {
        return Err(GrammarError::new(
            field,
            "must be exactly #rrggbb to render a leaf config",
        ));
    }
    Ok(format!("{}ff", &color[1..]))
}

/// A `#rrggbb` token as swaylock's `rrggbb` (its parser also takes a
/// leading `#` and an alpha pair, but the looks are opaque hex).
fn swaylock_color(field: &str, color: &str) -> Result<String, GrammarError> {
    if !is_hex_color(color) {
        return Err(GrammarError::new(
            field,
            "must be exactly #rrggbb to render a leaf config",
        ));
    }
    Ok(color[1..].to_string())
}

/// Render the launcher fragment (`fuzzel.ini`): the seven roles the
/// inlined CLI flags carry today (`fuzzel-theme.nix`), as a `[colors]`
/// table. No `[main]` section: the font, line count and every command
/// key (`launch-prefix`, `terminal`) stay the user's own config, exactly
/// what the flags leave alone today.
pub fn render_fuzzel(look: &ResolvedLook) -> Result<String, GrammarError> {
    let p = &look.palette;
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n",
        toml_str(&look.name)
    );
    out.push_str("\n[colors]\n");
    for (key, color) in [
        ("background", &p.background),
        ("text", &p.foreground),
        ("prompt", &p.foreground),
        ("match", &p.r#match),
        ("selection", &p.selection),
        ("selection-text", &p.selection_text),
        ("border", &p.focus),
    ] {
        let rendered = fuzzel_color(key, color)?;
        out.push_str(&kv_line(key, &rendered)?);
    }
    Ok(out)
}

/// Render the locker fragment (`swaylock`): the fourteen `key=value`
/// leaves the store config carries today (`idle-home.nix` `lockTheme`),
/// section-less, in swaylock's spelling.
pub fn render_swaylock(look: &ResolvedLook) -> Result<String, GrammarError> {
    let p = &look.palette;
    let mut out = format!(
        "# Rendered from look {} by scoot-look. Do not edit: re-rendered on every apply.\n",
        toml_str(&look.name)
    );
    out.push('\n');
    for (key, color) in [
        ("color", &p.background),
        ("inside-color", &p.background),
        ("ring-color", &p.focus),
        ("ring-ver-color", &p.accent),
        ("ring-clear-color", &p.hover),
        ("ring-wrong-color", &p.urgent),
        ("inside-ver-color", &p.accent),
        ("inside-clear-color", &p.hover),
        ("inside-wrong-color", &p.urgent),
        ("key-hl-color", &p.accent),
        ("bs-hl-color", &p.accent),
        ("text-color", &p.foreground),
        ("line-color", &p.border),
        ("separator-color", &p.border),
    ] {
        let rendered = swaylock_color(key, color)?;
        out.push_str(&kv_line(key, &rendered)?);
    }
    Ok(out)
}

/// Parse a rendered leaf fragment back: `[section]` headers, `key=value`
/// lines, `#` comments and blank lines. Anything else (a bare word, a
/// second `=`-less line, a broken header) is refused. The section-less
/// pairs of a swaylock fragment read under `""`. Strict by design: the
/// fragments never emit anything else, so a reparse failure names a
/// renderer bug, and `validate` runs this over exactly what `apply`
/// writes.
pub fn parse_kv_config(
    text: &str,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, GrammarError> {
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut current = String::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if !line.ends_with(']') || line.len() < 3 {
                return Err(GrammarError::new(
                    "leaf",
                    format!("line {} is not a section: {line}", index + 1),
                ));
            }
            current = line[1..line.len() - 1].to_string();
            if current.is_empty() || current.contains(['\n', '\r', '\0', '[', ']']) {
                return Err(GrammarError::new(
                    "leaf",
                    format!("line {} is not a section: {line}", index + 1),
                ));
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(GrammarError::new(
                "leaf",
                format!("line {} is not key=value: {line}", index + 1),
            ));
        };
        if key.is_empty() || key.contains(['\n', '\r', '\0']) {
            return Err(GrammarError::new(
                "leaf",
                format!("line {} has a bad key: {line}", index + 1),
            ));
        }
        sections
            .entry(current.clone())
            .or_default()
            .insert(key.to_string(), value.to_string());
    }
    Ok(sections)
}

/// A cache identity for `render.json`, not security: FNV-1a over the source
/// bytes. No hash crate enters the tree for this.
pub fn source_hash(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn json_str(s: &str) -> String {
    toml_str(s)
}

/// The `render.json` beside the fragments: the source, its hash and the
/// resolved inputs. The compositor reads this (not `<state>/look.json`,
/// which is the tool's record of the live choice) to tell that the layer's
/// identity changed.
pub fn render_json(name: &str, hash: &str, inputs: &RenderInputs) -> String {
    let wallpaper = inputs.wallpaper_abs.as_deref().unwrap_or("");
    let font = inputs.ui_font_file.as_deref().unwrap_or("");
    let mut dropped = inputs.bar_drop_sections.clone();
    dropped.sort();
    dropped.dedup();
    let dropped = dropped
        .iter()
        .map(|section| json_str(section))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"name\":{},\"source_hash\":{},\"wallpaper\":{},\"ui_font\":{},\"bar_popup\":{},\"bar_dropped\":[{dropped}],\"foot_legacy\":{}}}",
        json_str(name),
        json_str(hash),
        json_str(wallpaper),
        json_str(font),
        inputs.bar_popup,
        inputs.foot_legacy
    )
}

#[cfg(test)]
mod app_image_tests;
#[cfg(test)]
mod lock_motion_tests;
#[cfg(test)]
mod lock_side_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod weight_tests;
