//! The Linux shell: a Wayland compositor built on Smithay.
//!
//! It holds no layout of its own. Wayland says what windows exist, IPC and
//! keybindings say what should happen, and after either the compositor applies
//! whatever [`Arrangement`](scoot_core::Arrangement) the core produced.

mod activation;
mod alpha_modifier;
pub(crate) mod animation;
mod bind_budget;
mod bind_repeat;
mod binds;
mod child_reaper;
mod chrome_fade;
mod client_buffer;
mod client_fds;
pub(crate) mod config;
mod content_type;
mod cursor;
mod cursor_hide;
mod decorations;
mod dispatch;
mod dmabuf;
mod drawn;
mod drm_syncobj;
mod ext_workspace;
mod fd_pressure;
mod floating;
mod foreign_toplevel;
mod foreign_toplevel_management;
mod fullscreen;
mod gamma_control;
mod gesture;
mod global_shortcuts;
mod handlers;
pub(crate) mod headless;
mod idle;
mod input;
mod input_method;
mod ipc;
mod keybindings;
mod keyboard_focus;
mod layer_shell;
mod look_layer;
mod nested;
mod nested_dispatch;
mod no_memory;
pub(crate) mod nofile;
mod output_clip;
mod output_config;
mod output_identity;
mod output_management;
mod output_power;
mod output_scale;
mod outputs;
mod pixman_upscale;
mod pointer_focus;
mod popup;
mod popup_constraint;
mod popup_count;
mod popup_index;
mod popup_parent;
mod popup_reconstrain;
mod presentation_time;
mod reconnect;
mod relative_pointer;
mod reload;
pub(crate) mod render;
mod rounded;
mod screencopy;
mod screenshot;
mod scroll_binds;
mod selection;
mod session_env;
mod session_lock;
mod shell;
mod shm_pools;
mod show_keymap;
mod sighup;
mod single_pixel_buffer;
mod state;
mod subsurface_depth;
mod subsurface_role;
mod switcher;
mod tablet;
mod toplevel_cap;
mod toplevel_icon;
mod tty;
mod virtual_input;
mod wallpaper;
mod wayland_accept;
mod window_commit;
mod window_rules;
mod wl_buffers;
mod xwayland;
mod xwayland_budget;

/// The harness the real-`wayland-client` test suites share. Not a module of
/// the compositor proper -- it exists only under `cfg(test)`.
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;

use std::error::Error;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use smithay::reexports::calloop::EventLoop;
use smithay::reexports::wayland_server::Display;

use crate::cli::CompositorOptions;
pub use state::State;

pub fn run(options: CompositorOptions) -> Result<(), Box<dyn Error>> {
    init_logging();

    // Before anything opens more than a handful of fds, and before the first
    // client connects: wayland-backend reads the limit when each client is
    // created to size its unclaimed-fd cap. Children get the original back
    // (see `nofile.rs`).
    nofile::raise();

    // Loaded before `State::new` so its `Config`/`Keybindings` can be handed
    // in directly rather than built as defaults and patched after the fact.
    // The only error this can return is an explicit `--config PATH` that
    // couldn't be read -- every other config problem already resolved
    // itself to defaults inside `load` (see `config`'s module doc). The
    // user's own look state seeds what this session reads: an inherited
    // `$SCOOT_LOOK_STATE` is ignored here, so a `--nested` session started
    // inside a private session's terminal still starts on the user state,
    // and a private session seeds its own dir from this one below. The
    // active look layer merges under the user's file when one is in force;
    // a refused layer logs and runs without it, never failing startup.
    let user_look_dir = look_layer::state_dir(
        None,
        None,
        std::env::var_os("XDG_STATE_HOME"),
        std::env::var_os("HOME"),
    );
    let private_session =
        scoot_look::state::wants_private_session(options.nested, options.tty, options.private_look);
    if !private_session {
        // A session on the user state repairs its link from its record
        // before reading it, so a crash between the two renames heals here
        // rather than loading a stale layer. A private session never touches
        // the user dir, not even to repair it: its own repair runs on the
        // private dir after the seed below.
        if let Some(dir) = user_look_dir.as_deref() {
            log_link_repair(scoot_look::state::ensure_link(dir));
        }
    }
    let look_outcome = user_look_dir.as_deref().map(look_layer::load);
    let (look_text, look_identity, mut look_warn) = match look_outcome {
        Some(look_layer::LoadOutcome { load, warn }) => match load {
            look_layer::FragmentLoad::Present(fragment) => {
                let identity = fragment.identity.clone();
                (Some(fragment.text), Some(identity), warn)
            }
            _ => (None, None, warn),
        },
        None => (None, None, None),
    };
    let startup = config::load_with_layer(options.config.as_deref(), look_text.as_deref())?;
    look_warn = look_warn.or(startup.layer_warning.clone());
    if let Some(warning) = look_warn.as_deref() {
        tracing::error!("{warning}");
    }
    for shadowed in &startup.shadowed {
        tracing::info!(key = %shadowed, "user config shadows the active look");
    }
    for invalid in &startup.invalid {
        tracing::warn!(key = %invalid, "invalid user value fell back to the active look");
    }
    let loaded = startup.loaded;

    // `--nested` cannot honour a non-1.0 output scale: the host compositor
    // owns the scale of the window scoot is drawn in, so a scaled output
    // here would double-count it (render at 2x, then the host scales the
    // 2x-sized window again), and host-forwarded pointer coordinates arrive
    // in the host's logical space, which this compositor would then divide by
    // the configured scale a second time. Warn rather than silently accept a
    // broken session -- and rather than fail startup, which this project never
    // does over config (see `config.rs`'s module doc).
    let scale = if options.nested && loaded.scale != 1.0 {
        tracing::warn!(
            configured = loaded.scale,
            "output scaling is not supported under --nested (the host compositor owns \
             the window's scale); using 1.0"
        );
        1.0
    } else {
        loaded.scale
    };
    // `[[outputs]]` entries, for the same reason and more: under `--nested`
    // the one output is named `headless` like `--headless`'s first, so an
    // entry for it would otherwise quietly apply to a window whose size and
    // scale the host owns. One warning per entry, naming it.
    let output_entries = if options.nested {
        for entry in loaded.outputs.iter() {
            tracing::warn!(
                output = %entry.name,
                "[[outputs]] entries are ignored under --nested (the host compositor owns \
                 the window's size and scale)"
            );
        }
        output_config::OutputEntries::default()
    } else {
        loaded.outputs.clone()
    };

    // Resolved before `State::new` for the same reason the config is: the
    // renderer is fixed for the process's life, and `State` carries it so a
    // later resize rebuilds the pipeline this session started with.
    //
    // The request is flag > `SCOOT_RENDERER` > file > the `auto` default, read
    // exactly once here and passed in as `Option<&str>` (tests never mutate
    // the process environment, which is unsafe under `cargo test`'s shared
    // process). A bad env value warns and falls through to the file -- never
    // a refusal, because `--tty` must never be locked out -- while a bad
    // flag value stays a refusal at the parser. The variable is inherited
    // by children, including a nested `scoot`: that is the user's env, so
    // it is documented, not stripped (see `backends.md`).
    //
    // `--tty` + `auto` in a build with the scanout tier defers to the DRM
    // device (`tty::init` decides per device); every other combination
    // resolves here. The provisional tier below is what `State::new` holds
    // until `tty::init` overwrites it with the decided one.
    let session = if options.tty {
        render::policy::Session::Tty
    } else if options.nested {
        render::policy::Session::Nested
    } else {
        render::policy::Session::Headless
    };
    let env_renderer =
        std::env::var_os("SCOOT_RENDERER").map(|value| value.to_string_lossy().into_owned());
    let (request, source, early, _) = render::resolve(
        options.renderer,
        env_renderer.as_deref(),
        loaded.renderer,
        session,
    );
    let renderer = match early {
        render::policy::Early::Resolved(kind, _) => kind,
        // Provisional only: `tty::init` always overwrites `state.renderer`
        // with the device-time decision before any output exists.
        render::policy::Early::DecideOnDevice(_) => crate::cli::RendererKind::Pixman,
    };
    // Headless and nested resolve fully here, so the one INFO line per
    // session (see `tty::init` for `--tty`'s) is emitted here for them.
    if !options.tty
        && let render::policy::Early::Resolved(kind, reason) = early
    {
        tracing::info!(
            requested = %request,
            source = %source,
            tier = %kind,
            reason = %reason,
            driver = "-",
            gl_renderer = "-",
            "renderer chosen"
        );
    }

    let mut event_loop: EventLoop<'static, State> = EventLoop::try_new()?;
    let display: Display<State> = Display::new()?;
    // Clients briefly behind on events are buffered for, not disconnected.
    client_buffer::configure(&display);
    let mut state = State::new(
        &mut event_loop,
        display,
        loaded.config,
        loaded.keybindings,
        loaded.appearance,
        scale,
        renderer,
    )?;

    // What `Request::Reload` re-reads: the same path startup used (the
    // explicit `--config` when one was given, else the resolved XDG default
    // -- even when no file existed there, so a file created later still
    // reloads). Plus the values a reload diffs against: the `[tty] gpu`
    // snapshot (never advanced), and the `[autostart]` snapshot seeding the
    // spawn delta (advanced by every unlocked reload; see `reload.rs`).
    // Both come off `loaded` before the autostart drain below moves it.
    state.config_path = config::startup_path(
        options.config.as_deref(),
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    );
    // The look layer's identity at startup: the baseline reloads compare
    // against, set without emitting (see `reload.rs`). The user file's raw
    // bytes beside it: the baseline a look-scoped reload merges under.
    state.look_identity = look_identity;
    // Per-session look state (design section 4.2): `--headless` is private
    // by default and any backend opts in with `--private-look`, so an
    // agent's test session can swap looks without repointing the user's
    // desktop. The display names the dir, so this waits for `State::new`
    // (which binds the Wayland socket). The seed copies the user state the
    // config load read above, byte for byte, which is why the load needs
    // no re-merge: the fragment it merged is the fragment the private dir
    // now holds.
    state.private_look_dir = if private_session {
        let settled = settle_private_look(&state.socket_name, user_look_dir.as_deref());
        // The seed copies the user's record and link; the repair heals what
        // the user side could not supply (a record with no link reseeds as
        // a record alone, and the link is recreated from it here).
        if let Some(dir) = settled.as_deref() {
            log_link_repair(scoot_look::state::ensure_link(dir));
        }
        settled
    } else {
        None
    };
    state.user_snapshot = startup.user_text;
    state.startup_gpu = loaded.gpu.clone();
    state.startup_renderer_request = loaded.renderer;
    state.startup_autostart = loaded.autostart.clone();
    // Which windows float when they map: what a reload diffs against too.
    state.floating_rules = loaded.floating.clone();
    state.floating_modifier = loaded.floating_modifier;
    // Which config binds were skipped, with their reasons: what `scoot msg
    // binds` lists beside the live rows (see `binds.rs`).
    state.skipped_binds = loaded.skipped_binds;
    // `[global_shortcuts]`: the user-assigned chords; entries bind as apps
    // register their ids (see `global_shortcuts.rs`).
    state.global_shortcuts = loaded.global_shortcuts;
    state.global_shortcuts.apply_config();
    // Before any output exists: `headless::create_output` decides each
    // output's scale from these by name, the primary's included -- and
    // `headless_size` below sizes the outputs the file leaves unplaced.
    state.output_entries = output_entries;
    // The headless session-default size, for a reload that removes an
    // entry's mode (back to what a fresh output is created at). `--tty`
    // never reads it: there the connector's probe decides.
    state.default_size = (!options.tty).then_some((options.width, options.height));

    // `--tty` picks its own size from the connector's preferred mode (or
    // the `--mode` the user named) -- there's no host to negotiate a size
    // with the way `--nested` does, and no `--width`/`--height` to honor
    // the way `--headless` does -- so it has to run before
    // `headless::init`, which needs a concrete size to create the render
    // target at. Neither `--nested` nor plain `--headless` touch
    // `options.width`/`options.height` here.
    // `--tty` also names the output after its connector; the other two
    // backends have no connector, and keep the name clients have always
    // seen from them.
    //
    // The explicitly named DRM device, if any: `--gpu PATH` wins over
    // `[tty] gpu` when both name one, and an explicitly-set-but-empty path
    // in either is a hard startup error here rather than something the
    // session is asked to open (see `tty::resolve`). Resolved once so
    // both the `--tty` init below and the not-`--tty` warnings read the
    // same answer.
    let gpu = tty::resolve(options.gpu.as_deref(), loaded.gpu.as_deref())?;
    // One entry per output to create, in order (the first becomes the
    // primary): every connector `--tty` drives, each carrying the GPU scanout
    // renderer `tty::init` built alongside its `DrmCompositor` (which must be
    // built there, because it needs the renderer's formats) on its way to the
    // render target; or the one headless/nested output. See `ScanoutHandoff`.
    let heads: Vec<tty::StartupHead> = if options.tty {
        tty::init(
            state.loop_handle.clone(),
            &mut state,
            gpu,
            options.mode,
            request,
            source,
        )?
    } else {
        // Not silently dropped the way `--width`/`--height` are under
        // `--tty`: those have a sensible reading on the backend that
        // ignores them (the mode wins), whereas `--gpu` or `--mode` on a
        // backend with no DRM device at all means the user believes they
        // are on `--tty` and is not.
        if options.gpu.is_some() {
            tracing::warn!("--gpu names the DRM device for --tty; ignoring it on this backend");
        }
        if loaded.gpu.is_some() {
            tracing::warn!("[tty] gpu names the DRM device for --tty; ignoring it on this backend");
        }
        if options.mode.is_some() {
            tracing::warn!("--mode picks the display mode for --tty; ignoring it on this backend");
        }
        // An `[[outputs]]` entry's mode beats `--width`/`--height` for the
        // output it names (see `output_config.rs`); `--nested` has none.
        let (width, height) = headless_size(&state, headless::OUTPUT_NAME, &options);
        vec![tty::StartupHead {
            width,
            height,
            name: headless::OUTPUT_NAME.to_owned(),
            identity: output_identity::OutputIdentity::named(headless::OUTPUT_NAME),
            scanout: render::ScanoutHandoff::default(),
        }]
    };
    let mut heads = heads.into_iter().enumerate();
    let Some((_, first)) = heads.next() else {
        // `tty::init` refuses a device with no head that builds, and the
        // other two backends always have their one output -- so this is
        // unreachable, and an error rather than a panic all the same.
        return Err("no output to create".into());
    };
    let output_name = first.name.clone();
    let primary = headless::init_named(
        &mut state,
        &first.name,
        first.width,
        first.height,
        first.scanout,
    )?;
    // The full connector identity (name plus EDID under `--tty`, name-only
    // elsewhere), replacing the name-only one `init_named` registered -- so
    // a later unplug files the right record (see `reconnect.rs`).
    state.note_output_identity(primary, first.identity);
    tty::attach(&mut state, 0, primary);
    // Every further `--tty` connector, side by side to the right of the one
    // before (`add_output_with` measures off the previous output's logical
    // geometry, so each output's own scale is respected). A connector whose
    // output cannot be created is a warning and a dark screen, never a
    // refused session -- under `--tty` that would be a lockout.
    for (index, head) in heads {
        match headless::add_output_with(
            &mut state,
            &head.name,
            head.width,
            head.height,
            head.scanout,
        ) {
            Ok(id) => {
                state.note_output_identity(id, head.identity);
                tty::attach(&mut state, index, id);
            }
            Err(error) => tracing::warn!(
                %error,
                connector = %head.name,
                "could not create an output for this connector"
            ),
        }
    }
    tty::retain_attached(&mut state);

    // The extra `--headless --outputs N` outputs, after the primary one --
    // `add_output` refuses to run before it, so this order is checked rather
    // than assumed. Warned about and ignored on the other two backends:
    // `--nested` presents one window in its host, and `--tty` already drives
    // every connected monitor, so a virtual output there would be a session
    // quietly different from the one that was asked for. Each is named after
    // the first (`headless-2`, `headless-3`, ...), which is what a client
    // sees as `wl_output.name`.
    if options.tty || options.nested {
        if options.outputs != 1 {
            tracing::warn!(
                "--outputs adds virtual outputs to --headless; ignoring it on this backend"
            );
        }
    } else {
        for index in 2..=options.outputs {
            let name = format!("{output_name}-{index}");
            let (width, height) = headless_size(&state, &name, &options);
            headless::add_output(&mut state, &name, width, height)?;
        }
    }

    // Opt-in XWayland: after the outputs exist (X windows map into the
    // layout like any other, and the server is session-scoped, so it
    // starts once the session does) and before the `WAYLAND_DISPLAY` export
    // below, so the `DISPLAY` export joins it and both reach every spawned
    // child. `resolve` ORs the flag with the config key -- a flag can only
    // say yes -- and records the answer in `startup_xwayland` for reload to
    // diff against. A spawn failure is a loud log plus a Wayland-only
    // session, never a crash (see `xwayland/mod.rs`); without the Cargo feature
    // the knob warns once and does the same.
    let xwayland = xwayland::resolve(options.xwayland, loaded.xwayland);
    state.startup_xwayland = xwayland;
    state.xwayland_fractional = loaded.xwayland_fractional;
    // Virtual pointer and keyboard for remote control (wayvnc): after the
    // outputs exist (absolute motion maps onto them) and before the
    // `WAYLAND_DISPLAY` export below, so no client can bind before the
    // globals it should see exist. Records `enabled` in
    // `startup_virtual_input` for reload to diff against -- the globals are
    // advertised once here, never mid-session -- and `binds` in
    // `virtual_input_binds`, which every virtual key reads (see
    // `virtual_input.rs`); both are restart-only (see `reload.rs`).
    state.startup_virtual_input = loaded.virtual_input;
    state.virtual_input_binds = loaded.virtual_input_binds;
    state.animation = loaded.animation;
    state.accessibility = loaded.accessibility;
    state.scroll_binds.step = loaded.scroll_step;
    state.switcher.settings = loaded.switcher.clone();
    state.gestures.config = loaded.gestures;
    // Advertised once here, never mid-session (see `gesture/client.rs`); the
    // live `Option` is what reload diffs the file against.
    gesture::init_client_gestures(&mut state, loaded.client_gestures);
    virtual_input::init(&mut state, loaded.virtual_input);
    if xwayland {
        #[cfg(feature = "xwayland")]
        match xwayland::start(state.loop_handle.clone(), &mut state) {
            Ok(display_number) => {
                tracing::info!(
                    display = display_number,
                    "XWayland server starting; X11 clients can connect once it is ready"
                );
            }
            Err(error @ xwayland::StartError::Spawn(_)) => {
                // The whole `StartError`, not just its io cause: a bare "No
                // such file or directory" does not say *which* file, and the
                // usual cause is a login whose `PATH` lacks the binary --
                // hence the `PATH` searched, too (once, on this path only).
                tracing::error!(
                    %error,
                    path = %std::env::var_os("PATH").unwrap_or_default().to_string_lossy(),
                    "XWayland was requested but the server could not be started; \
                     continuing Wayland-only -- X11 applications will not run"
                );
            }
            Err(error @ xwayland::StartError::Insert(_)) => return Err(error.into()),
        }
        #[cfg(not(feature = "xwayland"))]
        tracing::warn!(
            "XWayland was requested (--xwayland or [xwayland] enabled) but this build \
             has no xwayland support (Cargo feature `xwayland`); continuing Wayland-only"
        );
    }

    // Order matters, and it's load-bearing, not incidental: `--nested`
    // connects to the *host* compositor via the caller's own WAYLAND_DISPLAY
    // (nested::init reads it via Connection::connect_to_env). That has to
    // happen before the set_var below replaces it with scoot's own socket
    // name for its own children -- reorder these and nested::init would
    // silently connect scoot to itself instead of its host, with no error
    // anywhere (this project has a documented history of exactly this shape
    // of bug: something quietly wrong because of missing flush or missing
    // ordering, not a crash). ipc::init has no such constraint; it's grouped
    // here only because it's the other one-time setup step.
    if options.nested {
        // Defense in depth behind the bind-time exclusion (`State::new`
        // never binds the host's own name, and skips every other live
        // socket): if this session somehow still bound the host's name,
        // `nested::init` would connect to itself and die only at the 10 s
        // registry timeout, having already unlinked the host socket. Fail
        // fast instead, naming the socket.
        if let Some(host) = wayland_accept::WaylandListener::host_excluded_name()
            && host == state.socket_name
        {
            return Err(format!(
                "nested: this session bound the host compositor's own socket `{}`; \
                 refusing to connect to itself",
                host.to_string_lossy()
            )
            .into());
        }
        nested::init(
            state.loop_handle.clone(),
            &mut state,
            options.width,
            options.height,
        )?;
    }
    ipc::init(&mut event_loop, &mut state, options.socket.clone())?;

    // Children reach both the compositor and its control socket through the
    // environment, so `scoot msg` works from inside the session too.
    //
    // Safety: `set_var` is unsound only if another thread could be reading
    // the environment concurrently. At this point in `run`, the event loop
    // hasn't started and no child process has been spawned yet, so this
    // process is still single-threaded and nothing else can observe a torn
    // read.
    unsafe {
        std::env::set_var("WAYLAND_DISPLAY", &state.socket_name);
        // The X display, iff our server is believed live (see
        // `xwayland/mod.rs`): `None` leaves `DISPLAY` untouched, so a
        // host-provided value under `--nested` survives an XWayland-off
        // session -- no clobber.
        if let Some(display) = state.xdisplay {
            std::env::set_var(xwayland::DISPLAY_ENV, xwayland::display_value(display));
        }
        if let Some(path) = &state.ipc_path {
            std::env::set_var(scoot_ipc::SOCKET_ENV, path);
        }
        // Who this session is, for the programs inside it: the portal
        // backend lookup (`XDG_CURRENT_DESKTOP` against `scoot-portals.conf`)
        // and the session-type/desktop readers (Qt, xdg-autostart) that no
        // protocol carries. Settled once here -- see `session_env` for the
        // ownership rules (unconditional vs fill-the-vacuum) -- and again
        // per child in `State::spawn`, which applies the same `resolve`
        // explicitly rather than relying on this inheritance.
        //
        // Read before `resolve` (not inline in its arguments): `var` returns
        // owned strings, and `resolve` borrows the kept values, so the
        // owners have to live somewhere past the call.
        let current_desktop = std::env::var(session_env::CURRENT_DESKTOP).ok();
        let session_type = std::env::var(session_env::SESSION_TYPE).ok();
        let session_desktop = std::env::var(session_env::SESSION_DESKTOP).ok();
        let session_env = session_env::resolve(
            current_desktop.as_deref(),
            session_type.as_deref(),
            session_desktop.as_deref(),
        );
        std::env::set_var(session_env::CURRENT_DESKTOP, session_env.current_desktop);
        std::env::set_var(session_env::SESSION_TYPE, session_env.session_type);
        std::env::set_var(session_env::SESSION_DESKTOP, session_env.session_desktop);
        // The cursor theme this compositor resolved, so a client that loads a
        // theme *itself* picks the same one. `wp-cursor-shape-v1` covers the
        // clients that ask the compositor to draw for them (see
        // `cursor/theme.rs`), but GTK3 and anything predating that protocol
        // still load their own -- and would otherwise take the session's
        // default while scoot drew a different theme's shapes, which is the
        // inconsistency the protocol exists to remove.
        //
        // Exported unconditionally rather than only when a theme was found:
        // `XCURSOR_THEME` names the theme scoot *would* use, and a client
        // that has one installed where scoot found none should still use it
        // rather than fall back to something else again.
        std::env::set_var("XCURSOR_THEME", state.cursor.theme().name());
        std::env::set_var("XCURSOR_SIZE", state.cursor.theme().size().to_string());
        // The look state this session reads, beside `XCURSOR_*`: only a
        // private session exports `SCOOT_LOOK_STATE`, to its direct children
        // (which is also how reloads resolve it, reading this same
        // environment). Systemd user units never see it -- it is not among
        // the variables `resources/scoot-session` imports -- so they always
        // act on the user state. A session on the user state strips an
        // inherited one instead, so a `--nested` session started inside a
        // private session's terminal does not follow its parent's private
        // dir.
        if let Some(dir) = &state.private_look_dir {
            std::env::set_var(scoot_look::state::STATE_ENV, dir);
        } else {
            std::env::remove_var(scoot_look::state::STATE_ENV);
        }
        // The look's default app configs (foot's colors, font and
        // padding) for the programs in this session, through the state
        // link so every apply reaches the next terminal: first in
        // `XDG_CONFIG_DIRS`, which an app searches only after the user's
        // own `XDG_CONFIG_HOME`, so a config of the user's still wins.
        let look_dir = state
            .private_look_dir
            .as_deref()
            .or(user_look_dir.as_deref());
        // The exact entry goes in `SCOOT_LOOK_XDG`, so a nested session
        // drops that one entry and nothing a user put there.
        let inherited = std::env::var_os(scoot_look::state::XDG_ENV);
        let existing = std::env::var_os("XDG_CONFIG_DIRS");
        if let Some((dirs, entry)) = look_dir.and_then(|dir| {
            scoot_look::state::config_dirs(dir, existing.as_deref(), inherited.as_deref())
        }) {
            std::env::set_var("XDG_CONFIG_DIRS", dirs);
            std::env::set_var(scoot_look::state::XDG_ENV, entry);
        }
    }

    // The SIGCHLD reaper, before the first spawn below: an exit between the
    // install and the first drain leaves no pending wakeup (its signal was
    // discarded or went elsewhere), and `install`'s synchronous drain is
    // what closes that race -- so the startup command must not run first.
    // Every later spawn (keybinding and IPC `spawn`) flows through the same
    // `State::spawn`, which is what tracks the pids this reaps.
    child_reaper::install(&event_loop.handle(), &mut state)?;

    // The SIGHUP reload trigger, next to the reaper: a HUP arriving before
    // this install keeps its default disposition and kills the session, so
    // this must not run after the first spawn either. Only the compositor
    // installs it -- `scoot msg` keeps the default meaning of HUP.
    sighup::install(&event_loop.handle())?;

    // The `[wallpaper]` section, handed to `scootbg apply-config` (see
    // `wallpaper.rs`): spawned, never waited on, so it costs startup one
    // fork/exec. Before `[autostart]`, so the wallpaper daemon starts as
    // early as anything else; spawn order promises nothing about which
    // client draws first.
    state.start_wallpaper(
        &loaded.wallpaper,
        wallpaper::profile_for(options.tty, options.nested),
    );

    // `[autostart]` first (the declared session baseline), then `--` (the
    // session script): both run through actions the session already knows
    // (`act` for the config entries, `spawn` for the one command), in the
    // same environment `--` has always had. The session starts unlocked, so
    // `act`'s lock gate passes here by construction; a non-`spawn` entry is
    // the user's choice (documented as such), and a config autostart plus a
    // script spawning the same bar yields two bars -- the same class as two
    // `spawn` binds, the user's composition to fix.
    for action in loaded.autostart {
        state.act(action);
    }

    if !options.command.is_empty() {
        let command = options.command.clone();
        state.spawn(&command);
    }

    tracing::info!(
        wayland = ?state.socket_name,
        ipc = ?state.ipc_path,
        renderer = %state.renderer,
        "scoot is up"
    );
    let loop_outcome = event_loop.run(None, &mut state, post_dispatch);
    // A clean return removes the private state, so per-display dirs never
    // accumulate: only a panic or a kill leaves one behind, and the next
    // session with that display name wipes and reseeds it at startup. This
    // runs whatever the loop reports, before the host-loss check below: a
    // nested session that lost its host still owns no state worth keeping.
    if let Some(dir) = state.private_look_dir.as_deref()
        && let Err(error) = scoot_look::state::remove_private_dir(dir)
    {
        tracing::warn!("{error}");
    }
    loop_outcome?;
    // A host-driven stop is clean at the loop level but a failure of the
    // session: without the host nothing presents and no input arrives, so
    // answering `Ok` here would report success for a session that lost its
    // display. Name the host connection rather than whatever calloop would
    // have said about the dead fd (see `nested::HostSource`).
    if state.host_loss.as_ref().is_some_and(|loss| loss.lost()) {
        return Err(
            "lost the connection to the host compositor, so the session stopped: \
             without it scoot can neither present nor take input"
                .into(),
        );
    }
    Ok(())
}

/// Runs once after every dispatch cycle, whatever woke the loop up.
///
/// Wayland events queue into each client's own outgoing buffer and stay there
/// until something flushes it, so every wakeup that queues one has to be
/// followed by a flush or the client never hears about it. Doing that per call
/// site is a discipline to remember at every future one, and the one that was
/// missed is exactly the bug this exists for: `tty/mod.rs`'s libinput callback
/// (and `nested_dispatch.rs`'s host-forwarded equivalent) hands a real
/// keystroke to `input::key`, which queues a `wl_keyboard.key` for the focused
/// client and nothing else -- a keystroke does not mark the screen dirty, so
/// `render()` (which would have flushed at the end) early-returns on
/// `!needs_render`, and the frame timer has already dropped itself on a quiet
/// screen. The keystroke then sat in the buffer until some unrelated wakeup --
/// mouse motion, another client's traffic, an IPC request -- happened to flush
/// it, which was measured at seconds on real `--tty` hardware.
///
/// Here it is structural instead: anything queued during a wakeup goes out at
/// the end of that same wakeup, for every backend, whatever queued it.
///
/// The three flush sites that predate this one all stay, and none of them is
/// redundant work: each flushes *earlier within its own wakeup* than this does
/// -- `state.rs`'s wayland display source before the loop moves on to another
/// source, `headless.rs`'s `render()` after a frame's frame-callbacks, and
/// `ipc/connection.rs`'s `step()` before a reply's own round trip can race it
/// -- and a flush with nothing queued costs no syscall at all (see below), so
/// the overlap is free. What is now stale is only the *justification* written
/// at two of them ("nothing else flushes until..."): something else does now,
/// just later.
///
/// Cost, because this runs on every wakeup including the busiest ones (a
/// libinput motion event, an IPC message, a DRM vblank): with nothing queued,
/// `flush_clients` takes one mutex, walks the client list, and for each client
/// runs `BufferedSocket::flush`, whose write loop is `while written <
/// bytes.len()` over an empty buffer -- zero syscalls, just bookkeeping
/// (verified in wayland-backend 0.3.17's `rs/socket.rs` and
/// `rs/server_impl/handle.rs`). So it is O(clients) of pointer arithmetic per
/// wakeup, and -- the part that matters for idle CPU -- `EventLoop::run(None,
/// ..)` blocks in `dispatch` until a source is actually ready
/// (`loop_logic.rs`: `while !stop { dispatch(timeout)?; cb(data); }`), so an
/// idle compositor has no wakeups and therefore no flushes.
///
/// With something actually queued, the cost is one `send()` per client that
/// has data waiting, once per wakeup rather than once per frame tick -- e.g.
/// a real pointer-motion flood measures as ~5.8x more wakeups on the client
/// side and a real, small, accepted compositor-side cost (~0.6% of one core
/// at realistic mouse rates); see `https://linear.app/yackey-labs/document/milestone-11-flush-a-real-keystroke-to-the-client-without-waiting-2c0d86d19ea9` for the measured
/// numbers and methodology, not the paraphrase.
///
/// Errors are dropped deliberately, matching every other flush site here: the
/// only thing this can report is one client's socket refusing its bytes, which
/// is that client's problem -- wayland-backend already swallows the per-client
/// error internally (`flush(None)` does `let _ = client.flush()` per client and
/// returns `Ok`), so there is nothing actionable left to propagate.
/// Seeds `$XDG_RUNTIME_DIR/scoot-look-<display>/` from the user state and
/// returns it, or `None` (the session shares the user state) with a warning
/// logged. Startup never fails over a look: a missing runtime dir, an
/// unnameable display or an unwritable private dir degrades to the user
/// state loudly rather than refusing the session. A `--tty` or `--nested`
/// session never reaches this (it shares the user state); a private one
/// that degrades this way warns, because its swaps then touch the user's
/// choice -- exactly what the private state exists to avoid.
///
/// The seed copies `look.json` byte for byte and replicates the `look`
/// link (resolved to absolute when relative, so it names the same directory
/// from the private dir) and never writes the user dir, so a headless test
/// session's later swaps leave the user's choice byte-identical.
///
/// `socket_name` is the Wayland socket `State::new` bound (`wayland-1`
/// onward), which is why the display -- and only the display -- can name a
/// per-display dir: nothing earlier in startup knows it.
fn settle_private_look(socket_name: &OsStr, user_dir: Option<&Path>) -> Option<PathBuf> {
    let degraded = |reason: &str| {
        tracing::warn!(
            "{reason}; this session shares the user look state, and its swaps will touch it"
        );
        None
    };
    let dir = match look_layer::private_state_dir(
        std::env::var_os("XDG_RUNTIME_DIR").as_deref(),
        socket_name,
    ) {
        Ok(dir) => dir,
        Err(error) => return degraded(&error),
    };
    // No user dir at all (no home resolves): an empty private state still
    // isolates, so create it rather than sharing nothing in particular.
    let Some(user) = user_dir else {
        return match scoot_look::state::prepare_private_dir(&dir) {
            Ok(()) => Some(dir),
            Err(error) => degraded(&error),
        };
    };
    match scoot_look::state::seed_private(user, &dir) {
        Ok(notes) => {
            for note in notes {
                tracing::info!("{note}");
            }
            Some(dir)
        }
        Err(error) => degraded(&error),
    }
}

/// Logs a startup link repair: a heal names what moved (a crash recovered),
/// a refusal names why, and the steady states stay silent (a missing record
/// with no link is the default install, not news).
fn log_link_repair(outcome: Result<scoot_look::state::LinkRepair, String>) {
    match outcome {
        Ok(scoot_look::state::LinkRepair::Consistent) => {}
        Ok(scoot_look::state::LinkRepair::Healed(note)) => tracing::warn!("{note}"),
        Ok(scoot_look::state::LinkRepair::Skipped(_)) => {}
        Err(error) => tracing::warn!("{error}"),
    }
}

/// The size a `--headless`/`--nested` output named `name` is created at:
/// its `[[outputs]]` entry's `mode` when it has one, else `--width` by
/// `--height`. A parsed mode is two positive `u16`s, so it is always inside
/// the `1..=MAX_OUTPUT_DIMENSION` range the flags are held to.
fn headless_size(state: &State, name: &str, options: &CompositorOptions) -> (i32, i32) {
    state
        .output_entries
        .mode_for(name)
        .map_or((options.width, options.height), |(width, height)| {
            (i32::from(width), i32::from(height))
        })
}

fn post_dispatch(state: &mut State) {
    let _ = state.display_handle.flush_clients();
}

/// Color only when a human is actually looking at a terminal.
///
/// `tracing_subscriber::fmt()` writes to stdout with ANSI on unconditionally
/// -- it never asks whether stdout is a terminal -- so every redirected or
/// piped capture used to arrive full of escape sequences. That is not
/// cosmetic here: this project's own hardware runbook captures logs with
/// `2>&1 | tee /tmp/fx/tty-auto.log` (`Asahi.md:278`), and a pipe is never a
/// terminal, so the canonical evidence path was the polluted one. It bit
/// `scripts/tty-tier-bench.sh`, which read the tier from
/// `scanout="gpu"` in a redirected log and silently matched nothing, because
/// what is really in the bytes is `scanout\x1b[0m\x1b[2m=\x1b[0m"gpu"`.
///
/// `stdout`, not `stderr`, because that is where `tracing_subscriber::fmt()`
/// writes by default; if the writer is ever pointed elsewhere, this has to
/// follow it or the gate silently tests the wrong file descriptor.
///
/// Guarded by `scripts/smoke-test.sh`, which redirects the compositor's
/// stdout to a file and asserts the file contains no escapes, rather than by
/// a unit test: in-process, the assertion could only say that the test
/// runner's own captured stdout is not a terminal, which measures nextest.
/// The regression is only observable from outside the process.
fn init_logging() {
    use std::io::IsTerminal;

    // The Smithay drm-compositor target is capped at `warn`: its only
    // `info!` at the pinned rev is the per-frame "failed to test cursor
    // plane state" on hardware whose kernel refuses the cursor TEST
    // (virtio-gpu does, every frame with damage), which would otherwise log
    // a line per frame indefinitely. Nothing else in that target logs at
    // `info`, so nothing else is lost -- and `RUST_LOG` still overrides all
    // of this per the usual `EnvFilter` rules when bringup needs the line
    // back (`RUST_LOG=info,smithay::backend::drm::compositor=info`).
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        tracing_subscriber::EnvFilter::new("info,smithay::backend::drm::compositor=warn")
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(std::io::stdout().is_terminal())
        .init();
}
