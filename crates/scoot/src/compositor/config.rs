//! Loading `[layout]`/`[binds]`/`[autostart]` from a TOML config file into the types the
//! rest of the compositor already uses: [`scoot_core::Config`] and
//! [`Keybindings`].
//!
//! # Failure semantics (read this before changing any of them)
//!
//! - An explicit `--config PATH` that doesn't exist or can't be read is a
//!   hard startup error (see [`load`]) -- the caller pointed at this file on
//!   purpose, so silently ignoring it would be worse than failing loud.
//! - Every other failure -- no file at the default path, malformed TOML, an
//!   unknown field (`deny_unknown_fields`), a bad individual bind, input
//!   nested past the `toml` crate's own depth limits -- logs a
//!   `tracing::error!`/`tracing::warn!` and falls back to defaults. It never
//!   fails startup.
//!
//! That second rule is deliberate and easy to "fix" into a hard failure
//! without understanding the cost of doing so: on `--tty`, the real
//! deployment target, scoot *is* the session -- there is no other window
//! manager to fall back to and no easy remote access the way this project's
//! dev VM has over SSH. A compositor that refuses to start over a config
//! typo is a hard lockout on real hardware. Starting with defaults and
//! saying what's wrong in the log is strictly better than that, even though
//! it means a typo can go unnoticed until someone reads the log.
//!
//! One deliberate exception: `[tty] gpu`, when the file names a device,
//! behaves like `--gpu PATH` -- exactly that device, no fallback, and a
//! startup error when it cannot be driven. Falling back to the automatic
//! pick there would be fail-open (silently driving a device the user
//! explicitly ruled out), so the fail-closed refusal wins over the
//! never-block-startup rule for this one key. See [`LoadedConfig::gpu`]
//! and `tty::gpu::resolve`.
//!
//! `[wallpaper]` is read more leniently still, and deliberately: an unknown
//! key or a value of the wrong type in it costs only the wallpaper (startup
//! logs the problem and runs no `scootbg`; a reload refuses the field and
//! applies the rest), never the rest of the file. The one exception is a
//! skipped value nested more than 16 levels deep, which fails the whole
//! parse like malformed TOML rather than recursing through it. See
//! `wallpaper/section.rs` for why, and for the stack that bound protects.
//!
//! `[renderer] backend` is a near-miss worth spelling out, because it splits
//! the two halves across the rule. An *unknown* name (`backend = "vulkan"`)
//! is an ordinary malformed value: warn, use the default, start. But a name
//! this build knows and then cannot build -- `"gpu"` on a box with no
//! working EGL -- fails startup, from the config file exactly as from
//! `--renderer gpu`, because silently compositing with the other renderer
//! would make every "verified under GPU" claim false while looking fine.
//! That is not the lockout the rule above exists to prevent: `--tty` never
//! reaches it (without the `gpu-scanout` feature it warns and keeps the CPU
//! renderer in `render::resolve`; with it the fallback happens in `tty::init`
//! instead), so the only
//! sessions that can fail this way are `--headless` and `--nested`, both of
//! which are started from a shell that is still there to read the error.
//! `auto` never fails startup on any backend: every no-GPU outcome is the
//! CPU renderer plus a reason.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use scoot_core::{Action, Config};
use scoot_ipc::{TOAST_DURATION_DEFAULT_MS, TOAST_DURATION_MAX_MS, TOAST_DURATION_MIN_MS};
use serde::Deserialize;
use smithay::input::keyboard::{Keysym, xkb};

use crate::cli::{RendererRequest, renamed_renderer};

use super::decorations::{Appearance, Color, WindowShadow};
use super::global_shortcuts::{GlobalShortcuts, parse_global_key};
use super::input::keysym_named;
use super::keybindings::{BindFlags, Bound, Keybindings, Modifiers, ScrollDir, Trigger};
use super::output_config::{OutputEntries, OutputEntryConfig};
use super::output_scale::{MAX_SCALE, MIN_SCALE, clamp_scale, clamp_scale_range};
use super::rounded::mask::CornerProfile;
use super::wallpaper::{Table as WallpaperTable, WallpaperConfig, WallpaperSetting};
use super::window_rules::{
    DEFAULT_DRAG_MODIFIER, FloatingConfig, FloatingRules, WindowRuleConfig, drag_modifier,
};

/// `[layout]`. Mirrors `scoot_core::Config` field-for-field, each optional
/// so a partial table (e.g. just `gap`) leaves the rest at their defaults
/// rather than requiring every field to be repeated.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct LayoutConfig {
    gap: Option<i32>,
    column_widths: Option<Vec<f64>>,
    default_column_width: Option<usize>,
}

impl LayoutConfig {
    fn into_config(self) -> Config {
        let defaults = Config::default();
        Config {
            gap: self.gap.unwrap_or(defaults.gap),
            column_widths: self.column_widths.unwrap_or(defaults.column_widths),
            default_column_width: self
                .default_column_width
                .unwrap_or(defaults.default_column_width),
        }
        // Range/sanity clamping (negative gap, an out-of-range default
        // index, ...) is `World::new`'s job via `Config::validated`, not
        // this module's -- no need to duplicate it here.
    }
}

/// `[output]`. One field today: `scale`, the output scale scoot advertises
/// to clients and renders at (see `output_scale.rs`). `Option`-everything for
/// the same reason [`LayoutConfig`] is: a partial table leaves the rest at
/// their defaults.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct OutputConfig {
    scale: Option<f64>,
}

impl OutputConfig {
    /// Resolves `scale` to a usable value, warning (never failing) when it
    /// had to change the configured one -- the same graceful-degradation rule
    /// every other config field follows (see this module's doc).
    ///
    /// TOML can spell `nan` and `inf`, and `NaN.clamp(..)` propagates NaN
    /// rather than clamping, so non-finite values are rejected explicitly
    /// before the range clamp. `Scale::fractional_scale()` feeding
    /// `physical / scale` (and `wl_output.scale`'s `ceil`) with NaN or
    /// infinity is a compositor that lays nothing out, so this is a
    /// correctness bound, not taste. The clamp itself (`clamp_scale`) also
    /// resolves to the nearest multiple of 1/120, the finest
    /// `wp_fractional_scale_v1` can express -- see `output_scale.rs`. That
    /// resolution is silent: an in-range value like 1.33 is not a
    /// misconfiguration, so only the range clamp warns, never the
    /// quantization.
    fn into_scale(self) -> f64 {
        let Some(scale) = self.scale else {
            return 1.0;
        };
        if !scale.is_finite() {
            tracing::warn!(
                configured = scale,
                "output scale is not a finite number; using 1.0"
            );
            return 1.0;
        }
        let clamped = clamp_scale(scale);
        if clamp_scale_range(scale) != scale {
            tracing::warn!(
                configured = scale,
                resolved = clamped,
                min = MIN_SCALE,
                max = MAX_SCALE,
                "output scale is out of range; clamping"
            );
        }
        clamped
    }
}

/// `[appearance]`. Mirrors [`Appearance`] field for field, the same
/// `Option`-everything pattern [`LayoutConfig`] uses -- except each color
/// field is a raw `"#rrggbb"`/`"#rrggbbaa"` string here, parsed one at a
/// time in [`AppearanceConfig::into_appearance`] rather than by `serde`
/// directly, so one malformed color string degrades gracefully instead of
/// invalidating the whole `[appearance]` table -- see that function's doc
/// and `apply_binds`'s identical philosophy for `[binds]`.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct AppearanceConfig {
    focus_ring_width: Option<i32>,
    focus_ring_inactive_width: Option<i32>,
    focus_ring_active_color: Option<String>,
    focus_ring_inactive_color: Option<String>,
    /// `0.0` to `1.0`; clamped (with a warning) in `Appearance::clamped`.
    focus_ring_app_tint: Option<f32>,
    /// `0.0` to `1.0`; clamped (with a warning) in `Appearance::clamped`.
    focus_ring_glow: Option<f32>,
    /// `none`, `soft`, `deep` or `glow`: a raw string, parsed in
    /// `into_appearance` like `corner_profile`, so a typo degrades this one
    /// key to its default instead of the whole table.
    window_shadow: Option<String>,
    background_color: Option<String>,
    corner_radius: Option<i32>,
    /// A raw string, parsed in `into_appearance` like the colors, so a typo
    /// degrades this one key to its default instead of the whole table.
    corner_profile: Option<String>,
    cursor_size: Option<i32>,
    cursor_color: Option<String>,
    cursor_theme: Option<String>,
    cursor_hide_after_ms: Option<u64>,
    prefer_no_csd: Option<bool>,
}

impl AppearanceConfig {
    /// `gap` is the `[layout]` gap this same file resolved to, already put
    /// through [`Config::clamp_gap`] by the caller -- used to clamp
    /// `focus_ring_width` at load time (see [`Appearance::clamped`]). It has
    /// to be the clamped value, not the raw one: the ring is sized against
    /// half the gap, and `World::new` clamps the gap it actually lays out
    /// with, so measuring the ring against a larger raw number would let a
    /// ring through that is wider than half the gap the layout really uses.
    /// `Appearance::clamped` treats a negative gap as zero anyway, so the
    /// lower half of that clamp changes nothing here. That same call also
    /// bounds `cursor_size`, which has nothing to do with `gap` -- see
    /// [`Appearance::clamped`].
    fn into_appearance(self, gap: i32, layer: Option<&LayerFile>) -> (Appearance, Vec<String>) {
        let defaults = Appearance::default();
        let mut invalid = Vec::new();
        // A malformed color falls back to the look layer's value when the layer
        // provides that key (the caller reports it as invalid and shadowing),
        // else to the built-in default with a warning.
        let mut color = |field: Option<String>,
                         name: &'static str,
                         default: Color,
                         layer_key: &'static str| match field {
            None => default,
            Some(raw) => Color::parse(&raw).unwrap_or_else(|| {
                if let Some(layer_raw) = layer
                    .and_then(|layer| layer.appearance.as_ref())
                    .and_then(|appearance| layer_color_raw(appearance, layer_key))
                    && let Some(fallback) = Color::parse(layer_raw)
                {
                    invalid.push(format!("appearance.{layer_key}"));
                    fallback
                } else {
                    tracing::warn!(
                        field = name,
                        value = %raw,
                        "invalid color in config file; using the default for this field only"
                    );
                    default
                }
            }),
        };
        let appearance = Appearance {
            focus_ring_width: self.focus_ring_width.unwrap_or(defaults.focus_ring_width),
            // Unset stays unset: the ring then follows the active width.
            focus_ring_inactive_width: self.focus_ring_inactive_width,
            focus_ring_active_color: color(
                self.focus_ring_active_color,
                "focus_ring_active_color",
                defaults.focus_ring_active_color,
                "focus_ring_active_color",
            ),
            focus_ring_inactive_color: color(
                self.focus_ring_inactive_color,
                "focus_ring_inactive_color",
                defaults.focus_ring_inactive_color,
                "focus_ring_inactive_color",
            ),
            focus_ring_app_tint: self
                .focus_ring_app_tint
                .unwrap_or(defaults.focus_ring_app_tint),
            focus_ring_glow: self.focus_ring_glow.unwrap_or(defaults.focus_ring_glow),
            window_shadow: match self.window_shadow {
                None => defaults.window_shadow,
                Some(raw) => WindowShadow::parse(&raw).unwrap_or_else(|| {
                    tracing::warn!(
                        field = "window_shadow",
                        value = %raw,
                        "unknown window_shadow in config file (expected \"none\", \"soft\", \"deep\" or \"glow\"); using the default for this field only"
                    );
                    defaults.window_shadow
                }),
            },
            background_color: color(
                self.background_color,
                "background_color",
                defaults.background_color,
                "background_color",
            ),
            corner_radius: self.corner_radius.unwrap_or(defaults.corner_radius),
            corner_profile: match self.corner_profile {
                None => defaults.corner_profile,
                Some(raw) => CornerProfile::parse(&raw).unwrap_or_else(|| {
                    tracing::warn!(
                        field = "corner_profile",
                        value = %raw,
                        "unknown corner_profile in config file (expected \"circular\" or \"continuous\"); using the default for this field only"
                    );
                    defaults.corner_profile
                }),
            },
            cursor_size: self.cursor_size.unwrap_or(defaults.cursor_size),
            cursor_color: color(
                self.cursor_color,
                "cursor_color",
                defaults.cursor_color,
                "cursor_color",
            ),
            // An empty string is treated as unset rather than as a theme
            // named "": it is what a user writing `cursor_theme = ""` to mean
            // "no override" would expect, and `Theme::load` would otherwise
            // search for a theme that cannot exist.
            cursor_theme: self.cursor_theme.filter(|name| !name.is_empty()),
            cursor_hide_after_ms: self
                .cursor_hide_after_ms
                .unwrap_or(defaults.cursor_hide_after_ms),
            prefer_no_csd: self.prefer_no_csd.unwrap_or(defaults.prefer_no_csd),
        }
        .clamped(gap);
        (appearance, invalid)
    }
}

/// One raw color string from a validated layer's `[appearance]`, for the
/// bad-user-value fallback in [`AppearanceConfig::into_appearance`]. The
/// layer is strictly validated before it merges, so a color key present
/// here always parses there.
fn layer_color_raw<'a>(appearance: &'a AppearanceConfig, key: &str) -> Option<&'a str> {
    match key {
        "focus_ring_active_color" => appearance.focus_ring_active_color.as_deref(),
        "focus_ring_inactive_color" => appearance.focus_ring_inactive_color.as_deref(),
        "background_color" => appearance.background_color.as_deref(),
        "cursor_color" => appearance.cursor_color.as_deref(),
        _ => None,
    }
}

/// `[tty]`. One field today: `gpu`, the DRM device `--tty` drives when
/// the automatic choice is wrong (see `tty::gpu`). `Option`-everything for
/// the same reason [`LayoutConfig`] is: a partial table leaves the rest at
/// their defaults.
///
/// An empty `gpu = ""` is *not* normalized to `None` here: silently
/// dropping what the user wrote would be fail-open (driving the automatic
/// pick while the config names a device). It parses to `Some("")` and
/// `tty::gpu::resolve` refuses it with a hard startup error naming the key.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct TtyConfig {
    gpu: Option<PathBuf>,
}

/// `[renderer]`. One field today: `backend`, which renderer composites each
/// frame -- `"auto"` (the default: the GPU renderer on real hardware, the
/// CPU renderer everywhere else; never fails startup), `"cpu"` (pixman; the
/// only one that needs no graphics device), or `"gpu"` (GLES; scanout on
/// `--tty`). Named `backend` for the renderer *behind* the
/// compositor, which is a different axis from `--headless`/`--nested`/`--tty`
/// (how the compositor presents what it drew); `site/src/content/docs/scoot/backends.md` says so in as
/// many words.
///
/// A `String` rather than a `RendererRequest` so that an unrecognised name
/// degrades the way every other malformed value in this file does -- a
/// warning naming the key, and the default for that field only (see
/// [`RendererConfig::into_request`]) -- instead of `serde` rejecting the whole
/// file over one typo. `--renderer` refuses the same typo outright, because
/// a flag is a thing the user just typed and can retype.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct RendererConfig {
    backend: Option<String>,
}

impl RendererConfig {
    /// `None` when the file says nothing (or says something unusable), which
    /// is what lets `--renderer` and the built-in default share one
    /// resolution rule -- see `render::resolve`.
    fn into_request(self) -> Option<RendererRequest> {
        let name = self.backend?;
        if let Some(request) = RendererRequest::parse(&name) {
            return Some(request);
        }
        match renamed_renderer(&name) {
            Some(new) => tracing::warn!(
                backend = %name,
                "unknown [renderer] backend in config file: `{name}` was renamed to `{new}`; \
                 expected `cpu`, `gpu` or `auto`, using the default"
            ),
            None => tracing::warn!(
                backend = %name,
                "unknown [renderer] backend in config file; expected `cpu`, `gpu` or `auto`, \
                 using the default"
            ),
        }
        None
    }
}

/// `[xwayland]`. Two fields: `enabled`, whether to run an XWayland
/// server inside the session so X11-only applications get a `DISPLAY`;
/// and `fractional`, what X draws at a fractional `[output] scale`
/// (see [`XwaylandFractional`]). `Option`-everything for the same reason
/// [`LayoutConfig`] is: a partial table leaves the rest at their defaults.
///
/// Off unless both the file and the flag agree it is on -- more precisely,
/// `compositor::run` ORs `enabled` with `--xwayland`, since a flag can only
/// say yes. Needs a build with the `xwayland` Cargo feature (on by default;
/// only `--no-default-features` minimal builds lack it); without one the knob
/// parses but warns and the session runs Wayland-only (see
/// `compositor::xwayland`). `enabled` takes effect on restart, like `[tty]
/// gpu` and `[renderer] backend` -- a reload refuses changes with a message
/// naming that (see `reload.rs`); `fractional` re-applies live through the
/// one X-scale chooser (see `xwayland/scale.rs`).
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct XwaylandConfig {
    enabled: Option<bool>,
    fractional: Option<String>,
}

/// `[virtual_input]`. Two fields: `enabled`, whether the session offers the
/// virtual-pointer (`zwlr_virtual_pointer_manager_v1`) and virtual-keyboard
/// (`zwp_virtual_keyboard_manager_v1`) globals remote-control tools like
/// wayvnc need; and `binds`, whether virtual-keyboard keys run compositor
/// keybindings (default off -- see below). Each `Option` for the same
/// reason [`LayoutConfig`] is: an absent key leaves the default.
///
/// Off unless the file says on. Any same-uid client could bind these and
/// type and click as the user, so unlike the clipboard globals (which every
/// same-uid process can already reach past) they are not advertised at all
/// until `enabled` is set -- see `virtual_input.rs` and `site/src/content/docs/scoot/protocols.md`.
/// `binds` widens the same boundary one step further: with it on, a client
/// that can bind the virtual keyboard can also spawn programs through binds
/// (e.g. a terminal) -- the same trust boundary `protocols.md` already
/// states (no security-context support), so keep it off except for a
/// webtop/VNC session the remote user owns. Both take effect on restart: a
/// reload refuses changes with a message naming that (see `reload.rs`).
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct VirtualInputConfig {
    enabled: Option<bool>,
    binds: Option<bool>,
}

/// `[xwayland] fractional`: what the X server draws at when an `[output]
/// scale` is fractional (1.25, 1.5, ...). X toolkits scale only by integers,
/// so at a fractional scale X must draw at a whole one and scoot resamples:
///
/// - [`Sharp`](Self::Sharp): X draws at `ceil(scale)` (2 at 1.5) and scoot
///   scales down -- sharp, at about four times the buffer memory of drawing
///   at 1. The default, and today's behavior.
/// - [`Light`](Self::Light): at a non-integer scale X draws at
///   `floor(scale)` (1 below 2) and scoot scales up -- blurry, at about a
///   quarter of the memory.
///
/// Scale 1 and integer scales draw at themselves either way, byte for byte.
/// Resolved by [`resolve`](Self::resolve): the named value, or [`Sharp`](Self::Sharp)
/// when the table or key is absent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum XwaylandFractional {
    /// X draws at `ceil(scale)` at a fractional scale (the default).
    #[default]
    Sharp,
    /// X draws at `floor(scale)` at a non-integer scale.
    Light,
}

impl XwaylandFractional {
    /// The config-file spelling both ways, for the reload refusal message.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sharp => "sharp",
            Self::Light => "light",
        }
    }

    /// `[xwayland] fractional`, resolved: the named value, or [`Sharp`](Self::Sharp)
    /// when the table or key is absent. `Err` carries a value that names
    /// neither `sharp` nor `light` -- startup warns and draws sharp, a
    /// reload refuses it by name and keeps what the session has (the same
    /// shape as `[floating] modifier`'s [`drag_modifier`](super::window_rules::drag_modifier)).
    pub fn resolve(fractional: Option<&str>) -> Result<Self, String> {
        let Some(name) = fractional else {
            return Ok(Self::default());
        };
        match name.trim() {
            "sharp" => Ok(Self::Sharp),
            "light" => Ok(Self::Light),
            _ => Err(name.to_owned()),
        }
    }
}

/// `[autostart]`. One field: `commands`, a flat list of action strings in
/// exactly the grammar `scoot msg action ...` (and a config file's `[binds]`
/// values) use -- see `scootctl::action`, reused here rather than duplicated.
/// No ordering, no conditionals, no supervision: entries run once each, in
/// file order, before the `--` command (see `compositor::run`), and anything
/// fancier belongs in the session script. A reload runs the spawn delta on
/// top -- entries the session has not seen yet run once each (new `Spawn`
/// entries only; anything else is refused by name), or skip while locked
/// and run on the first unlocked reload instead (see `reload.rs`).
/// Parsed lazily one at a time (see
/// [`AutostartConfig::into_actions`]), so one bad entry can't take the rest
/// down with it -- the same isolation philosophy [`apply_binds`] has for
/// `[binds]`.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct AutostartConfig {
    #[serde(default)]
    commands: Vec<String>,
}

impl AutostartConfig {
    /// Parses every entry through the shared action grammar, keeping the ones
    /// that check out, in file order.
    ///
    /// A malformed entry (an unknown action, a missing argument, trailing
    /// text after the action) is skipped with a `tracing::warn!` naming just
    /// that entry; every other entry still runs. Fail-open, the same rule
    /// `[binds]` follows: on `--tty` scoot *is* the session, so a typo must
    /// never cost the session -- that refusal-to-start shape is the
    /// user-facing harm this degrades away from, and it is pinned by test
    /// (see `an_invalid_autostart_entry_is_skipped_and_the_session_still_starts`).
    fn into_actions(self) -> Vec<Action> {
        let mut actions = Vec::new();
        for command in &self.commands {
            match parse_autostart(command) {
                Ok(action) => actions.push(action),
                Err(reason) => {
                    tracing::warn!(
                        command = %command, %reason,
                        "skipping an invalid [autostart] entry"
                    );
                }
            }
        }
        actions
    }
}

/// `[animation]`. Three fields: `enabled`, whether tiled windows slide
/// horizontally and vertically to their new place instead of jumping (and
/// fade in on open); `duration_ms`, how
/// long one slide or fade takes; and `easing`, the curve (`ease-out`, `linear` or `spring`).
/// All `Option` so a partial table leaves the rest at defaults. Disabled by
/// default; a reload applies live, and disabling mid-slide or mid-fade snaps to the
/// target.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct AnimationConfig {
    enabled: Option<bool>,
    duration_ms: Option<u32>,
    easing: Option<String>,
}

impl AnimationConfig {
    fn into_settings(self) -> super::animation::AnimationSettings {
        use super::animation::{AnimationSettings, Easing};
        let defaults = AnimationSettings::default();
        let duration = match self.duration_ms {
            None => defaults.duration,
            Some(raw) => {
                let clamped = AnimationSettings::clamp_duration_ms(raw);
                if clamped.as_millis() as u32 != raw {
                    tracing::warn!(
                        duration_ms = raw,
                        "invalid [animation] duration_ms; clamped into range"
                    );
                }
                clamped
            }
        };
        let easing = match Easing::parse(self.easing.as_deref()) {
            Ok(easing) => easing,
            Err(name) => {
                tracing::warn!(
                    easing = %name,
                    "unknown [animation] easing; expected `ease-out`, `linear` or `spring`, using the default"
                );
                Easing::default()
            }
        };
        AnimationSettings {
            enabled: self.enabled.unwrap_or(defaults.enabled),
            duration,
            easing,
        }
    }
}

/// `[accessibility]`: session-wide preferences the shell apps follow over
/// IPC (the `accessibility` event kind, `ipc/accessibility.rs`). One key
/// today, `reduce-transparency`: frosted and translucent floating surfaces
/// draw opaque. Off by default; a reload applies it live. The table is
/// where `reduce-motion` will sit (`https://linear.app/yackey-labs/issue/YAC-433`).
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct AccessibilityConfig {
    reduce_transparency: Option<bool>,
}

impl AccessibilityConfig {
    fn into_settings(self) -> scoot_ipc::Accessibility {
        scoot_ipc::Accessibility {
            reduce_transparency: self.reduce_transparency.unwrap_or(false),
        }
    }
}

/// `[toast]`: brief, history-free confirmations for scoot's own actions and
/// for shell scripts that ask over IPC. A reload applies it live; the toast
/// itself is drawn by scootnotify (see `toast.rs`).
///
/// Bad values degrade the way every other field in this file does: a warning
/// naming the key and the default for that field only. `duration` is a
/// whole number of milliseconds, clamped into the ranges the emitter uses; a
/// negative number warns and takes the default (a clamp would silently turn
/// "0 = forever" into half a second).
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ToastConfig {
    enable: Option<bool>,
    duration: Option<i64>,
    position: Option<String>,
    screenshot: Option<bool>,
    clipboard: Option<bool>,
    reload: Option<bool>,
    look: Option<bool>,
    volume: Option<bool>,
    brightness: Option<bool>,
    microphone: Option<bool>,
}

impl ToastConfig {
    fn into_settings(self) -> super::toast::ToastSettings {
        let defaults = super::toast::ToastSettings::default();
        let duration_ms = match self.duration {
            None => defaults.duration_ms,
            Some(ms) if ms < 0 => {
                tracing::warn!(
                    duration = ms,
                    "[toast] duration must not be negative; using the default"
                );
                defaults.duration_ms
            }
            Some(ms) => {
                let clamped = u32::try_from(ms)
                    .unwrap_or(u32::MAX)
                    .clamp(TOAST_DURATION_MIN_MS, TOAST_DURATION_MAX_MS);
                if clamped != u32::try_from(ms).unwrap_or(u32::MAX) {
                    tracing::warn!(
                        duration = ms,
                        "[toast] duration is outside {}..={} ms; clamped",
                        TOAST_DURATION_MIN_MS,
                        TOAST_DURATION_MAX_MS
                    );
                }
                clamped
            }
        };
        let position = match self.position.as_deref() {
            None => defaults.position,
            Some(name) => match scoot_ipc::ToastPosition::parse(name) {
                Some(position) => position,
                None => {
                    tracing::warn!(
                        position = %name,
                        "[toast] position is not one of top-right, top-left, bottom-right or bottom-left; using the default"
                    );
                    defaults.position
                }
            },
        };
        super::toast::ToastSettings {
            enable: self.enable.unwrap_or(defaults.enable),
            duration_ms,
            position,
            screenshot: self.screenshot.unwrap_or(defaults.screenshot),
            clipboard: self.clipboard.unwrap_or(defaults.clipboard),
            reload: self.reload.unwrap_or(defaults.reload),
            look: self.look.unwrap_or(defaults.look),
            volume: self.volume.unwrap_or(defaults.volume),
            brightness: self.brightness.unwrap_or(defaults.brightness),
            microphone: self.microphone.unwrap_or(defaults.microphone),
        }
    }
}

/// `[scroll]`: how scroll binds count continuous motion into steps (see
/// `scroll_binds.rs`). `step` is a number (integer or float) of scroll units
/// per step; kept as a raw value so a wrong type warns and falls back to the
/// default instead of failing the file.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct ScrollConfig {
    step: Option<toml::Value>,
}

impl ScrollConfig {
    /// The step in force: the default when unset, a warned default when not a
    /// finite number, a warned clamp into range when out of it.
    fn step(&self) -> f64 {
        use super::scroll_binds::{DEFAULT_STEP, MAX_STEP, MIN_STEP};
        let Some(value) = &self.step else {
            return DEFAULT_STEP;
        };
        let number = match value {
            toml::Value::Float(number) => *number,
            toml::Value::Integer(number) => *number as f64,
            other => {
                tracing::warn!(step = %other, "[scroll] step must be a number; using the default");
                return DEFAULT_STEP;
            }
        };
        if !number.is_finite() {
            tracing::warn!(
                step = number,
                "[scroll] step must be finite; using the default"
            );
            return DEFAULT_STEP;
        }
        let clamped = number.clamp(MIN_STEP, MAX_STEP);
        if clamped != number {
            tracing::warn!(
                step = number,
                "[scroll] step is outside {MIN_STEP}..={MAX_STEP}; clamped"
            );
        }
        clamped
    }
}

/// The whole file. `binds`' values and `autostart`'s entries are parsed
/// lazily, one at a time (see [`apply_binds`] and
/// [`AutostartConfig::into_actions`]), so one bad bind or entry can't take
/// the rest down with it.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    #[serde(default)]
    layout: Option<LayoutConfig>,
    #[serde(default)]
    appearance: Option<AppearanceConfig>,
    #[serde(default)]
    output: Option<OutputConfig>,
    /// `[[outputs]]`, an array of tables: a scale and a mode per output,
    /// by name (see `output_config.rs`).
    #[serde(default)]
    outputs: Vec<OutputEntryConfig>,
    #[serde(default)]
    renderer: Option<RendererConfig>,
    #[serde(default)]
    tty: Option<TtyConfig>,
    #[serde(default)]
    xwayland: Option<XwaylandConfig>,
    #[serde(default)]
    virtual_input: Option<VirtualInputConfig>,
    #[serde(default)]
    autostart: Option<AutostartConfig>,
    #[serde(default)]
    animation: Option<AnimationConfig>,
    #[serde(default)]
    accessibility: Option<AccessibilityConfig>,
    #[serde(default)]
    toast: Option<ToastConfig>,
    #[serde(default)]
    scroll: Option<ScrollConfig>,
    #[serde(default)]
    gestures: Option<super::gesture::GesturesFile>,
    #[serde(default)]
    floating: Option<FloatingConfig>,
    /// `[switcher]`: the window switcher's scope and UI command (see
    /// `switcher/settings.rs`).
    #[serde(default)]
    switcher: Option<super::switcher::SwitcherFile>,
    /// `[lock]`: the lock command and the idle timeout (see
    /// `lock_command.rs`).
    #[serde(default)]
    lock: Option<super::lock_command::LockFile>,
    /// `[[window_rule]]`, an array of tables: see `window_rules.rs`.
    #[serde(default)]
    window_rule: Vec<WindowRuleConfig>,
    /// `[wallpaper]`: read by a `Deserialize` that never fails, so a
    /// mistake in it costs the wallpaper, never the rest of the file (see
    /// `wallpaper/section.rs`).
    #[serde(default)]
    wallpaper: Option<WallpaperConfig>,
    // `toml::Value`, not `String`, so one entry's table form (see
    // `parse_bind`) cannot fail the whole file's parse and run the session on
    // defaults: `apply_binds` validates each entry and skips a malformed one
    // with a warning.
    #[serde(default)]
    binds: HashMap<String, toml::Value>,
    /// `[global_shortcuts]`: user-assigned chords for portal global
    /// shortcuts, keyed `app-id:shortcut-id` (see
    /// `https://linear.app/yackey-labs/document/global-shortcuts-design-stage-1-compositor-side-c7be6e47935b`). Values are combo strings in the
    /// same spelling as `[binds]` keys; `"none"` clears. The app's
    /// `preferred_trigger` never auto-binds: only this table (or
    /// `ShortcutBind` IPC) assigns a chord.
    #[serde(default)]
    global_shortcuts: HashMap<String, String>,
}

/// What loading a config file (or using defaults) produces: always a
/// complete, usable triple, never a partial state -- see the module doc.
#[derive(Debug)]
pub struct LoadedConfig {
    pub config: Config,
    pub keybindings: Keybindings,
    /// Every `[binds]` entry that never made it into [`LoadedConfig::keybindings`],
    /// each with its reason (see [`scoot_ipc::SkippedBind`]): what startup
    /// warns about per entry, and what `scoot msg binds` lists beside the
    /// live rows. Empty when every entry applied.
    pub skipped_binds: Vec<scoot_ipc::SkippedBind>,
    /// `[global_shortcuts]`: the user-assigned chords for portal global
    /// shortcuts, with bad keys reported in `skipped`. Entries start
    /// unbound until an app registers the id; the chords then apply (see
    /// `global_shortcuts.rs`).
    pub global_shortcuts: GlobalShortcuts,
    pub appearance: Appearance,
    /// The resolved `[output] scale`, already clamped (or the default 1.0):
    /// the session default every output without an `[[outputs]]` entry of
    /// its own runs at.
    pub scale: f64,
    /// The usable `[[outputs]]` entries (see `output_config.rs`): a scale
    /// and a mode per output name, overriding `scale` (and `--mode`,
    /// `--width`/`--height`) for that output alone. Empty for a file with
    /// none, which leaves every output at the session default.
    pub outputs: OutputEntries,
    /// The `[tty] gpu` device path, when the file names one. `None` (the
    /// normal case) means the automatic search picks; `Some` means drive
    /// exactly that device, the way `--gpu PATH` does -- including its
    /// fail-closed refusal when the device cannot be driven. `--gpu` wins
    /// over this when both name one (see `tty::gpu::resolve`), and an
    /// explicitly-set-but-empty path in either is a hard startup error,
    /// not a silent fallback. Meaningless outside `--tty`, where
    /// `compositor::run` ignores it with a warning, for the same reason as
    /// `--gpu` itself.
    pub gpu: Option<PathBuf>,
    /// The `[renderer] backend` the file asks for, when it names a request
    /// this build knows (`cpu`, `gpu` or `auto`). `None` -- no `[renderer]`
    /// table, no `backend` key, or any other name (warned about at load,
    /// with the old `pixman`/`gles` spellings naming their new value) --
    /// leaves the choice to `--renderer`/`SCOOT_RENDERER`, and to the `auto`
    /// default when those are unset too. `--renderer` wins over this when
    /// both name one; see `render::resolve`, which is also where `--tty`
    /// overrides.
    pub renderer: Option<RendererRequest>,
    /// Whether the file asks for an XWayland server in the session. `false`
    /// (the default) means Wayland-only; `true` means start one, OR-ed with
    /// `--xwayland` in `compositor::run` (see [`XwaylandConfig`]). Needs a
    /// build with the `xwayland` Cargo feature (on by default; only
    /// `--no-default-features` minimal builds lack it), and takes effect on restart -- a
    /// reload refuses changes with a message naming that (see `reload.rs`).
    pub xwayland: bool,
    /// Whether the session offers the virtual-pointer and virtual-keyboard
    /// globals (`[virtual_input] enabled`, default `false`). `true` lets a
    /// remote-control tool like wayvnc bind them and type and click as the
    /// user; `false` (or no table) means the globals are not advertised at
    /// all. Takes effect on restart -- a reload refuses changes with a
    /// message naming that (see `reload.rs` and [`VirtualInputConfig`]).
    pub virtual_input: bool,
    /// Whether virtual-keyboard keys run compositor keybindings
    /// (`[virtual_input] binds`, default `false`). `true` lets a client
    /// that can bind the virtual keyboard also spawn programs through binds
    /// (the same trust boundary `protocols.md` states); `false` means
    /// virtual keys are forwarded to the focused window only, never
    /// intercepted. Takes effect on restart with `enabled` (see `reload.rs`
    /// and [`VirtualInputConfig`]).
    pub virtual_input_binds: bool,
    /// What the X server draws at a fractional `[output] scale`: `sharp`
    /// (`ceil`) or `light` (`floor`) -- see [`XwaylandFractional`]. Re-applied
    /// live by a reload through the one X-scale chooser (see
    /// `xwayland/scale.rs`).
    pub xwayland_fractional: XwaylandFractional,
    /// The `[xwayland] fractional` value, when it named neither `sharp` nor
    /// `light`: startup warned and draws sharp; a reload refuses it by name
    /// and keeps the session's (see `reload.rs`).
    pub invalid_xwayland_fractional: Option<String>,
    /// The `[autostart] commands` that parsed, in file order. Entries that
    /// did not parse were already warned about and dropped at load (see
    /// [`AutostartConfig::into_actions`]); an empty `Vec` -- no table, no
    /// `commands` key, or nothing usable in it -- means nothing runs before
    /// the `--` command. `compositor::run` drains these through `State::act`
    /// before spawning `--`, so the full action grammar applies (a non-`spawn`
    /// action at startup is the user's choice, documented as such), and
    /// seeds `State::startup_autostart` with them for the reload spawn
    /// delta: a later reload runs only entries absent from that snapshot
    /// (new spawns; anything else refuses by name), or skips while locked
    /// (see `reload.rs`).
    pub autostart: Vec<Action>,
    /// `[floating] auto` and the usable `[[window_rule]]`s: which windows
    /// float when they map (see `window_rules.rs`). Rules that parsed but
    /// could not be used are warned about at load and listed in
    /// [`LoadedConfig::skipped_rules`].
    pub floating: FloatingRules,
    /// One line per `[[window_rule]]` that was skipped as unusable, naming
    /// it by its position in the file and why -- what a reload lists in its
    /// `refused` reply. Empty when every rule was usable.
    pub skipped_rules: Vec<String>,
    /// `[floating] modifier`: held with the left button to move a floating
    /// window and with the right button to resize one (see
    /// `floating/grab.rs`). Super unless the file names another modifier.
    pub floating_modifier: scoot_ipc::Modifier,
    /// The `[floating] modifier` value, when it named no modifier: startup
    /// warned and uses the default; a reload refuses it by name and keeps
    /// the session's (see `reload.rs`).
    pub invalid_floating_modifier: Option<String>,
    /// `[wallpaper]`, its paths resolved against the config file's
    /// directory and `HOME`: what scoot hands `scootbg apply-config` (see
    /// `wallpaper.rs`). Absent, a usable section, or a section with a
    /// problem (named; startup logs it and runs nothing, a reload refuses
    /// the field).
    pub wallpaper: WallpaperSetting,
    /// What was left out of the user's `[wallpaper]` while a wallpaper
    /// still shows, one line each, naming its key: `[wallpaper.times]`
    /// values (see `wallpaper::section::check_times`; the default stands
    /// in for each), and, under a look whose section the user's keeps,
    /// whatever else in the user's section was refused (see
    /// `merge_layer`). Logged at load; a reload refuses each by name.
    pub wallpaper_left_out: Vec<String>,
    /// `[accessibility]`: what the shell apps are told over IPC
    /// (`reduce-transparency`), all off by default.
    pub accessibility: scoot_ipc::Accessibility,
    /// `[toast]`: the live gates, hold and corner for scoot's own brief
    /// confirmations (see `toast.rs`). Every source is on by default; a
    /// reload applies it live.
    pub toast: super::toast::ToastSettings,
    /// `[animation]`: the optional window slide, disabled by default.
    /// Re-applied live by a reload; disabling snaps any live slide.
    pub animation: super::animation::AnimationSettings,
    /// `[scroll] step`: continuous scroll units per scroll-bind step, already
    /// clamped (see `scroll_binds.rs`). Re-applied live by a reload.
    pub scroll_step: f64,
    /// `[gestures]`: touchpad swipes (see `gesture.rs`). Re-applied live by a
    /// reload; a swipe already in progress finishes under the old values.
    pub gestures: super::gesture::GestureConfig,
    /// `[gestures] client_gestures` (default `false`): whether the session
    /// advertises `zwp_pointer_gestures_v1` (see `gesture/client.rs`).
    /// Applied once at startup; a reload that disagrees is refused.
    pub client_gestures: bool,
    /// `[switcher]`: which windows a cycle covers and the UI command (see
    /// `switcher.rs`). Re-applied live by a reload, from the next cycle.
    pub switcher: super::switcher::SwitcherSettings,
    /// The `[switcher] scope` value, when it named no scope: startup warned
    /// and uses `all`; a reload refuses it by name and keeps the session's.
    pub invalid_switcher_scope: Option<String>,
    /// `[lock]`: the lock command and the idle timeout (see
    /// `lock_command.rs`). Re-applied live by a reload.
    pub lock: super::lock_command::LockSettings,
}

impl LoadedConfig {
    fn defaults() -> Self {
        Self {
            config: Config::default(),
            keybindings: Keybindings::default(),
            skipped_binds: Vec::new(),
            global_shortcuts: GlobalShortcuts::new(),
            appearance: Appearance::default(),
            scale: 1.0,
            outputs: OutputEntries::default(),
            gpu: None,
            renderer: None,
            xwayland: false,
            virtual_input: false,
            virtual_input_binds: false,
            xwayland_fractional: XwaylandFractional::default(),
            invalid_xwayland_fractional: None,
            autostart: Vec::new(),
            floating: FloatingRules::default(),
            skipped_rules: Vec::new(),
            floating_modifier: DEFAULT_DRAG_MODIFIER,
            invalid_floating_modifier: None,
            wallpaper: WallpaperSetting::Absent,
            wallpaper_left_out: Vec::new(),
            animation: super::animation::AnimationSettings::default(),
            accessibility: scoot_ipc::Accessibility::default(),
            toast: super::toast::ToastSettings::default(),
            scroll_step: super::scroll_binds::DEFAULT_STEP,
            gestures: super::gesture::GestureConfig::default(),
            client_gestures: false,
            switcher: super::switcher::SwitcherSettings::default(),
            invalid_switcher_scope: None,
            lock: super::lock_command::LockSettings::default(),
        }
    }

    /// For the tests that build a `LoadedConfig` from a parsed file with no
    /// path: a relative `[wallpaper]` image resolves against `/`.
    #[cfg(test)]
    fn from_file(file: FileConfig) -> Self {
        Self::from_file_with_vt(file, Path::new("/config.toml"), false)
    }

    /// Builds the loaded config from a parsed file. `path` is the file it
    /// came from, which relative `[wallpaper]` paths resolve against. `vt`
    /// says whether this session drives `--tty`, in which case the
    /// replacement table gets the `Ctrl+Alt+F1..F12` recovery bindings
    /// layered on last -- exactly what `tty::init` does to the startup
    /// table (see [`enforce_vt_binds`]). Startup itself always passes
    /// `false` here: the VT bindings are added later, once `--tty` is known
    /// to be the backend.
    fn from_file_with_vt(file: FileConfig, path: &Path, vt: bool) -> Self {
        Self::from_file_with_layer(file, path, vt, None).loaded
    }

    /// Builds the loaded config from a parsed file merged over an optional
    /// validated look layer. See [`merge_layer`] for the merge rules and
    /// [`AppearanceConfig::into_appearance`] for the bad-user-value
    /// fallback.
    fn from_file_with_layer(
        file: FileConfig,
        path: &Path,
        vt: bool,
        layer: Option<&LayerFile>,
    ) -> LayeredLoaded {
        let fade = layer.and_then(LayerFile::fade);
        let (file, shadowed) = match layer {
            Some(layer) => merge_layer(file, layer),
            None => (file, Vec::new()),
        };
        let config = file.layout.unwrap_or_default().into_config();
        let (appearance, invalid) = file
            .appearance
            .unwrap_or_default()
            .into_appearance(Config::clamp_gap(config.gap), layer);
        let scale = file.output.unwrap_or_default().into_scale();
        let outputs = OutputEntries::resolve(file.outputs);
        let gpu = file.tty.and_then(|tty| tty.gpu);
        let renderer = file.renderer.unwrap_or_default().into_request();
        let xwayland = file
            .xwayland
            .as_ref()
            .and_then(|xwayland| xwayland.enabled)
            .unwrap_or(false);
        let virtual_input = file
            .virtual_input
            .as_ref()
            .and_then(|virtual_input| virtual_input.enabled)
            .unwrap_or(false);
        let virtual_input_binds = file
            .virtual_input
            .as_ref()
            .and_then(|virtual_input| virtual_input.binds)
            .unwrap_or(false);
        let (xwayland_fractional, invalid_xwayland_fractional) = match XwaylandFractional::resolve(
            file.xwayland
                .as_ref()
                .and_then(|xwayland| xwayland.fractional.as_deref()),
        ) {
            Ok(fractional) => (fractional, None),
            Err(name) => {
                tracing::warn!(
                    fractional = %name,
                    "[xwayland] fractional is not one of sharp or light; X draws sharp at fractional scales"
                );
                (XwaylandFractional::default(), Some(name))
            }
        };
        let autostart = file.autostart.unwrap_or_default().into_actions();
        let (keybindings, skipped_binds) = keybindings_for(&file.binds, vt);
        let global_shortcuts = global_shortcuts_for(&file.global_shortcuts);
        let (floating_modifier, invalid_floating_modifier) =
            match drag_modifier(file.floating.as_ref()) {
                Ok(modifier) => (modifier, None),
                Err(name) => {
                    tracing::warn!(
                        modifier = %name,
                        "[floating] modifier is not one of super, alt, ctrl or shift; dragging \
                         floating windows with super"
                    );
                    (DEFAULT_DRAG_MODIFIER, Some(name))
                }
            };
        let (floating, skipped_rules) =
            FloatingRules::from_config(file.floating, &file.window_rule);
        let animation = file.animation.unwrap_or_default().into_settings();
        let accessibility = file.accessibility.unwrap_or_default().into_settings();
        let toast = file.toast.unwrap_or_default().into_settings();
        let scroll_step = file.scroll.unwrap_or_default().step();
        let gestures_file = file.gestures.unwrap_or_default();
        let gestures = gestures_file.resolve();
        let client_gestures = gestures_file.client_gestures();
        let super::switcher::ResolvedSwitcher {
            settings: switcher,
            invalid_scope: invalid_switcher_scope,
        } = file.switcher.unwrap_or_default().resolve();
        let lock = file.lock.unwrap_or_default().resolve();
        let wallpaper_left_out = file
            .wallpaper
            .as_ref()
            .map(|wallpaper| wallpaper.dropped_times.clone())
            .unwrap_or_default();
        for problem in &wallpaper_left_out {
            tracing::warn!(%problem, "[wallpaper]: left out; the wallpaper still shows");
        }
        let wallpaper =
            WallpaperSetting::resolve(file.wallpaper, path, std::env::var_os("HOME").as_deref());
        for skipped in &skipped_rules {
            tracing::warn!(rule = %skipped, "skipping an unusable [[window_rule]]");
        }
        LayeredLoaded {
            loaded: Self {
                config,
                keybindings,
                skipped_binds,
                global_shortcuts,
                appearance,
                scale,
                outputs,
                gpu,
                renderer,
                xwayland,
                virtual_input,
                virtual_input_binds,
                xwayland_fractional,
                invalid_xwayland_fractional,
                autostart,
                floating,
                skipped_rules,
                floating_modifier,
                invalid_floating_modifier,
                wallpaper,
                wallpaper_left_out,
                animation,
                accessibility,
                toast,
                scroll_step,
                gestures,
                client_gestures,
                switcher,
                invalid_switcher_scope,
                lock,
            },
            shadowed,
            invalid,
            // The snapshot is set by the load entry points (`load`,
            // `reload_from_with_layer`), which know whether these bytes are
            // the file's -- never here, which only sees the parsed form.
            user_text: None,
            fade,
        }
    }
}

/// A [`LoadedConfig`] built over an optional look layer, plus the look
/// report: the user keys that override look tokens (`shadowed`), and the
/// user keys whose bad values fell back to the layer's (`invalid`, each
/// also in `shadowed`). `user_text` is the snapshot for the look-scoped
/// reload: the user file's raw bytes when they loaded successfully, `None`
/// when the load ran on defaults (a look-only install with no user file).
/// A scoped reload never commits this field -- the snapshot advances only
/// on a successful plain load -- so it is `None` on that path by
/// construction.
pub struct LayeredLoaded {
    pub loaded: LoadedConfig,
    pub shadowed: Vec<String>,
    pub invalid: Vec<String>,
    pub user_text: Option<String>,
    /// The look layer's own `[wallpaper]` transition timing: how long a
    /// change to this look takes and on which curve, which the window
    /// chrome cross-fades along (`chrome_fade.rs`). Read from the layer,
    /// never the merged section: it is the look's timing even where the
    /// user's own `[wallpaper]` shadows the look's wallpaper. `None` with
    /// no layer, no wallpaper in it, or a transition that lands at once.
    pub fade: Option<scoot_rt::fade::Fade>,
}

/// The user file when there is none: what a look-only install merges its
/// layer over, at startup and on reload alike. One helper so the two paths
/// cannot diverge about what "no user file" means.
fn default_user_file() -> FileConfig {
    FileConfig::default()
}

/// The config file a session started from: the explicit `--config PATH`
/// when one was given, else the resolved XDG default path -- whether or
/// not a file existed there at startup. What `Request::Reload` re-reads
/// (see `reload.rs`); `None` only when no path resolves at all (neither
/// `XDG_CONFIG_HOME` nor `HOME` set), in which case a reload answers an
/// error rather than guessing.
///
/// Pure over its two env vars like [`default_path`], for the same testability
/// reason -- `run` passes the live ones.
pub fn startup_path(
    explicit: Option<&Path>,
    xdg_config_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    explicit
        .map(Path::to_owned)
        .or_else(|| default_path(xdg_config_home, home))
}

/// Re-reads `path` the way startup would, but without any of startup's
/// graceful degradation: this runs against a live session, where falling
/// back to defaults over a typo would silently revert what the user has.
///
/// - The file must read and the whole TOML must validate (`deny_unknown_fields`
///   included): anything less keeps the running config untouched and comes
///   back as an `Err` naming the path and the reason -- never defaults,
///   never a partial load, never an exit. `LoadedConfig::from_file`'s own
///   per-field fallbacks (one bad color, one bad bind) still apply *within*
///   a file that validates, the same isolation startup has.
/// - `vt` is whether this session drives `--tty` (see
///   [`LoadedConfig::from_file_with_vt`](LoadedConfig::from_file_with_vt)).
///
/// Test-only: live code reloads through [`reload_from_with_layer`] (with no
/// layer when none is in force), so both run the one implementation.
#[cfg(test)]
pub fn reload_from(path: &Path, vt: bool) -> Result<LoadedConfig, ReloadError> {
    reload_from_with_layer(path, vt, None).map(|layered| layered.loaded)
}

/// Re-reads `path` like [`reload_from`], merged over the active look layer's
/// fragment (`layer_text`, the raw `scoot.toml` bytes, `None` for no layer).
/// The merge runs on the pre-derivation values by [`merge_layer`]; a bad
/// user color for a key the layer provides falls back to the layer's value
/// and is reported in `invalid` (and `shadowing`).
///
/// A layer that fails the strict parse refuses the whole reload like a bad
/// file: the running config is untouched. Startup instead logs and runs
/// without the layer (see [`load_with_layer`]).
///
/// A missing user file with a layer present reloads over
/// [`default_user_file`] (the same defaults startup merges the layer over),
/// so a look-only install swaps looks live; without a layer it refuses like
/// any vanished path. Any other read failure, and any unparsable file,
/// refuses the reload and keeps the running config.
pub fn reload_from_with_layer(
    path: &Path,
    vt: bool,
    layer_text: Option<&str>,
) -> Result<LayeredLoaded, ReloadError> {
    let fail = |reason: String| ReloadError {
        path: path.to_owned(),
        reason,
    };
    let layer = match layer_text {
        Some(text) => Some(
            parse_layer(text)
                .map_err(|reason| fail(format!("the look layer is refused ({reason})")))?,
        ),
        None => None,
    };
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(source) if source.kind() == io::ErrorKind::NotFound && layer.is_some() => {
            let file = default_user_file();
            let layered = LoadedConfig::from_file_with_layer(file, path, vt, layer.as_ref());
            return Ok(LayeredLoaded {
                loaded: layered.loaded,
                shadowed: layered.shadowed,
                invalid: layered.invalid,
                user_text: None,
                fade: layered.fade,
            });
        }
        Err(source) => return Err(fail(source.to_string())),
    };
    toml::from_str::<FileConfig>(&text)
        .map(|file| {
            let layered = LoadedConfig::from_file_with_layer(file, path, vt, layer.as_ref());
            LayeredLoaded {
                loaded: layered.loaded,
                shadowed: layered.shadowed,
                invalid: layered.invalid,
                user_text: Some(text),
                fade: layered.fade,
            }
        })
        .map_err(|source| fail(source.to_string()))
}

/// Derives a [`LayeredLoaded`] for the look-scoped reload: the freshly read
/// layer merged under `snapshot` -- the user file's raw bytes from the last
/// successful plain load (`None` for a look-only install running on
/// defaults) -- instead of re-reading the file. Pending edits wait for the
/// user's own plain reload; a half-written file cannot refuse this path
/// because it is never read.
///
/// A layer that fails the strict parse refuses the whole reload, and so
/// does a snapshot that no longer parses (unreachable in practice: only
/// successfully loaded bytes are ever stored) -- and in both cases the
/// running config is untouched. The error names the look layer, never the
/// user's file: this path never reads it.
pub fn reload_scoped_from_snapshot(
    snapshot: Option<&str>,
    layer_text: &str,
    path: &Path,
    vt: bool,
) -> Result<LayeredLoaded, ScopedReloadError> {
    let layer = parse_layer(layer_text).map_err(|reason| ScopedReloadError { reason })?;
    let file = match snapshot {
        Some(text) => toml::from_str::<FileConfig>(text).map_err(|source| ScopedReloadError {
            reason: format!("the saved config snapshot no longer parses: {source}"),
        })?,
        None => default_user_file(),
    };
    let layered = LoadedConfig::from_file_with_layer(file, path, vt, Some(&layer));
    Ok(LayeredLoaded {
        loaded: layered.loaded,
        shadowed: layered.shadowed,
        invalid: layered.invalid,
        // Never committed: the snapshot advances only on a successful
        // plain load (see `reload.rs`).
        user_text: None,
        fade: layered.fade,
    })
}

/// A look-scoped reload that could not load. The running config is
/// untouched; the message is what the scoped `reload` reply (and the log)
/// carries. It names the look layer, never the user's config file: the
/// scoped path never reads that file, so blaming it would send the user to
/// the wrong place.
#[derive(Debug)]
pub struct ScopedReloadError {
    reason: String,
}

impl fmt::Display for ScopedReloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "could not reload the look layer: {}; keeping the running config",
            self.reason
        )
    }
}

impl std::error::Error for ScopedReloadError {}

/// Loads like [`load`], merged over the active look layer's fragment
/// (`layer_text`, `None` for no layer). A layer that fails the strict parse
/// logs and runs without the layer: startup never fails over a look, and
/// the user's own file still applies.
///
/// The merge builds from the user file this same call parsed (or
/// [`default_user_file`] when no user file exists or it does not parse,
/// logging the failure the same way `load` does): a single read, so a plain
/// install with only a look still gets the look, an unparsable user file
/// still gets the look on top of defaults, and no second read can race the
/// first.
pub fn load_with_layer(
    explicit: Option<&Path>,
    layer_text: Option<&str>,
) -> Result<LayeredStartup, ConfigFileError> {
    let Some(text) = layer_text else {
        let (loaded, user_text) = load(explicit)?;
        return Ok(LayeredStartup {
            loaded,
            shadowed: Vec::new(),
            invalid: Vec::new(),
            layer_warning: None,
            user_text,
        });
    };
    let layer = match parse_layer(text) {
        Ok(layer) => layer,
        Err(reason) => {
            let (loaded, user_text) = load(explicit)?;
            return Ok(LayeredStartup {
                loaded,
                shadowed: Vec::new(),
                invalid: Vec::new(),
                layer_warning: Some(format!(
                    "the look layer is refused ({reason}); starting without it"
                )),
                user_text,
            });
        }
    };
    // One read of the user's file, shared with the merge below. The arms
    // follow `load_from`/`parse_or_defaults`' "never block startup" rule but
    // keep the parsed `FileConfig`, so the merge never re-reads and no second
    // read can race the first. `user_text` is `Some` only when these exact
    // bytes parsed, so the look-scoped reload's snapshot never holds a file
    // the session did not run.
    let (file, path, user_text) = match explicit {
        Some(path) => match fs::read_to_string(path) {
            Err(source) => {
                return Err(ConfigFileError {
                    path: path.to_owned(),
                    source,
                });
            }
            Ok(text) => match toml::from_str::<FileConfig>(&text) {
                Ok(file) => (file, path.to_owned(), Some(text)),
                Err(error) => {
                    tracing::error!(
                        path = %path.display(), %error,
                        "could not parse config file; using defaults"
                    );
                    (default_user_file(), path.to_owned(), None)
                }
            },
        },
        None => {
            match default_path(
                std::env::var_os("XDG_CONFIG_HOME"),
                std::env::var_os("HOME"),
            ) {
                // Neither XDG_CONFIG_HOME nor HOME is set: nowhere sensible
                // to look, same as "the default file doesn't exist".
                None => (default_user_file(), PathBuf::from("/config.toml"), None),
                Some(path) => match fs::read_to_string(&path) {
                    Ok(text) => match toml::from_str::<FileConfig>(&text) {
                        Ok(file) => (file, path, Some(text)),
                        Err(error) => {
                            tracing::error!(
                                path = %path.display(), %error,
                                "could not parse config file; using defaults"
                            );
                            (default_user_file(), path, None)
                        }
                    },
                    Err(source) if source.kind() == io::ErrorKind::NotFound => {
                        (default_user_file(), path, None)
                    }
                    Err(source) => {
                        tracing::error!(
                            path = %path.display(), %source,
                            "could not read the default config file; using defaults"
                        );
                        (default_user_file(), path, None)
                    }
                },
            }
        }
    };
    let layered = LoadedConfig::from_file_with_layer(file, &path, false, Some(&layer));
    Ok(LayeredStartup {
        loaded: layered.loaded,
        shadowed: layered.shadowed,
        invalid: layered.invalid,
        layer_warning: None,
        user_text,
    })
}

/// A [`load_with_layer`] result: the loaded config, the user keys that
/// override look tokens, the user keys whose bad values fell back to the
/// layer's, the warning when the layer was refused, and the snapshot text
/// for the look-scoped reload: the user file's raw bytes when they parsed
/// successfully, `None` when there was no file (or it did not parse, in
/// which case the load ran on defaults). Startup seeds
/// [`State::user_snapshot`](super::state::State::user_snapshot) from this;
/// a scoped reload merges its fresh layer under that snapshot instead of
/// re-reading the file.
pub struct LayeredStartup {
    pub loaded: LoadedConfig,
    pub shadowed: Vec<String>,
    pub invalid: Vec<String>,
    pub layer_warning: Option<String>,
    pub user_text: Option<String>,
}

/// A strictly validated look layer: the fragment's `[appearance]` and
/// `[wallpaper]` as the file had them, every key allowlisted and every
/// value of the allowlisted kind (see [`validate_layer`]).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerFile {
    appearance: Option<AppearanceConfig>,
    wallpaper: Option<WallpaperConfig>,
}

impl LayerFile {
    /// The look's change timing: its top-level `[wallpaper]` transition
    /// keys (see [`scoot_rt::fade::Fade::from_wallpaper`]), `None` without
    /// a wallpaper or for one that lands at once.
    fn fade(&self) -> Option<scoot_rt::fade::Fade> {
        let top = &self.wallpaper.as_ref()?.top;
        scoot_rt::fade::Fade::from_wallpaper(
            top.transition.as_deref(),
            top.duration_ms.as_deref(),
            top.easing.as_deref(),
        )
    }
}

/// Parses a look fragment and strictly validates it: only `appearance` and
/// `wallpaper` tables (`deny_unknown_fields` refuses a `[binds]`, a
/// `[layout]` or anything else by name), then every present value against
/// scoot's allowlist from `scoot-look` -- the same crate the tool renders
/// the fragment from, so the validator and the loader cannot disagree.
/// Any refusal names the key; the whole layer goes with it.
fn parse_layer(text: &str) -> Result<LayerFile, String> {
    let file: LayerFile = toml::from_str(text).map_err(|error| error.to_string())?;
    validate_layer(&file)?;
    Ok(file)
}

/// Validates a parsed layer against scoot's allowlist: every present key
/// allowlisted for `scoot`, every present value of the allowlisted kind. A
/// look may set colors, geometry, fonts, opacity, the wallpaper and the
/// cursor -- never a command, a bind, an autostart entry, or any restart-
/// only key, and the bar's geometry stays out the same way. `wallpaper.image`
/// is the one key whose rendered form differs from its authoring grammar
/// (an absolute path the tool resolved, not a relative one), so it is
/// checked as an absolute path here rather than through the relative kind.
fn validate_layer(layer: &LayerFile) -> Result<(), String> {
    if let Some(appearance) = &layer.appearance {
        check_layer_int("appearance.focus_ring_width", appearance.focus_ring_width)?;
        check_layer_int(
            "appearance.focus_ring_inactive_width",
            appearance.focus_ring_inactive_width,
        )?;
        check_layer_int("appearance.corner_radius", appearance.corner_radius)?;
        if let Some(tint) = appearance.focus_ring_app_tint
            && let Some(error) = scoot_look::check_app_value(
                "scoot",
                "appearance.focus_ring_app_tint",
                &toml::Value::Float(f64::from(tint)),
            )
        {
            return Err(error.to_string());
        }
        if let Some(glow) = appearance.focus_ring_glow
            && let Some(error) = scoot_look::check_app_value(
                "scoot",
                "appearance.focus_ring_glow",
                &toml::Value::Float(f64::from(glow)),
            )
        {
            return Err(error.to_string());
        }
        check_layer_int("appearance.cursor_size", appearance.cursor_size)?;
        check_layer_str(
            "appearance.window_shadow",
            appearance.window_shadow.as_deref(),
        )?;
        check_layer_str(
            "appearance.focus_ring_active_color",
            appearance.focus_ring_active_color.as_deref(),
        )?;
        check_layer_str(
            "appearance.focus_ring_inactive_color",
            appearance.focus_ring_inactive_color.as_deref(),
        )?;
        check_layer_str(
            "appearance.background_color",
            appearance.background_color.as_deref(),
        )?;
        check_layer_str(
            "appearance.cursor_color",
            appearance.cursor_color.as_deref(),
        )?;
        check_layer_str(
            "appearance.cursor_theme",
            appearance.cursor_theme.as_deref(),
        )?;
        if appearance.cursor_hide_after_ms.is_some() {
            return Err(
                "key `appearance.cursor_hide_after_ms` is not in the scoot look allowlist"
                    .to_owned(),
            );
        }
        if appearance.prefer_no_csd.is_some() {
            return Err(
                "key `appearance.prefer_no_csd` is not in the scoot look allowlist".to_owned(),
            );
        }
        if appearance.corner_profile.is_some() {
            return Err(
                "key `appearance.corner_profile` is not in the scoot look allowlist".to_owned(),
            );
        }
    }
    if let Some(wallpaper) = &layer.wallpaper {
        validate_layer_wallpaper(wallpaper)?;
    }
    Ok(())
}

/// Checks one optional layer integer against its allowlisted range.
fn check_layer_int(key: &str, value: Option<i32>) -> Result<(), String> {
    let Some(value) = value else {
        return Ok(());
    };
    match scoot_look::check_app_value("scoot", key, &toml::Value::Integer(i64::from(value))) {
        Some(error) => Err(error.to_string()),
        None => Ok(()),
    }
}

/// Validates a layer's `[wallpaper]`: no `command` (a look never runs one),
/// no `problems` the lenient parse collected, only the four look leaves per
/// table (`color`, `mode`, `fill`, `transition`) plus the top-level `image`,
/// each of the allowlisted kind, under output and workspace names the
/// allowlist accepts.
fn validate_layer_wallpaper(wallpaper: &WallpaperConfig) -> Result<(), String> {
    if !wallpaper.problems.is_empty() {
        return Err(format!(
            "the look layer's [wallpaper] is refused ({})",
            wallpaper.problems.join("; ")
        ));
    }
    if wallpaper.command.is_some() {
        return Err("key `wallpaper.command` is not in the scoot look allowlist".to_owned());
    }
    validate_layer_wallpaper_table("wallpaper", &wallpaper.top, true)?;
    if wallpaper.times.is_some() {
        return Err(
            "key `wallpaper.times` is not in the scoot look allowlist: the times \
                    of day are the user's own"
                .to_owned(),
        );
    }
    if let Some(scheme) = &wallpaper.scheme
        && !is_variant_scheme(scheme)
    {
        return Err(format!(
            "`wallpaper.scheme` is {scheme:?}: a look renders `dark` or `light`"
        ));
    }
    for (name, variant) in wallpaper.variants.iter().flatten() {
        let at = format!("wallpaper.variant.{name}");
        match variant.get("image") {
            Some(image) => check_layer_image(&format!("{at}.image"), image)?,
            None => return Err(format!("`{at}` has no `image`")),
        }
        if let Some(time) = variant.get("time")
            && !matches!(time.as_str(), "dawn" | "day" | "dusk" | "night")
        {
            return Err(format!("`{at}.time` is {time:?}: dawn, day, dusk or night"));
        }
        if let Some(scheme) = variant.get("scheme")
            && !is_variant_scheme(scheme)
        {
            return Err(format!("`{at}.scheme` is {scheme:?}: dark or light"));
        }
    }
    if let Some(outputs) = &wallpaper.outputs {
        for (name, output) in outputs {
            let prefix = format!("wallpaper.output.{name}");
            gate_wallpaper_name(&prefix)?;
            validate_layer_wallpaper_table(&prefix, &output.table, false)?;
            if let Some(workspaces) = &output.workspaces {
                for (workspace, table) in workspaces {
                    let nested = format!("{prefix}.workspace.{workspace}");
                    gate_wallpaper_name(&nested)?;
                    validate_layer_wallpaper_table(&nested, table, false)?;
                }
            }
        }
    }
    if let Some(workspaces) = &wallpaper.workspaces {
        for (name, table) in workspaces {
            let prefix = format!("wallpaper.workspace.{name}");
            gate_wallpaper_name(&prefix)?;
            validate_layer_wallpaper_table(&prefix, table, false)?;
        }
    }
    Ok(())
}

/// A scheme a look renders: its polarity.
fn is_variant_scheme(scheme: &str) -> bool {
    matches!(scheme, "dark" | "light")
}

/// Refuses a wallpaper dotted prefix the allowlist does not hold (which is
/// also what enforces the output/workspace name shape).
fn gate_wallpaper_name(prefix: &str) -> Result<(), String> {
    if scoot_look::allows("scoot", &format!("{prefix}.color")) {
        Ok(())
    } else {
        Err(format!("key `{prefix}` is not in the scoot look allowlist"))
    }
}

/// Validates one wallpaper table's leaves: only `color`, `mode`, `fill` and
/// `transition` (plus `image` at the top level), each of the allowlisted
/// kind. `filter`, `sha256`, the transition tunables and any per-output
/// `image` are render-time or user-file concerns, never look leaves.
fn validate_layer_wallpaper_table(
    prefix: &str,
    table: &WallpaperTable,
    allow_image: bool,
) -> Result<(), String> {
    if let Some(image) = &table.image {
        if !allow_image {
            return Err(format!(
                "key `{prefix}.image` is not in the scoot look allowlist"
            ));
        }
        check_layer_image(&format!("{prefix}.image"), image)?;
    }
    check_layer_str(&format!("{prefix}.color"), table.color.as_deref())?;
    check_layer_str(&format!("{prefix}.mode"), table.mode.as_deref())?;
    check_layer_str(&format!("{prefix}.fill"), table.fill.as_deref())?;
    check_layer_str(&format!("{prefix}.transition"), table.transition.as_deref())?;
    // A look's transition tunables (the top level only: a per-output or
    // per-workspace key is not in the allowlist, which refuses it here).
    check_layer_str(
        &format!("{prefix}.duration-ms"),
        table.duration_ms.as_deref(),
    )?;
    check_layer_str(&format!("{prefix}.position"), table.position.as_deref())?;
    check_layer_str(&format!("{prefix}.feather"), table.feather.as_deref())?;
    check_layer_str(&format!("{prefix}.glow"), table.glow.as_deref())?;
    for key in ["filter", "sha256", "easing", "angle"] {
        let present = match key {
            "filter" => table.filter.is_some(),
            "sha256" => table.sha256.is_some(),
            "easing" => table.easing.is_some(),
            _ => table.angle.is_some(),
        };
        if present {
            return Err(format!(
                "key `{prefix}.{key}` is not in the scoot look allowlist"
            ));
        }
    }
    Ok(())
}

/// Checks one optional layer string against its allowlisted kind.
fn check_layer_str(key: &str, value: Option<&str>) -> Result<(), String> {
    let Some(value) = value else {
        return Ok(());
    };
    match scoot_look::check_app_value("scoot", key, &toml::Value::String(value.to_owned())) {
        Some(error) => Err(error.to_string()),
        None => Ok(()),
    }
}

/// The rendered form of `wallpaper.image`: an absolute path the tool
/// resolved, not the relative path the authoring grammar checks.
fn check_layer_image(key: &str, path: &str) -> Result<(), String> {
    if path.is_empty() || path.len() > 4096 || path.contains('\0') || path.contains('\n') {
        return Err(format!("`{key}` must be a plain absolute path"));
    }
    if !path.starts_with('/') {
        return Err(format!("`{key}` must be an absolute path"));
    }
    Ok(())
}

/// Merges a validated look layer under the user's parsed file, on the
/// pre-derivation values, by the three rules:
///
/// 1. Every `[appearance]` key merges per key: the user's value if their
///    file sets it, else the look's.
/// 2. `[wallpaper]` merges as the one unit: the user's whole section when
///    their file has any `[wallpaper]` key, else the look's whole section.
/// 3. `focus_ring_inactive_width` follows the layer that supplied its base:
///    the user's when they set it; else dropped from the look when they set
///    `focus_ring_width`, so the unset value follows the user's width; else
///    the look's.
///
/// Returns the merged file plus the shadowed user keys (dotted;
/// `wallpaper` as one entry when the user's section wins the unit).
fn merge_layer(mut user: FileConfig, layer: &LayerFile) -> (FileConfig, Vec<String>) {
    let mut shadowed = Vec::new();
    if let Some(layer_appearance) = &layer.appearance {
        let user_appearance = user
            .appearance
            .get_or_insert_with(AppearanceConfig::default);
        // Rule 3 keys off what the user's file set, read before the per-key
        // merge below fills unset keys from the look: after the merge an
        // `is_some` on the active width cannot tell the user's own key from
        // the look's, and the derived key would follow the wrong layer.
        let user_set_width = user_appearance.focus_ring_width.is_some();
        let user_set_inactive_width = user_appearance.focus_ring_inactive_width.is_some();
        merge_appearance_key(
            &mut user_appearance.focus_ring_width,
            layer_appearance.focus_ring_width,
            "appearance.focus_ring_width",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.focus_ring_active_color,
            layer_appearance.focus_ring_active_color.clone(),
            "appearance.focus_ring_active_color",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.focus_ring_inactive_color,
            layer_appearance.focus_ring_inactive_color.clone(),
            "appearance.focus_ring_inactive_color",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.background_color,
            layer_appearance.background_color.clone(),
            "appearance.background_color",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.corner_radius,
            layer_appearance.corner_radius,
            "appearance.corner_radius",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.focus_ring_app_tint,
            layer_appearance.focus_ring_app_tint,
            "appearance.focus_ring_app_tint",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.focus_ring_glow,
            layer_appearance.focus_ring_glow,
            "appearance.focus_ring_glow",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.window_shadow,
            layer_appearance.window_shadow.clone(),
            "appearance.window_shadow",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.cursor_size,
            layer_appearance.cursor_size,
            "appearance.cursor_size",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.cursor_color,
            layer_appearance.cursor_color.clone(),
            "appearance.cursor_color",
            &mut shadowed,
        );
        merge_appearance_key(
            &mut user_appearance.cursor_theme,
            layer_appearance.cursor_theme.clone(),
            "appearance.cursor_theme",
            &mut shadowed,
        );
        // Rule 3: the derived key follows the layer that supplied its base.
        // The user's own inactive width always wins; else, when the user's
        // file set the active width, the look's inactive width is dropped
        // so the unset value follows the user's (reported shadowing the
        // look's key, since the user's width is what decides it); else the
        // look's stands.
        if user_set_inactive_width {
            if layer_appearance.focus_ring_inactive_width.is_some() {
                shadowed.push("appearance.focus_ring_inactive_width".to_owned());
            }
        } else if user_set_width {
            if layer_appearance.focus_ring_inactive_width.is_some() {
                shadowed.push("appearance.focus_ring_inactive_width".to_owned());
            }
            user_appearance.focus_ring_inactive_width = None;
        } else {
            user_appearance.focus_ring_inactive_width = layer_appearance.focus_ring_inactive_width;
        }
    }
    if let Some(layer_wallpaper) = &layer.wallpaper {
        if wallpaper_has_keys(user.wallpaper.as_ref()) {
            if wallpaper_has_keys(Some(layer_wallpaper)) {
                shadowed.push("wallpaper".to_owned());
            }
        } else {
            // A user section of only `[wallpaper.times]` keeps the look's
            // section and lays the user's times over it: the times are the
            // user's own clock, never a look's (the layer cannot carry
            // them: `validate_layer_wallpaper`).
            // What the user's section got wrong (an unknown key, a value of
            // the wrong type) left it with no key of its own, so the look's
            // stands; the problems go along to be reported, never dropped.
            let mine = user.wallpaper.take().unwrap_or_default();
            let mut wallpaper = layer_wallpaper.clone();
            wallpaper.times = mine.times;
            wallpaper.dropped_times = mine.dropped_times;
            wallpaper.dropped_times.extend(
                mine.problems
                    .into_iter()
                    .map(|problem| format!("{problem}; left out, the look's wallpaper shows")),
            );
            user.wallpaper = Some(wallpaper);
        }
    }
    shadowed.sort();
    shadowed.dedup();
    (user, shadowed)
}

/// Merges one `[appearance]` key: the user's value stands (shadowed when
/// the layer also sets the key), else the look's fills in.
fn merge_appearance_key<T: Clone>(
    user: &mut Option<T>,
    layer: Option<T>,
    dotted: &str,
    shadowed: &mut Vec<String>,
) {
    if user.is_some() {
        if layer.is_some() {
            shadowed.push(dotted.to_owned());
        }
    } else {
        *user = layer;
    }
}

/// Whether a `[wallpaper]` section has any key: the unit rule's trigger. An
/// explicitly empty table (or no section) has none, so the look's passes
/// through; a bare `command` counts, like any other key the file sets.
/// `[wallpaper.times]` alone does not: it is the user's clock for the
/// look's variants, laid over the look's section (`merge_layer`).
fn wallpaper_has_keys(wallpaper: Option<&WallpaperConfig>) -> bool {
    let Some(wallpaper) = wallpaper else {
        return false;
    };
    if wallpaper.command.is_some()
        || wallpaper.scheme.is_some()
        || wallpaper.variants.is_some()
        || wallpaper.aspects.is_some()
    {
        return true;
    }
    if wallpaper_table_has_keys(&wallpaper.top) {
        return true;
    }
    if wallpaper.outputs.as_ref().is_some_and(|outputs| {
        outputs.values().any(|output| {
            wallpaper_table_has_keys(&output.table)
                || output
                    .workspaces
                    .as_ref()
                    .is_some_and(|workspaces| workspaces.values().any(wallpaper_table_has_keys))
        })
    }) {
        return true;
    }
    wallpaper
        .workspaces
        .as_ref()
        .is_some_and(|workspaces| workspaces.values().any(wallpaper_table_has_keys))
}

/// Whether one wallpaper table names any leaf.
fn wallpaper_table_has_keys(table: &WallpaperTable) -> bool {
    table.image.is_some()
        || table.color.is_some()
        || table.mode.is_some()
        || table.fill.is_some()
        || table.filter.is_some()
        || table.sha256.is_some()
        || table.transition.is_some()
        || table.duration_ms.is_some()
        || table.easing.is_some()
        || table.angle.is_some()
        || table.position.is_some()
        || table.feather.is_some()
        || table.glow.is_some()
}
/// A reload that could not load or validate the file. The running config is
/// untouched; the message is what the `reload` reply (and the log) carries.
#[derive(Debug)]
pub struct ReloadError {
    path: PathBuf,
    reason: String,
}

impl fmt::Display for ReloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "could not reload config file `{}`: {}; keeping the running config",
            self.path.display(),
            self.reason
        )
    }
}

impl std::error::Error for ReloadError {}

/// Builds the keybinding table a config file's `[binds]` describes: the
/// defaults, the file's binds layered on via [`apply_binds`], and -- when
/// `vt` -- the `--tty` `Ctrl+Alt+F1..F12` recovery bindings on top of those
/// (see [`enforce_vt_binds`]). Startup builds with `false` (the VT bindings
/// land later, in `tty::init`); a reload builds with whether this session
/// drives `--tty`, so a reload can neither strip the recovery path nor gain
/// it on a backend that never had it.
///
/// Returns the table plus every config entry that never made it in, each
/// with its reason (see [`scoot_ipc::SkippedBind`]) -- what `scoot msg
/// binds` lists beside the live rows.
pub fn keybindings_for(
    binds: &HashMap<String, toml::Value>,
    vt: bool,
) -> (Keybindings, Vec<scoot_ipc::SkippedBind>) {
    let mut table = Keybindings::default();
    let mut skipped = Vec::new();
    apply_binds(&mut table, binds, &mut skipped, vt);
    if vt {
        enforce_vt_binds(&mut table);
    }
    (table, skipped)
}

/// Layers the `--tty`-only `Ctrl+Alt+F1..F12` VT-switch bindings over
/// `table`, overriding any colliding bind with a warning.
///
/// One function rather than two call sites (`tty::init` at startup,
/// [`keybindings_for`] on reload) so the two cannot disagree about what
/// "the recovery path always wins" means: a config-file bind landing on the
/// same combo as a VT switch -- a typo or a well-meaning-but-dangerous
/// rebind -- would otherwise silently shadow the one recovery path this
/// project has on real hardware (see this module's doc).
pub fn enforce_vt_binds(table: &mut Keybindings) {
    for (mods, keysym, replaced) in table.extend(Keybindings::vt_switch_bindings()) {
        tracing::warn!(
            ?mods,
            keysym = keysym.raw(),
            ?replaced,
            "a config-file keybinding on this combo was overridden by --tty's \
             VT-switch binding, which must always work as the recovery path"
        );
    }
}

/// Builds the `[global_shortcuts]` table a config file describes: the raw
/// chords filed by `(app_id, shortcut_id)`, with malformed keys reported
/// in `skipped`. Bad combos are *not* refused here: they are reported when
/// `GlobalShortcuts::apply_config` resolves them, so a reload re-reports
/// them the same way.
pub fn global_shortcuts_for(raw: &HashMap<String, String>) -> GlobalShortcuts {
    let mut table = GlobalShortcuts::new();
    let mut keys: Vec<&String> = raw.keys().collect();
    keys.sort();
    for key in keys {
        let combo = &raw[key];
        match parse_global_key(key) {
            Some((app_id, shortcut_id)) => {
                table.config.insert((app_id, shortcut_id), combo.clone());
            }
            None => {
                tracing::warn!(
                    bind = %key,
                    "skipping a [global_shortcuts] entry whose key is not `app-id:shortcut-id`"
                );
                let skipped = scoot_ipc::SkippedBind {
                    bind: key.clone(),
                    value: combo.clone(),
                    reason: "the key is not `app-id:shortcut-id`".to_owned(),
                };
                table.key_errors.push(skipped.clone());
                table.skipped.push(skipped);
            }
        }
    }
    table
}

/// Whether `(mods, keysym)` is one of `--tty`'s `Ctrl+Alt+F1..F12`
/// VT-switch combos: what an unbind of one reports instead of "unbinds
/// nothing" (see `apply_binds`). Twelve entries on a cold path, so a linear
/// scan rather than a second table to keep in agreement.
fn is_vt_combo(mods: Modifiers, keysym: Keysym) -> bool {
    Keybindings::vt_switch_bindings()
        .into_iter()
        .any(|(vt_mods, vt_key, _)| vt_mods == mods && vt_key == keysym)
}

/// Emits a starting config file generated from the compositor's own live
/// defaults: [`Config::default`], [`Appearance::default`],
/// [`Keybindings::default`], scale 1.0, no `[tty] gpu`, no `[renderer]`
/// backend, xwayland off, and no `[autostart]` entries.
///
/// Every key is present and commented out with its default as the value, so
/// the emitted file as-is *is* the defaults -- uncomment a line to set it
/// explicitly. That shape is also what makes the anti-drift test possible:
/// the output parses back (through [`FileConfig`], the same type startup
/// reads) to the defaults it was generated from, so a changed default
/// changes the emitted file automatically instead of going stale like a
/// hand-maintained string would.
///
/// Three appearance colors are the nearest `"#rrggbb"` to built-ins none of
/// whose floats is exactly representable in 8 bits (see
/// `site/src/content/docs/scoot/appearance.md`) -- and "nearest" is renderer-dependent by 1 LSB
/// (pixman truncates where the emitter rounds; GLES agrees with the
/// emitter), so no emitted hex is pixel-exact everywhere. Leave one
/// commented for the real default. The conversion is [`hex`]'s, and the
/// test below pins the fixed point: parsing the emitted hex and re-emitting
/// it is byte-stable.
///
/// Determinism is structural, not sorted-at-the-end: `[binds]` iterates the
/// default table in its hardcoded order (see [`Keybindings::iter`]), and
/// every other section is a scalar in a fixed position -- so two emissions
/// are byte-identical, with no timestamp and no `HashMap` order in play.
/// (The file *loader* reads `[binds]` into a `HashMap`, which is why it
/// refuses to arbitrate collisions; the emitter never touches that map.)
pub fn default_config_toml() -> String {
    let config = Config::default();
    let appearance = Appearance::default();
    let keybindings = Keybindings::default();

    let mut out = String::new();
    out.push_str(
        "# A starting scoot config, generated from the compositor's own built-in\n\
         # defaults (`scoot --print-default-config`). Every key is present and\n\
         # commented out with its default as the value, so this file as-is is\n\
         # exactly the defaults: uncomment a line to set it explicitly, and save\n\
         # it as ~/.config/scoot/config.toml (or pass it with --config PATH).\n\
         #\n\
         # The ring/background colors are the nearest \"#rrggbb\" to built-ins\n\
         # none of whose floats is exactly representable in 8 bits -- leave one\n\
         # commented for the real default (see site/src/content/docs/scoot/configure.md#the-config-file, which these\n\
         # comments summarize, not replace).\n\
         #\n\
         # Gap, column widths, the output scale, the ring/background/cursor\n\
         # appearance fields, binds, [floating] and [[window_rule]], new\n\
         # [autostart] spawn entries, [wallpaper], [xwayland] fractional,\n\
         # [scroll], [gestures], [animation] and [lock]\n\
         # re-apply live with `scoot msg reload`; [tty] gpu, [renderer]\n\
         # backend, [xwayland] enabled, [virtual_input] enabled,\n\
         # [virtual_input] binds and [gestures] client_gestures take effect on\n\
         # restart and a reload refuses them with a message.\n",
    );

    out.push_str("\n[layout]\n");
    out.push_str(
        "# Gap between columns, between windows stacked in a column, and at output edges.\n",
    );
    out.push_str(&format!("# gap = {}\n", config.gap));
    out.push_str("# Column widths as fractions of the output width, in cycle order.\n");
    let widths: Vec<String> = config
        .column_widths
        .iter()
        .map(|w| format!("{w:?}"))
        .collect();
    out.push_str(&format!("# column_widths = [{}]\n", widths.join(", ")));
    out.push_str("# Index into column_widths for newly created columns.\n");
    out.push_str(&format!(
        "# default_column_width = {}\n",
        config.default_column_width
    ));

    out.push_str("\n[appearance]\n");
    out.push_str("# Ring thickness; clamped to at most half of gap.\n");
    out.push_str(&format!(
        "# focus_ring_width = {}\n",
        appearance.focus_ring_width
    ));
    out.push_str(
        "# Ring thickness around every window that is not focused; unset means the same\n\
         # as focus_ring_width (shown here with that default; uncommenting it pins the value,\n\
         # so it stops following focus_ring_width). Same clamp; 0 is no ring.\n",
    );
    out.push_str(&format!(
        "# focus_ring_inactive_width = {}\n",
        appearance.ring_width(false)
    ));
    out.push_str(&format!(
        "# focus_ring_active_color = \"{}\"\n",
        hex(appearance.focus_ring_active_color)
    ));
    out.push_str(&format!(
        "# focus_ring_inactive_color = \"{}\"\n",
        hex(appearance.focus_ring_inactive_color)
    ));
    out.push_str(
        "# How far the focused ring's hue turns toward its window's app hue, at\n\
         # the active color's own lightness and chroma: 0.0 is the plain\n\
         # focus_ring_active_color, 1.0 the app's hue.\n",
    );
    out.push_str(&format!(
        "# focus_ring_app_tint = {:?}\n",
        appearance.focus_ring_app_tint
    ));
    out.push_str(
        "# A soft glow of the ring color around the focused window, in the gaps\n\
         # around it: 0.0 is none, 1.0 the strongest. Drawn only where the focused\n\
         # window has a ring.\n",
    );
    out.push_str(&format!(
        "# focus_ring_glow = {:?}\n",
        appearance.focus_ring_glow
    ));
    out.push_str(
        "# The shadow every window casts, the look's [effects] shadow preset the\n\
         # bar and the notification cards cast: \"none\", \"soft\", \"deep\" or\n\
         # \"glow\" (the focused ring's color).\n",
    );
    out.push_str(&format!(
        "# window_shadow = \"{}\"\n",
        appearance.window_shadow.name()
    ));
    out.push_str(&format!(
        "# background_color = \"{}\"\n",
        hex(appearance.background_color)
    ));
    out.push_str("# Window corner radius in logical pixels; 0 is square. The effective\n");
    out.push_str("# radius is clamped per window to half its smaller dimension.\n");
    out.push_str(&format!("# corner_radius = {}\n", appearance.corner_radius));
    out.push_str("# The curve rounded corners follow: \"circular\", or \"continuous\" for a\n");
    out.push_str("# superellipse that flows into the straight edge (the macOS/iOS shape).\n");
    out.push_str(&format!(
        "# corner_profile = \"{}\"\n",
        appearance.corner_profile.name()
    ));
    out.push_str(&format!("# cursor_size = {}\n", appearance.cursor_size));
    out.push_str(&format!(
        "# cursor_color = \"{}\"\n",
        hex(appearance.cursor_color)
    ));
    out.push_str(
        "# Unset follows $XCURSOR_THEME, then \"default\"; name one here only to override that.\n",
    );
    out.push_str("# cursor_theme = \"Adwaita\"\n");
    out.push_str("# Hide the pointer after this many milliseconds still over a\n");
    out.push_str("# fullscreen window covering its output; 0 never hides. Lets\n");
    out.push_str("# that window scan out directly on a display with no cursor\n");
    out.push_str("# plane; the next motion, button or scroll shows it again.\n");
    out.push_str(&format!(
        "# cursor_hide_after_ms = {}\n",
        appearance.cursor_hide_after_ms
    ));
    out.push_str(&format!("# prefer_no_csd = {}\n", appearance.prefer_no_csd));

    out.push_str("\n[output]\n");
    out.push_str("# Output scale advertised to clients and rendered at.\n");
    out.push_str("# scale = 1.0\n");

    out.push_str(
        "\n# Per-output overrides of [output] scale (and of --mode, or --width/--height\n\
         # under --headless), one table per output, matched by the name\n\
         # `scoot msg outputs` lists. Scale, mode and position re-apply on reload.\n\
         # [[outputs]]\n\
         # name = \"eDP-1\"\n\
         # scale = 2.0\n\
         # mode = \"2560x1600\"\n\
         # position = [-1920, 0]\n",
    );

    out.push_str("\n[renderer]\n");
    out.push_str(
        "# Which renderer composites each frame: \"auto\" (the default: the GPU\n\
         # renderer on real hardware, the CPU renderer everywhere else; never fails\n\
         # startup), \"cpu\" (pixman; needs no graphics device), or \"gpu\" (GLES;\n\
         # scanout on --tty). --renderer wins over this when both name one, and\n\
         # SCOOT_RENDERER beats this when --renderer is absent.\n",
    );
    out.push_str(&format!(
        "# backend = \"{}\"\n",
        RendererRequest::Auto.as_str()
    ));

    out.push_str("\n[tty]\n");
    out.push_str(
        "# Unset means the automatic search picks; --gpu PATH wins over this when both name one.\n\
         # Name the display controller (prefer a stable /dev/dri/by-path/... alias):\n",
    );
    out.push_str("# gpu = \"/dev/dri/card0\"\n");

    out.push_str("\n[xwayland]\n");
    out.push_str(
        "# Run an XWayland server inside the session (opt-in X11 support, off\n\
          # by default). --xwayland wins when either names it: the two are OR-ed.\n\
          # Needs a build with the `xwayland` Cargo feature (on by default;\n\
          # only `--no-default-features` minimal builds lack it); without one\n\
          # the knob warns and the session runs Wayland-only. `enabled` takes\n\
          # effect on restart.\n\
          # `fractional` re-applies live on reload: `sharp` draws X at\n\
          # ceil(scale) at a fractional scale (sharp, more memory), `light` at\n\
          # floor(scale) (blurry, about a quarter of the memory); 1 and integer\n\
          # scales draw at themselves either way.\n",
    );
    out.push_str("# enabled = false\n");
    out.push_str("# fractional = \"sharp\"\n");

    out.push_str("\n[animation]\n");
    out.push_str(
        "# Slide tiled windows horizontally and vertically to their new place instead of\n\
         # jumping (columns scrolling into view, a column opening/closing/moving,\n\
         # stacked windows shifting when a sibling opens/closes,\n\
         # focus moving the view), and fade new windows in on open (closes snap).\n\
         # Off by default; re-applies live on reload. The slide moves\n\
         # already-committed buffers and the fade only changes their opacity:\n\
         # clients are never asked to re-commit for either.\n",
    );
    out.push_str("# enabled = false\n");
    out.push_str(&format!(
        "# duration_ms = {}  # 0 snaps immediately, clamped {}..={}\n",
        super::animation::DEFAULT_DURATION_MS,
        super::animation::MIN_DURATION_MS,
        super::animation::MAX_DURATION_MS,
    ));
    out.push_str("# easing = \"ease-out\"  # \"linear\" or \"spring\"\n");

    out.push_str("\n[accessibility]\n");
    out.push_str(
        "# reduce-transparency makes scootnotify's frosted and translucent\n\
         # surfaces (the notification cards, their pill and the center) opaque.\n\
         # It follows the setting over IPC the moment a reload changes it.\n",
    );
    out.push_str("# reduce-transparency = false\n");

    out.push_str("\n[toast]\n");
    out.push_str(
        "# Brief, history-free confirmations for scoot's own actions: a screenshot or\n\
         # clipboard copy (the capture scripts ask over IPC), a reload that failed or\n\
         # found something to report, a look change, and (with no bar) a volume,\n\
         # brightness or microphone level. They never enter the notification center.\n\
         # Every source is on; `enable = false` turns them all off, and each key\n\
         # turns one off. `position` is top-right, top-left, bottom-right or\n\
         # bottom-left; `duration` is milliseconds. Re-applies live on reload.\n",
    );
    out.push_str("# enable = true\n");
    out.push_str(&format!(
        "# duration = {}  # clamped {}..={}\n",
        TOAST_DURATION_DEFAULT_MS, TOAST_DURATION_MIN_MS, TOAST_DURATION_MAX_MS,
    ));
    out.push_str("# position = \"top-right\"\n");
    for source in [
        "screenshot",
        "clipboard",
        "reload",
        "look",
        "volume",
        "brightness",
        "microphone",
    ] {
        out.push_str(&format!("# {source} = true\n"));
    }

    out.push_str("\n[scroll]\n");
    out.push_str(
        "# Scroll binds (\"super+scroll-down\" = \"focus-window down\" in [binds]) fire once\n\
         # per wheel click, and once per `step` units of continuous scroll (touchpad\n\
         # two-finger scroll; a wheel click is 15 units). Re-applies live on reload.\n",
    );
    out.push_str(&format!(
        "# step = {}  # clamped {}..={}\n",
        super::scroll_binds::DEFAULT_STEP,
        super::scroll_binds::MIN_STEP,
        super::scroll_binds::MAX_STEP,
    ));

    out.push_str("\n[switcher]\n");
    out.push_str(
        "# The Alt+Tab / Super+Tab window switcher. `scope` is \"all\" (every workspace\n\
         # and output), \"output\" or \"workspace\"; `command` draws it ([] draws nothing,\n\
         # the keys still switch). Re-applies live on reload, from the next switch.\n",
    );
    {
        let defaults = super::switcher::SwitcherSettings::default();
        let command: Vec<String> = defaults
            .command
            .iter()
            .map(|arg| format!("\"{arg}\""))
            .collect();
        out.push_str(&format!("# scope = \"{}\"\n", defaults.scope.name()));
        out.push_str(&format!("# command = [{}]\n", command.join(", ")));
    }

    out.push_str("\n[lock]\n");
    out.push_str(
        "# The lock: `command` runs for the `lock` action (Super+Escape), `scoot msg lock`\n\
         # and the idle timeout, with no shell: a string splits on whitespace, an array\n\
         # (`[\"swaylock\", \"-f\"]`) is the arguments as written. `idle_timeout` locks\n\
         # after that many seconds without input (0 is off; an idle inhibitor holds it\n\
         # off). Re-applies live on reload.\n",
    );
    {
        let defaults = super::lock_command::LockSettings::default();
        out.push_str(&format!("# command = \"{}\"\n", defaults.command.join(" ")));
        out.push_str(&format!(
            "# idle_timeout = {}\n",
            defaults.idle_timeout.as_secs()
        ));
    }

    out.push_str("\n[gestures]\n");
    out.push_str(
        "# Multi-finger touchpad swipes. Exactly `swipe_fingers` fingers (3 or 4) are\n\
         # scoot's: a horizontal swipe scrolls the strip under the fingers and focuses\n\
         # the column it settles on, a vertical one steps workspaces or windows.\n\
         # Fewer or more fingers stay the client's. Both axes \"none\" turns swipes off.\n\
         # Re-applies live on reload; a swipe in progress finishes under the old values.\n",
    );
    let gestures = super::gesture::GestureConfig::default();
    out.push_str(&format!(
        "# swipe_fingers = {}  # 3 or 4\n",
        gestures.fingers
    ));
    out.push_str(&format!(
        "# horizontal = \"{}\"  # or \"none\"\n",
        gestures.horizontal.name()
    ));
    out.push_str(&format!(
        "# vertical = \"{}\"  # \"focus-window\" or \"none\"\n",
        gestures.vertical.name()
    ));
    out.push_str(&format!(
        "# natural = {}  # content follows the fingers; false reverses both axes\n",
        gestures.natural
    ));
    out.push_str(&format!(
        "# sensitivity = {:?}  # how far the strip follows the fingers, clamped {}..={}\n",
        gestures.sensitivity,
        super::gesture::MIN_SENSITIVITY,
        super::gesture::MAX_SENSITIVITY,
    ));
    out.push_str(
        "# Offer clients zwp_pointer_gestures_v1, so a browser or viewer can use the\n\
         # pad's pinch, hold and (non-scoot) swipe gestures. Off by default: it\n\
         # changes what some toolkits do with a touchpad. Takes effect on restart.\n\
         # client_gestures = false\n",
    );

    out.push_str("\n[virtual_input]\n");
    out.push_str(
        "# Offer the virtual-pointer and virtual-keyboard globals a remote-control\n\
         # tool like wayvnc needs to drive the session (off by default: any same-uid\n\
         # client could bind them and type and click as the user). Takes effect on\n\
         # restart. See site/src/content/docs/scoot/remote-desktop.md.\n",
    );
    out.push_str("# enabled = false\n");
    out.push_str(
        "# Let virtual-keyboard keys run compositor keybindings, by translated\n\
         # seat keysym (off by default: with binds on, a client that can bind\n\
         # the virtual keyboard can also spawn programs through binds -- the\n\
         # same trust boundary as `enabled` above, so keep it off except for\n\
         # a webtop/VNC session the remote user owns). Takes effect on\n\
         # restart. See site/src/content/docs/scoot/remote-desktop.md.\n",
    );
    out.push_str("# binds = false\n");

    out.push_str("\n[autostart]\n");
    out.push_str("# Action strings to run once each, in file order, at session startup.\n");
    out.push_str("# A reload runs entries the session has not seen yet (new spawns only).\n");
    out.push_str("# commands = []\n");

    out.push_str("\n[floating]\n");
    out.push_str(
        "# Float windows that say they are dialogs (xdg-dialog-v1), name a parent,\n\
         # or have a fixed size, when they first map. [[window_rule]]s still apply\n\
         # when this is off.\n",
    );
    out.push_str(&format!("# auto = {}\n", FloatingRules::default().auto));
    out.push_str(
        "# Held with the left button to move a floating window, and with the\n\
         # right button to resize it from the nearest edge or corner: super,\n\
         # alt, ctrl or shift.\n",
    );
    out.push_str(&format!(
        "# modifier = \"{}\"\n",
        DEFAULT_DRAG_MODIFIER.name()
    ));

    out.push_str(
        "\n# [wallpaper] -- handed to scootbg, the wallpaper daemon (its own package),\n\
         # at startup and on every reload. Leave the whole table commented out for no\n\
         # wallpaper: an empty [wallpaper] means \"clear it\". `~/` and relative\n\
         # paths resolve against HOME and this file's directory.\n",
    );
    out.push_str("# [wallpaper]\n");
    out.push_str("# image = \"~/Pictures/hills.jpg\"   # or: color = \"#1e1e2e\"\n");
    out.push_str("# mode = \"fill\"                    # fill | fit | stretch | center | tile\n");
    out.push_str("# command = \"scootbg\"              # found on PATH unless a path is given\n");
    out.push_str("# [wallpaper.output.\"DP-2\"]        # optional, per output\n");
    out.push_str("# color = \"#101014\"\n");
    out.push_str("# [wallpaper.workspace.\"2\"]       # optional, while workspace 2 is active\n");
    out.push_str("# image = \"~/Pictures/focus.jpg\"\n");

    out.push_str("\n# [[window_rule]] -- repeat the table for more rules. Each rule names at\n");
    out.push_str("# least one whole-string glob (* any run, ? one character, case-sensitive)\n");
    out.push_str("# and sets float and/or size (an initial [width, height] in logical px for\n");
    out.push_str("# a floating window). Later matching rules override earlier ones. Rules\n");
    out.push_str("# apply when a window first maps; a reload affects windows mapped after it.\n");
    out.push_str("# [[window_rule]]\n");
    out.push_str("# match_app_id = \"org.gnome.Calculator\"\n");
    out.push_str("# float = true\n");
    out.push_str("# [[window_rule]]\n");
    out.push_str("# match_title = \"*Picture-in-Picture*\"\n");
    out.push_str("# float = true\n");
    out.push_str("# size = [640, 360]\n");

    out.push_str("\n[binds]\n");
    for (mods, keysym, bound, _) in keybindings.iter() {
        match bound {
            Bound::Action(action) => {
                out.push_str(&format!(
                    "# \"{}\" = \"{}\"\n",
                    combo_string(mods, keysym),
                    action_string(action)
                ));
            }
            // No config spelling exists for these: the session layers them onto the
            // table (`enforce_vt_binds`). The defaults hold none, but emitting a
            // comment keeps the output total rather than silently dropping a binding.
            Bound::ChangeVt(vt) => {
                out.push_str(&format!(
                    "# (plus a session-managed VT-switch binding for VT {vt}, \
                     which has no config spelling)\n"
                ));
            }
            Bound::Shell(action) => {
                out.push_str(&format!(
                    "# \"{}\" = \"{}\"\n",
                    combo_string(mods, keysym),
                    shell_action_string(*action)
                ));
            }
        }
    }
    out.push_str(
        "# Under --tty, Ctrl+Alt+F1..F12 VT-switch bindings are layered on last and\n\
         # always win over a colliding bind here; they have no config spelling.\n",
    );
    out
}

/// This color as `"#rrggbb"` (opaque) or `"#rrggbbaa"`, the nearest 8-bit
/// value per channel.
///
/// Nearest, not exact: none of the built-in floats is exactly representable
/// in 8 bits, and the two renderers disagree by 1 LSB on backgrounds anyway
/// (pixman's float-to-16-bit conversion truncates where `.round()` rounds,
/// so a pixman session renders the running default 1 LSB below this hex;
/// GLES agrees with it). No hex string is pixel-exact on both renderers --
/// leave the line commented for the real default. What `.round()` does buy
/// is the fixed point: parsing the emitted hex and re-emitting it is
/// byte-stable (see the round-trip test), so an uncommented line never
/// drifts a second time.
fn hex(color: Color) -> String {
    let channel = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let (r, g, b, a) = (
        channel(color.r),
        channel(color.g),
        channel(color.b),
        channel(color.a),
    );
    if a == u8::MAX {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}

/// One `[binds]` combo back in the string form the file loader parses
/// (`parse_combo`): modifiers in a fixed order, then the keysym's own name.
///
/// The name comes from xkb itself (`keysym_get_name`), not a table kept
/// beside the defaults -- the same lookup `keysym_named` resolves through,
/// so whatever it spells is spellable back. The round-trip test pins that
/// for every default bind.
///
/// `pub(crate)`: the live-keymap reply (`binds.rs`) spells combos the same
/// way, so the two cannot disagree about the canonical form.
pub(crate) fn combo_string(mods: Modifiers, keysym: Keysym) -> String {
    trigger_string(mods, Trigger::Key(keysym))
}

/// [`combo_string`] for any trigger: a scroll direction spells as its
/// `scroll-*` name, which `parse_combo` reads back.
pub(crate) fn trigger_string(mods: Modifiers, trigger: Trigger) -> String {
    let mut combo = String::new();
    if mods.super_ {
        combo.push_str("super+");
    }
    if mods.shift {
        combo.push_str("shift+");
    }
    if mods.ctrl {
        combo.push_str("ctrl+");
    }
    if mods.alt {
        combo.push_str("alt+");
    }
    match trigger {
        Trigger::Key(keysym) => combo.push_str(&xkb::keysym_get_name(keysym)),
        Trigger::Scroll(dir) => combo.push_str(dir.name()),
    }
    combo
}

/// One action back in the string form the file loader parses
/// (`scootctl::action`): the same grammar `scoot msg action ...` and a
/// `[binds]` value use, so whatever this spells loads back to the same
/// [`Action`]. Total over every variant -- including ones the defaults hold
/// none of -- so a future default needs no second change here.
///
/// `pub(crate)`: the live-keymap reply (`binds.rs`) spells actions the same
/// way, so the two cannot disagree either.
pub(crate) fn action_string(action: &Action) -> String {
    use scoot_core::{Horizontal, Vertical};
    let direction = |h: &Horizontal| match h {
        Horizontal::Left => "left",
        Horizontal::Right => "right",
    };
    let vertical = |v: &Vertical| match v {
        Vertical::Up => "up",
        Vertical::Down => "down",
    };
    match action {
        Action::FocusColumn(d) => format!("focus-column {}", direction(d)),
        Action::MoveColumn(d) => format!("move-column {}", direction(d)),
        Action::ConsumeOrExpel(d) => format!("consume-or-expel {}", direction(d)),
        Action::FocusWindow(d) => format!("focus-window {}", vertical(d)),
        Action::MoveWindow(d) => format!("move-window {}", vertical(d)),
        Action::FocusWindowId(id) => format!("focus-window-id {}", id.0),
        Action::FocusWorkspace(d) => format!("focus-workspace {}", vertical(d)),
        Action::FocusWorkspaceIndex(index) => format!("focus-workspace-index {index}"),
        Action::FocusOutputWorkspaceIndex { output, index } => {
            format!("focus-workspace-index {index} --output {}", output.0)
        }
        Action::MoveWindowToWorkspace(d) => {
            format!("move-window-to-workspace {}", vertical(d))
        }
        Action::MoveWindowToWorkspaceIndex(index) => {
            format!("move-window-to-workspace-index {index}")
        }
        Action::MoveFocusedWindowToOutput(id) => format!("move-window-to-output {}", id.0),
        Action::FocusOutput(id) => format!("focus-output {}", id.0),
        Action::MoveFocusedWindowToOutputIndex(index) => {
            format!("move-window-to-output-index {index}")
        }
        Action::FocusOutputIndex(index) => format!("focus-output-index {index}"),
        // The stepping halves spell as the verbs that parse back to them
        // (one verb per side, so neither overloads the id forms' argument).
        Action::FocusOutputDirection(d) => match d {
            Horizontal::Left => "focus-output-left".to_owned(),
            Horizontal::Right => "focus-output-right".to_owned(),
        },
        Action::MoveWindowToOutputDirection(d) => match d {
            Horizontal::Left => "move-window-to-output-left".to_owned(),
            Horizontal::Right => "move-window-to-output-right".to_owned(),
        },
        Action::CycleColumnWidth => "cycle-column-width".to_owned(),
        Action::SetColumnWidth(index) => format!("set-column-width {index}"),
        Action::ScrollViewToColumn(index) => format!("scroll-view-to-column {index}"),
        Action::ToggleFullscreen => "toggle-fullscreen".to_owned(),
        Action::SetFullscreen { id, fullscreen } => format!(
            "set-fullscreen {} {}",
            id.0,
            if *fullscreen { "on" } else { "off" }
        ),
        Action::ToggleMaximize => "toggle-maximize".to_owned(),
        Action::SetMaximized { id, maximized } => format!(
            "set-maximized {} {}",
            id.0,
            if *maximized { "on" } else { "off" }
        ),
        Action::ToggleFloating => "toggle-floating".to_owned(),
        Action::SetFloating { id, floating } => format!(
            "set-floating {} {}",
            id.0,
            if *floating { "on" } else { "off" }
        ),
        Action::ToggleFloatingFocus => "toggle-floating-focus".to_owned(),
        Action::MoveFloating { id, x, y } => format!("move-floating {} {x} {y}", id.0),
        // Only the size-by-number form has a spelling (it keeps the top-left
        // corner); a pointer resize's other edges exist only mid-drag and
        // never reach a config file.
        Action::ResizeFloating { id, size, .. } => {
            format!(
                "resize-floating {} {} {}",
                id.0,
                size.w.max(0),
                size.h.max(0)
            )
        }
        Action::CloseFocused => "close".to_owned(),
        Action::Spawn(command) => format!("spawn {}", command.join(" ")),
        Action::ShowKeymap => "show-keymap".to_owned(),
        Action::Quit => "quit".to_owned(),
    }
}

/// A shell action (`switcher.rs`) in the grammar `scootctl::action` parses
/// back: `switcher next`, `switcher commit 7`, `focus-recent 1`.
pub(crate) fn shell_action_string(action: scoot_ipc::ShellAction) -> String {
    use scoot_ipc::{ShellAction, SwitcherStep};
    match action {
        ShellAction::FocusRecent { n } => format!("focus-recent {n}"),
        ShellAction::Lock => "lock".to_owned(),
        ShellAction::Switcher { step, window } => {
            let step = match step {
                SwitcherStep::Next => "next",
                SwitcherStep::Prev => "prev",
                SwitcherStep::Commit => "commit",
                SwitcherStep::Cancel => "cancel",
            };
            match window {
                Some(id) => format!("switcher {step} {id}"),
                None => format!("switcher {step}"),
            }
        }
    }
}

/// One bound target back in a readable string: an action through
/// [`action_string`], a session-managed VT-switch bind as `change-vt N`
/// (which has no config spelling -- see `default_config_toml`'s emission).
/// What the live-keymap reply names a row's old action with when it says
/// `replaces` or `unbinds`.
pub(crate) fn bound_string(bound: &Bound) -> String {
    match bound {
        Bound::Action(action) => action_string(action),
        Bound::ChangeVt(vt) => format!("change-vt {vt}"),
        Bound::Shell(action) => shell_action_string(*action),
    }
}

/// An explicit `--config PATH` that doesn't exist or can't be read. The one
/// config-related failure that stops startup -- see the module doc.
#[derive(Debug)]
pub struct ConfigFileError {
    path: PathBuf,
    source: io::Error,
}

impl fmt::Display for ConfigFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "could not read config file `{}`: {}",
            self.path.display(),
            self.source
        )
    }
}

impl std::error::Error for ConfigFileError {}

/// Resolves the config path and loads it. `explicit` is `--config PATH`,
/// when given. See the module doc for the three-way fallback behavior this
/// implements.
pub fn load(explicit: Option<&Path>) -> Result<(LoadedConfig, Option<String>), ConfigFileError> {
    match explicit {
        Some(path) => load_from(path, true),
        None => {
            match default_path(
                std::env::var_os("XDG_CONFIG_HOME"),
                std::env::var_os("HOME"),
            ) {
                Some(path) => load_from(&path, false),
                // Neither XDG_CONFIG_HOME nor HOME is set: nowhere sensible
                // to look, same as "the default file doesn't exist".
                None => Ok((LoadedConfig::defaults(), None)),
            }
        }
    }
}

/// `$XDG_CONFIG_HOME/scoot/config.toml`, else `~/.config/scoot/config.toml`.
/// A pure function of the two env vars it needs, like
/// `scoot_ipc::socket::resolve`, so this is testable without touching real
/// environment state.
///
/// Shared by both readers and the one writer: [`load`] (and
/// [`startup_path`]) resolve the file to read through this, and
/// [`write_default_config`] resolves the file to create through this -- so
/// `--write` can never disagree with startup about where the default config
/// lives.
pub fn default_path(xdg_config_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let non_empty = |v: &OsString| !v.is_empty();
    xdg_config_home
        .filter(non_empty)
        .map(|dir| PathBuf::from(dir).join("scoot/config.toml"))
        .or_else(|| {
            home.filter(non_empty)
                .map(|dir| PathBuf::from(dir).join(".config/scoot/config.toml"))
        })
}

/// What `scoot --print-default-config --write` can fail with. Every variant
/// is a loud refusal -- a non-zero exit naming the path -- never a silent
/// fallback and never a clobber.
#[derive(Debug)]
pub enum WriteDefaultConfigError {
    /// No default location resolves at all (neither `XDG_CONFIG_HOME` nor
    /// `HOME` is set and non-empty): nowhere sensible to write, and writing
    /// to the current directory instead would strand a config where neither
    /// the user nor the loader looks for it.
    NoBaseDir,
    /// The parent directory is missing and could not be created.
    Mkdir { path: PathBuf, source: io::Error },
    /// Something already exists at the default location, so there is nothing
    /// to do. This includes a symlink: `create_new` (`O_CREAT|O_EXCL`)
    /// refuses the link itself without following it, so neither a live
    /// target nor a dangling link is ever clobbered through this path.
    Exists { path: PathBuf },
    /// The file was created but its bytes could not be written (a
    /// permissions failure past create, a full disk, ...). A mid-write
    /// failure removes the partial file best-effort (see
    /// [`finish_new_file_write`]), so this never leaves a torn config
    /// behind to confuse the next startup.
    Write { path: PathBuf, source: io::Error },
}

impl fmt::Display for WriteDefaultConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoBaseDir => write!(
                f,
                "could not resolve the default config location: \
                 neither XDG_CONFIG_HOME nor HOME is set"
            ),
            Self::Mkdir { path, source } => write!(
                f,
                "could not create the config directory `{}`: {}",
                path.display(),
                source
            ),
            Self::Exists { path } => write!(
                f,
                "refusing to overwrite the existing config file `{}`",
                path.display()
            ),
            Self::Write { path, source } => write!(
                f,
                "could not write the default config to `{}`: {}",
                path.display(),
                source
            ),
        }
    }
}

impl std::error::Error for WriteDefaultConfigError {}

/// Writes the [`default_config_toml`] emission to the default config
/// location and returns that path, creating the parent directory when it is
/// missing. The content is the same `String` stdout would have carried --
/// one function, not a second formatter -- so the anti-drift pins cover
/// both.
///
/// The create is `O_CREAT|O_EXCL` (`create_new`), not check-then-truncate:
/// two concurrent invocations leave exactly one winner and one [`Exists`]
/// refusal, never a torn file. The new file is mode `0o600` at creation --
/// the config may one day hold sensitive values, matching the socket's
/// posture -- and `0o600` carries no group/other bits for any umask to
/// strip, so it stays private under every umask.
///
/// Resolution is [`default_path`] with the same two live env vars [`load`]
/// reads: `--write` and startup cannot disagree about where the default
/// config lives.
pub fn write_default_config() -> Result<PathBuf, WriteDefaultConfigError> {
    let Some(path) = default_path(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    ) else {
        return Err(WriteDefaultConfigError::NoBaseDir);
    };
    write_default_config_to(&path)?;
    Ok(path)
}

/// The env-free core of [`write_default_config`], over an explicit path so
/// tests can exercise it without touching process environment state.
fn write_default_config_to(path: &Path) -> Result<(), WriteDefaultConfigError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|source| WriteDefaultConfigError::Mkdir {
            path: parent.to_owned(),
            source,
        })?;
    }
    let text = default_config_toml();
    use std::os::unix::fs::OpenOptionsExt as _;
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|source| {
            if source.kind() == io::ErrorKind::AlreadyExists {
                WriteDefaultConfigError::Exists {
                    path: path.to_owned(),
                }
            } else {
                WriteDefaultConfigError::Write {
                    path: path.to_owned(),
                    source,
                }
            }
        })?;
    finish_new_file_write(file, path, text.as_bytes())
}

/// Completes a create-new write. A mid-write I/O error (disk full, quota,
/// ...) removes the partial file best-effort first: a torn config at the
/// default location would read back as malformed on the next startup, which
/// is worse than no file at all. The unlink is best-effort deliberately --
/// on a full disk there may be nothing left to unlink with -- and its
/// outcome never shadows the write error, which is what the refusal
/// reports.
fn finish_new_file_write(
    mut file: fs::File,
    path: &Path,
    bytes: &[u8],
) -> Result<(), WriteDefaultConfigError> {
    use std::io::Write as _;
    if let Err(source) = file.write_all(bytes) {
        let _ = fs::remove_file(path);
        return Err(WriteDefaultConfigError::Write {
            path: path.to_owned(),
            source,
        });
    }
    Ok(())
}

/// Loads `path`. `explicit` says whether this came from `--config`, which is
/// what decides whether a missing/unreadable file is a hard error or silent
/// defaults -- see the module doc.
fn load_from(
    path: &Path,
    explicit: bool,
) -> Result<(LoadedConfig, Option<String>), ConfigFileError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(source) if explicit => {
            return Err(ConfigFileError {
                path: path.to_owned(),
                source,
            });
        }
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            // No config yet, or a fresh install: not a mistake, nothing to
            // warn about.
            return Ok((LoadedConfig::defaults(), None));
        }
        Err(source) => {
            // Not `NotFound` (that's the arm above, including a broken
            // symlink -- it resolves to ENOENT too) -- something like a
            // permissions error, where the path exists but couldn't be
            // read. Same "never block startup" rule as a parse failure
            // below.
            tracing::error!(
                path = %path.display(), %source,
                "could not read the default config file; using defaults"
            );
            return Ok((LoadedConfig::defaults(), None));
        }
    };
    Ok(parse_or_defaults(&text, path))
}

/// Parses `text`; a parse failure (malformed TOML, or a `deny_unknown_fields`
/// rejection) logs why and falls back to full defaults instead of failing
/// startup -- see the module doc.
///
/// # Why deeply nested input can't abort the process here
///
/// `toml` 1.1.6 bounds nesting itself, in two places, both hard-coded at 80
/// and both active unless the crate's `unbounded` feature is on (it is not;
/// `unbounded` is a zero-dependency flag so `-e features` can't see it either
/// way -- `cargo tree -p scoot --target all -f "{p} | {f}"` is the command
/// that actually shows it, and prints `toml v1.1.6+spec-1.1.0 | default,
/// display,parse,serde,std` with no `unbounded` suffix): a `RecursionGuard`
/// over combined
/// inline-table/array nesting, and a separate cap on dotted-key and table-header
/// path segments. Past either, parsing stops and reports an error, which lands
/// in the arm below like any other malformed config -- so at the stack budget
/// this actually runs with, no config file reaches the "recurse until the stack
/// is gone" failure this module's no-hard-failure promise could not otherwise
/// survive.
///
/// That budget is an assumption, not a guarantee, and so are two other things
/// about *how* this is called; all three are invisible at the site that would
/// break them (measured on aarch64 Linux + macOS, `toml` 1.1.6, 2026-09-13 --
/// see `https://linear.app/yackey-labs/issue/YAC-575` for the raw
/// numbers and the commands that produced them):
///
/// - **The 8 MiB main-thread stack.** [`load`] runs on the process's main thread
///   via `compositor::run`, so it gets `RLIMIT_STACK`, which is 8 MiB by default
///   on Linux and macOS. Two ways to lose that: moving config parsing to a
///   spawned thread, which gets Rust's 2 MiB default instead, or launching
///   scoot under a reduced `ulimit -s`. A *debug* build has no margin for
///   either -- under `ulimit -s 2048` it aborts with `fatal runtime error: stack
///   overflow` on a 13 KB file a user could paste by accident. A release build
///   needs 932 KiB and survives both.
/// - **How deep a file can get.** The two limits multiply rather than add: a
///   dotted key can sit at every level of nesting, so the deepest tree they
///   allow is 6,561 nested tables/arrays (counting the document root) out of a
///   13,448-byte file. *Parsing* it is cheap -- 476 KiB of stack in a debug
///   build, and in a release build under the ~134 KiB floor glibc puts beneath
///   any thread stack here, which is as precise as that one gets. The recursive
///   *drop* of the parsed tree is the real cost: 932 KiB release (scoot's
///   `panic = "abort"` profile; ~1,140 KiB if built to unwind, which is what
///   `cargo test --release` produces) and 6,680 KiB debug.
/// - **The deserialization target.** The cost is a function of the target, not
///   just the input: `FileConfig` is shallow and `deny_unknown_fields` stops
///   serde at the first key, but deserializing the same bytes into a
///   `toml::Table` (a passthrough section, say) descends the whole tree --
///   7,288 KiB release, which still fits in 8 MiB but with under 1 MiB to spare
///   rather than over 7, and 32,100 KiB debug, which does not fit at all.
///   A lenient section that *skips* what it does not know is the same trap
///   by another route: `[wallpaper]` first drained unknown values with
///   serde's `IgnoredAny`, which descends as deep as the tree goes, and the
///   worst case under it overflowed a debug build's 8 MiB (review of PR
///   #297, B1). Its drain is bounded now (`wallpaper/section.rs`, `Drain`),
///   and `wallpaper/tests/section.rs` pins the worst case on both paths.
fn parse_or_defaults(text: &str, path: &Path) -> (LoadedConfig, Option<String>) {
    match toml::from_str::<FileConfig>(text) {
        Ok(file) => (
            LoadedConfig::from_file_with_vt(file, path, false),
            Some(text.to_owned()),
        ),
        Err(error) => {
            tracing::error!(
                path = %path.display(), %error,
                "could not parse config file; using defaults"
            );
            (LoadedConfig::defaults(), None)
        }
    }
}

/// Parses every `[binds]` entry and applies the ones that check out, on top
/// of whatever `keybindings` already holds (the defaults).
///
/// Two isolation rules, both in service of the module doc's "a config
/// mistake degrades gracefully" principle:
///
/// - A bind that fails to parse (bad combo syntax, an unknown key name, a
///   bad action string, trailing text after the action) is skipped with a
///   `tracing::warn!` naming just that bind; every other bind in the file
///   still loads.
/// - Two *different* combo strings that resolve to the same (modifiers,
///   key) once parsed -- aliases (`super`/`logo`/`meta`/`cmd`), modifier
///   order (`super+shift+h` vs `shift+super+h`), or case (`Super+H` vs
///   `super+h`, see `parse_combo`) -- can't be given a well-defined winner:
///   `binds` is a `HashMap`, and its iteration order has no relationship to
///   the order the keys were written in the TOML source, so "the last one
///   in the file wins" isn't something this code can honor truthfully.
///   Rather than pick a winner that would silently vary from run to run,
///   every bind in the colliding group is skipped, with one warning naming
///   all of them; whatever was bound to that combo before this file was
///   loaded (a default, or nothing) is left alone.
// One collision group in `apply_binds`: every raw bind string that
// resolved to the same combo, with what each parsed to. Named so the map
// below stays under clippy's `type_complexity` bound.
type BindGroup = Vec<(String, ParsedBind, BindFlags)>;

fn apply_binds(
    keybindings: &mut Keybindings,
    binds: &HashMap<String, toml::Value>,
    skipped: &mut Vec<scoot_ipc::SkippedBind>,
    vt: bool,
) {
    let mut parsed: Vec<(String, Modifiers, Trigger, ParsedBind, BindFlags)> = Vec::new();
    for (raw, value) in binds {
        match parse_bind(raw, value) {
            Ok((mods, trigger, bind, flags)) => {
                parsed.push((raw.clone(), mods, trigger, bind, flags));
            }
            Err(reason) => {
                tracing::warn!(
                    bind = %raw, value = %value, %reason,
                    "skipping an invalid config-file bind"
                );
                skipped.push(scoot_ipc::SkippedBind {
                    bind: raw.clone(),
                    value: value.to_string(),
                    reason,
                });
            }
        }
    }

    // Group by the resolved combo so collisions are found regardless of
    // `HashMap`'s iteration order.
    let mut groups: HashMap<(Modifiers, Trigger), BindGroup> = HashMap::new();
    for (raw, mods, trigger, bind, flags) in parsed {
        groups
            .entry((mods, trigger))
            .or_default()
            .push((raw, bind, flags));
    }

    for ((mods, trigger), group) in groups {
        if group.len() > 1 {
            let mut names: Vec<&str> = group.iter().map(|(raw, _, _)| raw.as_str()).collect();
            names.sort_unstable();
            tracing::warn!(
                binds = ?names,
                "these config-file binds all resolve to the same key combination; \
                 none of them will be applied -- remove all but one"
            );
            for (raw, _, _) in &group {
                let others = names
                    .iter()
                    .filter(|name| **name != raw.as_str())
                    .map(|name| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                skipped.push(scoot_ipc::SkippedBind {
                    bind: raw.clone(),
                    value: binds
                        .get(raw)
                        .map(toml::Value::to_string)
                        .unwrap_or_default(),
                    reason: format!(
                        "resolves to the same key combination as {others}; \
                         none of the group applies -- remove all but one"
                    ),
                });
            }
            continue;
        }
        let (raw, bind, flags) = group.into_iter().next().expect("group.len() == 1");
        match bind {
            ParsedBind::Bind(bound) => {
                keybindings.insert_trigger(mods, trigger, bound, flags);
            }
            ParsedBind::Unbind => {
                if keybindings.remove_trigger(mods, trigger).is_none() {
                    // Unbinding a `--tty` VT-switch combo lands here -- the
                    // VT bindings layer on after this file's binds (see
                    // `keybindings_for`), so at this point the combo holds
                    // nothing. Say the recovery bind stays, rather than the
                    // "unbinds nothing" the combo would otherwise report.
                    let reason = if vt
                        && matches!(trigger, Trigger::Key(keysym) if is_vt_combo(mods, keysym))
                    {
                        "this combo is one of --tty's VT-switch bindings, which are \
                         always enforced and cannot be unbound"
                            .to_owned()
                    } else {
                        "unbinds nothing: no default or config bind holds this combo".to_owned()
                    };
                    tracing::warn!(
                        bind = %raw,
                        "skipping a config-file unbind that removes nothing"
                    );
                    skipped.push(scoot_ipc::SkippedBind {
                        bind: raw.clone(),
                        value: binds
                            .get(&raw)
                            .map(toml::Value::to_string)
                            .unwrap_or_default(),
                        reason,
                    });
                }
            }
        }
    }
    // Deterministic by construction: `binds` iterates a `HashMap`, so
    // without this the reply (and a reload's applied/refused diff) would
    // order skipped entries run-to-run.
    skipped.sort_by(|a, b| a.bind.cmp(&b.bind).then_with(|| a.reason.cmp(&b.reason)));
}

/// What one `[binds]` entry asks for: a binding to install, or the removal
/// of whatever (if anything) the combo holds.
#[derive(Clone, Debug, PartialEq)]
enum ParsedBind {
    Bind(Bound),
    Unbind,
}

/// Parses one `[binds]` entry: `key` is the TOML key (`"super+h"`), `value`
/// is either an action string in exactly the grammar `scoot msg action ...`
/// (and its `scoot msg action ...` alias) uses (`"focus-column left"`,
/// `"close"`, `"spawn" "foot"`, ...) -- see `scootctl::action`, reused here
/// rather than duplicated -- or a table with that string under `action` plus
/// the per-bind opt-ins:
///
/// ```toml
/// [binds]
/// "XF86AudioRaiseVolume" = { action = "spawn wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+", repeat = true, allow_when_locked = true }
/// ```
///
/// The table form is niri's shape (`repeat`, `allow-when-locked` on the bind
/// itself) rather than a second list of combos elsewhere in the file: one
/// entry carries everything about one combo, so the flags cannot disagree
/// with the action the way two parallel lists could, and a reload diffs them
/// as one binding. `repeat` re-fires the bind while its key is held, at the
/// seat keyboard's own delay and rate; `allow_when_locked` lets a `spawn`
/// bind fire while the session is locked (see `bind_repeat.rs`). Both
/// default off, so a plain string behaves exactly as before.
fn parse_bind(
    key: &str,
    value: &toml::Value,
) -> Result<(Modifiers, Trigger, ParsedBind, BindFlags), String> {
    let (mods, trigger) = parse_combo(key)?;
    let (action_text, mut flags) = parse_bind_value(key, value)?;
    // The unbind: `none` is not an action (`scootctl::action` has no such
    // verb), in either the string (`"super+h" = "none"`) or the table
    // (`{ action = "none" }`) form, so this spelling cannot collide with a
    // real bind. Flags beside one are meaningless -- there is no binding
    // left to repeat or allow -- so they warn and are ignored, the way
    // unknown table fields already do.
    if action_text.trim() == "none" {
        if flags.repeat || flags.allow_when_locked {
            tracing::warn!(
                bind = key,
                "`none` removes a bind: `repeat`/`allow_when_locked` beside it are ignored"
            );
        }
        return Ok((mods, trigger, ParsedBind::Unbind, BindFlags::default()));
    }
    let mut tokens = action_text.split_whitespace().map(str::to_owned);
    let action = scootctl::action(&mut tokens).map_err(|error| error.to_string())?;
    if tokens.next().is_some() {
        return Err(format!("trailing text after the action in `{action_text}`"));
    }
    let action: Action = match Action::try_from(action) {
        Ok(action) => action,
        // `switcher ...`, `focus-recent N` and `lock`: answered by scoot
        // itself (see `switcher.rs`, `lock_command.rs`). None takes a flag --
        // a switcher step already repeats while its key is held, a held
        // `lock` must not start locker after locker, and none fires while
        // locked except `lock` over an abandoned lock, which needs no flag --
        // and scroll binds run layout actions only, so none binds to one.
        Err(shell) => {
            if matches!(trigger, Trigger::Scroll(_)) {
                return Err(format!(
                    "`{}` cannot be bound to a scroll: it needs a key",
                    action_text.trim()
                ));
            }
            if flags.repeat || flags.allow_when_locked {
                tracing::warn!(
                    bind = key,
                    action = action_text,
                    "`repeat`/`allow_when_locked` on `switcher`, `focus-recent` or `lock` are \
                     ignored: a switcher step repeats while held anyway, and none of them \
                     takes either flag"
                );
            }
            return Ok((
                mods,
                trigger,
                ParsedBind::Bind(Bound::Shell(shell)),
                BindFlags::default(),
            ));
        }
    };
    // Clamped beyond parsing, loudly: holding `quit` must never end the
    // session, holding `close` must never work through every window, and
    // holding the keymap key must never stack terminals. Layout, focus, close
    // and quit keep the lock refusal, so only a `spawn` may name
    // `allow_when_locked`. See `bind_repeat.rs`.
    if flags.repeat
        && matches!(
            action,
            Action::Quit | Action::CloseFocused | Action::ShowKeymap
        )
    {
        tracing::warn!(
            bind = key,
            action = action_text,
            "`repeat` on `quit`, `close` or `show-keymap` is ignored: those never repeat"
        );
        flags.repeat = false;
    }
    // A scroll has no held key to repeat while: it already fires once per
    // step. Clamped loudly rather than half-honored.
    if flags.repeat && matches!(trigger, Trigger::Scroll(_)) {
        tracing::warn!(
            bind = key,
            "`repeat` on a scroll bind is ignored: it already fires once per scroll step"
        );
        flags.repeat = false;
    }
    if flags.allow_when_locked && !matches!(action, Action::Spawn(_)) {
        tracing::warn!(
            bind = key,
            action = action_text,
            "`allow_when_locked` on anything but `spawn` is ignored: only spawns may fire while locked"
        );
        flags.allow_when_locked = false;
    }
    Ok((
        mods,
        trigger,
        ParsedBind::Bind(Bound::Action(action)),
        flags,
    ))
}

/// Splits one `[binds]` value into its action string and its flags (see
/// `parse_bind`). A non-string, non-table value (a number, a list) is not a
/// bind at all and is refused; a table's unknown keys warn and are ignored
/// (the bind still applies with what was recognized -- losing a working bind
/// over a flag typo would be worse than running it once-per-press); a
/// non-string `action` is refused the same way a bad action string is, and a
/// non-boolean flag warns and is treated as off (the rest of the entry
/// applies).
///
/// Two flags are clamped beyond parsing, loudly: `repeat` on `quit` or
/// `close` is ignored (holding quit must never end the session, and holding
/// close must never work through every window -- see `bind_repeat.rs`), and
/// `allow_when_locked` on anything but `spawn` is ignored (layout, focus,
/// close and quit keep today's lock refusal -- see `bind_repeat.rs`). Both
/// warn naming the bind, so opting in is never silently half-honored.
fn parse_bind_value<'a>(key: &str, value: &'a toml::Value) -> Result<(&'a str, BindFlags), String> {
    match value {
        toml::Value::String(text) => Ok((text.as_str(), BindFlags::default())),
        toml::Value::Table(table) => {
            let action_text = table
                .get("action")
                .and_then(toml::Value::as_str)
                .ok_or_else(|| format!("the table form of bind `{key}` needs a string `action`"))?;
            let flag = |name: &str| match table.get(name).map(toml::Value::as_bool) {
                Some(Some(value)) => value,
                Some(None) => {
                    tracing::warn!(
                        bind = key,
                        field = name,
                        "a [binds] table flag must be a boolean; treating it as off"
                    );
                    false
                }
                None => false,
            };
            let mut unknown: Vec<&str> = table
                .keys()
                .filter(|name| !matches!(name.as_str(), "action" | "repeat" | "allow_when_locked"))
                .map(String::as_str)
                .collect();
            if !unknown.is_empty() {
                unknown.sort_unstable();
                tracing::warn!(
                    bind = key,
                    fields = ?unknown,
                    "unknown field(s) in this [binds] entry; ignoring them"
                );
            }
            Ok((
                action_text,
                BindFlags {
                    repeat: flag("repeat"),
                    allow_when_locked: flag("allow_when_locked"),
                },
            ))
        }
        _ => Err(format!(
            "a [binds] value must be an action string or a table with one, got {value}"
        )),
    }
}

/// Parses one `[autostart]` entry: `value` is an action string in exactly the
/// grammar `scoot msg action ...` (and a `[binds]` value) uses -- see
/// `scootctl::action`, reused here rather than duplicated. No spawn-only
/// restriction: a non-`spawn` action at startup (say, `focus-workspace-index
/// 2`) is the user's choice, documented as such where `[autostart]` is
/// documented.
fn parse_autostart(value: &str) -> Result<Action, String> {
    let mut tokens = value.split_whitespace().map(str::to_owned);
    let action = scootctl::action(&mut tokens).map_err(|error| error.to_string())?;
    if tokens.next().is_some() {
        return Err(format!("trailing text after the action in `{value}`"));
    }
    // A switcher step or `focus-recent` at startup has no history to act
    // on (nothing has been focused yet) and no key to release: refused.
    Action::try_from(action).map_err(|_| {
        format!(
            "`{}` needs a running session and cannot autostart",
            value.trim()
        )
    })
}

/// Parses a combo string (`"super+shift+t"`) into this table's `Modifiers`
/// plus a `Keysym`. Reuses `scoot_ipc::KeyCombo`'s modifier/key-name
/// splitting -- already parsed the same way for `scoot msg key ...` and
/// well-tested there -- rather than writing a second parser for the same
/// `mod+mod+key` syntax.
///
/// A single ASCII letter is folded to lowercase before resolving it. xkb
/// gives single Latin letters two *different* valid keysyms depending on
/// case (`h` and `H` are both real, distinct keysyms), but
/// `keybindings.rs`'s whole table -- like niri and sway -- binds by the
/// unshifted (level-0) keysym only, tracking Shift as an ordinary modifier
/// (see that module's doc). Without folding first, `"Super+H"` would
/// resolve to `Keysym::H`: a syntactically valid bind that can never fire,
/// since no real keypress ever reports that keysym under this project's
/// matching scheme -- exactly the silently-wrong-config class this loader
/// exists to avoid.
///
/// The fold is deliberately scoped to single ASCII letters, not the whole
/// name the way this function used to do it: some multi-character names
/// are cased pairs of *distinct* keysyms (`OE`/`oe` are Œ/œ), and folding
/// those would silently redirect the bind to another key. Multi-character
/// names resolve exactly as written, through `keysym_named`'s existing
/// case-insensitive fallback -- the same one already used for e.g.
/// `"return"` -- and non-ASCII passes through unfolded, since keysym case
/// semantics outside ASCII are murky (e.g. Turkish dotted/dotless I): a
/// name the lookup doesn't know stays an unknown key, skipped with a
/// warning by `apply_binds`, rather than a folded guess at another keysym.
/// `keysym_named` itself is untouched, so `scoot msg key A` keeps refusing
/// rather than silently becoming `a`.
///
/// Folding changes what the bind means -- `"A"` is the unshifted `a` key,
/// *not* `shift+a` -- so it warns, naming the bind and the spelling for
/// Shift, rather than applying silently. Only an actually ambiguous fold
/// warns: a letter that changed case on a combo that does *not* name Shift.
/// With Shift named (`"shift+A"`) there is no question what was meant --
/// the chord is shift+a either way -- so folding warns about nothing. A
/// lone lowercase letter needs no warning either: nothing was changed.
fn parse_combo(s: &str) -> Result<(Modifiers, Trigger), String> {
    let combo: scoot_ipc::KeyCombo =
        s.parse().map_err(|error: scoot_ipc::ParseKeyComboError| {
            format!("invalid key combination `{s}`: {error}")
        })?;
    let mut mods = Modifiers::default();
    for modifier in &combo.modifiers {
        match modifier {
            scoot_ipc::Modifier::Super => mods.super_ = true,
            scoot_ipc::Modifier::Shift => mods.shift = true,
            scoot_ipc::Modifier::Ctrl => mods.ctrl = true,
            scoot_ipc::Modifier::Alt => mods.alt = true,
        }
    }
    // A scroll direction is a trigger of its own, not a keysym: no xkb name
    // starts `scroll-`, so the prefix claims the namespace and a typo gets a
    // message naming the four spellings instead of "unknown key".
    if combo
        .key
        .get(..SCROLL_PREFIX.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(SCROLL_PREFIX))
    {
        let dir = ScrollDir::parse(&combo.key).ok_or_else(|| {
            format!(
                "unknown scroll direction `{}`: expected scroll-left, scroll-right, \
                 scroll-up or scroll-down",
                combo.key
            )
        })?;
        return Ok((mods, Trigger::Scroll(dir)));
    }
    let (name, warn) = fold_letter(&combo.key, mods.shift);
    if warn {
        tracing::warn!(
            bind = s,
            "a single capital letter in [binds] names the unshifted key -- \
             this bind means plain `{}`, not `shift+{}`; write `shift+{}` \
             if Shift was meant",
            name,
            name,
            name,
        );
    }
    let keysym = keysym_named(&name).ok_or_else(|| format!("unknown key `{}`", combo.key))?;
    Ok((mods, Trigger::Key(keysym)))
}

/// What every scroll-direction key name starts with.
const SCROLL_PREFIX: &str = "scroll-";

/// Folds a single ASCII letter to lowercase for `[binds]` matching (see
/// `parse_combo`), reporting alongside whether the fold is worth a warning.
///
/// The `bool` is the warn decision, factored out so tests can pin it
/// without a tracing subscriber: only a letter that actually changed case,
/// on a combo that does *not* hold Shift, is ambiguous enough to warn
/// about. Everything else -- an already-lowercase letter, a digit, a
/// multi-character name, a non-ASCII name, or any letter with Shift named
/// -- resolves quietly.
fn fold_letter(key: &str, shift_held: bool) -> (Cow<'_, str>, bool) {
    // One byte: a single ASCII letter is exactly one byte, so this also
    // excludes every non-ASCII letter without naming an encoding.
    if key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic() {
        let folded = key.to_ascii_lowercase();
        if folded == key {
            (Cow::Borrowed(key), false)
        } else {
            (Cow::Owned(folded), !shift_held)
        }
    } else {
        (Cow::Borrowed(key), false)
    }
}

#[cfg(test)]
mod tests {
    mod gestures;
    mod lock;
    mod ring_glow;
    mod ring_tint;
    mod scroll;
    mod site_copy;
    mod toast;
    mod wallpaper_variants;
    mod window_edge;
    mod window_shadow;

    use std::io::Write;

    use scoot_core::{Action, Horizontal};

    use super::*;

    fn write_temp(contents: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("config.toml");
        let mut file = fs::File::create(&path).expect("create temp config file");
        file.write_all(contents.as_bytes())
            .expect("write temp config");
        (dir, path)
    }

    /// `match_key` without the flags: most binds tests pin the action mapping,
    /// and the flags have their own tests below.
    fn matched(keybindings: &Keybindings, keysym: Keysym, mods: Modifiers) -> Option<Bound> {
        keybindings.match_key(keysym, mods).map(|(bound, _)| bound)
    }

    #[test]
    fn startup_path_is_the_explicit_path_or_the_xdg_default() {
        let explicit = PathBuf::from("/etc/scoot/config.toml");
        assert_eq!(
            startup_path(Some(&explicit), None, None),
            Some(explicit.clone()),
            "an explicit --config wins over every default"
        );
        assert_eq!(
            startup_path(
                None,
                Some(OsString::from("/xdg")),
                Some(OsString::from("/home/dev")),
            ),
            Some(PathBuf::from("/xdg/scoot/config.toml")),
            "XDG_CONFIG_HOME wins over HOME"
        );
        assert_eq!(
            startup_path(
                None,
                Some(OsString::from("")),
                Some(OsString::from("/home/dev"))
            ),
            Some(PathBuf::from("/home/dev/.config/scoot/config.toml")),
            "an empty XDG_CONFIG_HOME falls back to HOME"
        );
        assert_eq!(
            startup_path(None, None, None),
            None,
            "nowhere to look means no path, not a guessed one"
        );
    }

    #[test]
    fn reload_from_loads_a_valid_file_and_refuses_a_bad_one() {
        let (_dir, path) = write_temp("[layout]\ngap = 20\n");
        let loaded = reload_from(&path, false).expect("a valid file reloads");
        assert_eq!(loaded.config.gap, 20);

        let (_dir, bad) = write_temp("this is not valid toml [[[");
        let error = reload_from(&bad, false).expect_err("a malformed file must not reload");
        assert!(
            error.to_string().contains("keeping the running config"),
            "the refusal must say the session is untouched: {error}"
        );

        let missing = bad.parent().unwrap().join("does-not-exist.toml");
        reload_from(&missing, false).expect_err("a vanished path must not reload");
    }

    #[test]
    fn reload_from_rejects_an_unknown_field_like_startup_parses_it() {
        let (_dir, path) = write_temp("[layout]\ngaps = 5\n");
        reload_from(&path, false).expect_err("an unknown field must not reload");
    }

    #[test]
    fn reload_with_layer_and_no_user_file_applies_the_layer() {
        // A look-only install has no user file: the reload must merge the
        // layer over defaults, the way startup does, not refuse it.
        let dir = tempfile::tempdir().expect("a temp dir");
        let missing = dir.path().join("config.toml");
        let layered = reload_from_with_layer(
            &missing,
            false,
            Some("[appearance]\nbackground_color = \"#2B3648\"\n"),
        )
        .expect("a layer with no user file reloads over defaults");
        assert_eq!(
            hex(layered.loaded.appearance.background_color),
            "#2b3648",
            "the layer supplies what defaults leave unset"
        );
        assert!(layered.shadowed.is_empty());
        assert!(layered.invalid.is_empty());
    }

    #[test]
    fn reload_with_layer_and_no_user_file_follows_a_layer_swap() {
        // Switching looks swaps the `look` link: two reloads with no user
        // file, each with its layer's fragment, apply each layer in turn.
        let dir = tempfile::tempdir().expect("a temp dir");
        let missing = dir.path().join("config.toml");
        let first = reload_from_with_layer(
            &missing,
            false,
            Some("[appearance]\nbackground_color = \"#2B3648\"\n"),
        )
        .expect("the first layer reloads");
        assert_eq!(hex(first.loaded.appearance.background_color), "#2b3648");
        let second = reload_from_with_layer(
            &missing,
            false,
            Some("[appearance]\nbackground_color = \"#FF9A49\"\n"),
        )
        .expect("the swapped layer reloads");
        assert_eq!(
            hex(second.loaded.appearance.background_color),
            "#ff9a49",
            "the swapped layer replaces the first"
        );
    }

    #[test]
    fn reload_without_a_layer_and_without_a_file_still_refuses() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let missing = dir.path().join("config.toml");
        match reload_from_with_layer(&missing, false, None) {
            Err(error) => assert!(
                error.to_string().contains("keeping the running config"),
                "the refusal keeps the session: {error}"
            ),
            Ok(_) => panic!("no file, no layer refuses"),
        }
    }

    #[test]
    fn reload_with_layer_but_an_unparsable_user_file_still_refuses() {
        // An unparsable user file refuses the reload even with a layer: the
        // running config is untouched (startup instead logs and runs the
        // layer over defaults).
        let (_dir, bad) = write_temp("this is not valid toml [[[");
        match reload_from_with_layer(
            &bad,
            false,
            Some("[appearance]\nbackground_color = \"#2B3648\"\n"),
        ) {
            Err(error) => assert!(
                error.to_string().contains("keeping the running config"),
                "the refusal keeps the session: {error}"
            ),
            Ok(_) => panic!("a malformed file must not reload, layer or not"),
        }
    }

    #[test]
    fn a_full_valid_file_round_trips() {
        let toml = r#"
            [layout]
            gap = 20
            column_widths = [0.25, 0.5, 0.75]
            default_column_width = 2

            [binds]
            "super+n" = "focus-column right"
            "super+shift+q" = "spawn foot -e htop"
        "#;
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        assert_eq!(
            file.layout,
            Some(LayoutConfig {
                gap: Some(20),
                column_widths: Some(vec![0.25, 0.5, 0.75]),
                default_column_width: Some(2),
            })
        );
        assert_eq!(file.binds.len(), 2);

        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.config.gap, 20);
        assert_eq!(loaded.config.column_widths, vec![0.25, 0.5, 0.75]);
        assert_eq!(loaded.config.default_column_width, 2);
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("n").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::FocusColumn(Horizontal::Right)))
        );
    }

    #[test]
    fn a_partial_layout_table_only_overrides_what_it_names() {
        let toml = "[layout]\ngap = 3\n";
        let file: FileConfig = toml::from_str(toml).unwrap();
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.config.gap, 3);
        assert_eq!(loaded.config.column_widths, Config::default().column_widths);
        assert_eq!(
            loaded.config.default_column_width,
            Config::default().default_column_width
        );
    }

    #[test]
    fn deny_unknown_fields_rejects_a_typo() {
        let toml = "[layout]\ngaps = 5\n";
        assert!(toml::from_str::<FileConfig>(toml).is_err());
    }

    #[test]
    fn deny_unknown_fields_rejects_a_typo_at_the_top_level() {
        let toml = "[layuot]\ngap = 5\n";
        assert!(toml::from_str::<FileConfig>(toml).is_err());
    }

    #[test]
    fn a_missing_file_at_the_default_path_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("does-not-exist.toml");
        let (loaded, _) =
            load_from(&missing, false).expect("a missing default path is not an error");
        assert_eq!(loaded.config, Config::default());
    }

    #[test]
    fn an_explicit_missing_path_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("does-not-exist.toml");
        let error = load_from(&missing, true).expect_err("an explicit --config must be readable");
        assert!(error.to_string().contains("does-not-exist.toml"));
    }

    #[test]
    fn a_user_bind_overrides_the_matching_default() {
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "super+h" = "close"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(
            matched(
                &loaded.keybindings,
                Keysym::h,
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::CloseFocused))
        );
    }

    #[test]
    fn an_index_action_parses_through_a_digit_combo_bind() {
        // Through the shared `scootctl::action` parser rather than a parallel one.
        // Rebinding `super+3`, which has a default, replaces that default.
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "super+3" = "move-window-to-workspace-index 2"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("3").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::MoveWindowToWorkspaceIndex(2)))
        );
    }

    #[test]
    fn the_output_actions_parse_through_a_bind_and_emit_back() {
        // Through the shared `scootctl::action` parser (which makes ids 3+
        // bindable; the defaults ship 1 and 2 only), and back out through
        // `action_string` byte-identically so a `--print-default-config` emission
        // containing one would reload.
        for (spelling, action) in [
            (
                "move-window-to-output 2",
                Action::MoveFocusedWindowToOutput(scoot_core::OutputId(2)),
            ),
            (
                "focus-output 2",
                Action::FocusOutput(scoot_core::OutputId(2)),
            ),
        ] {
            let (_dir, path) = write_temp(&format!("[binds]\n\"super+F1\" = \"{spelling}\"\n"));
            let (loaded, _) = load_from(&path, true).expect("valid config");
            assert_eq!(
                matched(
                    &loaded.keybindings,
                    keysym_named("F1").unwrap(),
                    Modifiers {
                        super_: true,
                        ..Modifiers::default()
                    }
                ),
                Some(Bound::Action(action.clone())),
                "{spelling} did not parse through a bind"
            );
            assert_eq!(action_string(&action), spelling);
        }
    }

    #[test]
    fn an_output_targeted_workspace_switch_parses_through_a_bind_and_emits_back() {
        // Round-trips byte-identically through `action_string`, so a
        // `--print-default-config` emission containing one would reload. The
        // unflagged spelling keeps meaning the focused output.
        let spelling = "focus-workspace-index 1 --output 2";
        let action = Action::FocusOutputWorkspaceIndex {
            output: scoot_core::OutputId(2),
            index: 1,
        };
        let (_dir, path) = write_temp(&format!("[binds]\n\"super+F1\" = \"{spelling}\"\n"));
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("F1").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(action.clone())),
            "{spelling} did not parse through a bind"
        );
        assert_eq!(action_string(&action), spelling);
    }

    #[test]
    fn set_column_width_parses_through_a_bind_and_emits_back() {
        // Round-trips byte-identically through `action_string`, so a
        // `--print-default-config` emission containing one would reload.
        let spelling = "set-column-width 3";
        let action = Action::SetColumnWidth(3);
        let (_dir, path) = write_temp(&format!("[binds]\n\"super+F1\" = \"{spelling}\"\n"));
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("F1").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(action.clone())),
            "{spelling} did not parse through a bind"
        );
        assert_eq!(action_string(&action), spelling);
    }

    #[test]
    fn scroll_view_to_column_parses_through_a_bind_and_emits_back() {
        let spelling = "scroll-view-to-column 2";
        let action = Action::ScrollViewToColumn(2);
        let (_dir, path) = write_temp(&format!("[binds]\n\"super+F1\" = \"{spelling}\"\n"));
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("F1").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(action.clone())),
            "{spelling} did not parse through a bind"
        );
        assert_eq!(action_string(&action), spelling);
    }

    #[test]
    fn the_fullscreen_actions_parse_through_a_bind_and_emit_back() {
        // Both spellings through the shared `scootctl::action` parser and
        // back out through `action_string` byte-identically -- the toggle is
        // a default bind, so `--print-default-config` emits it, and the
        // by-id form must round-trip too for `action_string` to stay total.
        for (spelling, action) in [
            ("toggle-fullscreen", Action::ToggleFullscreen),
            (
                "set-fullscreen 7 on",
                Action::SetFullscreen {
                    id: scoot_core::WindowId(7),
                    fullscreen: true,
                },
            ),
            (
                "set-fullscreen 7 off",
                Action::SetFullscreen {
                    id: scoot_core::WindowId(7),
                    fullscreen: false,
                },
            ),
        ] {
            let (_dir, path) = write_temp(&format!("[binds]\n\"super+F1\" = \"{spelling}\"\n"));
            let (loaded, _) = load_from(&path, true).expect("valid config");
            assert_eq!(
                matched(
                    &loaded.keybindings,
                    keysym_named("F1").unwrap(),
                    Modifiers {
                        super_: true,
                        ..Modifiers::default()
                    }
                ),
                Some(Bound::Action(action.clone())),
                "{spelling} did not parse through a bind"
            );
            assert_eq!(action_string(&action), spelling);
        }
    }

    #[test]
    fn the_maximize_actions_parse_through_a_bind_and_emit_back() {
        // Like the fullscreen pair above: the toggle is a default bind
        // (`Super+m`), so `--print-default-config` emits it, and the by-id
        // form must round-trip too for `action_string` to stay total.
        for (spelling, action) in [
            ("toggle-maximize", Action::ToggleMaximize),
            (
                "set-maximized 7 on",
                Action::SetMaximized {
                    id: scoot_core::WindowId(7),
                    maximized: true,
                },
            ),
            (
                "set-maximized 7 off",
                Action::SetMaximized {
                    id: scoot_core::WindowId(7),
                    maximized: false,
                },
            ),
        ] {
            let (_dir, path) = write_temp(&format!("[binds]\n\"super+F1\" = \"{spelling}\"\n"));
            let (loaded, _) = load_from(&path, true).expect("valid config");
            assert_eq!(
                matched(
                    &loaded.keybindings,
                    keysym_named("F1").unwrap(),
                    Modifiers {
                        super_: true,
                        ..Modifiers::default()
                    }
                ),
                Some(Bound::Action(action.clone())),
                "{spelling} did not parse through a bind"
            );
            assert_eq!(action_string(&action), spelling);
        }
    }

    #[test]
    fn a_malformed_bind_is_skipped_and_the_rest_of_the_file_still_loads() {
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "super+notakey" = "close"
            "super+n" = "focus-column right"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("the file still parses as toml");
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("n").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::FocusColumn(Horizontal::Right)))
        );
    }

    #[test]
    fn a_bad_action_string_is_skipped_without_touching_other_binds() {
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "super+n" = "not-a-real-action"
            "super+m" = "close"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("the file still parses as toml");
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("m").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::CloseFocused))
        );
    }

    #[test]
    fn trailing_text_after_the_action_is_rejected() {
        assert_eq!(
            parse_bind(
                "super+n",
                &toml::Value::from("focus-column left extra-garbage")
            ),
            Err("trailing text after the action in `focus-column left extra-garbage`".into())
        );
    }

    #[test]
    fn none_removes_a_default_and_stops_it_firing() {
        // The unbind, in both spellings: the default is gone from the
        // table, so `match_key` (what the keypress path asks) misses and
        // the key forwards to the client instead of firing.
        for value in [toml::Value::from("none"), table_value("none", false, false)] {
            let mut binds = HashMap::new();
            binds.insert("super+h".to_owned(), value);
            let (table, skipped) = keybindings_for(&binds, false);
            assert_eq!(skipped, vec![]);
            assert_eq!(
                table.match_key(
                    keysym_named("h").unwrap(),
                    Modifiers {
                        super_: true,
                        ..Modifiers::default()
                    }
                ),
                None,
                "super+h must stop firing once unbound"
            );
            let mut defaults = Keybindings::default();
            defaults.remove(
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                },
                keysym_named("h").unwrap(),
            );
            assert!(table.same_bindings_as(&defaults));
        }
    }

    #[test]
    fn none_beside_flags_warns_and_still_unbinds() {
        let (_, _, bind, flags) = parse_bind("super+h", &table_value("none", true, true))
            .expect("an unbind with flags still parses");
        assert_eq!(bind, ParsedBind::Unbind);
        assert_eq!(flags, BindFlags::default());
        let mut binds = HashMap::new();
        binds.insert("super+h".to_owned(), table_value("none", true, true));
        let (table, skipped) = keybindings_for(&binds, false);
        assert_eq!(skipped, vec![]);
        assert_eq!(
            table.match_key(
                keysym_named("h").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            None
        );
    }

    #[test]
    fn an_unbind_with_nothing_to_remove_is_skipped_loudly() {
        // `super+z` holds no default: the entry parses but removes nothing,
        // so it lands in the skipped list (and the log) rather than
        // vanishing silently -- likely a typo for a real combo.
        let mut binds = HashMap::new();
        binds.insert("super+z".to_owned(), toml::Value::from("none"));
        let (table, skipped) = keybindings_for(&binds, false);
        assert!(table.same_bindings_as(&Keybindings::default()));
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].bind, "super+z");
        assert!(
            skipped[0].reason.contains("unbinds nothing"),
            "unexpected reason: {}",
            skipped[0].reason
        );
    }

    #[test]
    fn an_unbind_of_a_vt_switch_says_the_recovery_bind_stays() {
        // `ctrl+alt+F2` holds no default or config bind -- the VT bindings
        // layer on after the file's (see `keybindings_for`) -- so a bare
        // "unbinds nothing" would imply the combo is free while the session
        // bind holds it. Under `--tty` the message says the recovery path
        // stays enforced; without it the ordinary message applies.
        let mut binds = HashMap::new();
        binds.insert("ctrl+alt+F2".to_owned(), toml::Value::from("none"));
        let (table, skipped) = keybindings_for(&binds, true);
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].bind, "ctrl+alt+F2");
        assert!(
            skipped[0].reason.contains("VT-switch")
                && skipped[0].reason.contains("always enforced"),
            "unexpected reason: {}",
            skipped[0].reason
        );
        assert_eq!(
            table.match_key(
                keysym_named("F2").unwrap(),
                Modifiers {
                    ctrl: true,
                    alt: true,
                    ..Modifiers::default()
                }
            ),
            Some((Bound::ChangeVt(2), BindFlags::default())),
            "the recovery bind must survive the unbind attempt"
        );

        let (_, skipped) = keybindings_for(&binds, false);
        assert_eq!(skipped.len(), 1);
        assert!(
            skipped[0].reason.contains("unbinds nothing"),
            "unexpected reason: {}",
            skipped[0].reason
        );
    }

    #[test]
    fn an_unbind_collides_like_any_other_bind() {
        // Two spellings of one combo where one is an unbind: the group rule
        // holds (no well-defined winner), so both are skipped and the
        // default stays.
        let mut binds = HashMap::new();
        binds.insert("super+h".to_owned(), toml::Value::from("none"));
        binds.insert("Super+H".to_owned(), toml::Value::from("close"));
        let (table, skipped) = keybindings_for(&binds, false);
        assert_eq!(
            table.match_key(
                keysym_named("h").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some((
                Bound::Action(Action::FocusColumn(Horizontal::Left)),
                BindFlags::default()
            )),
            "the colliding unbind must leave the default alone"
        );
        assert_eq!(skipped.len(), 2, "{skipped:?}");
        assert!(
            skipped
                .iter()
                .all(|entry| entry.reason.contains("same key combination")),
            "{skipped:?}"
        );
    }

    /// One table-form `[binds]` value, for the direct `parse_bind` tests
    /// below.
    fn table_value(action: &str, repeat: bool, allow_when_locked: bool) -> toml::Value {
        let mut table = toml::map::Map::new();
        table.insert("action".into(), toml::Value::String(action.into()));
        table.insert("repeat".into(), toml::Value::Boolean(repeat));
        table.insert(
            "allow_when_locked".into(),
            toml::Value::Boolean(allow_when_locked),
        );
        toml::Value::Table(table)
    }

    #[test]
    fn a_table_bind_parses_its_action_and_both_flags() {
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "XF86AudioRaiseVolume" = { action = "spawn wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+", repeat = true, allow_when_locked = true }
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(
            loaded.keybindings.match_key(
                keysym_named("XF86AudioRaiseVolume").unwrap(),
                Modifiers::default()
            ),
            Some((
                Bound::Action(Action::Spawn(vec![
                    "wpctl".into(),
                    "set-volume".into(),
                    "@DEFAULT_AUDIO_SINK@".into(),
                    "5%+".into(),
                ])),
                BindFlags {
                    repeat: true,
                    allow_when_locked: true,
                },
            )),
        );
    }

    #[test]
    fn a_string_bind_carries_no_flags() {
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "XF86AudioRaiseVolume" = "spawn wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(
            loaded.keybindings.match_key(
                keysym_named("XF86AudioRaiseVolume").unwrap(),
                Modifiers::default()
            ),
            Some((
                Bound::Action(Action::Spawn(vec![
                    "wpctl".into(),
                    "set-volume".into(),
                    "@DEFAULT_AUDIO_SINK@".into(),
                    "5%+".into(),
                ])),
                BindFlags::default(),
            )),
            "a plain string behaves exactly as before: fire once, never locked"
        );
    }

    #[test]
    fn repeat_on_quit_and_close_is_ignored() {
        for action in ["quit", "close"] {
            let (mods, trigger, bind, flags) =
                parse_bind("super+q", &table_value(action, true, false))
                    .expect("a valid bind with a clamped flag");
            assert_eq!(
                (mods, trigger),
                parse_combo("super+q").expect("the combo parses")
            );
            assert!(matches!(
                bind,
                ParsedBind::Bind(Bound::Action(Action::Quit))
                    | ParsedBind::Bind(Bound::Action(Action::CloseFocused))
            ));
            assert!(!flags.repeat, "`repeat` on `{action}` must be cleared");
        }
    }

    #[test]
    fn repeat_on_show_keymap_is_ignored() {
        let (_, _, bind, flags) = parse_bind("super+q", &table_value("show-keymap", true, false))
            .expect("a valid bind with a clamped flag");
        assert!(matches!(
            bind,
            ParsedBind::Bind(Bound::Action(Action::ShowKeymap))
        ));
        assert!(!flags.repeat, "`repeat` on `show-keymap` must be cleared");
    }

    #[test]
    fn allow_when_locked_on_anything_but_spawn_is_ignored() {
        let (_, _, _, flags) =
            parse_bind("super+h", &table_value("focus-column left", false, true))
                .expect("a valid bind with a clamped flag");
        assert!(!flags.allow_when_locked);
        let (_, _, bind, flags) = parse_bind("super+t", &table_value("spawn foot", false, true))
            .expect("a valid spawn bind");
        assert!(matches!(
            bind,
            ParsedBind::Bind(Bound::Action(Action::Spawn(_)))
        ));
        assert!(flags.allow_when_locked, "a spawn keeps the flag");
        // The keymap overlay must not open from behind the lock screen: like
        // any non-spawn action, `show-keymap` loses the flag.
        let (_, _, _, flags) = parse_bind("super+t", &table_value("show-keymap", false, true))
            .expect("a valid keymap bind with a clamped flag");
        assert!(!flags.allow_when_locked);
    }

    #[test]
    fn a_non_string_non_table_bind_value_is_skipped_and_the_rest_loads() {
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "super+n" = 5
            "super+m" = "close"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("the file still parses as toml");
        assert_eq!(
            matched(
                &loaded.keybindings,
                Keysym::m,
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::CloseFocused))
        );
    }

    #[test]
    fn a_table_bind_without_an_action_string_is_skipped() {
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "super+n" = { repeat = true }
            "super+m" = "close"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("the file still parses as toml");
        assert_eq!(
            matched(
                &loaded.keybindings,
                Keysym::m,
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::CloseFocused)),
            "the action-less entry is skipped, the good one loads"
        );
    }

    #[test]
    fn an_unknown_table_field_applies_the_rest() {
        // A flag typo must not cost the whole bind: the entry applies with
        // what was recognized (here, once-per-press), and the warning names
        // the field.
        let mut table = toml::map::Map::new();
        table.insert("action".into(), toml::Value::String("spawn foot".into()));
        table.insert("repeet".into(), toml::Value::Boolean(true));
        let mut binds = HashMap::new();
        binds.insert("super+t".to_owned(), toml::Value::Table(table));
        let mut keybindings = Keybindings::default();
        let mut skipped = Vec::new();
        apply_binds(&mut keybindings, &binds, &mut skipped, false);
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(
            matched(
                &keybindings,
                Keysym::t,
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::Spawn(vec!["foot".into()]))),
        );
        assert_eq!(
            keybindings.match_key(
                Keysym::t,
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some((
                Bound::Action(Action::Spawn(vec!["foot".into()])),
                BindFlags::default(),
            )),
            "the typo'd flag reads as off, not as repeat"
        );
    }

    #[test]
    fn malformed_toml_falls_back_to_full_defaults_not_an_error() {
        let (_dir, path) = write_temp("this is not valid toml [[[");
        let (loaded, _) = load_from(&path, true).expect("a parse failure must never fail startup");
        assert_eq!(loaded.config, Config::default());
    }

    #[test]
    fn an_unknown_field_falls_back_to_full_defaults_not_an_error() {
        let (_dir, path) = write_temp("[layout]\ngaps = 5\n");
        let (loaded, _) = load_from(&path, true).expect("a bad field must never fail startup");
        assert_eq!(loaded.config, Config::default());
    }

    #[test]
    fn toml_itself_rejects_a_literal_duplicate_key() {
        // TOML forbids defining the same key twice in a table -- this is a
        // syntax error the `toml` crate's parser raises, before `FileConfig`
        // (or its `HashMap`) ever sees it. There is no "duplicate key" case
        // for this module's code to handle at the Rust level.
        let toml = "[binds]\n\"super+h\" = \"close\"\n\"super+h\" = \"quit\"\n";
        assert!(toml::from_str::<FileConfig>(toml).is_err());
    }

    #[test]
    fn two_combo_strings_that_normalize_the_same_are_both_skipped() {
        // "Super+H" and "super+h" are two *different* TOML keys (so this
        // parses fine as TOML), but both resolve to the same (mods, keysym)
        // once parsed -- exactly the collision `apply_binds` refuses to
        // arbitrate. Neither is applied; the default for Super+h survives.
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "Super+H" = "close"
            "super+h" = "quit"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid toml");
        assert_eq!(
            matched(
                &loaded.keybindings,
                Keysym::h,
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::FocusColumn(Horizontal::Left))),
            "the collision must be skipped entirely, leaving the default in place"
        );
    }

    #[test]
    fn a_lone_capital_letter_bind_fires_on_the_unshifted_key() {
        // `"A"` must bind the `a` key: matching only ever sees the unshifted `a`,
        // while an exact lookup yields the distinct `A` keysym.
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "A" = "close"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid toml");
        assert_eq!(
            matched(&loaded.keybindings, Keysym::a, Modifiers::default()),
            Some(Bound::Action(Action::CloseFocused)),
            "`\"A\"` must bind the unshifted `a` key"
        );
    }

    #[test]
    fn only_a_single_ascii_letter_is_case_folded() {
        assert_eq!(parse_combo("A").unwrap().1, Trigger::Key(Keysym::a));
        assert_eq!(parse_combo("a").unwrap().1, Trigger::Key(Keysym::a));
        assert_eq!(parse_combo("Z").unwrap().1, Trigger::Key(Keysym::z));
        assert_eq!(
            parse_combo("1").unwrap().1,
            Trigger::Key(keysym_named("1").unwrap())
        );
        // Multi-character names resolve exactly as written -- including via
        // the case-insensitive fallback -- never folded first. That matters
        // because some are cased pairs of distinct keysyms: folding the
        // whole name would silently redirect "OE" (Œ) to "oe" (œ).
        assert_ne!(
            keysym_named("OE"),
            keysym_named("oe"),
            "premise: OE/oe must really be distinct keysyms for this test to mean anything"
        );
        assert_eq!(
            parse_combo("OE").unwrap().1,
            Trigger::Key(keysym_named("OE").unwrap())
        );
        assert_eq!(parse_combo("F1").unwrap().1, Trigger::Key(Keysym::F1));
        assert_eq!(
            parse_combo("Return").unwrap().1,
            Trigger::Key(Keysym::Return)
        );
        assert_eq!(
            parse_combo("RETURN").unwrap().1,
            Trigger::Key(Keysym::Return)
        );
        // Non-ASCII passes through unfolded: keysym case semantics outside
        // ASCII are murky (e.g. Turkish dotted/dotless I), so a name the
        // lookup doesn't know stays an unknown key -- skipped with a warning
        // by `apply_binds` -- rather than a folded guess at another keysym.
        assert_eq!(
            parse_combo("É"),
            Err("unknown key `É`".into()),
            "`É` is not an xkb keysym name and must not fold into one"
        );
    }

    #[test]
    fn shift_plus_lowercase_still_requires_shift() {
        // The other direction: naming Shift explicitly still means Shift.
        // A lone `"A"` (previous test) must not grow a Shift requirement,
        // and `"shift+a"` must not lose its one.
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "shift+a" = "close"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid toml");
        assert_eq!(
            matched(&loaded.keybindings, Keysym::a, Modifiers::default()),
            None,
            "an unshifted `a` must not fire a `shift+a` bind"
        );
        assert_eq!(
            matched(
                &loaded.keybindings,
                Keysym::a,
                Modifiers {
                    shift: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::CloseFocused)),
            "`shift+a` must fire with Shift held"
        );
    }

    #[test]
    fn a_capital_with_shift_named_binds_shift_quietly() {
        // `"shift+A"` means shift+a either way, so warning that it means plain `a`
        // would be wrong. Only an ambiguous fold warns.
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "shift+A" = "close"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid toml");
        assert_eq!(
            matched(&loaded.keybindings, Keysym::a, Modifiers::default()),
            None,
            "an unshifted `a` must not fire a `shift+A` bind"
        );
        assert_eq!(
            matched(
                &loaded.keybindings,
                Keysym::a,
                Modifiers {
                    shift: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::CloseFocused)),
            "`shift+A` must fire with Shift held"
        );
        // The warn decision itself, pinned without a tracing subscriber:
        // `parse_combo` warns exactly when `fold_letter` says so.
        let (name, warn) = fold_letter("A", false);
        assert_eq!(name.as_ref(), "a");
        assert!(warn, "a bare capital is ambiguous: warn");
        let (name, warn) = fold_letter("A", true);
        assert_eq!(name.as_ref(), "a");
        assert!(!warn, "Shift named means shift+a either way: stay quiet");
        let (name, warn) = fold_letter("a", false);
        assert_eq!(name.as_ref(), "a");
        assert!(!warn, "nothing changed: stay quiet");
        let (name, warn) = fold_letter("OE", false);
        assert_eq!(name.as_ref(), "OE");
        assert!(!warn, "never folded: stay quiet");
    }

    #[test]
    fn a_multi_character_key_name_is_also_case_insensitive() {
        // "return" is not itself a distinct keysym: the exact-case lookup fails
        // and falls back to case-insensitive, so this exercises the fallback
        // rather than the single-letter fold.
        assert_eq!(
            parse_combo("super+Return").unwrap(),
            parse_combo("super+return").unwrap()
        );
    }

    #[test]
    fn modifier_aliases_collide_like_case_does() {
        let (_dir, path) = write_temp(
            r#"
            [binds]
            "super+n" = "close"
            "logo+n" = "quit"
        "#,
        );
        let (loaded, _) = load_from(&path, true).expect("valid toml");
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("n").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            None,
            "no default exists for Super+n, and the collision must not apply either alias"
        );
    }

    #[test]
    fn a_full_autostart_table_round_trips_in_file_order() {
        let toml = r#"
            [autostart]
            commands = [
                "spawn waybar",
                "spawn foot -e htop",
                "focus-workspace-index 2",
            ]
        "#;
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(
            loaded.autostart,
            vec![
                Action::Spawn(vec!["waybar".into()]),
                Action::Spawn(vec!["foot".into(), "-e".into(), "htop".into()]),
                Action::FocusWorkspaceIndex(2),
            ]
        );
    }

    #[test]
    fn a_missing_autostart_table_means_nothing_runs() {
        let file: FileConfig = toml::from_str("").unwrap();
        let loaded = LoadedConfig::from_file(file);
        assert!(loaded.autostart.is_empty());
    }

    #[test]
    fn an_empty_autostart_list_means_nothing_runs() {
        let (_dir, path) = write_temp("[autostart]\ncommands = []\n");
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert!(loaded.autostart.is_empty());
    }

    #[test]
    fn an_invalid_autostart_entry_is_skipped_and_the_session_still_starts() {
        // A typo in one entry must cost that entry, never the session: on `--tty`
        // scoot is the session, so a refusal would lock the user out.
        let (_dir, path) = write_temp(
            r#"
            [autostart]
            commands = [
                "not-a-real-action",
                "spawn waybar",
                "focus-column sideways",
                "",
                "close extra-garbage",
            ]

            [binds]
            "super+n" = "focus-column right"
        "#,
        );
        let (loaded, _) =
            load_from(&path, true).expect("a bad autostart entry must never fail startup");
        assert_eq!(
            loaded.autostart,
            vec![Action::Spawn(vec!["waybar".into()])],
            "only the one valid entry survives"
        );
        assert_eq!(
            matched(
                &loaded.keybindings,
                keysym_named("n").unwrap(),
                Modifiers {
                    super_: true,
                    ..Modifiers::default()
                }
            ),
            Some(Bound::Action(Action::FocusColumn(Horizontal::Right))),
            "a bad autostart entry must not cost the rest of the file"
        );
    }

    #[test]
    fn autostart_trailing_text_after_the_action_is_rejected() {
        assert_eq!(
            parse_autostart("focus-column left extra-garbage"),
            Err("trailing text after the action in `focus-column left extra-garbage`".into())
        );
        // `spawn` consumes the rest of the line as its command, so this is
        // one spawn of three words, not an action plus trailing text.
        assert_eq!(
            parse_autostart("spawn foot -e htop"),
            Ok(Action::Spawn(vec![
                "foot".into(),
                "-e".into(),
                "htop".into()
            ]))
        );
    }

    #[test]
    fn autostart_accepts_a_non_spawn_action() {
        // No spawn-only restriction: the full action grammar applies, and a
        // non-spawn action at startup is the user's choice.
        assert_eq!(
            parse_autostart("focus-workspace-index 2"),
            Ok(Action::FocusWorkspaceIndex(2))
        );
        assert_eq!(parse_autostart("quit"), Ok(Action::Quit));
    }

    #[test]
    fn an_autostart_wrong_type_falls_back_to_full_defaults() {
        // `commands` given the wrong type is a whole-file parse error, the
        // same as any other mistyped field -- fail-open at the file level
        // (defaults, never a refusal), while a bad *entry* only costs that
        // entry (see the fail-open pin above).
        let (_dir, path) = write_temp("[autostart]\ncommands = \"spawn waybar\"\n");
        let (loaded, _) = load_from(&path, true).expect("a mistyped field must never fail startup");
        assert_eq!(loaded.config, Config::default());
        assert!(loaded.autostart.is_empty());
    }

    #[test]
    fn deny_unknown_fields_rejects_an_autostart_typo() {
        let toml = "[autostart]\ncommand = [\"spawn waybar\"]\n";
        assert!(toml::from_str::<FileConfig>(toml).is_err());
    }

    #[test]
    fn a_hundred_entry_autostart_list_parses() {
        // A cold-path parse paid once at startup: no bound needed.
        let mut toml = String::from("[autostart]\ncommands = [\n");
        for i in 0..100 {
            toml.push_str(&format!("    \"spawn program-{i}\",\n"));
        }
        toml.push_str("]\n");
        let file: FileConfig = toml::from_str(&toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.autostart.len(), 100);
        assert_eq!(
            loaded.autostart[99],
            Action::Spawn(vec!["program-99".into()])
        );
    }

    #[test]
    fn default_path_prefers_xdg_config_home_over_home() {
        assert_eq!(
            default_path(Some("/xdg".into()), Some("/home/u".into())),
            Some(PathBuf::from("/xdg/scoot/config.toml"))
        );
    }

    #[test]
    fn default_path_falls_back_to_home() {
        assert_eq!(
            default_path(None, Some("/home/u".into())),
            Some(PathBuf::from("/home/u/.config/scoot/config.toml"))
        );
    }

    #[test]
    fn default_path_is_none_with_neither_var_set() {
        assert_eq!(default_path(None, None), None);
    }

    #[test]
    fn a_full_appearance_table_round_trips() {
        let toml = r##"
            [appearance]
            focus_ring_width = 5
            focus_ring_active_color = "#ff0000"
            focus_ring_inactive_color = "#00ff0080"
            background_color = "#101010"
            corner_radius = 12
            cursor_size = 32
            cursor_color = "#ff8000"
            cursor_theme = "Adwaita"
            prefer_no_csd = false
        "##;
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.appearance.focus_ring_width, 5);
        assert_eq!(loaded.appearance.corner_radius, 12);
        assert_eq!(loaded.appearance.cursor_size, 32);
        assert_eq!(
            loaded.appearance.cursor_theme.as_deref(),
            Some("Adwaita"),
            "cursor_theme did not round-trip"
        );
        assert_eq!(
            loaded.appearance.cursor_color,
            Color::new(1.0, 128.0 / 255.0, 0.0, 1.0)
        );
        assert_eq!(
            loaded.appearance.focus_ring_active_color,
            Color::new(1.0, 0.0, 0.0, 1.0)
        );
        assert_eq!(
            loaded.appearance.focus_ring_inactive_color,
            Color::new(0.0, 1.0, 0.0, 128.0 / 255.0)
        );
        assert_eq!(
            loaded.appearance.background_color,
            Color::new(16.0 / 255.0, 16.0 / 255.0, 16.0 / 255.0, 1.0)
        );
        assert!(!loaded.appearance.prefer_no_csd);
    }

    #[test]
    fn a_missing_appearance_table_uses_defaults() {
        let file: FileConfig = toml::from_str("").unwrap();
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.appearance, Appearance::default());
    }

    #[test]
    fn a_negative_corner_radius_is_clamped_to_zero_at_load() {
        let toml = "[appearance]\ncorner_radius = -12\n";
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.appearance.corner_radius, 0);
    }

    #[test]
    fn corner_profile_parses_both_names_and_defaults_to_circular() {
        let load = |toml: &str| {
            let file: FileConfig = toml::from_str(toml).expect("valid toml");
            LoadedConfig::from_file(file).appearance.corner_profile
        };
        assert_eq!(load("[appearance]\n"), CornerProfile::Circular);
        assert_eq!(
            load("[appearance]\ncorner_profile = \"continuous\"\n"),
            CornerProfile::Continuous
        );
        assert_eq!(
            load("[appearance]\ncorner_profile = \"circular\"\n"),
            CornerProfile::Circular
        );
    }

    /// A typo degrades this one key to its default and keeps the rest of
    /// `[appearance]`, like a malformed color.
    #[test]
    fn an_unknown_corner_profile_falls_back_without_losing_the_table() {
        let toml = "[appearance]\ncorner_radius = 9\ncorner_profile = \"Continuous\"\n";
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.appearance.corner_profile, CornerProfile::Circular);
        assert_eq!(loaded.appearance.corner_radius, 9);
    }

    /// A look may not set the profile: it is refused by name, whole layer
    /// with it, like the other keys outside the allowlist.
    #[test]
    fn a_look_layer_may_not_set_the_corner_profile() {
        let error = parse_layer("[appearance]\ncorner_profile = \"continuous\"\n")
            .expect_err("corner_profile is not look-settable");
        assert!(error.contains("appearance.corner_profile"), "{error}");
    }

    #[test]
    fn deny_unknown_fields_rejects_an_appearance_typo() {
        let toml = "[appearance]\nfocus_ring_wdith = 5\n";
        assert!(toml::from_str::<FileConfig>(toml).is_err());
    }

    #[test]
    fn a_malformed_color_falls_back_to_just_that_fields_default() {
        let toml = r##"
            [appearance]
            focus_ring_active_color = "not-a-color"
            focus_ring_inactive_color = "#00ff00"
        "##;
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(
            loaded.appearance.focus_ring_active_color,
            Appearance::default().focus_ring_active_color,
            "the bad field falls back to its own default"
        );
        assert_eq!(
            loaded.appearance.focus_ring_inactive_color,
            Color::new(0.0, 1.0, 0.0, 1.0),
            "a bad neighboring field must not affect a valid one"
        );
    }

    #[test]
    fn a_ring_width_wider_than_half_the_configured_gap_is_clamped() {
        let toml = r#"
            [layout]
            gap = 6

            [appearance]
            focus_ring_width = 20
        "#;
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(
            loaded.appearance.focus_ring_width, 3,
            "clamped to half of gap=6"
        );
    }

    /// The ring is measured against the gap the layout will actually use, not
    /// the raw number in the file: `scoot_core::Config::validated` caps the
    /// gap at `MAX_GAP`, so a ring sized against an out-of-range gap would
    /// otherwise end up wider than half of the real one.
    #[test]
    fn a_ring_is_clamped_against_the_capped_gap_not_the_configured_one() {
        let toml = format!(
            "[layout]\ngap = {}\n\n[appearance]\nfocus_ring_width = {}\n",
            i32::MAX,
            Config::MAX_GAP
        );
        let file: FileConfig = toml::from_str(&toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(
            loaded.appearance.focus_ring_width,
            Config::MAX_GAP / 2,
            "clamped to half of the capped gap"
        );
    }

    fn ring_widths(toml: &str) -> (i32, i32) {
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        let appearance = LoadedConfig::from_file(file).appearance;
        (appearance.ring_width(true), appearance.ring_width(false))
    }

    #[test]
    fn an_unset_inactive_ring_width_equals_the_active_one() {
        assert_eq!(ring_widths(""), (3, 3), "the defaults render as before");
        assert_eq!(
            ring_widths("[layout]\ngap = 20\n\n[appearance]\nfocus_ring_width = 6\n"),
            (6, 6)
        );
        let file: FileConfig =
            toml::from_str("[appearance]\nfocus_ring_width = 2\n").expect("valid toml");
        assert_eq!(
            LoadedConfig::from_file(file)
                .appearance
                .focus_ring_inactive_width,
            None,
            "unset stays unset, so it keeps following the active width"
        );
    }

    #[test]
    fn an_inactive_ring_width_is_independent_of_the_active_one() {
        assert_eq!(
            ring_widths(
                "[layout]\ngap = 20\n\n[appearance]\nfocus_ring_width = 4\nfocus_ring_inactive_width = 1\n"
            ),
            (4, 1)
        );
        assert_eq!(
            ring_widths(
                "[layout]\ngap = 20\n\n[appearance]\nfocus_ring_width = 2\nfocus_ring_inactive_width = 5\n"
            ),
            (2, 5)
        );
    }

    #[test]
    fn a_zero_inactive_ring_width_means_no_ring_on_unfocused_windows() {
        assert_eq!(
            ring_widths("[appearance]\nfocus_ring_width = 3\nfocus_ring_inactive_width = 0\n"),
            (3, 0)
        );
    }

    #[test]
    fn a_negative_inactive_ring_width_is_left_alone_like_the_active_one() {
        // Unclamped below, as `focus_ring_width` is: every ring site gates
        // on `> 0`, so it draws no ring.
        let (active, inactive) =
            ring_widths("[appearance]\nfocus_ring_width = 3\nfocus_ring_inactive_width = -2\n");
        assert_eq!(active, 3);
        assert_eq!(inactive, -2);
    }

    #[test]
    fn an_inactive_ring_width_wider_than_half_the_gap_is_clamped() {
        assert_eq!(
            ring_widths(
                "[layout]\ngap = 6\n\n[appearance]\nfocus_ring_width = 2\nfocus_ring_inactive_width = 20\n"
            ),
            (2, 3),
            "clamped to half of gap=6"
        );
        let toml = format!(
            "[layout]\ngap = {}\n\n[appearance]\nfocus_ring_inactive_width = {}\n",
            i32::MAX,
            i32::MAX
        );
        let (_, inactive) = ring_widths(&toml);
        assert_eq!(
            inactive,
            Config::MAX_GAP / 2,
            "clamped against the capped gap, so `rect.w + 2 * width` cannot overflow"
        );
    }

    #[test]
    fn an_unset_inactive_ring_width_is_clamped_with_the_active_one() {
        assert_eq!(
            ring_widths("[layout]\ngap = 6\n\n[appearance]\nfocus_ring_width = 20\n"),
            (3, 3)
        );
    }

    /// A config file sets just the cursor fields: they apply, and nothing
    /// else in `[appearance]` moves off its default.
    #[test]
    fn a_partial_appearance_table_can_set_only_the_cursor_fields() {
        let (_dir, path) = write_temp(
            r##"
            [appearance]
            cursor_size = 48
            cursor_color = "#0080ff"
            cursor_hide_after_ms = 3000
        "##,
        );
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(loaded.appearance.cursor_size, 48);
        assert_eq!(
            loaded.appearance.cursor_color,
            Color::new(0.0, 128.0 / 255.0, 1.0, 1.0)
        );
        assert_eq!(loaded.appearance.cursor_hide_after_ms, 3_000);
        assert_eq!(
            loaded.appearance.focus_ring_active_color,
            Appearance::default().focus_ring_active_color
        );
        assert_eq!(
            loaded.appearance.background_color,
            Appearance::default().background_color
        );
    }

    /// Unset means off: the default session never hides its pointer
    /// unasked.
    #[test]
    fn an_unset_cursor_hide_after_ms_is_zero() {
        let (_dir, path) = write_temp("[layout]\ngap = 8\n");
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(loaded.appearance.cursor_hide_after_ms, 0);
    }

    /// An explicit zero is the same off: it is the disabled value, not an
    /// "immediate" one (which would flicker the pointer on every motion).
    #[test]
    fn a_zero_cursor_hide_after_ms_is_off() {
        let (_dir, path) = write_temp("[appearance]\ncursor_hide_after_ms = 0\n");
        let (loaded, _) = load_from(&path, true).expect("valid config");
        assert_eq!(loaded.appearance.cursor_hide_after_ms, 0);
    }

    /// Past a day the delay clamps (with a warning): the deadline
    /// arithmetic must never see a value that can overflow `Instant`.
    #[test]
    fn an_absurd_cursor_hide_after_ms_is_clamped_to_a_day() {
        let (_dir, path) =
            write_temp("[appearance]\ncursor_hide_after_ms = 18446744073709551615\n");
        let (loaded, _) = load_from(&path, true).expect("a huge delay must not fail startup");
        assert_eq!(
            loaded.appearance.cursor_hide_after_ms,
            Appearance::MAX_CURSOR_HIDE_AFTER_MS
        );
    }

    /// The same graceful-degradation rule every other `[appearance]` color
    /// follows: one unparseable string costs that field its value, not the
    /// file.
    #[test]
    fn a_malformed_cursor_color_falls_back_to_just_that_field() {
        let (_dir, path) = write_temp(
            r##"
            [appearance]
            cursor_size = 24
            cursor_color = "ff8000"
        "##,
        );
        let (loaded, _) = load_from(&path, true).expect("a bad color must not fail startup");
        assert_eq!(
            loaded.appearance.cursor_color,
            Appearance::default().cursor_color,
            "the bad color falls back to its own default"
        );
        assert_eq!(
            loaded.appearance.cursor_size, 24,
            "a bad color must not cost a valid neighboring field"
        );
    }

    /// Both ends of the clamp, from a real file: a size a config file can
    /// spell but the bitmap path must never see (see
    /// `Appearance::MAX_CURSOR_SIZE` for why the upper bound is about an
    /// allocation, not taste).
    #[test]
    fn an_out_of_range_cursor_size_is_clamped_at_load_time() {
        for (configured, expected) in [
            (i32::MAX, Appearance::MAX_CURSOR_SIZE),
            (Appearance::MAX_CURSOR_SIZE + 1, Appearance::MAX_CURSOR_SIZE),
            (0, Appearance::MIN_CURSOR_SIZE),
            (-16, Appearance::MIN_CURSOR_SIZE),
            (i32::MIN, Appearance::MIN_CURSOR_SIZE),
        ] {
            let (_dir, path) = write_temp(&format!("[appearance]\ncursor_size = {configured}\n"));
            let (loaded, _) = load_from(&path, true).expect("a bad size must not fail startup");
            assert_eq!(
                loaded.appearance.cursor_size, expected,
                "cursor_size {configured} was not clamped"
            );
        }
    }

    /// A size outside `i32` entirely is a *parse* failure, not a clamp -- the
    /// field's type decides that, and the whole file falls back to defaults
    /// (same rule as any other type mismatch; see the module doc). 3e9 is a
    /// legal TOML integer (they are 64-bit) but not a legal `i32`, so this is
    /// serde's range check, not the TOML parser's.
    #[test]
    fn a_cursor_size_too_large_for_i32_is_a_whole_file_fallback() {
        let (_dir, path) =
            write_temp("[layout]\ngap = 20\n\n[appearance]\ncursor_size = 3000000000\n");
        let (loaded, _) = load_from(&path, true).expect("a parse failure must never fail startup");
        assert_eq!(loaded.appearance, Appearance::default());
        assert_eq!(
            loaded.config.gap,
            Config::default().gap,
            "the whole file is discarded, including a valid [layout]"
        );
    }

    /// The cursor clamp and the ring clamp are independent: `cursor_size` has
    /// nothing to do with the gap, and must survive a gap small enough to
    /// clamp the ring to nothing.
    #[test]
    fn a_tiny_gap_clamps_the_ring_but_not_the_cursor() {
        let toml = r#"
            [layout]
            gap = 0

            [appearance]
            focus_ring_width = 9
            cursor_size = 64
        "#;
        let file: FileConfig = toml::from_str(toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.appearance.focus_ring_width, 0);
        assert_eq!(loaded.appearance.cursor_size, 64);
    }

    /// The actual overflow-risking input, not just the visual-consistency
    /// case above: with an unclamped gap, `focus_ring_width = i32::MAX` at
    /// `gap = i32::MAX` would clamp to `gap.max(0) / 2 = 1073741823`, and
    /// `decorations::ring_rects`'s `rect.w + 2 * width` overflows for any
    /// `rect.w >= 2` -- a debug panic or a release wraparound on every
    /// render, from a config file alone. Clamping the gap first closes this,
    /// not just the proportion between the ring and the gap.
    #[test]
    fn an_out_of_range_ring_width_is_also_clamped_against_the_capped_gap() {
        let toml = format!(
            "[layout]\ngap = {}\n\n[appearance]\nfocus_ring_width = {}\n",
            i32::MAX,
            i32::MAX
        );
        let file: FileConfig = toml::from_str(&toml).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(
            loaded.appearance.focus_ring_width,
            Config::MAX_GAP / 2,
            "clamped to half of the capped gap, not half of i32::MAX"
        );
    }

    #[test]
    fn a_fractional_output_scale_round_trips() {
        let file: FileConfig = toml::from_str("[output]\nscale = 1.5\n").expect("valid toml");
        assert_eq!(file.output, Some(OutputConfig { scale: Some(1.5) }));
        assert_eq!(LoadedConfig::from_file(file).scale, 1.5);
    }

    /// An in-range scale that is not a multiple of 1/120 resolves to the
    /// nearest one through the real config path (`into_scale`), not just
    /// through `clamp_scale` directly -- and applies silently: the
    /// out-of-range warning below fires on the range clamp, which is the
    /// identity here (see `clamp_scale_range_is_the_warning_predicate` in
    /// `output_scale/tests.rs` for the pinned distinction).
    #[test]
    fn an_in_range_output_scale_resolves_to_120ths() {
        let file: FileConfig = toml::from_str("[output]\nscale = 1.33\n").expect("valid toml");
        assert_eq!(LoadedConfig::from_file(file).scale, 160.0 / 120.0);
    }

    /// TOML integers and floats are distinct types; `scale = 2` is the way
    /// most people will write a whole-number scale, and serde's `f64` visitor
    /// accepts an integer for exactly this reason. Pinned here so a future
    /// field type change can't silently make `scale = 2` a parse failure.
    #[test]
    fn an_integer_output_scale_is_accepted_as_a_float() {
        let file: FileConfig = toml::from_str("[output]\nscale = 2\n").expect("valid toml");
        assert_eq!(LoadedConfig::from_file(file).scale, 2.0);
    }

    #[test]
    fn a_missing_output_table_means_scale_one() {
        let file: FileConfig = toml::from_str("").unwrap();
        assert_eq!(LoadedConfig::from_file(file).scale, 1.0);
    }

    #[test]
    fn deny_unknown_fields_rejects_an_output_typo() {
        let toml = "[output]\nscales = 2\n";
        assert!(toml::from_str::<FileConfig>(toml).is_err());
    }

    /// `[output]` and `[[outputs]]` side by side: the default, and one
    /// output's own scale and mode (see `output_config.rs`).
    #[test]
    fn outputs_entries_load_beside_the_default_scale() {
        let file: FileConfig = toml::from_str(
            "[output]\nscale = 1.5\n\n\
             [[outputs]]\nname = \"eDP-1\"\nscale = 2.0\n\n\
             [[outputs]]\nname = \"DP-1\"\nmode = \"1280x720\"\n",
        )
        .expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.scale, 1.5);
        assert_eq!(loaded.outputs.scale_for("eDP-1", loaded.scale), 2.0);
        assert_eq!(loaded.outputs.scale_for("DP-1", loaded.scale), 1.5);
        assert_eq!(loaded.outputs.mode_for("DP-1"), Some((1280, 720)));
        assert_eq!(loaded.outputs.scale_for("HDMI-A-1", loaded.scale), 1.5);
    }

    /// No `[[outputs]]` at all is no entries -- the session every output
    /// runs at the default in.
    #[test]
    fn a_missing_outputs_array_means_no_entries() {
        let file: FileConfig = toml::from_str("[output]\nscale = 2\n").expect("valid toml");
        assert!(LoadedConfig::from_file(file).outputs.is_empty());
    }

    /// An unknown key inside an entry is an unknown field like any other:
    /// the whole file fails to parse (startup then runs on defaults, and a
    /// reload refuses with an error) -- so a misspelt `scale` can never
    /// quietly leave a screen at the wrong size.
    #[test]
    fn deny_unknown_fields_rejects_an_outputs_entry_typo() {
        let toml = "[[outputs]]\nname = \"eDP-1\"\nscael = 2\n";
        assert!(toml::from_str::<FileConfig>(toml).is_err());
    }

    /// The same graceful-degradation rule every other config field follows:
    /// an out-of-range scale is clamped with a warning, never a startup
    /// failure -- on `--tty` a refused config would be a hard lockout.
    #[test]
    fn an_out_of_range_output_scale_is_clamped() {
        // Spelled as TOML *float* literals: `1e300` rather than an
        // integer-looking string, which TOML would reject as integer overflow
        // before the field type ever saw it.
        for (configured, expected) in [
            ("0.1", MIN_SCALE),
            ("-1.0", MIN_SCALE),
            ("9.0", MAX_SCALE),
            ("1e300", MAX_SCALE),
        ] {
            let text = format!("[output]\nscale = {configured}\n");
            let file: FileConfig = toml::from_str(&text).expect("valid toml");
            assert_eq!(
                LoadedConfig::from_file(file).scale,
                expected,
                "scale {configured} was not clamped"
            );
        }
    }

    /// TOML can spell `nan` and `inf`; neither is a usable output scale, so
    /// both resolve to 1.0 rather than poisoning `physical / scale`.
    #[test]
    fn a_non_finite_output_scale_falls_back_to_one() {
        for spelling in ["nan", "inf", "-inf"] {
            let text = format!("[output]\nscale = {spelling}\n");
            let file: FileConfig = toml::from_str(&text).expect("valid toml");
            assert_eq!(
                LoadedConfig::from_file(file).scale,
                1.0,
                "scale = {spelling} did not fall back to 1.0"
            );
        }
    }

    /// Every way TOML can nest, each built to exactly `depth` levels, always
    /// as (or under) one top-level key `a` so `deny_unknown_fields` gives the
    /// same "unknown field" rejection for all five whenever the *parse* got
    /// that far. The first two are bounded by `toml`'s `RecursionGuard`, the
    /// last three by its separate key-path limit -- see `parse_or_defaults`'
    /// doc.
    const NESTING_FORMS: [&str; 5] = [
        "inline table",
        "array",
        "dotted key",
        "table header",
        "array-of-tables header",
    ];

    fn nested_toml(form: &str, depth: usize) -> String {
        let segments = "a.".repeat(depth.saturating_sub(1));
        match form {
            "inline table" => format!("a = {}1{}", "{a=".repeat(depth), "}".repeat(depth)),
            "array" => format!("a = {}{}", "[".repeat(depth), "]".repeat(depth)),
            "dotted key" => format!("{segments}a = 1"),
            "table header" => format!("[{segments}a]\n"),
            "array-of-tables header" => format!("[[{segments}a]]\n"),
            other => unreachable!("unknown nesting form `{other}`"),
        }
    }

    /// Pins where `toml` 1.1.6 stops recursing, through this module's real
    /// parse path. Depth 80 parses (and is then rejected by
    /// `deny_unknown_fields`, which is how we know the parser got all the way
    /// through); 81 is refused by the crate itself.
    ///
    /// This is the regression test that matters if the `toml` dependency
    /// moves: `toml = "1"` accepts any 1.x, and the limits are only active
    /// while the crate's `unbounded` feature is off, which feature unification
    /// from some future dependency could silently flip. Either change fails
    /// this test by assertion -- long before it can fail as an unbounded
    /// recursion on a user's config file.
    #[test]
    fn tomls_own_depth_limits_stop_at_80_levels_of_every_nesting_form() {
        for form in NESTING_FORMS {
            let at_limit = toml::from_str::<FileConfig>(&nested_toml(form, 80))
                .expect_err("the top-level key is not a known field");
            assert!(
                at_limit.message().contains("unknown field"),
                "80 levels of {form} must still parse, leaving only the \
                 unknown-field rejection; got: {}",
                at_limit.message()
            );

            let past_limit = toml::from_str::<FileConfig>(&nested_toml(form, 81))
                .expect_err("81 levels is past toml's limit");
            assert!(
                past_limit.message().contains("recurs"),
                "81 levels of {form} must be refused by toml's own depth \
                 limit; got: {}",
                past_limit.message()
            );
        }
    }

    /// The module's promise under the input the backlog entry worried about:
    /// 100,000 levels of nesting is a logged parse error and full defaults,
    /// not a stack overflow. `toml` stops at level 81, so the remaining
    /// ~400 KB of the file is skipped iteratively and never becomes stack
    /// frames.
    #[test]
    fn an_absurdly_deep_config_file_falls_back_to_defaults_not_a_crash() {
        for form in NESTING_FORMS {
            let (_dir, path) = write_temp(&nested_toml(form, 100_000));
            let (loaded, _) =
                load_from(&path, true).expect("deep nesting must never fail startup either");
            assert_eq!(loaded.config, Config::default(), "{form}");
        }
    }

    /// The deepest *tree* `toml`'s two limits allow between them: its 80-level
    /// nesting guard and its 80-segment key-path limit multiply rather than
    /// add, because a dotted key can sit at every level of nesting. Each of the
    /// three parts below is at its own cap, so nothing a config file can
    /// express goes deeper:
    ///
    /// - an 80-segment *array-of-tables* header, worth 81 levels -- its last
    ///   segment is an array holding a table, one level more than the plain
    ///   `[a.a...]` header spends there;
    /// - 80 nested inline tables (all the `RecursionGuard` allows), each keyed
    ///   by a fresh 80-segment dotted key, worth 80 levels apiece;
    /// - an 80-segment dotted key for the leaf, worth 79 more.
    ///
    /// 13,448 bytes, 6,561 nested tables/arrays counting the document root,
    /// with the scalar at the bottom as the 6,562nd node on that path.
    ///
    /// Dropping that tree is recursive, which is what actually costs stack
    /// here -- parsing it needs 476 KiB in a debug build and less than a thread
    /// stack's ~134 KiB floor in a release one. Measured 2026-09-13 on aarch64
    /// (macOS and the Linux dev VM), `toml` 1.1.6: this test's body completes
    /// on a 6,684 KiB stack in a debug build, 1,140 KiB in a release one. So it
    /// runs on an 8 MiB thread, matching the main thread `compositor::run` --
    /// and therefore `load` -- actually gets, rather than the 2 MiB `cargo
    /// test` would otherwise hand it. If this ever overflows, that is a real
    /// finding about production, not test flakiness: the margin in a debug
    /// build is only ~1.5 MiB. Note the symptom to expect, since the overflow
    /// would happen on the spawned thread: it aborts the whole test binary, so
    /// every test reports nothing rather than this one failing an assertion.
    #[test]
    fn the_deepest_tree_tomls_limits_allow_falls_back_to_defaults_too() {
        let segments = "a.".repeat(79);
        let text = format!(
            "[[{segments}a]]\n{}{segments}a = 1{}\n",
            format!("{segments}a = {{").repeat(80),
            "}".repeat(80)
        );
        assert_eq!(
            text.len(),
            13_448,
            "the worst case this test means to build"
        );

        let config = std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let (_dir, path) = write_temp(&text);
                load_from(&path, true)
                    .expect("the deepest possible file must never fail startup")
                    .0
                    .config
            })
            .expect("spawn the 8 MiB parse thread")
            .join()
            .expect("parsing the deepest possible config must not panic or abort");
        assert_eq!(config, Config::default());
    }

    /// The other half of that: a real config is nowhere near any of it. The
    /// deepest shape scoot's own schema can produce is a table holding an
    /// array (3 levels), so the 80-level limits cost a legitimate config
    /// nothing, whichever TOML spelling it uses.
    #[test]
    fn a_realistic_config_nests_far_below_tomls_limits() {
        let inline = "layout = { gap = 7, column_widths = [0.3, 0.7] }\n";
        let dotted = "layout.gap = 7\nlayout.column_widths = [0.3, 0.7]\n";
        for text in [inline, dotted] {
            let (_dir, path) = write_temp(text);
            let (loaded, _) = load_from(&path, true).expect("valid toml");
            assert_eq!(loaded.config.gap, 7, "{text}");
            assert_eq!(loaded.config.column_widths, vec![0.3, 0.7], "{text}");
        }
    }

    /// An empty `cursor_theme` means "no override", not "a theme called
    /// nothing" -- see `into_appearance`. Without this, `Theme::load` would
    /// search for a theme that cannot exist instead of falling through to
    /// `$XCURSOR_THEME`.
    #[test]
    fn an_empty_cursor_theme_is_treated_as_unset() {
        let file: FileConfig = toml::from_str(
            r#"
            [appearance]
            cursor_theme = ""
        "#,
        )
        .expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.appearance.cursor_theme, None);
    }

    #[test]
    fn a_renderer_backend_key_round_trips_for_all_names() {
        for (name, expected) in [
            ("cpu", RendererRequest::Cpu),
            ("gpu", RendererRequest::Gpu),
            ("auto", RendererRequest::Auto),
        ] {
            let toml = format!("[renderer]\nbackend = \"{name}\"\n");
            let file: FileConfig = toml::from_str(&toml).expect("valid toml");
            assert_eq!(
                file.renderer,
                Some(RendererConfig {
                    backend: Some(name.to_owned()),
                })
            );
            assert_eq!(LoadedConfig::from_file(file).renderer, Some(expected));
        }
    }

    #[test]
    fn a_missing_renderer_table_or_backend_key_leaves_the_choice_open() {
        // `None`, not `Some(Pixman)`: the file saying nothing is what lets
        // `--renderer` decide, and the default only applies when neither
        // does (see `render::resolve`).
        let file: FileConfig = toml::from_str("").unwrap();
        assert_eq!(file.renderer, None);
        assert_eq!(LoadedConfig::from_file(file).renderer, None);

        let file: FileConfig = toml::from_str("[renderer]\n").expect("valid toml");
        assert_eq!(file.renderer, Some(RendererConfig { backend: None }));
        assert_eq!(LoadedConfig::from_file(file).renderer, None);
    }

    /// An unknown renderer name is an ordinary malformed value: warn, use
    /// the default, start. Unlike `--renderer`, which refuses it -- see this
    /// module's doc for why the two halves of the same key differ, and note
    /// that the whole *file* survives, unlike a type mismatch.
    #[test]
    fn an_unknown_renderer_backend_falls_back_without_taking_the_file_down() {
        // Old spellings fall back the same way, with a warning naming the new
        // value; there are deliberately no aliases.
        for bad in ["vulkan", "GPU", "gpu2", "", "opengl", "pixman", "gles"] {
            let toml = format!("[layout]\ngap = 20\n\n[renderer]\nbackend = \"{bad}\"\n");
            let file: FileConfig = toml::from_str(&toml).expect("valid toml");
            let loaded = LoadedConfig::from_file(file);
            assert_eq!(loaded.renderer, None, "{bad}");
            assert_eq!(
                loaded.config.gap, 20,
                "{bad}: the rest of the file survives"
            );
        }
    }

    #[test]
    fn deny_unknown_fields_rejects_a_renderer_typo() {
        assert!(toml::from_str::<FileConfig>("[renderer]\nbackends = \"gles\"\n").is_err());
        assert!(toml::from_str::<FileConfig>("[render]\nbackend = \"gles\"\n").is_err());
    }

    #[test]
    fn a_renderer_backend_of_the_wrong_type_is_a_whole_file_fallback() {
        // Same rule as any other type mismatch (see the module doc): the
        // file is discarded, not the key. A *name* this build doesn't know
        // is the graceful case above; a value that isn't even a string is
        // not.
        let (_dir, path) = write_temp("[layout]\ngap = 20\n\n[renderer]\nbackend = true\n");
        let (loaded, _) = load_from(&path, true).expect("a parse failure must never fail startup");
        assert_eq!(loaded.renderer, None);
        assert_eq!(
            loaded.config.gap,
            Config::default().gap,
            "the whole file is discarded, including a valid [layout]"
        );
    }

    #[test]
    fn an_xwayland_enabled_key_round_trips_and_defaults_off() {
        let file: FileConfig = toml::from_str("[xwayland]\nenabled = true\n").expect("valid toml");
        assert_eq!(
            file.xwayland,
            Some(XwaylandConfig {
                enabled: Some(true),
                fractional: None,
            })
        );
        assert!(LoadedConfig::from_file(file).xwayland);

        // Missing table, missing key, and explicit false all mean off --
        // the flag is what can still turn it on (see `compositor::run`).
        for toml in ["", "[xwayland]\n", "[xwayland]\nenabled = false\n"] {
            let file: FileConfig = toml::from_str(toml).expect("valid toml");
            assert!(
                !LoadedConfig::from_file(file).xwayland,
                "{toml:?} should leave xwayland off"
            );
        }
    }

    #[test]
    fn deny_unknown_fields_rejects_an_xwayland_typo() {
        assert!(toml::from_str::<FileConfig>("[xwayland]\nenable = true\n").is_err());
        assert!(toml::from_str::<FileConfig>("[xways]\nenabled = true\n").is_err());
    }

    #[test]
    fn an_xwayland_fractional_key_round_trips_and_defaults_sharp() {
        for (toml, want) in [
            (
                "[xwayland]\nfractional = \"sharp\"\n",
                XwaylandFractional::Sharp,
            ),
            (
                "[xwayland]\nfractional = \"light\"\n",
                XwaylandFractional::Light,
            ),
        ] {
            let file: FileConfig = toml::from_str(toml).expect("valid toml");
            let loaded = LoadedConfig::from_file(file);
            assert_eq!(loaded.xwayland_fractional, want, "{toml:?}");
            assert_eq!(loaded.invalid_xwayland_fractional, None, "{toml:?}");
        }

        // A missing table or key means sharp.
        for toml in ["", "[xwayland]\n", "[xwayland]\nenabled = true\n"] {
            let file: FileConfig = toml::from_str(toml).expect("valid toml");
            let loaded = LoadedConfig::from_file(file);
            assert_eq!(
                loaded.xwayland_fractional,
                XwaylandFractional::Sharp,
                "{toml:?} should draw sharp"
            );
            assert_eq!(loaded.invalid_xwayland_fractional, None, "{toml:?}");
        }
    }

    #[test]
    fn an_xwayland_fractional_that_names_neither_choice_warns_and_draws_sharp() {
        // Fail-soft like `[floating] modifier`: the session starts sharp
        // rather than discarding the whole file over one key, and records
        // the value so a reload can refuse it by name.
        let file: FileConfig =
            toml::from_str("[xwayland]\nfractional = \"crisp\"\n").expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.xwayland_fractional, XwaylandFractional::Sharp);
        assert_eq!(loaded.invalid_xwayland_fractional, Some("crisp".to_owned()));
    }

    #[test]
    fn the_emitted_default_config_draws_sharp() {
        // The emission is commented out, so uncomment the one line the same
        // way a user would and check it parses to the default.
        let emitted = default_config_toml();
        let line = emitted
            .lines()
            .find(|line| line.trim() == "# fractional = \"sharp\"")
            .expect("the emission names the fractional default");
        let uncommented = line.trim().strip_prefix("# ").expect("a comment");
        let file: FileConfig =
            toml::from_str(&format!("[xwayland]\n{uncommented}\n")).expect("valid toml");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.xwayland_fractional, XwaylandFractional::Sharp);
        assert_eq!(loaded.invalid_xwayland_fractional, None);
    }

    #[test]
    fn virtual_input_is_off_unless_the_file_says_on() {
        let file: FileConfig = toml::from_str("").expect("an empty file parses");
        let loaded = LoadedConfig::from_file(file);
        assert!(!loaded.virtual_input, "no table means no virtual globals");
        assert!(
            !loaded.virtual_input_binds,
            "no table means virtual keys never bind"
        );
        let file: FileConfig =
            toml::from_str("[virtual_input]\nenabled = true\n").expect("a switch parses");
        let loaded = LoadedConfig::from_file(file);
        assert!(loaded.virtual_input, "enabled means advertised");
        assert!(
            !loaded.virtual_input_binds,
            "binds stays off unless asked: enabling the globals must not enable binds"
        );
        let file: FileConfig = toml::from_str("[virtual_input]\nenabled = true\nbinds = true\n")
            .expect("both switches parse");
        let loaded = LoadedConfig::from_file(file);
        assert!(loaded.virtual_input, "enabled means advertised");
        assert!(loaded.virtual_input_binds, "binds means virtual keys bind");
        assert!(
            toml::from_str::<FileConfig>("[virtual_input]\nenabled = true\nextra = 1\n").is_err(),
            "a typo in the new table must not parse"
        );
    }

    #[test]
    fn the_emitted_default_config_leaves_virtual_input_off() {
        // Uncomment the line the way a user would and check it parses to the
        // default. `# enabled = false` appears twice in the emission (xwayland's
        // first), so find the one under this section's header.
        let emitted = default_config_toml();
        let lines: Vec<&str> = emitted.lines().collect();
        let section = lines
            .iter()
            .position(|line| line.trim() == "[virtual_input]")
            .expect("the emission has a [virtual_input] section");
        let line = lines[section..]
            .iter()
            .find(|line| line.trim() == "# enabled = false")
            .expect("the emission names the virtual-input default");
        let uncommented = line.trim().strip_prefix("# ").expect("a comment");
        let file: FileConfig =
            toml::from_str(&format!("[virtual_input]\n{uncommented}\n")).expect("valid toml");
        assert!(!LoadedConfig::from_file(file).virtual_input);
        let line = lines[section..]
            .iter()
            .find(|line| line.trim() == "# binds = false")
            .expect("the emission names the virtual-binds default");
        let uncommented = line.trim().strip_prefix("# ").expect("a comment");
        let file: FileConfig =
            toml::from_str(&format!("[virtual_input]\n{uncommented}\n")).expect("valid toml");
        assert!(!LoadedConfig::from_file(file).virtual_input_binds);
    }

    #[test]
    fn an_xwayland_enabled_of_the_wrong_type_is_a_whole_file_fallback() {
        // Same rule as any other type mismatch (see the module doc): the
        // file is discarded, not the key.
        let (_dir, path) = write_temp("[layout]\ngap = 20\n\n[xwayland]\nenabled = \"yes\"\n");
        let (loaded, _) = load_from(&path, true).expect("a parse failure must never fail startup");
        assert!(!loaded.xwayland);
        assert_eq!(
            loaded.config.gap,
            Config::default().gap,
            "the whole file is discarded, including a valid [layout]"
        );
    }

    #[test]
    fn a_tty_gpu_key_round_trips() {
        let file: FileConfig =
            toml::from_str("[tty]\ngpu = \"/dev/dri/card1\"\n").expect("valid toml");
        assert_eq!(
            file.tty,
            Some(TtyConfig {
                gpu: Some(PathBuf::from("/dev/dri/card1")),
            })
        );
        assert_eq!(
            LoadedConfig::from_file(file).gpu,
            Some(PathBuf::from("/dev/dri/card1"))
        );
    }

    #[test]
    fn a_missing_tty_table_or_gpu_key_means_no_explicit_device() {
        let file: FileConfig = toml::from_str("").unwrap();
        assert_eq!(file.tty, None);
        assert_eq!(LoadedConfig::from_file(file).gpu, None);

        let file: FileConfig = toml::from_str("[tty]\n").expect("valid toml");
        assert_eq!(file.tty, Some(TtyConfig { gpu: None }));
        assert_eq!(LoadedConfig::from_file(file).gpu, None);
    }

    #[test]
    fn deny_unknown_fields_rejects_a_tty_typo() {
        let toml = "[tty]\ngpus = \"/dev/dri/card1\"\n";
        assert!(toml::from_str::<FileConfig>(toml).is_err());
    }

    #[test]
    fn a_tty_gpu_of_the_wrong_type_is_a_whole_file_fallback() {
        // Same rule as any other type mismatch (see the module doc): the
        // file is discarded, not the key.
        let (_dir, path) = write_temp("[layout]\ngap = 20\n\n[tty]\ngpu = 5\n");
        let (loaded, _) = load_from(&path, true).expect("a parse failure must never fail startup");
        assert_eq!(loaded.gpu, None);
        assert_eq!(
            loaded.config.gap,
            Config::default().gap,
            "the whole file is discarded, including a valid [layout]"
        );
    }

    /// An empty `gpu = ""` parses to `Some("")`, not `None`: the loader
    /// must not silently swallow what the user wrote (that would be
    /// fail-open -- driving the automatic pick while the config names a
    /// device). Refusing it is `gpu::resolve`'s job at startup, where a
    /// hard error can name the key; see that function's doc.
    #[test]
    fn an_empty_tty_gpu_is_preserved_for_resolve_to_refuse() {
        let file: FileConfig = toml::from_str("[tty]\ngpu = \"\"\n").expect("valid toml");
        assert_eq!(
            LoadedConfig::from_file(file).gpu,
            Some(PathBuf::from("")),
            "an empty gpu must survive loading so resolve can refuse it loudly"
        );
    }

    /// The loop-closing pin from the ticket: the emitted file is generated
    /// from the live defaults, so parsing it back through the same
    /// [`FileConfig`] startup reads must yield those same defaults. A
    /// changed default changes the emission automatically; if the two ever
    /// disagree -- a hand-edited emission, a new field someone forgot to
    /// emit -- this fails.
    ///
    /// The user-facing harm this guards is an emitted file that does not
    /// parse back, or parses to different behavior: a starting config that
    /// silently is not the defaults. Load-bearing, and proven so by
    /// mutation (a wrong `gap` in the emission fails the first assertion).
    #[test]
    fn the_emitted_default_config_parses_back_to_the_live_defaults() {
        let emitted = default_config_toml();
        let file: FileConfig =
            toml::from_str(&emitted).expect("the emitted file must parse as a config");
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(
            loaded.config,
            Config::default(),
            "the [layout] emission drifted from Config::default()"
        );
        assert!(
            loaded.keybindings.same_bindings_as(&Keybindings::default()),
            "the [binds] emission drifted from Keybindings::default()"
        );
        assert_eq!(loaded.scale, 1.0, "the [output] emission drifted");
        assert_eq!(loaded.gpu, None, "the [tty] emission drifted");
        assert_eq!(loaded.renderer, None, "the [renderer] emission drifted");
        assert!(
            loaded.autostart.is_empty(),
            "the [autostart] emission drifted"
        );
        assert_eq!(
            loaded.floating,
            FloatingRules::default(),
            "the [floating] emission drifted"
        );
        assert_eq!(
            loaded.floating_modifier, DEFAULT_DRAG_MODIFIER,
            "the [floating] modifier emission drifted"
        );
        assert!(loaded.skipped_rules.is_empty());
        let defaults = Appearance::default();
        // Exact, not approximate: every appearance key is commented out, so
        // the file carries no color value at all and each field falls back
        // to its built-in -- including the three colors none of whose floats
        // is exactly representable in 8 bits. The nearest-hex approximation
        // only enters when a user uncomments a color line, which is disclosed
        // in the emission's own header comment.
        assert_eq!(
            loaded.appearance, defaults,
            "the [appearance] emission drifted from Appearance::default()"
        );
        // What must hold for those uncommented colors is the fixed point:
        // parsing an emitted hex and re-emitting it is byte-stable, so an
        // uncommented line never drifts a second time.
        for (name, built_in) in [
            ("focus_ring_active_color", defaults.focus_ring_active_color),
            (
                "focus_ring_inactive_color",
                defaults.focus_ring_inactive_color,
            ),
            ("background_color", defaults.background_color),
            ("cursor_color", defaults.cursor_color),
        ] {
            let parsed = Color::parse(&hex(built_in))
                .unwrap_or_else(|| panic!("the emission of {name} is not a parseable color"));
            assert_eq!(
                hex(parsed),
                hex(built_in),
                "{name} is not a fixed point: re-emitting the parsed color moves it"
            );
        }
    }

    /// The second cheap pin: every `[section]` the loader knows must appear
    /// in the output, so a newly added table cannot silently go un-emitted
    /// while the round-trip test above still passes on everything else.
    #[test]
    fn the_emitted_default_config_names_every_section_the_loader_knows() {
        let emitted = default_config_toml();
        for section in [
            "[layout]",
            "[appearance]",
            "[output]",
            "[renderer]",
            "[tty]",
            "[xwayland]",
            "[autostart]",
            "[floating]",
            "[binds]",
        ] {
            assert!(
                emitted.lines().any(|line| line.trim() == section),
                "the emission never names {section}"
            );
        }
    }

    /// The emitted `[[window_rule]]` example is commented out (an array of
    /// tables cannot be "present with its default" -- the default is none),
    /// so nothing else parses it. Uncommented, it must be two usable rules,
    /// or the file teaches a syntax the loader refuses.
    #[test]
    fn the_emitted_window_rule_example_is_two_usable_rules_uncommented() {
        let emitted = default_config_toml();
        let example: String = emitted
            .lines()
            .skip_while(|line| line.trim() != "# [[window_rule]]")
            .take_while(|line| line.trim() != "[binds]")
            .filter_map(|line| line.trim().strip_prefix("# "))
            .map(|line| format!("{line}\n"))
            .collect();
        let file: FileConfig = toml::from_str(&example)
            .unwrap_or_else(|error| panic!("the example does not parse ({error}):\n{example}"));
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.floating.rules.len(), 2, "{example}");
        assert!(
            loaded.skipped_rules.is_empty(),
            "{:?}",
            loaded.skipped_rules
        );
    }

    /// The emitted `[[outputs]]` example is commented out for the same
    /// reason; uncommented, it must be one usable entry with all three keys.
    #[test]
    fn the_emitted_outputs_example_is_one_usable_entry_uncommented() {
        let emitted = default_config_toml();
        let example: String = emitted
            .lines()
            .skip_while(|line| line.trim() != "# [[outputs]]")
            .take_while(|line| line.trim() != "[renderer]")
            .filter_map(|line| line.trim().strip_prefix("# "))
            .map(|line| format!("{line}\n"))
            .collect();
        let file: FileConfig = toml::from_str(&example)
            .unwrap_or_else(|error| panic!("the example does not parse ({error}):\n{example}"));
        let loaded = LoadedConfig::from_file(file);
        assert_eq!(loaded.outputs.iter().count(), 1, "{example}");
        assert_eq!(loaded.outputs.scale_for("eDP-1", 1.0), 2.0, "{example}");
        assert_eq!(
            loaded.outputs.mode_for("eDP-1"),
            Some((2560, 1600)),
            "{example}"
        );
        assert_eq!(
            loaded.outputs.position_for("eDP-1"),
            Some((-1920, 0)),
            "{example}"
        );
    }

    #[test]
    fn floating_and_window_rules_load_in_file_order() {
        let (_dir, path) = write_temp(
            "[floating]\nauto = false\n\n\
             [[window_rule]]\nmatch_app_id = \"foot\"\nfloat = true\nsize = [800, 600]\n\n\
             [[window_rule]]\nmatch_title = \"*Save*\"\nfloat = false\n",
        );
        let (loaded, _) = load(Some(&path)).expect("a loadable file");
        assert!(!loaded.floating.auto);
        assert_eq!(loaded.floating.rules.len(), 2);
        assert!(loaded.skipped_rules.is_empty());
    }

    #[test]
    fn a_bad_window_rule_is_skipped_and_the_rest_still_load() {
        let (_dir, path) = write_temp(
            "[[window_rule]]\nfloat = true\n\n\
             [[window_rule]]\nmatch_app_id = \"foot\"\nsize = [0, 10]\nfloat = true\n\n\
             [[window_rule]]\nmatch_app_id = \"mpv\"\nfloat = true\n\n\
             [layout]\ngap = 4\n",
        );
        let (loaded, _) = load(Some(&path)).expect("a loadable file");
        assert_eq!(loaded.floating.rules.len(), 1);
        assert_eq!(loaded.skipped_rules.len(), 2, "{:?}", loaded.skipped_rules);
        assert!(loaded.skipped_rules[0].starts_with("window_rule #1 ("));
        assert!(loaded.skipped_rules[1].starts_with("window_rule #2 ("));
        assert_eq!(loaded.config.gap, 4, "the rest of the file still loads");
    }

    #[test]
    fn an_unknown_window_rule_key_falls_back_to_full_defaults() {
        // `deny_unknown_fields` like every other table: a typo is a
        // whole-file fallback at startup (and a refused reload), never a rule
        // that silently matches everything.
        let (_dir, path) = write_temp(
            "[[window_rule]]\nmatch_appid = \"foot\"\nfloat = true\n\n[layout]\ngap = 4\n",
        );
        let (loaded, _) = load(Some(&path)).expect("startup never fails over a parse error");
        assert_eq!(loaded.config, Config::default());
        assert!(loaded.floating.rules.is_empty());
    }

    /// The third pin, at key granularity for `[appearance]`: the round-trip
    /// test above compares the parsed emission against the live defaults,
    /// which a *missing* key also satisfies (a missing key falls back to its
    /// default) -- so an omitted key would pass it silently. Every appearance
    /// key must be named in the emission, commented out with its default.
    #[test]
    fn the_emitted_default_config_names_every_appearance_key() {
        let emitted = default_config_toml();
        for key in [
            "focus_ring_width",
            "focus_ring_inactive_width",
            "focus_ring_active_color",
            "focus_ring_inactive_color",
            "focus_ring_app_tint",
            "focus_ring_glow",
            "window_shadow",
            "background_color",
            "corner_radius",
            "corner_profile",
            "cursor_size",
            "cursor_color",
            "cursor_theme",
            "cursor_hide_after_ms",
            "prefer_no_csd",
        ] {
            assert!(
                emitted.lines().any(|line| {
                    let trimmed = line.trim();
                    trimmed.starts_with('#') && trimmed[1..].trim_start().starts_with(key)
                }),
                "the emission never names [appearance] {key}"
            );
        }
    }

    /// Byte-identical across runs: no timestamps, and no `HashMap` iteration
    /// order anywhere in the emission path (`[binds]` iterates the default
    /// table's hardcoded `Vec` order -- see `Keybindings::iter`). Humans
    /// diff this output; run-to-run noise would be `apply_binds`' collision
    /// rule applied to the project's own file.
    #[test]
    fn the_emitted_default_config_is_byte_identical_across_runs() {
        assert_eq!(default_config_toml(), default_config_toml());
    }

    /// The ticket's format model: every key present *and* commented, with
    /// its default as the value -- so the file as-is is exactly the
    /// defaults -- and every default bind spelled back in a form the loader
    /// accepts, resolving to the same combo and the same action.
    #[test]
    fn every_emitted_key_is_commented_and_every_default_bind_loads_back() {
        let emitted = default_config_toml();
        for line in emitted.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('[') {
                continue;
            }
            assert!(
                trimmed.starts_with('#'),
                "a live (uncommented) key line, which would stop being the defaults: {line}"
            );
        }

        let mut binds = 0;
        for (mods, keysym, bound, _) in Keybindings::default().iter() {
            let spelling = match bound {
                Bound::Action(action) => action_string(action),
                Bound::Shell(action) => shell_action_string(*action),
                Bound::ChangeVt(_) => {
                    panic!("the defaults hold no session-managed binds to emit as comments")
                }
            };
            let combo = combo_string(mods, keysym);
            assert!(
                emitted
                    .lines()
                    .any(|line| line.trim() == format!("# \"{combo}\" = \"{spelling}\"")),
                "default bind {combo} = {spelling} is missing from the emission"
            );
            let (parsed_mods, parsed_trigger) =
                parse_combo(&combo).expect("an emitted combo must parse");
            assert_eq!(
                (parsed_mods, parsed_trigger),
                (mods, Trigger::Key(keysym)),
                "emitted combo {combo} does not resolve back"
            );
            let mut tokens = spelling.split_whitespace().map(str::to_owned);
            let parsed = scootctl::action(&mut tokens).expect("an emitted action must parse");
            assert!(
                tokens.next().is_none(),
                "emitted action `{spelling}` leaves trailing text"
            );
            let resolved = match Action::try_from(parsed) {
                Ok(action) => Bound::Action(action),
                Err(shell) => Bound::Shell(shell),
            };
            assert_eq!(
                resolved, *bound,
                "emitted action `{spelling}` does not resolve back"
            );
            binds += 1;
        }
        // Every default bind is emitted: a dropped one must fail loudly here,
        // not just shrink the file.
        assert_eq!(binds, 52, "a default bind was added or lost");
    }

    /// Commented scalar values are pinned to their live defaults, not just
    /// to being commented: the round-trip test above passes on an
    /// all-commented file regardless of comment text (every `Option` is
    /// `None`), so without this a future edit could hardcode a stale
    /// `# gap = 8` while `Config::default().gap` moves and stay green.
    /// Every expectation below is derived from the live defaults -- never
    /// from the emitter -- so a hardcoded emission fails here.
    #[test]
    fn every_emitted_commented_scalar_names_its_live_default() {
        let emitted = default_config_toml();
        let config = Config::default();
        let appearance = Appearance::default();
        let widths: Vec<String> = config
            .column_widths
            .iter()
            .map(|w| format!("{w:?}"))
            .collect();
        for expected in [
            format!("# gap = {}", config.gap),
            format!("# column_widths = [{}]", widths.join(", ")),
            format!("# default_column_width = {}", config.default_column_width),
            format!("# focus_ring_width = {}", appearance.focus_ring_width),
            format!(
                "# focus_ring_inactive_width = {}",
                appearance.ring_width(false)
            ),
            format!(
                "# focus_ring_active_color = \"{}\"",
                hex(appearance.focus_ring_active_color)
            ),
            format!(
                "# focus_ring_inactive_color = \"{}\"",
                hex(appearance.focus_ring_inactive_color)
            ),
            format!(
                "# background_color = \"{}\"",
                hex(appearance.background_color)
            ),
            format!("# cursor_size = {}", appearance.cursor_size),
            format!("# cursor_color = \"{}\"", hex(appearance.cursor_color)),
            format!("# prefer_no_csd = {}", appearance.prefer_no_csd),
            format!("# auto = {}", FloatingRules::default().auto),
            format!(
                "# backend = \"{}\"",
                crate::cli::RendererRequest::Auto.as_str()
            ),
        ] {
            assert!(
                emitted.lines().any(|line| line.trim() == expected),
                "the emission no longer carries its live default: {expected}"
            );
        }
    }

    /// The 8-bit spelling's other half: a translucent color emits
    /// `"#rrggbbaa"` and parses back to itself, so the alpha arm of `hex`
    /// is pinned even though no default exercises it.
    #[test]
    fn a_translucent_color_emits_eight_digits_and_parses_back() {
        let color = Color::new(1.0, 0.5, 0.0, 0.5);
        let spelled = hex(color);
        assert_eq!(
            spelled.len(),
            9,
            "expected `#` plus eight digits: {spelled}"
        );
        let parsed = Color::parse(&spelled).expect("the emitted alpha form must parse");
        assert_eq!(hex(parsed), spelled, "the alpha form is not a fixed point");
    }

    /// The default write location is the same resolution the loader reads:
    /// with neither env var set there is no path at all, which is what
    /// [`write_default_config`] refuses as `NoBaseDir` rather than writing
    /// to the current directory.
    #[test]
    fn no_base_dir_resolves_to_no_path() {
        assert_eq!(default_path(None, None), None);
    }

    /// The ticket's first acceptance: an existing file is refused loudly --
    /// a `NoBaseDir`-shaped refusal naming the path, never a truncate --
    /// and its bytes are untouched.
    #[test]
    fn write_refuses_an_existing_file_and_leaves_it_untouched() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("scoot/config.toml");
        fs::create_dir_all(path.parent().expect("a parent")).expect("parents");
        fs::write(&path, b"sentinel").expect("sentinel");
        let error = write_default_config_to(&path).expect_err("an existing file must be refused");
        assert!(
            matches!(error, WriteDefaultConfigError::Exists { .. }),
            "wrong refusal for an existing file: {error:?}"
        );
        assert!(
            error.to_string().contains(path.to_str().expect("utf-8")),
            "the refusal must name the path: {error}"
        );
        assert_eq!(
            fs::read(&path).expect("re-read"),
            b"sentinel",
            "a refused write touched the existing file"
        );
    }

    /// File-vs-stdout identity: the write path emits through the same
    /// [`default_config_toml`], so the anti-drift pins cover both by
    /// construction -- and this pins the construction.
    #[test]
    fn write_is_byte_identical_to_the_stdout_emission() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("scoot/config.toml");
        write_default_config_to(&path).expect("a fresh path writes");
        assert_eq!(
            fs::read_to_string(&path).expect("re-read"),
            default_config_toml()
        );
    }

    /// Missing parents are created, like any tool writing its own config.
    #[test]
    fn write_creates_missing_parents() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("a/b/c/config.toml");
        assert!(!path.parent().expect("a parent").exists());
        write_default_config_to(&path).expect("missing parents are created");
        assert_eq!(
            fs::read_to_string(&path).expect("re-read"),
            default_config_toml()
        );
    }

    /// The created file is private to the user (`0o600`, matching the
    /// socket's posture -- the config may one day hold sensitive values).
    /// Set at creation, where no umask can add bits back.
    #[test]
    fn write_is_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("scoot/config.toml");
        write_default_config_to(&path).expect("a fresh path writes");
        let mode = fs::metadata(&path).expect("stat").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the written config is not private: {mode:o}");
    }

    /// A symlink at the default location is refused *as the link* --
    /// `O_EXCL` applies before any traversal -- so neither a live target
    /// nor a dangling link is clobbered through this path.
    #[test]
    fn write_refuses_a_symlink_without_touching_its_target() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let target = dir.path().join("real.toml");
        fs::write(&target, b"sentinel").expect("target");
        let link = dir.path().join("config.toml");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        let error = write_default_config_to(&link).expect_err("a symlink must be refused");
        assert!(
            matches!(error, WriteDefaultConfigError::Exists { .. }),
            "wrong refusal for a symlink: {error:?}"
        );
        assert_eq!(
            fs::read(&target).expect("re-read"),
            b"sentinel",
            "a refused write followed the symlink onto its target"
        );
        assert!(
            fs::symlink_metadata(&link)
                .expect("lstat")
                .file_type()
                .is_symlink(),
            "a refused write replaced the symlink"
        );

        // Dangling links refuse the same way: the refusal is about the link
        // itself existing, not about what it points at.
        let dangling = dir.path().join("dangling.toml");
        std::os::unix::fs::symlink(dir.path().join("nope.toml"), &dangling)
            .expect("dangling symlink");
        assert!(
            matches!(
                write_default_config_to(&dangling).expect_err("dangling refused"),
                WriteDefaultConfigError::Exists { .. }
            ),
            "a dangling symlink took a different refusal path"
        );
    }

    /// Two concurrent invocations leave exactly one winner and one refusal,
    /// never a torn file: the race is on the create-new itself (parents
    /// pre-created so `mkdir` is not what serializes them).
    #[test]
    fn concurrent_double_invoke_leaves_one_winner_and_an_intact_file() {
        use std::sync::{Arc, Barrier};
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("scoot/config.toml");
        fs::create_dir_all(path.parent().expect("a parent")).expect("parents");
        let racers = 8;
        let barrier = Arc::new(Barrier::new(racers));
        let handles: Vec<_> = (0..racers)
            .map(|_| {
                let (barrier, path) = (Arc::clone(&barrier), path.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    write_default_config_to(&path).is_ok()
                })
            })
            .collect();
        let winners = handles
            .into_iter()
            .map(|handle| handle.join().expect("racer"))
            .filter(|won| *won)
            .count();
        assert_eq!(
            winners, 1,
            "concurrent invocations must leave exactly one winner, not {winners}"
        );
        assert_eq!(
            fs::read_to_string(&path).expect("re-read"),
            default_config_toml(),
            "the winner's file is torn"
        );
    }

    /// An unwritable parent is a loud refusal naming the path, not a panic
    /// and not a file elsewhere.
    ///
    /// Permission bits do not bind a process with `CAP_DAC_OVERRIDE` (root,
    /// as in a dev container), so there the premise cannot be built at all:
    /// the test probes for that and says so instead of failing on a
    /// directory that is not actually unwritable. The refusal path itself
    /// stays covered for root by
    /// [`a_parent_that_is_a_file_is_a_loud_refusal`], which no privilege
    /// gets past.
    #[test]
    fn an_unwritable_parent_is_a_loud_refusal() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("a temp dir");
        let locked = dir.path().join("locked");
        fs::create_dir(&locked).expect("locked dir");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).expect("lock");
        let probe = locked.join("probe");
        if fs::create_dir(&probe).is_ok() {
            eprintln!(
                "skipped: a 0555 directory is writable here (running with \
                 CAP_DAC_OVERRIDE, e.g. as root), so it cannot stand for an \
                 unwritable parent; a_parent_that_is_a_file_is_a_loud_refusal \
                 covers the refusal instead"
            );
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("unlock");
            return;
        }
        let path = locked.join("scoot/config.toml");
        let error = write_default_config_to(&path).expect_err("an unwritable dir must be refused");
        assert!(
            error.to_string().contains(locked.to_str().expect("utf-8")),
            "the refusal must name the path: {error}"
        );
        assert!(!path.exists(), "a refused write left a file behind");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("unlock");
    }

    /// A parent that cannot be created is refused the same way whatever the
    /// cause: here a regular file stands where a directory is needed
    /// (`ENOTDIR`), which fails for every user, root included -- so this is
    /// the refusal's coverage on a box where permission bits do not bind.
    #[test]
    fn a_parent_that_is_a_file_is_a_loud_refusal() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let blocker = dir.path().join("blocker");
        fs::write(&blocker, b"not a directory").expect("blocker file");
        let path = blocker.join("scoot/config.toml");
        let error = write_default_config_to(&path).expect_err("a file as a parent must be refused");
        assert!(
            matches!(error, WriteDefaultConfigError::Mkdir { .. }),
            "wrong error for an uncreatable parent: {error:?}"
        );
        assert!(
            error.to_string().contains(blocker.to_str().expect("utf-8")),
            "the refusal must name the path: {error}"
        );
        assert!(!path.exists(), "a refused write left a file behind");
        assert_eq!(
            fs::read(&blocker).expect("blocker still readable"),
            b"not a directory",
            "the refusal must not touch what was in the way"
        );
    }

    /// A mid-write I/O failure (disk full, quota, ...) removes the partial
    /// file: a torn config at the default location would read back as
    /// malformed on the next startup, which is worse than no file at all.
    /// Proven through [`finish_new_file_write`] over a read-only handle,
    /// where every write deterministically fails the way ENOSPC would.
    #[test]
    fn a_mid_write_failure_removes_the_partial_file() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("config.toml");
        fs::write(&path, b"partial").expect("partial");
        let read_only = fs::File::open(&path).expect("a read-only handle");
        let error = finish_new_file_write(read_only, &path, b"more bytes")
            .expect_err("a failed write must be an error");
        assert!(
            matches!(error, WriteDefaultConfigError::Write { .. }),
            "wrong error for a failed write: {error:?}"
        );
        assert!(!path.exists(), "a failed write left a partial file behind");
    }

    /// Emits-then-loads: the written file parses back through the loader to
    /// the live defaults, closing the ticket's loop end to end.
    #[test]
    fn a_written_file_loads_back_to_the_live_defaults() {
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("scoot/config.toml");
        write_default_config_to(&path).expect("a fresh path writes");
        let (loaded, _) = load(Some(&path)).expect("the written file must load");
        assert_eq!(
            loaded.config,
            Config::default(),
            "the written [layout] drifted from Config::default()"
        );
        assert!(
            loaded.keybindings.same_bindings_as(&Keybindings::default()),
            "the written [binds] drifted from Keybindings::default()"
        );
        assert_eq!(loaded.scale, 1.0, "the written [output] drifted");
        assert_eq!(loaded.gpu, None, "the written [tty] drifted");
        assert_eq!(loaded.renderer, None, "the written [renderer] drifted");
        assert!(
            loaded.autostart.is_empty(),
            "the written [autostart] drifted"
        );
        assert_eq!(
            loaded.appearance,
            Appearance::default(),
            "the written [appearance] drifted from Appearance::default()"
        );
    }

    /// The look layer merges under the user's file on raw keys, before
    /// derivation (design section 4.3). These tests pin the three merge
    /// rules, the strict layer parse, and the bad-user-value fallback; the
    /// reload reply and the `Look` event ride on top in `reload/tests.rs`.
    fn layer(text: &str) -> LayerFile {
        parse_layer(text).expect("a valid test layer parses")
    }

    fn user_file(text: &str) -> FileConfig {
        toml::from_str(text).expect("a valid test user file parses")
    }

    #[test]
    fn a_user_cursor_size_alone_keeps_the_look_theme_and_accent() {
        let layer = layer(
            r##"
            [appearance]
            focus_ring_width = 2
            focus_ring_inactive_width = 2
            focus_ring_active_color = "#FF9A49"
            focus_ring_inactive_color = "#5E4B5B"
            background_color = "#2B3648"
            corner_radius = 14
            cursor_size = 24
            cursor_color = "#FF9A49"
            cursor_theme = "Mocu"
            "##,
        );
        let (merged, shadowed) = merge_layer(user_file("[appearance]\ncursor_size = 32\n"), &layer);
        let appearance = merged.appearance.expect("the layer supplies appearance");
        assert_eq!(appearance.cursor_size, Some(32), "the user's size wins");
        assert_eq!(
            appearance.cursor_theme.as_deref(),
            Some("Mocu"),
            "the look's theme survives a lone user size"
        );
        assert_eq!(
            appearance.cursor_color.as_deref(),
            Some("#FF9A49"),
            "the look's accent survives a lone user size"
        );
        assert_eq!(
            appearance.focus_ring_width,
            Some(2),
            "an unset user key takes the look's"
        );
        assert_eq!(
            appearance.focus_ring_inactive_width,
            Some(2),
            "the look's inactive width stands when the user set neither key"
        );
        assert_eq!(
            shadowed,
            vec!["appearance.cursor_size"],
            "only the overridden key is shadowed"
        );
    }

    #[test]
    fn wallpaper_merges_as_one_unit_never_per_key() {
        let layer = layer("[wallpaper]\nimage = \"/looks/moonrise.png\"\nmode = \"fill\"\n");
        // A user color with a look image yields the user's section whole:
        // per-key merging would hand scootbg both and lose the wallpaper.
        let (merged, shadowed) =
            merge_layer(user_file("[wallpaper]\ncolor = \"#112233\"\n"), &layer);
        let wallpaper = merged.wallpaper.expect("a merged section");
        assert_eq!(
            wallpaper.top.color.as_deref(),
            Some("#112233"),
            "the user's color stands"
        );
        assert_eq!(
            wallpaper.top.image, None,
            "the look's image does not leak into the user's section"
        );
        assert_eq!(shadowed, vec!["wallpaper"]);

        let (merged, shadowed) = merge_layer(user_file("[layout]\ngap = 20\n"), &layer);
        let wallpaper = merged.wallpaper.expect("the look's section passes through");
        assert_eq!(wallpaper.top.image.as_deref(), Some("/looks/moonrise.png"));
        assert_eq!(wallpaper.top.mode.as_deref(), Some("fill"));
        assert!(shadowed.is_empty());
    }

    #[test]
    fn a_derived_inactive_width_follows_the_layer_that_supplied_its_base() {
        let layer = layer("[appearance]\nfocus_ring_width = 2\nfocus_ring_inactive_width = 1\n");
        // User active width alone: the look's inactive width is dropped so
        // the unset value follows the user's width -- and the drop is
        // reported shadowing the look's key, since the user's width is what
        // decides it.
        let (merged, shadowed) =
            merge_layer(user_file("[appearance]\nfocus_ring_width = 5\n"), &layer);
        let appearance = merged.appearance.expect("merged appearance");
        assert_eq!(appearance.focus_ring_width, Some(5));
        assert_eq!(
            appearance.focus_ring_inactive_width, None,
            "the look's inactive width is dropped, not paired with the user's base"
        );
        assert_eq!(
            shadowed,
            vec![
                "appearance.focus_ring_inactive_width",
                "appearance.focus_ring_width"
            ],
            "the user's width shadows, and the dropped inactive width reports too"
        );

        let (merged, shadowed) = merge_layer(
            user_file("[appearance]\nfocus_ring_inactive_width = 4\n"),
            &layer,
        );
        let appearance = merged.appearance.expect("merged appearance");
        assert_eq!(appearance.focus_ring_width, Some(2));
        assert_eq!(appearance.focus_ring_inactive_width, Some(4));
        assert_eq!(shadowed, vec!["appearance.focus_ring_inactive_width"]);
    }

    #[test]
    fn a_forbidden_key_refuses_the_whole_layer() {
        for fragment in [
            "[binds]\n\"super+h\" = \"close\"\n",
            "[layout]\ngap = 20\n",
            "[appearance]\nprefer_no_csd = true\n",
            "[appearance]\ncursor_hide_after_ms = 100\n",
            "[wallpaper]\ncommand = \"scootbg\"\n",
            "[wallpaper]\nfilter = \"lanczos\"\n",
        ] {
            assert!(
                parse_layer(fragment).is_err(),
                "a non-look key must refuse the layer: {fragment}"
            );
        }
    }

    #[test]
    fn a_bad_layer_value_refuses_the_whole_layer() {
        for fragment in [
            "[appearance]\nfocus_ring_width = 99\n",
            "[appearance]\nbackground_color = \"not-a-color\"\n",
            "[appearance]\nbackground_color = \"#11223344\"\n",
            "[appearance]\ncursor_theme = \"..\"\n",
            "[wallpaper]\nmode = \"spin\"\n",
            "[wallpaper]\nimage = \"relative.png\"\n",
            "[wallpaper.output.HDMI-1]\nimage = \"/x.png\"\n",
        ] {
            assert!(
                parse_layer(fragment).is_err(),
                "a bad look value must refuse the layer: {fragment}"
            );
        }
    }

    #[test]
    fn a_per_output_color_override_is_a_valid_layer_key() {
        let layer = layer("[wallpaper.output.HDMI-1]\ncolor = \"#112233\"\n");
        let (merged, _) = merge_layer(user_file("[layout]\ngap = 20\n"), &layer);
        let wallpaper = merged.wallpaper.expect("the look's section passes through");
        let output = wallpaper
            .outputs
            .as_ref()
            .expect("outputs")
            .get("HDMI-1")
            .expect("the named output");
        assert_eq!(output.table.color.as_deref(), Some("#112233"));
    }

    #[test]
    fn a_bad_user_color_falls_back_to_the_layer_not_the_default() {
        let layer = layer("[appearance]\nbackground_color = \"#2B3648\"\n");
        let layered = LoadedConfig::from_file_with_layer(
            user_file("[appearance]\nbackground_color = \"nope\"\n"),
            Path::new("/config.toml"),
            false,
            Some(&layer),
        );
        assert_eq!(
            hex(layered.loaded.appearance.background_color),
            "#2b3648",
            "the bad user value falls back to the layer's, not the default"
        );
        assert_eq!(layered.invalid, vec!["appearance.background_color"]);
        assert_eq!(layered.shadowed, vec!["appearance.background_color"]);
    }

    #[test]
    fn a_bad_user_color_without_a_layer_key_falls_back_to_the_default() {
        let layered = LoadedConfig::from_file_with_layer(
            user_file("[appearance]\nbackground_color = \"nope\"\n"),
            Path::new("/config.toml"),
            false,
            None,
        );
        assert_eq!(
            layered.loaded.appearance.background_color,
            Appearance::default().background_color
        );
        assert!(layered.invalid.is_empty());
        assert!(layered.shadowed.is_empty());
    }

    #[test]
    fn load_with_layer_applies_the_layer_over_an_unparsable_user_file() {
        // The layer must still apply over defaults when the user file does not
        // parse, with the bad file logged once by the single shared read.
        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("config.toml");
        fs::write(&path, "this is not valid toml [[[").expect("a bad user file");
        let startup = load_with_layer(
            Some(&path),
            Some("[appearance]\nbackground_color = \"#2B3648\"\n"),
        )
        .expect("startup never fails over a look");
        assert_eq!(startup.layer_warning, None);
        assert_eq!(
            hex(startup.loaded.appearance.background_color),
            "#2b3648",
            "the layer applies over defaults when the user file does not parse"
        );
    }

    #[test]
    fn load_with_layer_applies_the_layer_over_defaults_without_a_user_file() {
        // No user file at an explicit path is a hard error, so this pins the merge
        // the no-file path builds from: defaults under the layer.
        let layered = LoadedConfig::from_file_with_layer(
            FileConfig::default(),
            Path::new("/config.toml"),
            false,
            Some(&layer("[appearance]\nbackground_color = \"#2B3648\"\n")),
        );
        assert_eq!(
            hex(layered.loaded.appearance.background_color),
            "#2b3648",
            "the layer supplies what defaults leave unset"
        );
        assert!(layered.shadowed.is_empty());
        assert!(layered.invalid.is_empty());
    }

    #[test]
    fn load_with_layer_without_a_layer_is_plain_load() {
        let (_dir, path) = write_temp("[layout]\ngap = 20\n");
        let startup = load_with_layer(Some(&path), None).expect("no layer loads like plain load");
        assert_eq!(startup.loaded.config.gap, 20);
        assert!(startup.shadowed.is_empty());
        assert!(startup.layer_warning.is_none());
    }
}
