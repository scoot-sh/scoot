//! Re-reading the config file on a live session (`Request::Reload`).
//!
//! Startup reads every setting once and degrades gracefully (see
//! `config.rs`'s module doc); a reload must not do either of those. It
//! loads the file into a temp [`LoadedConfig`](super::config::LoadedConfig)
//! and validates it fully *before* touching live state -- a malformed file,
//! an unknown field, or a vanished path keeps the running config untouched
//! and answers an error, never defaults and never a half-applied session.
//!
//! # What applies, and what refuses
//!
//! - `[layout] gap`, `column_widths` and `default_column_width`: applied
//!   through `World::set_config` (which validates like `new` and clamps
//!   every live column preset into a shorter width list, the same clamp
//!   `Config::validated` already applies to `default_column_width` --
//!   clamping rather than a proportional remap, so only a column that would
//!   otherwise index past the end of the new list moves, and no window
//!   silently changes relative size), then `apply()` recomputes the
//!   arrangement and requests a render. New columns take the reloaded
//!   default from their next creation on; `cycle-column-width` steps, and
//!   `set-column-width N` range-checks, against the new list's length from
//!   the same reload on.
//! - `[appearance]` ring width and colors, background, `corner_radius`,
//!   `prefer_no_csd`, and the cursor fields (`cursor_size`, `cursor_color`,
//!   `cursor_theme`): applied -- every reader takes the ring/background
//!   values live from `State::appearance` (the render path,
//!   `XdgDecorationHandler`), and the cursor ones rebuild `Cursor` in place
//!   (`Cursor::rebuild`: new fallback bitmaps, the theme reloaded, the
//!   current shape re-resolved) with `State::appearance` written alongside
//!   so the next reload diffs against what this one did. A render is
//!   requested; the arrangement is untouched (cursor pixels are not
//!   placement), so no `apply()` runs.
//!   `XCURSOR_THEME`/`XCURSOR_SIZE` for future children follow from the same
//!   rebuild -- see `State::spawn`, which exports the live theme per child.
//! - `[output] scale` and each `[[outputs]]` entry's `scale`: every output's
//!   scale is re-decided (its entry's, else the default -- see
//!   `output_config.rs`), re-advertised on every output
//!   (bound `wl_output` clients hear the current mode, scale and `done`
//!   through the same `set_mode` startup uses, whether or not that output's
//!   own scale moved) and re-sent to every live surface (the
//!   fractional `preferred_scale` plus its integer companion, each told its
//!   own output's scale, walked over every window, layer, lock and cursor
//!   tree), then re-laid-out: every logical geometry is recomputed and filed
//!   with the core, the arrangement recomputed and the screen redrawn.
//!   Reported per field -- `output.scale` for the default and
//!   `outputs.<name>.scale` for an entry -- even when the output it names is
//!   not connected (the value is stored, and applies when it is). Under
//!   `--nested` any change refuses -- the host owns the scale there --
//!   rather than applying.
//! - `[[outputs]]` `mode`: applied live, per backend. Under `--headless`
//!   the output's render target is resized through the same
//!   `resize_output_of` a host resize uses; under `--tty` the stored mode
//!   requests are swapped for the fresh list and the device re-probed, so
//!   a changed mode is the hotplug path's `NewMode` on a driven head (see
//!   `output_config.rs`), with the power state re-applied behind it -- an
//!   output that is off comes back off. A mode no connector offers, or a
//!   resize the target refuses, keeps the running size, and the reply says
//!   so (`outputs.<name>.mode (could not switch to WxH; kept AxB)`) rather
//!   than reporting it applied. An entry for a monitor that is not
//!   connected is stored, reported applied, and applies when it is plugged
//!   in. Under `--nested` any change refuses -- the host owns the size
//!   there -- rather than applying.
//! - `[[outputs]]` `position`: applied live -- placed outputs move to
//!   their entries while unplaced ones repack behind them (see
//!   `headless.rs`'s layout), reported per field
//!   (`outputs.<name>.position`), even when the output it names is not
//!   connected (the value is stored, and applies when it is).
//! - `[binds]`: rebuilt from defaults plus the file (see
//!   [`keybindings_for`](super::config::keybindings_for)), with the `--tty`
//!   `Ctrl+Alt+F1..F12` recovery bindings layered on last when this session
//!   drives `--tty` -- so a reload can neither strip the recovery path nor
//!   gain it on a backend that never had it. Swapped in whole; a key held
//!   across the swap cannot wedge or drop, because press/release routing
//!   never consults the table mid-hold: the press records its keycode in
//!   `suppressed_keys` (or doesn't), and the release is routed by that set,
//!   not by what the table says now (see `input::key`).
//! - `[switcher]` `scope` and `command`: applied live, from the next cycle
//!   (a cycle already open keeps the windows it opened with, and a UI
//!   already running keeps running). A `scope` that names no scope is
//!   refused by name and the session keeps its own, like `[floating]
//!   modifier`. See `switcher.rs`.
//! - `[lock]` `command` and `idle_timeout`: applied live. The next lock
//!   runs the new command (a locker already running keeps running); a new
//!   timeout restarts the quiet period at that value. See `lock_command.rs`.
//! - `[global_shortcuts]`: the user-assigned chords are swapped in and
//!   re-resolved against the live registrations (see `global_shortcuts.rs`).
//!   Registrations survive a reload -- only the file's chords move -- and a
//!   key held across the swap cannot wedge or drop, for the same routing
//!   reason as `[binds]` (the press-time identity lives in
//!   `global_suppressed`). A changed table emits `ShortcutsChanged`.
//! - `[tty] gpu`, `[renderer] backend`, `[xwayland] enabled`,
//!   `[virtual_input] enabled` and `[virtual_input] binds`: refused when
//!   they differ from what the session runs, naming restart as the remedy.
//!   Each names something fixed before the first frame (the device already
//!   driven, the renderer with client textures in it, the X server started
//!   once or never, the globals advertised once or never, the trust
//!   boundary a connected remote already holds) that no live swap can reach
//!   proportionate to its risk -- rebuilding any of them mid-session is a
//!   restart keeping clients, every step fallible mid-flight -- so the
//!   refusal stands and says so. (`binds` is read on every virtual key, so
//!   it *could* flip live like `[binds]`; it refuses with the section
//!   instead, so the whole `[virtual_input]` contract is one restart-only
//!   gate and a mid-hold flip can never strand virtual suppressed state --
//!   see `virtual_input.rs`.)
//! - `[gestures] client_gestures`: refused when it differs from whether
//!   `zwp_pointer_gestures_v1` is advertised, naming restart. Withdrawing
//!   the global would strand objects clients already hold, and advertising
//!   it mid-session changes how running toolkits treat the touchpad. The
//!   rest of `[gestures]` applies live.
//! - `[xwayland] fractional`: applied -- the stored choice is swapped and
//!   the X scale re-chosen through the one chooser
//!   (`State::refit_xwayland`), exactly like a scale change: the client
//!   scale, the XSETTINGS toolkits read and every open X window's
//!   configure follow when the choice moves the X scale, and nothing is
//!   sent when it does not (scale 1 and integer scales draw the same
//!   either way). A value that names neither `sharp` nor `light` is refused
//!   by name and the session keeps its own, like `[floating] modifier`.
//!   Applies under lock too: only scale numbers move, never client pixels
//!   (see "While locked" below).
//! - `[autostart] commands`: the spawn delta applies -- entries the session
//!   has not seen run once each, in file order, through the same `act` path
//!   startup drains. New `Spawn` entries only: a reloaded non-spawn action
//!   (`quit` included) is refused by name and never acted on. Seen means "in
//!   the `startup_autostart` snapshot", by value per occurrence: an edited
//!   entry is new, a removed-then-re-added entry runs again, and duplicates
//!   count per occurrence. A spawn the OS refuses (a missing program) is
//!   refused by name and stays pending -- retried on the next reload, never
//!   silently dropped -- so `applied` means the entry started, not merely
//!   that it was attempted. The snapshot advances past decided entries only
//!   (accepted spawns, refused non-spawns), which is why a second identical
//!   reload is silent.
//!
//! - `[floating] modifier`: applied -- the next Mod+press reads it (a drag
//!   under way when the reload lands carries on). A value that is not a
//!   modifier is refused by name, and the session keeps its own.
//! - `[floating] auto` and `[[window_rule]]`: applied -- swapped in whole
//!   and read at every window's first commit from then on. Windows already
//!   mapped are not re-decided (rules apply at map time; see
//!   `floating.rs`), so nothing re-arranges. A rule that parses but cannot
//!   be used (no matcher, a bad size, ...) is refused by its position in the
//!   file, e.g. `window_rule #3 (sets neither float nor size): skipped as
//!   unusable`, and the rest apply.
//!
//! - `[wallpaper]`: handed to `scootbg apply-config` again on every reload
//!   while the section exists, and `{}` on the reload that removes it (see
//!   `wallpaper.rs`). Reported applied as `wallpaper` when the section's
//!   values differ from what the session last handed over, and as
//!   `wallpaper.command` when `command` does (both, when both do) --
//!   "applied" meaning handed over, never waited on. A section with a
//!   problem (inside `[wallpaper]`, an unknown key no longer fails the
//!   whole reload) is refused by name on every reload that finds it, and
//!   the running one is kept and re-run. A `[wallpaper.times]` value
//!   that is not `HH:MM`, or times out of order, costs only the times:
//!   refused as `wallpaper.times` on every reload that finds it, while the
//!   section runs with the defaults in their place. Under a look, a user
//!   `[wallpaper]` left with no key of its own (only `times`, or keys
//!   misspelled or of the wrong type) keeps the look's section: each
//!   problem in it is refused by name, as `wallpaper.times` when it is
//!   about the times and `wallpaper` otherwise, while the look's wallpaper
//!   keeps showing.
//!
//! Every refusal names the field; nothing is silently ignored. Both lists
//! name only fields that *differed* -- a field the file and the session
//! agree on appears in neither, so two empty lists together mean "the
//! reload changed nothing it was asked to". Two exceptions are refused on
//! every reload that finds them: an unusable window rule, and a
//! `[wallpaper]` section with a problem (neither is ever in effect, so each
//! always differs from what the file says).
//!
//! # The look-scoped reload
//!
//! `Request::ReloadLook` (driven by `scoot look apply`, never by `SIGHUP`)
//! merges the freshly read look layer under a snapshot of the user file --
//! its raw bytes from the last successful plain load, kept in
//! [`State::user_snapshot`] -- and swaps only what the layer supplies
//! (appearance and wallpaper). The user's file is never re-read, so a swap
//! never applies pending edits, spawns no autostart entry and swaps no
//! binds; a half-written file cannot refuse it. A missing or broken layer
//! refuses it whole with everything untouched, and the reply carries the
//! scope that ran (`Response::Reloaded::scope`). The tag is distinct from
//! `Request::Reload`, so an older compositor answers it with an ordinary
//! unknown-request error, never a silent plain reload.
//!
//! # While locked
//!
//! A reload applies under session lock, deliberately. Nothing in the applied
//! set can disclose locked content: the ring, background and cursor pixels
//! are all derived from config values and installed theme files, never from
//! a client surface -- and the cursor rebuild replaces only those pixels
//! without touching `status` (which shape shows; the lock reset it to the
//! default at lock time), so a locked frame draws the same shape from new
//! pixels, never new content. Gap, column widths and binds are
//! input-side -- widths only re-derive column frames from config
//! proportions, never from what a client drew -- and the only binds that fire while locked are
//! `spawn`s flagged `allow_when_locked` (`input::key` forwards every other
//! bind to the lock client), which draw nothing and take no focus over the
//! lock surface. A scale change only
//! re-derives the same geometry the lock path already publishes (lock
//! surfaces are reconfigured to their output's new logical size, exactly as
//! a `--tty` hotplug resize does) and re-sends config-derived scale values
//! to surfaces that keep showing the blanked frame -- no client pixels move
//! across the lock boundary. A mode change resizes through that same
//! resize path (lock surfaces reconfigured to the new size, power state
//! re-applied behind it), and a position change only moves origins (lock
//! surfaces are sized, not placed) -- neither discloses anything either.
//! Refusing under lock
//! would strand an agent that edits the file mid-lock with an error for a
//! request that is safe to serve.
//!
//! `[wallpaper]` applies under lock too: scootbg draws on the background
//! layer, which a locked frame does not show, so the new wallpaper
//! discloses nothing and is simply there on unlock.
//!
//! Autostart is the deliberate exception: a reload under lock neither runs
//! new spawn entries -- a spawned program at lock time could disclose a
//! window onto, or interfere with, the locked session -- nor drops them.
//! The snapshot freezes, the reply refuses the field as skipped-while-locked,
//! and the first unlocked reload decides what is still pending: new spawns
//! run, non-spawns refuse by name. Deferred, not denied. (An empty delta --
//! a pure removal, or nothing new at all -- stays silent even under lock;
//! there is nothing actionable to skip.)

use scoot_core::{Action, OutputId};
use scoot_ipc::{ReloadScope, Response};

use scoot_rt::fade::Fade;

use super::State;
use super::chrome_fade::Chrome;
use super::config::{self, LoadedConfig};
use super::look_layer::{self, Fragment, FragmentAbsent, FragmentLoad};
use super::output_config::EntriesDiff;
use super::tty::Tty;
use super::wallpaper::Reloaded;

/// The look layer as a reload sees it: absent, broken (refuse whole), or
/// present with the fragment bytes to strictly validate.
#[derive(Debug)]
pub(crate) enum LookLayerState {
    Absent,
    Broken(String),
    Present(Fragment),
}

/// Resolves the look state dir from the live environment and loads the
/// active rendered look's fragment. A dangling link or an unreadable
/// fragment refuses the reload whole; a missing link is no layer.
pub(crate) fn look_layer_state() -> LookLayerState {
    let Some(dir) = look_layer::state_dir(
        None,
        std::env::var_os("SCOOT_LOOK_STATE"),
        std::env::var_os("XDG_STATE_HOME"),
        std::env::var_os("HOME"),
    ) else {
        return LookLayerState::Absent;
    };
    let look_layer::LoadOutcome { load, warn } = look_layer::load(&dir);
    match load {
        FragmentLoad::Absent(FragmentAbsent::Missing) => LookLayerState::Absent,
        FragmentLoad::Absent(FragmentAbsent::Broken) => LookLayerState::Broken(
            warn.unwrap_or_else(|| "the look layer cannot be read".to_owned()),
        ),
        FragmentLoad::Present(fragment) => LookLayerState::Present(fragment),
    }
}

#[cfg(test)]
mod tests;

/// A look's change timing as the reload reply carries it.
fn look_fade(fade: Fade) -> scoot_ipc::LookFade {
    scoot_ipc::LookFade {
        duration_ms: fade.duration_ms(),
        easing: fade.easing.name().to_owned(),
    }
}

/// Dotted names for the reply lists. One constant per field rather than
/// `stringify!`-style derives, so renaming a config key without updating its
/// reload name fails loudly at the use site, not silently on the wire.
mod field {
    pub const GAP: &str = "layout.gap";
    pub const COLUMN_WIDTHS: &str = "layout.column_widths";
    pub const DEFAULT_COLUMN_WIDTH: &str = "layout.default_column_width";
    pub const RING_WIDTH: &str = "appearance.focus_ring_width";
    pub const RING_INACTIVE_WIDTH: &str = "appearance.focus_ring_inactive_width";
    pub const RING_ACTIVE: &str = "appearance.focus_ring_active_color";
    pub const RING_INACTIVE: &str = "appearance.focus_ring_inactive_color";
    pub const RING_APP_TINT: &str = "appearance.focus_ring_app_tint";
    pub const RING_GLOW: &str = "appearance.focus_ring_glow";
    pub const WINDOW_SHADOW: &str = "appearance.window_shadow";
    pub const BACKGROUND: &str = "appearance.background_color";
    pub const CORNER_RADIUS: &str = "appearance.corner_radius";
    pub const CORNER_PROFILE: &str = "appearance.corner_profile";
    pub const CURSOR_SIZE: &str = "appearance.cursor_size";
    pub const CURSOR_COLOR: &str = "appearance.cursor_color";
    pub const CURSOR_THEME: &str = "appearance.cursor_theme";
    pub const CURSOR_HIDE: &str = "appearance.cursor_hide_after_ms";
    pub const PREFER_NO_CSD: &str = "appearance.prefer_no_csd";
    pub const SCALE: &str = "output.scale";
    /// `outputs.<name>.scale` / `outputs.<name>.mode` /
    /// `outputs.<name>.position`: per output, so the
    /// name is built from the entry (see `output_field`).
    pub const OUTPUTS: &str = "outputs";
    pub const GPU: &str = "tty.gpu";
    pub const BACKEND: &str = "renderer.backend";
    pub const XWAYLAND: &str = "xwayland.enabled";
    /// `[virtual_input] enabled`: whether the virtual-pointer and
    /// virtual-keyboard globals are advertised.
    pub const VIRTUAL_INPUT: &str = "virtual_input.enabled";
    /// `[virtual_input] binds`: whether virtual-keyboard keys run binds.
    pub const VIRTUAL_INPUT_BINDS: &str = "virtual_input.binds";
    /// `[xwayland] fractional`: what X draws at a fractional scale.
    pub const FRACTIONAL: &str = "xwayland.fractional";
    pub const AUTOSTART: &str = "autostart.commands";
    pub const FLOATING_AUTO: &str = "floating.auto";
    pub const FLOATING_MODIFIER: &str = "floating.modifier";
    pub const WINDOW_RULES: &str = "window_rule";
    pub const BINDS: &str = "binds";
    pub const ANIMATION_ENABLED: &str = "animation.enabled";
    pub const ANIMATION_DURATION: &str = "animation.duration_ms";
    pub const ANIMATION_EASING: &str = "animation.easing";
    pub const REDUCE_TRANSPARENCY: &str = "accessibility.reduce-transparency";
    pub const TOAST: &str = "toast";
    pub const SCROLL_STEP: &str = "scroll.step";
    pub const SWITCHER_SCOPE: &str = "switcher.scope";
    pub const SWITCHER_COMMAND: &str = "switcher.command";
    pub const LOCK_COMMAND: &str = "lock.command";
    pub const LOCK_IDLE_TIMEOUT: &str = "lock.idle_timeout";
    pub const GESTURES_SWIPE_FINGERS: &str = "gestures.swipe_fingers";
    pub const GESTURES_HORIZONTAL: &str = "gestures.horizontal";
    pub const GESTURES_VERTICAL: &str = "gestures.vertical";
    pub const GESTURES_NATURAL: &str = "gestures.natural";
    pub const GESTURES_SENSITIVITY: &str = "gestures.sensitivity";
    /// `[gestures] client_gestures`: whether `zwp_pointer_gestures_v1` is
    /// advertised.
    pub const GESTURES_CLIENT_GESTURES: &str = "gestures.client_gestures";
    pub const GLOBAL_SHORTCUTS: &str = "global_shortcuts";
    pub const WALLPAPER: &str = "wallpaper";
    pub const WALLPAPER_TIMES: &str = "wallpaper.times";
    pub const WALLPAPER_COMMAND: &str = "wallpaper.command";
}

impl State {
    /// Serves `Request::Reload`: re-reads [`State::config_path`] and
    /// re-applies what can be re-applied live. See the module doc for the
    /// field list, the failure semantics, and the while-locked decision.
    ///
    /// The active look layer (`<state>/look/scoot.toml`) merges under the
    /// user's file on raw keys before derivation (see `look_layer.rs` and
    /// `config::merge_layer`). A layer that fails the strict parse refuses
    /// the whole reload -- everything kept. A reload that sees the layer's
    /// identity change emits `EventKind::Look`. The snapshot
    /// ([`State::user_snapshot`]) refreshes from this load only after the
    /// apply below, so a refused reload leaves it holding the last applied
    /// file.
    pub fn reload(&mut self) -> Response {
        self.reload_with_state(look_layer_state())
    }

    /// Serves `Request::ReloadLook`: merges the freshly read layer under
    /// the snapshot -- the user file's raw bytes from the last
    /// successful plain load -- and swaps only what the look layer supplies
    /// (appearance and wallpaper). The user's file is never re-read, so
    /// pending edits wait for their own plain reload; no autostart entry
    /// spawns and no bind swaps. A missing or broken layer refuses the
    /// reload whole, leaving everything untouched; a half-written user file
    /// cannot refuse it, because it is never read. The snapshot never
    /// advances here; the layer identity commits after the apply, like a
    /// plain reload.
    pub fn reload_scoped(&mut self) -> Response {
        self.reload_scoped_with_state(look_layer_state())
    }

    /// Serves a reload against an explicit look layer state. The live edge
    /// ([`State::reload`], SIGHUP) resolves the state through
    /// [`look_layer_state`]; tests pass their layer (or its absence)
    /// directly, so no test depends on ambient `SCOOT_LOOK_STATE` /
    /// `XDG_STATE_HOME` and no layer test can leak into another test
    /// through process-global environment state.
    pub(crate) fn reload_with_state(&mut self, layer: LookLayerState) -> Response {
        let Some(path) = self.config_path.clone() else {
            // Logged as well as answered: over IPC the client sees the
            // error, but a SIGHUP trigger has no reply channel, so without
            // this nothing would observe the refusal anywhere.
            tracing::error!(
                "config reload refused: no resolvable config path; keeping the running config"
            );
            self.toast_reload_failed("no config file could be resolved");
            return Response::error(
                "refused: this session started with no resolvable config path \
                 (neither XDG_CONFIG_HOME nor HOME is set), so there is no \
                 file to reload; keeping the running config",
            );
        };
        let layer_text = match layer {
            LookLayerState::Absent => None,
            LookLayerState::Broken(reason) => {
                tracing::error!(%reason, "config reload failed");
                self.toast_reload_failed(&format!("the look layer is refused ({reason})"));
                return Response::error(format!(
                    "refused: the look layer is refused ({reason}); keeping the running config"
                ));
            }
            LookLayerState::Present(fragment) => Some(fragment),
        };
        let identity = layer_text
            .as_ref()
            .map(|fragment| fragment.identity.clone());
        let fresh = match config::reload_from_with_layer(
            &path,
            self.tty.is_some(),
            layer_text.as_ref().map(|fragment| fragment.text.as_str()),
        ) {
            Ok(fresh) => fresh,
            Err(error) => {
                tracing::error!(%error, "config reload failed");
                self.toast_reload_failed(&error.to_string());
                return Response::error(error.to_string());
            }
        };
        // The look's timing fades the chrome only when the look itself changed: a
        // plain reload of the same look (an edit to the user's file) lands at once.
        let fade = (identity != self.look_identity)
            .then_some(fresh.fade)
            .flatten();
        let report = self.apply_reload(&fresh.loaded, fade);
        // Both commits happen after the apply, never before: a reload that
        // fails to load returns above without touching either, so a broken
        // layer or file can never advance the snapshot or the identity past
        // what applied. Per-field refusals in the report do not hold them
        // back -- the layer was seen and its applicable fields applied, and
        // the next reload diffs against what this one did -- which is the
        // same commit-after-apply ordering scootbar's look reload uses.
        self.user_snapshot = fresh.user_text;
        // One toast per reload at most: a warning it found is more useful
        // than "the look changed" when both happened.
        let mentioned = !report.refused.is_empty() || !fresh.invalid.is_empty();
        self.toast_reload_report(&report.refused, &fresh.invalid);
        if identity != self.look_identity {
            self.look_identity = identity.clone();
            let (name, source_hash) = match &identity {
                Some(identity) => (identity.name.clone(), identity.source_hash.clone()),
                None => (None, String::new()),
            };
            if !mentioned {
                self.toast_look_changed(name.as_deref());
            }
            self.emit_look_changed(name, source_hash);
        }
        tracing::info!(
            applied = ?report.applied,
            refused = ?report.refused,
            "config reloaded"
        );
        Response::Reloaded {
            applied: report.applied,
            refused: report.refused,
            shadowed: fresh.shadowed,
            invalid: fresh.invalid,
            scope: None,
            fade: fade.map(look_fade),
        }
    }

    /// Runs a plain reload for a wallpaper-wait park: the same shared path
    /// as [`State::reload_with_state`], but returning the report instead of
    /// the reply, so the caller can park it until the wallpaper run exits.
    /// `Err` is the refusal message (answered at once, never parked).
    pub(crate) fn reload_for_wait(
        &mut self,
        layer: LookLayerState,
    ) -> Result<crate::compositor::ipc::reload_wait::WaitReport, String> {
        let Some(path) = self.config_path.clone() else {
            tracing::error!(
                "config reload refused: no resolvable config path; keeping the running config"
            );
            self.toast_reload_failed("no config file could be resolved");
            return Err(
                "refused: this session started with no resolvable config path \
                 (neither XDG_CONFIG_HOME nor HOME is set), so there is no \
                 file to reload; keeping the running config"
                    .to_owned(),
            );
        };
        let layer_text = match layer {
            LookLayerState::Absent => None,
            LookLayerState::Broken(reason) => {
                tracing::error!(%reason, "config reload failed");
                self.toast_reload_failed(&format!("the look layer is refused ({reason})"));
                return Err(format!(
                    "refused: the look layer is refused ({reason}); keeping the running config"
                ));
            }
            LookLayerState::Present(fragment) => Some(fragment),
        };
        let identity = layer_text
            .as_ref()
            .map(|fragment| fragment.identity.clone());
        let fresh = match config::reload_from_with_layer(
            &path,
            self.tty.is_some(),
            layer_text.as_ref().map(|fragment| fragment.text.as_str()),
        ) {
            Ok(fresh) => fresh,
            Err(error) => {
                tracing::error!(%error, "config reload failed");
                self.toast_reload_failed(&error.to_string());
                return Err(error.to_string());
            }
        };
        let fade = (identity != self.look_identity)
            .then_some(fresh.fade)
            .flatten();
        let report = self.apply_reload(&fresh.loaded, fade);
        self.user_snapshot = fresh.user_text;
        let mentioned = !report.refused.is_empty() || !fresh.invalid.is_empty();
        self.toast_reload_report(&report.refused, &fresh.invalid);
        if identity != self.look_identity {
            self.look_identity = identity.clone();
            let (name, source_hash) = match &identity {
                Some(identity) => (identity.name.clone(), identity.source_hash.clone()),
                None => (None, String::new()),
            };
            if !mentioned {
                self.toast_look_changed(name.as_deref());
            }
            self.emit_look_changed(name, source_hash);
        }
        tracing::info!(
            applied = ?report.applied,
            refused = ?report.refused,
            "config reloaded (wallpaper-wait park)"
        );
        Ok(crate::compositor::ipc::reload_wait::WaitReport {
            applied: report.applied,
            refused: report.refused,
            shadowed: fresh.shadowed,
            invalid: fresh.invalid,
        })
    }

    /// Serves a look-scoped reload against an explicit look layer state.
    /// The live edge ([`State::reload_scoped`]) resolves the state through
    /// [`look_layer_state`]; tests pass their layer directly, so no test
    /// depends on ambient `SCOOT_LOOK_STATE` / `XDG_STATE_HOME` and no layer
    /// test can leak into another test through process-global environment
    /// state.
    pub(crate) fn reload_scoped_with_state(&mut self, layer: LookLayerState) -> Response {
        let Some(path) = self.config_path.clone() else {
            tracing::error!(
                "config reload refused: no resolvable config path; keeping the running config"
            );
            self.toast_reload_failed("no config file could be resolved");
            return Response::error(
                "refused: this session started with no resolvable config path \
                 (neither XDG_CONFIG_HOME nor HOME is set), so there is no \
                 file to reload; keeping the running config",
            );
        };
        let fragment = match layer {
            LookLayerState::Absent => {
                let reason = "no look layer is configured, refusing the look-scoped reload";
                tracing::error!("config reload failed: {reason}");
                self.toast_reload_failed(reason);
                return Response::error(format!("refused: {reason}; keeping the running config"));
            }
            LookLayerState::Broken(reason) => {
                // The startup warning ends "continuing without it": true at
                // startup, false in a refusal, so the scoped path strips it
                // rather than re-wrapping it. The reason already names the
                // look layer, so no extra wrapper blaming the user's file.
                let cleaned = reason
                    .strip_suffix("; continuing without it")
                    .unwrap_or(&reason);
                tracing::error!(%reason, "config reload failed");
                self.toast_reload_failed(&format!("the look layer is refused ({cleaned})"));
                return Response::error(format!("refused: {cleaned}; keeping the running config"));
            }
            LookLayerState::Present(fragment) => fragment,
        };
        let identity = Some(fragment.identity.clone());
        let fresh = match config::reload_scoped_from_snapshot(
            self.user_snapshot.as_deref(),
            fragment.text.as_str(),
            &path,
            self.tty.is_some(),
        ) {
            Ok(fresh) => fresh,
            Err(error) => {
                tracing::error!(%error, "config reload failed");
                self.toast_reload_failed(&error.to_string());
                return Response::error(error.to_string());
            }
        };
        let report = self.apply_look_reload(&fresh.loaded, fresh.fade);
        // The identity commits after the apply, never before; the snapshot
        // never moves here -- it advances only on a successful plain load,
        // so a later scoped reload still merges under the file the session
        // runs, not under anything this swap saw.
        let mentioned = !report.refused.is_empty() || !fresh.invalid.is_empty();
        self.toast_reload_report(&report.refused, &fresh.invalid);
        if identity != self.look_identity {
            self.look_identity = identity.clone();
            let (name, source_hash) = match &identity {
                Some(identity) => (identity.name.clone(), identity.source_hash.clone()),
                None => (None, String::new()),
            };
            if !mentioned {
                self.toast_look_changed(name.as_deref());
            }
            self.emit_look_changed(name, source_hash);
        }
        tracing::info!(
            applied = ?report.applied,
            refused = ?report.refused,
            "config reloaded (look scope)"
        );
        Response::Reloaded {
            applied: report.applied,
            refused: report.refused,
            shadowed: fresh.shadowed,
            invalid: fresh.invalid,
            scope: Some(ReloadScope::Look),
            fade: fresh.fade.map(look_fade),
        }
    }

    /// Diffs a validated `fresh` load against the running session and swaps
    /// in what applies. Pure comparison first, mutation after -- and the
    /// only mutation of live layout/appearance/cursor/binds state on this
    /// path, so a failure above (which returns before this runs) cannot
    /// half-apply.
    ///
    /// One applier per field family, in dependency order (layout before
    /// appearance: the ring re-clamp reads the applied gap). Each compares
    /// against the live value -- or, where there is no live value to read
    /// (the device already driven), against the `startup_*` snapshot `run`
    /// wrote once and nothing ever advances -- and writes
    /// `State::appearance`/cursor/world/binds alongside every report entry,
    /// so a second reload diffs against what the first applied and
    /// re-reports nothing. (`startup_autostart` is the one snapshot that
    /// advances: every *unlocked* reload moves it past the entries the reload
    /// decided (accepted spawns, refused non-spawns) -- a failed spawn stays
    /// pending and retries, so decided entries never re-report; a *locked*
    /// reload freezes it, deferring the delta to the first unlocked reload.)
    fn apply_reload(&mut self, fresh: &LoadedConfig, fade: Option<Fade>) -> Report {
        let mut report = Report::default();
        self.apply_layout_reload(fresh, &mut report);
        self.apply_appearance_reload(fresh, fade, &mut report);
        self.apply_output_reload(fresh, &mut report);
        self.apply_xwayland_fractional_reload(fresh, &mut report);
        self.apply_device_reload(fresh, &mut report);
        self.apply_autostart_reload(fresh, &mut report);
        self.apply_floating_reload(fresh, &mut report);
        self.apply_binds_reload(fresh, &mut report);
        self.apply_animation_reload(fresh, &mut report);
        self.apply_accessibility_reload(fresh, &mut report);
        self.apply_toast_reload(fresh, &mut report);
        self.apply_scroll_reload(fresh, &mut report);
        self.apply_switcher_reload(fresh, &mut report);
        self.apply_lock_reload(fresh, &mut report);
        self.apply_gestures_reload(fresh, &mut report);
        self.apply_global_shortcuts_reload(fresh, &mut report);
        self.apply_wallpaper_reload(fresh, &mut report);

        self.finish_reload(&report);
        report
    }

    /// Diffs a look-scoped `fresh` load -- the fresh layer merged under the
    /// snapshot -- against the running session and swaps in only what the
    /// look layer supplies: appearance and wallpaper. Everything else
    /// (layout, output, autostart, floating, binds, device refusals) is
    /// untouched by construction: the snapshot did not move, so those
    /// derive identically on both sides, and the appliers that would act on
    /// them never run here. A pending autostart entry stays pending for the
    /// next plain reload; pending binds wait there too.
    fn apply_look_reload(&mut self, fresh: &LoadedConfig, fade: Option<Fade>) -> Report {
        let mut report = Report::default();
        self.apply_appearance_reload(fresh, fade, &mut report);
        self.apply_wallpaper_reload(fresh, &mut report);

        self.finish_reload(&report);
        report
    }

    /// Recomputes the arrangement and requests a render when placement
    /// moved, else redraws for a ring, background, corner or cursor change.
    /// Shared by the plain and the look-scoped paths: the scoped path can
    /// only ever report appearance names, so it takes the redraw branches,
    /// never the re-arrange one.
    fn finish_reload(&mut self, report: &Report) {
        // Recompute the arrangement and request a render when placement
        // moved. A binds-only reload skips it: no placement changed, so
        // there is nothing to configure and nothing dirty. Ring, background
        // and corner changes request a redraw without `apply()`: every
        // reader takes those values live from `State::appearance`, so
        // re-arranging (and reconfiguring every window) buys nothing but
        // client re-renders. A cursor-only reload redraws without
        // re-arranging for the same reason: cursor pixels are not placement.
        if report.applied.iter().any(|name| {
            name == field::GAP
                || name == field::COLUMN_WIDTHS
                || name == field::DEFAULT_COLUMN_WIDTH
        }) || report.relayout
        {
            self.apply();
        } else if report.applied.iter().any(|name| {
            name == field::RING_WIDTH
                || name == field::RING_INACTIVE_WIDTH
                || name == field::RING_ACTIVE
                || name == field::RING_INACTIVE
                || name == field::RING_APP_TINT
                || name == field::RING_GLOW
                || name == field::WINDOW_SHADOW
                || name == field::BACKGROUND
                || name == field::CORNER_RADIUS
                || name == field::CORNER_PROFILE
        }) {
            self.request_render();
            if report
                .applied
                .iter()
                .any(|name| name == field::CORNER_RADIUS || name == field::CORNER_PROFILE)
            {
                // The radius wraps, unwraps or re-cuts every window's
                // element while no client commits, so the damage tracker --
                // which keys a wrapper change on the inner commit alone --
                // reports nothing and the old margin and corner pixels stay
                // (see `Backend::reset_damage`). Forgetting its history
                // repaints the whole output on the next frame instead. A
                // reload is a cold path; the per-frame wrapper is untouched.
                for (id, output) in self.outputs.iter_with_ids() {
                    if let Some(backend) = self.backends.get_mut(&id) {
                        backend.reset_damage(output);
                    }
                }
                // The reset above cannot reach the scanout tier: `DrmCompositor`
                // owns its own `OutputDamageTracker`, never read from the
                // backend's, and an empty frame there keeps the old pixels on
                // screen (`render_and_queue`: nothing queued, previous frame
                // stays). So the same reload arms one composite-only frame on
                // every output's scanout presenter and drops its swapchain
                // slots (`reset_buffers` leaves no buffer age to trust, which
                // is what forces the full redraw -- the pinned fork's
                // `damage_output_internal` repaints everything at age 0). The
                // lookup is a no-op where there is no scanout presenter: a
                // headless/nested session, a dumb-tier `--tty` head, or a
                // build without `gpu-scanout`. Same pattern as
                // `force_scanout_composite` for stale captures, minus its
                // immediate render: `request_render` above already queued the
                // frame this arming will composite.
                let ids: Vec<OutputId> = self.outputs.iter_with_ids().map(|(id, _)| id).collect();
                for id in ids {
                    #[cfg(test)]
                    self.scanout_radius_arms_for_test.push(id);
                    #[cfg(feature = "gpu-scanout")]
                    if let Some(presenter) = self.tty.as_mut().and_then(|tty| tty.scanout_mut(id)) {
                        presenter.arm_force_composite();
                        presenter.invalidate_scanout();
                    }
                    #[cfg(all(not(test), not(feature = "gpu-scanout")))]
                    let _ = id;
                }
            }
        }
        // A rebuilt cursor is a cursor change like any other: a redraw where
        // frames draw it, and news for every capture that asked for the
        // pointer (`State::cursor_changed`) -- on its own path so a reload
        // that also moved placement pays both, and one that changed only the
        // cursor re-serves no capture that did not ask for it.
        if report.applied.iter().any(|name| {
            name == field::CURSOR_SIZE || name == field::CURSOR_COLOR || name == field::CURSOR_THEME
        }) {
            self.cursor_image_changed();
        }
    }

    /// `[layout]`: `gap`, `column_widths` and `default_column_width` apply
    /// through one `World::set_config` (which validates like `new` and
    /// clamps live presets into a shorter width list, so `arrange` stays in
    /// range). Each field reports under its own name, but a single swap
    /// serves all three -- widths, default and gap are one `Config`, never
    /// a half-applied session. Compared against the live world config, and
    /// the stored config is exactly what was compared, so the next reload
    /// agrees silently.
    fn apply_layout_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        let live = self.world.config();
        let gap = fresh.config.gap != live.gap;
        let widths = fresh.config.column_widths != live.column_widths;
        let default = fresh.config.default_column_width != live.default_column_width;
        if gap || widths || default {
            let mut config = live.clone();
            config.gap = fresh.config.gap;
            config.column_widths.clone_from(&fresh.config.column_widths);
            config.default_column_width = fresh.config.default_column_width;
            self.world.set_config(config);
            if gap {
                report.applied.push(field::GAP.to_owned());
            }
            if widths {
                report.applied.push(field::COLUMN_WIDTHS.to_owned());
            }
            if default {
                report.applied.push(field::DEFAULT_COLUMN_WIDTH.to_owned());
            }
        }
    }

    /// `[appearance]`: the ring/background/corner/`prefer_no_csd` fields
    /// write `State::appearance` live; the cursor fields additionally
    /// rebuild `Cursor` in place. Compared against the pre-mutation clone,
    /// so every field diffs against the running session even when an
    /// earlier one in this same reload already wrote.
    ///
    /// The ring colors, tint and glow diff against what the session runs,
    /// which mid-fade is the chrome fade's target, not the mix on screen; with a
    /// `fade` (the look's timing) a change to them cross-fades from what
    /// is on screen instead of landing at once (see `chrome_fade.rs`).
    fn apply_appearance_reload(
        &mut self,
        fresh: &LoadedConfig,
        fade: Option<Fade>,
        report: &mut Report,
    ) {
        let appearance = &fresh.appearance;
        let shown = Chrome::of(&self.appearance);
        let mut live = self.appearance.clone();
        if let Some(running) = &self.chrome_fade {
            running.target().write(&mut live);
        }
        let mut appearance_changed = false;
        if appearance.focus_ring_width != live.focus_ring_width {
            self.appearance.focus_ring_width = appearance.focus_ring_width;
            report.applied.push(field::RING_WIDTH.to_owned());
            appearance_changed = true;
        }
        if appearance.focus_ring_inactive_width != live.focus_ring_inactive_width {
            self.appearance.focus_ring_inactive_width = appearance.focus_ring_inactive_width;
            report.applied.push(field::RING_INACTIVE_WIDTH.to_owned());
            appearance_changed = true;
        }
        if appearance.focus_ring_active_color != live.focus_ring_active_color {
            self.appearance.focus_ring_active_color = appearance.focus_ring_active_color;
            report.applied.push(field::RING_ACTIVE.to_owned());
            appearance_changed = true;
        }
        if appearance.focus_ring_inactive_color != live.focus_ring_inactive_color {
            self.appearance.focus_ring_inactive_color = appearance.focus_ring_inactive_color;
            report.applied.push(field::RING_INACTIVE.to_owned());
            appearance_changed = true;
        }
        // Repaints only the focused ring: `Decorations::refresh_focus_tint`
        // keys its cache on the tint, so the next frame recomputes it.
        if appearance.focus_ring_app_tint != live.focus_ring_app_tint {
            self.appearance.focus_ring_app_tint = appearance.focus_ring_app_tint;
            report.applied.push(field::RING_APP_TINT.to_owned());
            appearance_changed = true;
        }
        // Rebuilds only the glow's tables: `Decorations` keys them on the
        // strength, so the next frame repaints them (or drops them at 0).
        if appearance.focus_ring_glow != live.focus_ring_glow {
            self.appearance.focus_ring_glow = appearance.focus_ring_glow;
            report.applied.push(field::RING_GLOW.to_owned());
            appearance_changed = true;
        }
        // Rebuilds only the shadow's tables: `Decorations` keys them on the
        // style, so the next frame repaints them (or drops them at none).
        if appearance.window_shadow != live.window_shadow {
            self.appearance.window_shadow = appearance.window_shadow;
            report.applied.push(field::WINDOW_SHADOW.to_owned());
            appearance_changed = true;
        }
        if appearance.background_color != live.background_color {
            self.appearance.background_color = appearance.background_color;
            report.applied.push(field::BACKGROUND.to_owned());
            appearance_changed = true;
        }
        if appearance.corner_radius != live.corner_radius {
            self.appearance.corner_radius = appearance.corner_radius;
            report.applied.push(field::CORNER_RADIUS.to_owned());
            appearance_changed = true;
        }
        // Re-cuts every rounded window like a radius change, so it takes the
        // same damage reset below.
        if appearance.corner_profile != live.corner_profile {
            self.appearance.corner_profile = appearance.corner_profile;
            report.applied.push(field::CORNER_PROFILE.to_owned());
            appearance_changed = true;
        }
        if appearance.prefer_no_csd != live.prefer_no_csd {
            self.appearance.prefer_no_csd = appearance.prefer_no_csd;
            report.applied.push(field::PREFER_NO_CSD.to_owned());
            // No re-render needed on its own: this only answers future
            // `zxdg_toplevel_decoration_v1` requests, it repaints nothing.
        }
        // The cursor triple: each field reports under its own name, but one
        // rebuild serves all three -- bitmaps, theme and re-resolution are
        // one atomic swap, never a half-rebuilt cursor. `fresh` is already
        // load-clamped (including `cursor_size`), and what is stored here is
        // exactly what was compared, so the next reload agrees silently.
        // `Theme::load` never fails (an unresolvable name is an empty theme
        // drawn as the fallback shapes), so there is no failure half to
        // guard: the writes below cannot partially happen. Known corner, not
        // a bug: reloading `cursor_theme` back to unset resolves through
        // `$XCURSOR_THEME`, which startup already overwrote with the
        // resolved name -- so the session keeps the startup value rather
        // than re-reading the outer environment. Self-consistent and
        // idempotent; only a restart picks up an externally changed variable.
        //
        // The bitmap build runs on a worker, not here: it exceeds a frame
        // at common cursor sizes (measured 23 ms at 24 px in a release
        // build), so building it on the loop would drop frames on every
        // cursor-changing swap. What is stored below is exactly what the
        // worker builds from; the swap lands when its answer arrives.
        let cursor_size = appearance.cursor_size != live.cursor_size;
        let cursor_color = appearance.cursor_color != live.cursor_color;
        let cursor_theme = appearance.cursor_theme != live.cursor_theme;
        if cursor_size || cursor_color || cursor_theme {
            self.appearance.cursor_size = appearance.cursor_size;
            self.appearance.cursor_color = appearance.cursor_color;
            self.appearance
                .cursor_theme
                .clone_from(&appearance.cursor_theme);
            self.spawn_cursor_rebuild();
            if cursor_size {
                report.applied.push(field::CURSOR_SIZE.to_owned());
            }
            if cursor_color {
                report.applied.push(field::CURSOR_COLOR.to_owned());
            }
            if cursor_theme {
                report.applied.push(field::CURSOR_THEME.to_owned());
            }
            appearance_changed = true;
        }
        // `Appearance::clamped` bounds the ring against half the gap at
        // load, and the gap may just have moved: re-clamp the applied ring
        // against the applied gap rather than trusting the file's
        // arithmetic. `clamped` warns on its own when it changes anything.
        // (The cursor size needs no second clamp here: `rebuild` applies
        // the same bound at the allocation, and the stored value is the
        // load-clamped one both sides agree on. The hide delay's bound --
        // the one-day cap in `Appearance::clamped`, which every load and
        // reload runs through -- likewise already holds on `fresh`.)
        // The chrome cross-fades to its new colors, or lands at once without
        // the look's timing; a reload that left them alone leaves a running
        // fade running. Before the clamp below, which reads the colors it
        // writes: every mix of two clamped values is in range already.
        let target = Chrome::of(appearance);
        let paper = [live.background_color, appearance.background_color];
        self.retarget_chrome(shown, target, target != Chrome::of(&live), paper, fade);
        if appearance_changed {
            let gap = self.world.config().gap;
            self.appearance = self.appearance.clone().clamped(gap);
        }
        // The hide delay is not placement and rebuilds nothing: it only
        // moves the deadline the cursor-hide timer serves. Re-timed here
        // rather than left to the next `apply()`, so disabling -- or
        // shortening or lengthening -- the delay takes effect on this
        // reload: `update_cursor_hide` would leave an armed deadline
        // computed under the old delay in place.
        if appearance.cursor_hide_after_ms != live.cursor_hide_after_ms {
            self.appearance.cursor_hide_after_ms = appearance.cursor_hide_after_ms;
            report.applied.push(field::CURSOR_HIDE.to_owned());
            self.retime_cursor_hide(std::time::Instant::now());
        }
    }

    /// `[output] scale` and `[[outputs]]`: every output's scale re-decided
    /// and re-applied live, every changed mode resized live, every changed
    /// position moved live (see the module doc). Compared against the live
    /// [`State::default_scale`] and [`State::output_entries`], and what is
    /// stored is exactly what was compared, so a second reload agrees
    /// silently. `fresh` is already load-clamped (including the non-finite
    /// fallbacks), so an out-of-range value applies as its clamped self,
    /// never as a refusal.
    ///
    /// The outputs are re-laid-out only when a connected output's scale,
    /// mode or position actually moves: a changed entry for a monitor that
    /// is not connected, or a default every connected output overrides, is
    /// stored and reported without re-announcing anything.
    ///
    /// Every live `output-scale` scale ([`State::runtime_scales`]) is
    /// dropped here, file changed or not: a reload means "the file's
    /// scales", and a reload that fails to load never gets this far, so it
    /// keeps them. A dropped scale that differs from the file's is a scale
    /// the reload moved, so it reports as `outputs.<name>.scale` in
    /// `applied` like a changed entry (once per name, sorted, whether or
    /// not that monitor is connected now: a replug would have come back at
    /// it); one equal to the file's moved nothing and reports nothing.
    ///
    /// Under `--nested` every difference refuses instead: the host owns the
    /// scale there (`compositor::run` forced the live value to 1.0 with a
    /// warning and ignored every entry), so nothing is stored.
    fn apply_output_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        let nested = self.host.is_some();
        let default = scale_reload(fresh.scale, self.default_scale, nested);
        let entries = self.output_entries.diff(&fresh.outputs);
        report
            .refused
            .extend(output_refusals(&default, &entries, nested));
        if nested {
            return;
        }
        // Live IPC scales (`output-scale`) end here: a reload goes back to
        // the config file's scales, which is what `configured_scale` reads
        // once the map is empty. Each one the file disagrees with is a
        // move this reload makes, reported unless a changed entry for the
        // same name already reports it. Sorted, because the map's order is
        // not the caller's to see. A reload is a cold path; the `Vec` is
        // empty, and allocates nothing, without a live scale.
        let mut dropped: Vec<String> = self
            .runtime_scales
            .drain()
            .filter(|(name, scale)| {
                *scale != fresh.outputs.scale_for(name, fresh.scale)
                    && !entries.scales.contains(name)
            })
            .map(|(name, _)| name)
            .collect();
        dropped.sort_unstable();
        if default == ScaleReload::Agree
            && entries.scales.is_empty()
            && entries.modes.is_empty()
            && entries.positions.is_empty()
            && dropped.is_empty()
        {
            return;
        }
        self.default_scale = fresh.scale;
        self.output_entries = fresh.outputs.clone();
        if default == ScaleReload::Apply {
            report.applied.push(field::SCALE.to_owned());
        }
        for name in entries.scales.iter().chain(&dropped) {
            report.applied.push(output_field(name, "scale"));
        }
        // Modes first: physical sizes settle before the logical layout
        // below is re-derived from them.
        self.apply_mode_reload(fresh, &entries, report);
        let moved = self.outputs.iter().any(|output| {
            self.configured_scale(&output.name()) != super::output_scale::scale_of(output)
        });
        if moved {
            // Re-chooses the X scale too, once the new layout is in place
            // (see `xwayland/scale.rs`).
            self.rescale_outputs();
            self.resend_output_scale();
            report.relayout = true;
        }
        // Positions: a changed entry for a connected output moves it (and
        // may shift the unplaced outputs packed behind it); one for a
        // monitor that is not connected was stored above, and applies when
        // it is plugged in. Heads re-announce (positions moved on the
        // wire), the X layout re-fits (the union moved), and the pointer
        // comes home (it may sit in a fresh gap) -- the same tail a resize
        // runs, minus the size-dependent steps, which a pure move has none
        // of.
        for name in &entries.positions {
            report.applied.push(output_field(name, "position"));
        }
        if !entries.positions.is_empty() && self.repack_outputs() {
            self.refresh_output_heads();
            #[cfg(feature = "xwayland")]
            self.refit_xwayland();
            self.rehome_pointer();
            report.relayout = true;
        }
    }

    /// `[[outputs]]` `mode`: applied live, per backend (see the module doc
    /// for what each backend does and what the reply says when a mode does
    /// not move its output).
    ///
    /// Runs after the fresh entries are stored, so every path below -- a
    /// `--tty` re-probe, a hotplug add, the headless resize's own repack --
    /// reads the reloaded file rather than the startup one.
    fn apply_mode_reload(
        &mut self,
        fresh: &LoadedConfig,
        entries: &EntriesDiff,
        report: &mut Report,
    ) {
        if entries.modes.is_empty() {
            return;
        }
        if self.tty.is_some() {
            // `--tty`: swap the stored requests and re-probe, so a changed
            // mode is a `NewMode` like any re-probe (see
            // `hotplug::apply_reloaded_modes`). With no DRM master the
            // re-probe declines and the requests wait for the next
            // reactivation -- as a hotplug that fired while switched away
            // would -- so every changed entry reports applied: stored, and
            // effective then. A hotplug racing this reload needs no lock:
            // both are event-loop callbacks, so one runs fully before the
            // other starts, and both read the same stored requests --
            // whichever runs second plans `Unchanged` against what the
            // first applied.
            let active = self.tty.as_ref().is_some_and(Tty::is_active);
            super::tty::hotplug::apply_reloaded_modes(self, &fresh.outputs);
            for name in &entries.modes {
                let requested = fresh
                    .outputs
                    .mode_for(name)
                    .map(|(width, height)| (i32::from(width), i32::from(height)));
                match (requested, connected_size(self, name)) {
                    (Some(requested), Some((_, actual))) if requested == actual || !active => {
                        report.applied.push(output_field(name, "mode"));
                    }
                    (Some(requested), Some((_, actual))) => {
                        report.refused.push(unapplied_mode(name, requested, actual));
                    }
                    // Not connected: stored above, applies when it is
                    // plugged in (the next re-probe reads these requests).
                    _ => {
                        report.applied.push(output_field(name, "mode"));
                    }
                }
            }
            return;
        }
        // `--headless` (`--nested` refused above): the output's render target is
        // resized through the same `resize_output_of` a host resize uses, which
        // repacks the outputs behind it and re-runs the arrangement itself.
        for name in &entries.modes {
            let requested = match fresh
                .outputs
                .mode_for(name)
                .map(|(width, height)| (i32::from(width), i32::from(height)))
            {
                Some(requested) => requested,
                // The entry went away: back to the session default every
                // fresh output is created at. Unknown only to a session
                // that bypassed `run` (every test harness); there the size
                // stays, and the removal is still stored above for the
                // outputs to come.
                None => match self.default_size {
                    Some(size) => size,
                    None => {
                        report.applied.push(output_field(name, "mode"));
                        continue;
                    }
                },
            };
            let Some((id, actual)) = connected_size(self, name) else {
                // Not connected: stored above, applies when it is plugged in.
                report.applied.push(output_field(name, "mode"));
                continue;
            };
            if actual == requested {
                report.applied.push(output_field(name, "mode"));
                continue;
            }
            if self.resize_output_of(id, requested.0, requested.1) {
                report.applied.push(output_field(name, "mode"));
            } else {
                report.refused.push(unapplied_mode(name, requested, actual));
            }
        }
    }

    /// `[xwayland] fractional`: swapped live and re-applied through the one
    /// X-scale chooser (`State::refit_xwayland`), exactly like a scale
    /// change -- see the module doc. Compared against the live choice, and
    /// what is stored is exactly what was compared, so a second reload
    /// agrees silently. A reload that moves the X scale needs no `apply()`:
    /// the logical layout is untouched, and `refit_xwayland` reconfigures
    /// every managed X window itself.
    fn apply_xwayland_fractional_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        if let Some(name) = &fresh.invalid_xwayland_fractional {
            report.refused.push(format!(
                "{} (`{name}` is not one of sharp or light; kept {})",
                field::FRACTIONAL,
                self.xwayland_fractional.name()
            ));
            return;
        }
        if fresh.xwayland_fractional != self.xwayland_fractional {
            self.xwayland_fractional = fresh.xwayland_fractional;
            report.applied.push(field::FRACTIONAL.to_owned());
            #[cfg(feature = "xwayland")]
            self.refit_xwayland();
        }
    }

    /// The fields with no live state to compare against: `[tty] gpu`,
    /// `[renderer] backend`, `[xwayland] enabled`, the `[virtual_input]` pair
    /// and `[gestures] client_gestures`. Each diffs against the
    /// `startup_*` snapshot (or the fixed live value, where the session
    /// carries one) and refuses when it differs -- see the module doc for
    /// why none applies live.
    /// (`[output] scale` used to refuse here too; it applies live now,
    /// through `apply_output_reload` above. `[autostart]` runs its spawn
    /// delta instead, through `apply_autostart_reload` below.)
    fn apply_device_reload(&self, fresh: &LoadedConfig, report: &mut Report) {
        if fresh.gpu != self.startup_gpu {
            report.refused.push(refused(
                field::GPU,
                "takes effect on restart: the session already drives its device",
            ));
        }
        if fresh
            .renderer
            .is_some_and(|request| Some(request) != self.startup_renderer_request)
        {
            report.refused.push(refused(
                field::BACKEND,
                "takes effect on restart: the live renderer holds client textures",
            ));
        }
        // The X server starts once at startup (or never), so flipping the
        // knob later cannot do what it says: starting one mid-session would
        // hand existing children a `DISPLAY` some of them already read as
        // absent, and stopping one would orphan every connected X client.
        // Compared against the request snapshot, not `xdisplay` liveness --
        // an enabled-but-crashed server still refuses, because "start one
        // now" is the same unstartable ask.
        if fresh.xwayland != self.startup_xwayland {
            report.refused.push(refused(
                field::XWAYLAND,
                "takes effect on restart: the X server starts once at startup (and needs the Xwayland binary on PATH)",
            ));
        }
        // The globals are advertised once at startup (or never), so
        // flipping the knob later cannot do what it says: advertising
        // mid-session would hand every connected client a new global
        // (and un-advertising would strand bound devices). Compared
        // against the request snapshot, like `xwayland` above.
        if fresh.virtual_input != self.startup_virtual_input {
            report.refused.push(refused(
                field::VIRTUAL_INPUT,
                "takes effect on restart: the virtual-pointer and virtual-keyboard globals are advertised once at startup",
            ));
        }
        // Same shape as the virtual-input globals above: a global that
        // clients bind and toolkits change behaviour on, advertised once at
        // startup (or never). Compared against the live `Option`, which no
        // reload writes.
        if fresh.client_gestures != self.client_gestures.is_some() {
            report.refused.push(refused(
                field::GESTURES_CLIENT_GESTURES,
                "takes effect on restart: zwp_pointer_gestures_v1 is advertised once at startup",
            ));
        }
        // The bind gate is read on every virtual key, so it could flip
        // live -- but it refuses with the section instead: `binds` widens
        // the same trust boundary `enabled` opens (a bound keyboard can
        // spawn through binds), so the section stays one restart-only
        // contract, and a mid-hold flip can never strand a suppressed
        // virtual release (see `virtual_input.rs`). Compared against the
        // live value, which no reload ever writes.
        if fresh.virtual_input_binds != self.virtual_input_binds {
            report.refused.push(refused(
                field::VIRTUAL_INPUT_BINDS,
                "takes effect on restart: the virtual-keyboard bind gate is fixed at startup with the virtual-input globals",
            ));
        }
    }

    /// `[autostart] commands`: run-only-new-`Spawn`-entries, through the
    /// same `act` path startup drains (so the lock backstop, the spawn
    /// environment and the per-entry ordering apply unchanged), then advance
    /// the snapshot past the decided entries.
    ///
    /// Never a full re-drain -- entries the snapshot already holds stay
    /// silent -- and never a non-spawn action: a reloaded `quit` is refused
    /// by name rather than handed to `act`, which would end the session.
    /// A spawn the OS refuses stays pending rather than decided: it is
    /// refused by name (the cause is in the log), the snapshot does not
    /// advance past it, and the next reload retries it. Under lock nothing
    /// runs and the snapshot freezes (see the module doc): the delta defers
    /// to the first unlocked reload.
    fn apply_autostart_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        let delta = autostart_delta(&fresh.autostart, &self.startup_autostart);
        if self.session_lock.is_locked() {
            if !delta.run.is_empty() || !delta.refuse.is_empty() {
                report.refused.push(refused(
                    field::AUTOSTART,
                    "skipped while locked: pending entries are decided on the first unlocked reload",
                ));
            }
            return;
        }
        let mut accepted = Vec::new();
        let mut failed = Vec::new();
        for action in &delta.run {
            tracing::info!(?action, "running a new autostart entry from config reload");
            if self.act(action.clone()) {
                accepted.push(action.clone());
            } else {
                failed.push(action.clone());
            }
        }
        if !accepted.is_empty() {
            report.applied.push(field::AUTOSTART.to_owned());
        }
        for action in &failed {
            report.refused.push(refused(
                field::AUTOSTART,
                &format!("{action:?} failed to start; still pending, retried on the next reload"),
            ));
        }
        for action in &delta.refuse {
            report.refused.push(refused(
                field::AUTOSTART,
                &format!("{action:?} is not a spawn entry; only new spawn entries run on reload"),
            ));
        }
        // The snapshot becomes the fresh list minus the still-failing
        // spawns. Removals shrink it -- nothing is remembered past the file,
        // so a removed-then-re-added entry runs again -- decided entries
        // never re-report, and a failed spawn stays out so the next reload
        // sees it as unseen and retries it. Each failed occurrence removes
        // exactly one fresh occurrence, so duplicates keep the
        // per-occurrence accounting `autostart_delta` computes; a failed
        // entry always names a fresh occurrence (it came out of this
        // reload's own delta), so the search below always lands.
        let mut snapshot = fresh.autostart.clone();
        for action in &failed {
            if let Some(index) = snapshot.iter().position(|entry| entry == action) {
                snapshot.remove(index);
            }
        }
        self.startup_autostart = snapshot;
    }

    /// `[floating] auto` and `[[window_rule]]`: swapped in whole, and read
    /// by every window's first commit from then on (see `floating.rs`).
    /// Windows already mapped keep the layout they have -- rules decide at
    /// map time, never later -- so nothing is re-arranged. Each rule that
    /// was skipped as unusable is refused by name, on every reload that
    /// finds it: unlike a field that agrees with the session, a broken rule
    /// is never in effect, so saying so again is the only way the user
    /// learns it is still broken.
    fn apply_floating_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        let live = &self.floating_rules;
        let auto = fresh.floating.auto != live.auto;
        let rules = fresh.floating.rules != live.rules;
        if auto || rules {
            self.floating_rules = fresh.floating.clone();
            if auto {
                report.applied.push(field::FLOATING_AUTO.to_owned());
            }
            if rules {
                report.applied.push(field::WINDOW_RULES.to_owned());
            }
        }
        for skipped in &fresh.skipped_rules {
            report
                .refused
                .push(format!("{skipped}: skipped as unusable"));
        }
        // Read at each Mod+press, so the next one uses it; a drag already
        // under way is not ended by it. A value that names no modifier is
        // refused and the session keeps its own, like any refusal here.
        if let Some(name) = &fresh.invalid_floating_modifier {
            report.refused.push(format!(
                "{} (`{name}` is not one of super, alt, ctrl or shift; kept {})",
                field::FLOATING_MODIFIER,
                self.floating_modifier.name()
            ));
        } else if fresh.floating_modifier != self.floating_modifier {
            self.floating_modifier = fresh.floating_modifier;
            report.applied.push(field::FLOATING_MODIFIER.to_owned());
        }
    }

    /// `[wallpaper]`: handed to `scootbg apply-config` again on every reload
    /// while the section exists (an unchanged one is a no-op there, and
    /// brings back a daemon that crashed), `{}` on the reload that removes
    /// it (see `wallpaper.rs`). Reported applied when the section's values
    /// (`wallpaper`) or its `command` (`wallpaper.command`) differ from what
    /// the session last handed over -- "applied" meaning handed over: the
    /// run is spawned, never waited on, and its outcome is in the log. A
    /// section with a problem (an unknown key, a value that is not a
    /// string, a path that cannot be resolved) is refused by name on every
    /// reload that finds it, and the running one kept and re-run (see
    /// `State::reload_wallpaper`). Runs under lock too: the wallpaper is
    /// drawn on the background layer, which a locked frame does not show.
    fn apply_wallpaper_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        // A bad time costs only itself: the section goes on with the
        // default in its place, and the reply names what was left out --
        // under `wallpaper.times` when the problem is about the times.
        for problem in &fresh.wallpaper_left_out {
            let name = if names_times(problem) {
                field::WALLPAPER_TIMES
            } else {
                field::WALLPAPER
            };
            report.refused.push(refused(name, problem));
        }
        match self.reload_wallpaper(&fresh.wallpaper) {
            Reloaded::Unchanged => {}
            Reloaded::Applied { values, command } => {
                if values {
                    report.applied.push(field::WALLPAPER.to_owned());
                }
                if command {
                    report.applied.push(field::WALLPAPER_COMMAND.to_owned());
                }
            }
            Reloaded::Refused(problem) => {
                report.refused.push(refused(
                    field::WALLPAPER,
                    &format!("{problem}; kept the running section"),
                ));
            }
        }
    }

    /// Builds the new cursor bitmaps on a worker and swaps them in when its
    /// answer arrives, rather than rebuilding on the loop: the build exceeds
    /// a frame at common cursor sizes (23 ms at 24 px in a release build),
    /// so building it here would drop frames on every cursor-changing swap.
    /// What the worker builds from is exactly what this reload stored above,
    /// so a second reload diffs against the new values (not the still-old
    /// pixels) and agrees silently.
    ///
    /// If the worker cannot spawn (a thread per rebuild is one short-lived
    /// thread per rare swap; only resource exhaustion refuses it), the
    /// rebuild runs synchronously instead: a slow reload beats a stale
    /// cursor, and the reply already reports the fields applied.
    fn spawn_cursor_rebuild(&mut self) {
        if self.ensure_cursor_sink().is_err() {
            tracing::warn!("no cursor completion channel; rebuilding on the loop thread");
            self.cursor.rebuild(
                self.appearance.cursor_size,
                self.appearance.cursor_color,
                self.appearance.cursor_theme.as_deref(),
            );
            super::headless::sync_cursor_scales(self);
            return;
        }
        self.cursor_generation = self.cursor_generation.wrapping_add(1);
        let generation = self.cursor_generation;
        let input = super::cursor::RebuildInput {
            size: self.appearance.cursor_size,
            color: self.appearance.cursor_color,
            theme_name: self.appearance.cursor_theme.clone(),
            icon: self.cursor.status_icon(),
            scales: self.cursor.scale_list(),
        };
        let done = self
            .cursor_sink
            .as_ref()
            .expect("the sink was just ensured")
            .done
            .clone();
        let worker = std::thread::Builder::new()
            .name("scoot-cursor".to_string())
            .spawn(move || {
                let rebuilt = super::cursor::Cursor::rebuild_async(input);
                let _ = done.send(super::cursor::CursorBuilt {
                    generation,
                    rebuilt,
                });
            });
        if worker.is_err() {
            tracing::warn!("the cursor worker would not spawn; rebuilding on the loop thread");
            self.cursor.rebuild(
                self.appearance.cursor_size,
                self.appearance.cursor_color,
                self.appearance.cursor_theme.as_deref(),
            );
            super::headless::sync_cursor_scales(self);
        }
    }

    /// Creates the cursor worker's completion channel and its event source,
    /// once per session: every rebuild answers through the same registered
    /// source, so an abandoned source can never accumulate (the screenshot
    /// worker's arrangement).
    fn ensure_cursor_sink(&mut self) -> Result<(), ()> {
        use smithay::reexports::calloop::channel::{self, Event as ChannelEvent};

        if self.cursor_sink.is_some() {
            return Ok(());
        }
        let (done_tx, done_rx) = channel::channel::<super::cursor::CursorBuilt>();
        self.loop_handle
            .insert_source(done_rx, |event, _, state: &mut State| {
                if let ChannelEvent::Msg(built) = event {
                    state.install_cursor(built);
                }
                // `Closed` means the sending end is gone, which only happens
                // with this `State` -- and then this source is gone too, so
                // there is nothing to clean up here.
            })
            .map_err(|_| ())?;
        self.cursor_sink = Some(super::cursor::CursorSink { done: done_tx });
        Ok(())
    }

    /// Installs a worker-built cursor bitmap set, when it is still the
    /// newest: two quick swaps cannot land out of order (the older answer is
    /// dropped, the cursor keeps the newest). Then what the synchronous
    /// rebuild did: drop the overlay twins keyed by the old images' ids,
    /// sync the live output scales, and re-serve pointer captures.
    fn install_cursor(&mut self, built: super::cursor::CursorBuilt) {
        if built.generation != self.cursor_generation {
            return;
        }
        self.cursor.install_rebuilt(built.rebuilt);
        // The overlay-plane twins are keyed by the old images' ids: drop
        // them now rather than leaving stale dma-bufs cached per output
        // until the bound turns over (see `render::cursor_plane`).
        #[cfg(feature = "gpu-scanout")]
        if let Some(tty) = self.tty.as_mut() {
            tty.clear_cursor_overlays();
        }
        // The paints changed for every scale, and the output set may have
        // scales no entry serves yet: build for the live set now (cold),
        // never on the frame path.
        super::headless::sync_cursor_scales(self);
        self.cursor_image_changed();
    }
    /// `[binds]`: rebuilt from defaults plus the file (see
    /// [`keybindings_for`](super::config::keybindings_for)), swapped in
    /// whole. A key held across the swap neither wedges nor drops -- see
    /// the module doc.
    fn apply_binds_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        // The skipped list rides with the table: it describes the file this
        // table was built from, so a reload that only fixes a broken bind
        // (no effective row changes) still reports `binds` as applied -- the
        // `binds` reply changed, and saying otherwise would be silent.
        // Both lists are order-stable (`apply_binds` sorts the skipped, and
        // `same_bindings_as` compares order-insensitively), so an identical
        // reload still reports nothing.
        if !fresh.keybindings.same_bindings_as(&self.keybindings)
            || fresh.skipped_binds != self.skipped_binds
        {
            self.keybindings = fresh.keybindings.clone();
            self.skipped_binds = fresh.skipped_binds.clone();
            // A half-counted scroll step belonged to the old table.
            self.scroll_binds.reset_partial_steps();
            // The in-flight repeat's action and flags came from the old
            // table: it ends here rather than re-firing something the file
            // no longer binds. (The held key itself neither wedges nor
            // drops -- release routing never consults the table mid-hold,
            // see the module doc.)
            self.cancel_bind_repeat();
            report.applied.push(field::BINDS.to_owned());
        }
    }

    /// `[global_shortcuts]`: swaps the user-assigned chord table and
    /// re-resolves it against the live registrations (see
    /// `global_shortcuts.rs`). Registrations survive a reload -- only the
    /// file's chords move -- and a key held across the swap neither wedges
    /// nor drops: release routing reads the press-time identity filed in
    /// `global_suppressed`, never the table. Reports `global_shortcuts`
    /// when the file's table (or its skipped list) changed; a changed
    /// binding emits `ShortcutsChanged` so a subscribed backend re-lists.
    fn apply_global_shortcuts_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        if fresh.global_shortcuts.config == self.global_shortcuts.config
            && fresh.global_shortcuts.key_errors == self.global_shortcuts.key_errors
        {
            return;
        }
        self.global_shortcuts.config = fresh.global_shortcuts.config.clone();
        self.global_shortcuts.key_errors = fresh.global_shortcuts.key_errors.clone();
        self.global_shortcuts.apply_config();
        self.emit_shortcuts_changed();
        report.applied.push(field::GLOBAL_SHORTCUTS.to_owned());
    }

    /// `[accessibility]`: swaps the live settings; a change goes to the
    /// `accessibility` subscribers at the next tick.
    fn apply_accessibility_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        let before = self.accessibility;
        if self.set_accessibility(fresh.accessibility)
            && before.reduce_transparency != fresh.accessibility.reduce_transparency
        {
            report.applied.push(field::REDUCE_TRANSPARENCY.to_owned());
        }
    }

    /// `[toast]`: swaps the live gates, hold and corner. Nothing that is
    /// already up changes; the next toast reads them.
    fn apply_toast_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        if self.toast != fresh.toast {
            self.toast = fresh.toast;
            report.applied.push(field::TOAST.to_owned());
        }
    }

    /// `[scroll]`: swaps the live step. A half-counted step is forgotten, so
    /// the new threshold never inherits motion measured against the old one.
    fn apply_scroll_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        if self.scroll_binds.step != fresh.scroll_step {
            self.scroll_binds.step = fresh.scroll_step;
            self.scroll_binds.reset_partial_steps();
            report.applied.push(field::SCROLL_STEP.to_owned());
        }
    }

    /// `[switcher]`: swaps the live scope and command. Both are read when a
    /// cycle opens, so an open cycle finishes under the old values and the
    /// next one uses these.
    fn apply_switcher_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        // Whatever stopped the UI from running may be fixed by now.
        self.switcher.ui.reset();
        let live = &mut self.switcher.settings;
        if let Some(name) = &fresh.invalid_switcher_scope {
            report.refused.push(format!(
                "{} (`{name}` is not one of all, workspace or output; kept {})",
                field::SWITCHER_SCOPE,
                live.scope.name()
            ));
        } else if fresh.switcher.scope != live.scope {
            live.scope = fresh.switcher.scope;
            report.applied.push(field::SWITCHER_SCOPE.to_owned());
        }
        if fresh.switcher.command != live.command {
            live.command.clone_from(&fresh.switcher.command);
            report.applied.push(field::SWITCHER_COMMAND.to_owned());
        }
    }

    /// `[lock]`: swaps the live command (the next lock runs it; a locker
    /// already running keeps running) and the idle timeout, which restarts
    /// the quiet period at the new value (see `lock_command.rs`).
    fn apply_lock_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        let live = &mut self.lock_command.settings;
        if fresh.lock.command != live.command {
            live.command.clone_from(&fresh.lock.command);
            report.applied.push(field::LOCK_COMMAND.to_owned());
        }
        if fresh.lock.idle_timeout != live.idle_timeout {
            live.idle_timeout = fresh.lock.idle_timeout;
            self.retime_idle_lock(std::time::Instant::now());
            report.applied.push(field::LOCK_IDLE_TIMEOUT.to_owned());
        }
    }

    /// `[gestures]`: swaps the live setting, key by key. A swipe in progress
    /// keeps the values it began with (and its route, so a client never gets
    /// half a sequence); the next one uses these.
    fn apply_gestures_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        let live = self.gestures.config;
        let next = fresh.gestures;
        if live == next {
            return;
        }
        if live.fingers != next.fingers {
            report
                .applied
                .push(field::GESTURES_SWIPE_FINGERS.to_owned());
        }
        if live.horizontal != next.horizontal {
            report.applied.push(field::GESTURES_HORIZONTAL.to_owned());
        }
        if live.vertical != next.vertical {
            report.applied.push(field::GESTURES_VERTICAL.to_owned());
        }
        if live.natural != next.natural {
            report.applied.push(field::GESTURES_NATURAL.to_owned());
        }
        if live.sensitivity != next.sensitivity {
            report.applied.push(field::GESTURES_SENSITIVITY.to_owned());
        }
        self.gestures.config = next;
    }

    /// `[animation]`: swaps the live setting. Disabling snaps any live
    /// slide or fade to its target (clears, then redraws the final frame); changing
    /// the duration or easing only affects slides and fades started after the reload
    /// (in-flight slides and fades keep the timing they started with, so nothing jumps).
    /// Reports each changed key under its dotted name.
    fn apply_animation_reload(&mut self, fresh: &LoadedConfig, report: &mut Report) {
        let live = self.animation;
        let next = fresh.animation;
        if live.enabled != next.enabled {
            self.animation.enabled = next.enabled;
            report.applied.push(field::ANIMATION_ENABLED.to_owned());
            if !next.enabled
                && (!self.slides.is_empty()
                    || !self.viewport_slides.is_empty()
                    || !self.fades.is_empty())
            {
                self.slides.clear();
                self.viewport_slides.clear();
                self.fades.clear();
                self.request_render();
            }
        }
        if live.duration != next.duration {
            self.animation.duration = next.duration;
            report.applied.push(field::ANIMATION_DURATION.to_owned());
        }
        if live.easing != next.easing {
            self.animation.easing = next.easing;
            report.applied.push(field::ANIMATION_EASING.to_owned());
        }
    }
}

/// A reload's applied-vs-refused lists, in reply order.
#[derive(Debug, Default)]
struct Report {
    applied: Vec<String>,
    refused: Vec<String>,
    /// Whether an output's geometry actually moved -- a scale, mode or
    /// position -- so the arrangement must be re-derived: not the same
    /// question as "an output field applied", which can store a value no
    /// connected output runs at.
    relayout: bool,
}

/// What a reload of `[output] scale` and `[[outputs]]` refuses, in reply
/// order: under `--nested` every difference (the host owns the one window's
/// size and scale); elsewhere nothing -- scales, modes and positions all
/// apply live (see the module doc). Pure, so the `--nested` refusal pins
/// without a host connection, which no test harness can fake.
fn output_refusals(default: &ScaleReload, entries: &EntriesDiff, nested: bool) -> Vec<String> {
    let mut refusals = Vec::new();
    if !nested {
        return refusals;
    }
    if *default == ScaleReload::RefuseNested {
        refusals.push(refused(
            field::SCALE,
            "refused under --nested: the host compositor owns the window's scale",
        ));
    }
    for (name, key) in entries
        .scales
        .iter()
        .map(|name| (name, "scale"))
        .chain(entries.modes.iter().map(|name| (name, "mode")))
        .chain(entries.positions.iter().map(|name| (name, "position")))
    {
        refusals.push(refused(
            &output_field(name, key),
            "refused under --nested: the host compositor owns the window's size and scale",
        ));
    }
    refusals
}

/// The reply name for one `[[outputs]]` entry's `key`: `outputs.DP-1.scale`.
fn output_field(name: &str, key: &str) -> String {
    format!("{}.{name}.{key}", field::OUTPUTS)
}

/// The refusal for an `[[outputs]]` mode that did not move its output: no
/// connector offers the requested size, or the switch failed (the log names
/// the cause) -- so the output keeps the size it runs at.
fn unapplied_mode(name: &str, requested: (i32, i32), kept: (i32, i32)) -> String {
    refused(
        &output_field(name, "mode"),
        &format!(
            "could not switch to {}x{}; kept {}x{}",
            requested.0, requested.1, kept.0, kept.1
        ),
    )
}

/// The connected output `name` names and the physical size it runs at now,
/// or `None` when no connected output has that name: what a reloaded mode
/// is answered against. Pure over live state, so both backends share the
/// "stored, applies on plug" answer for an absent monitor.
fn connected_size(state: &State, name: &str) -> Option<(OutputId, (i32, i32))> {
    state
        .outputs
        .iter_with_ids()
        .find(|(_, output)| output.name() == name)
        .and_then(|(id, output)| {
            output
                .current_mode()
                .map(|mode| (id, (mode.size.w, mode.size.h)))
        })
}

/// What a reloaded `[output] scale` (the session default) does: applies
/// live, agrees silently, or refuses under `--nested`.
#[derive(Debug, PartialEq, Eq)]
enum ScaleReload {
    /// The file and the session agree: silent in both lists.
    Agree,
    /// A new value on a backend the compositor scales itself: re-advertise,
    /// re-send, re-lay-out, report applied.
    Apply,
    /// A differing value under `--nested`, where the host owns the scale.
    RefuseNested,
}

/// Diffs a reloaded scale against the live one. Pure so the `--nested`
/// refusal pins without a host connection, which no test harness can fake:
/// `nested` is whether the session presents into a host compositor.
fn scale_reload(fresh: f64, live: f64, nested: bool) -> ScaleReload {
    if fresh == live {
        ScaleReload::Agree
    } else if nested {
        ScaleReload::RefuseNested
    } else {
        ScaleReload::Apply
    }
}

/// What a reloaded `[autostart] commands` decides: the unseen entries split
/// by variant. Unseen means "absent from the snapshot", by value, counted
/// per occurrence -- see `autostart_delta`.
#[derive(Debug, Default, PartialEq, Eq)]
struct AutostartDelta {
    /// Unseen `Spawn` entries, in file order: the caller runs each through
    /// `act`, reports the field applied for what started, and refuses by
    /// name what the OS would not start (which stays pending for the next
    /// reload).
    run: Vec<Action>,
    /// Unseen non-`Spawn` entries, in file order: the caller refuses each by
    /// name. A reloaded `quit` lands here, never in `run` -- handing it to
    /// `act` would end the session.
    refuse: Vec<Action>,
}

/// Diffs a reloaded autostart list against the entries the session has
/// already decided (ran at startup, or ran/refused by an earlier unlocked
/// reload). Pure so the matrix pins without spawning: a multiset difference
/// by value, in file order -- an entry edited in place is a new entry
/// (there is no identity subtler than the action itself to key on), a
/// removed-then-re-added entry is new again (no memory past the last
/// snapshot), and duplicates count per occurrence (two identical entries run
/// twice at startup, so one seen plus two fresh is one run, not zero).
fn autostart_delta(fresh: &[Action], seen: &[Action]) -> AutostartDelta {
    let mut consumed = vec![false; seen.len()];
    let mut delta = AutostartDelta::default();
    for action in fresh {
        let prior = seen
            .iter()
            .enumerate()
            .find(|(index, seen)| !consumed[*index] && *seen == action);
        match prior {
            Some((index, _)) => consumed[index] = true,
            None if matches!(action, Action::Spawn(_)) => delta.run.push(action.clone()),
            None => delta.refuse.push(action.clone()),
        }
    }
    delta
}

/// Whether a left-out `[wallpaper]` problem is about `[wallpaper.times]`:
/// it names the table itself or one of its keys, never a top-level key
/// that only begins with `times` (`timesx`).
fn names_times(problem: &str) -> bool {
    problem.contains("`wallpaper.times`") || problem.contains("`wallpaper.times.")
}

fn refused(field: &str, reason: &str) -> String {
    format!("{field} ({reason})")
}
