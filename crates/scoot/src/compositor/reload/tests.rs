//! Serving `Request::Reload` against a live `State`: what applies, what
//! refuses, and what a failed reload leaves behind.
//!
//! The unknown-request half of the wire contract (an older server meeting a
//! new `reload` client with an error, not a kill) is pinned in
//! `scoot-ipc/tests/wire.rs` and in `connection`'s decode-failure arm, not
//! here: by the time `handle_request` runs, the request has decoded.
//!
//! The two held-key pins live in `input/tests.rs` next to the
//! `suppressed_keys` mechanism they exercise (they need `resolve_combo`,
//! which is private to `input`); the `--tty` VT-guard pin for a live table
//! is impossible without hardware, so it is pinned purely through
//! `keybindings_for` below instead.

use std::fs;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use scoot_core::{Action, Config, Event, Horizontal, OutputId, WindowId, WindowInfo};
use scoot_ipc::{Request, Response};
use smithay::reexports::calloop::EventLoop;
use smithay::reexports::wayland_server::Display;
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1, ext_session_lock_v1,
};

use super::{ScaleReload, autostart_delta, field, output_refusals, scale_reload};
use crate::cli::{RendererKind, RendererRequest};
use crate::compositor::config;
use crate::compositor::decorations::{Appearance, Color};
use crate::compositor::gesture::{GestureConfig, HorizontalMode, Route, VerticalMode};
use crate::compositor::headless;
use crate::compositor::keybindings::{BindFlags, Bound, Keybindings, Modifiers};
use crate::compositor::output_config::EntriesDiff;
use crate::compositor::rounded::mask::CornerProfile;
use crate::compositor::state::State;
use crate::compositor::test_support::{
    Harness, assert_marker_never_appears, locker, marker_path, test_renderer, touch_entry,
    wait_for, wait_for_marker,
};

const CANVAS: i32 = 200;

/// A live `State` on a headless backend with `config_path` pointed at a
/// temp file holding `contents` -- the shape `input/tests.rs` builds its
/// `State` in, minus the clients (no test here needs one).
struct Fixture {
    state: State,
    path: PathBuf,
    _dir: tempfile::TempDir,
    event_loop: EventLoop<'static, State>,
}

impl Fixture {
    fn with_config(contents: &str) -> Self {
        Self::with_config_scale_size(contents, 1.0, CANVAS, CANVAS)
    }

    /// [`with_config`] starting at `scale` on a `width`x`height` output --
    /// what a session whose config already asked for that scale starts with,
    /// rather than the scale-1.0 square every other test assumes.
    fn with_config_scale_size(contents: &str, scale: f64, width: i32, height: i32) -> Self {
        let mut event_loop: EventLoop<'static, State> =
            EventLoop::try_new().expect("an event loop");
        let display: Display<State> = Display::new().expect("a wayland display");
        let mut state = State::new(
            &mut event_loop,
            display,
            Config::default(),
            Keybindings::default(),
            Appearance::default(),
            scale,
            test_renderer(),
        )
        .expect("a compositor state with a wayland socket");
        headless::init(&mut state, width, height).expect("a headless backend");

        let dir = tempfile::tempdir().expect("a temp dir");
        let path = dir.path().join("config.toml");
        fs::write(&path, contents).expect("a config file");
        state.config_path = Some(path.clone());
        // Quiet the render the startup `apply` requested, so `needs_render`
        // below witnesses the reload's own `apply` and nothing else.
        state.needs_render = false;
        state.scene_dirty = false;
        Self {
            state,
            path,
            _dir: dir,
            event_loop,
        }
    }

    fn rewrite(&self, contents: &str) {
        fs::write(&self.path, contents).expect("a rewritten config file");
    }

    fn reload(&mut self) -> Response {
        self.state.handle_request(Request::Reload)
    }

    /// Runs the event loop until the cursor worker's answer lands (or a
    /// bound passes): cursor bitmaps arrive asynchronously since the build
    /// moved off the loop thread, so a test that asserts on rebuilt pixels
    /// settles first and a test that asserts on stored values needs nothing.
    fn settle_cursor(&mut self, theme: &str, size: u32) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.state.cursor.theme().name() != theme || self.state.cursor.theme().size() != size
        {
            assert!(
                Instant::now() < deadline,
                "the cursor worker never answered"
            );
            self.event_loop
                .dispatch(Some(Duration::from_millis(25)), &mut self.state)
                .expect("a compositor dispatch");
        }
    }
}

fn applied(response: &Response) -> &[String] {
    match response {
        Response::Reloaded { applied, .. } => applied,
        other => panic!("expected a reload report, got {other:?}"),
    }
}

fn refused(response: &Response) -> &[String] {
    match response {
        Response::Reloaded { refused, .. } => refused,
        other => panic!("expected a reload report, got {other:?}"),
    }
}

fn refused_names(response: &Response) -> Vec<&str> {
    refused(response)
        .iter()
        .map(|entry| entry.split(' ').next().expect("a field name"))
        .collect()
}

#[test]
fn reload_applies_gap_appearance_and_binds_and_lists_them() {
    let mut fixture = Fixture::with_config("");
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty() && refused(&response).is_empty(),
        "an empty file agrees with the defaults it produced: {response:?}"
    );

    fixture.rewrite(
        r##"
        [layout]
        gap = 20

        [appearance]
        background_color = "#ff0000"
        corner_radius = 12

        [binds]
        "super+n" = "focus-column right"
        "##,
    );
    let response = fixture.reload();
    for name in [
        field::GAP,
        field::BACKGROUND,
        field::CORNER_RADIUS,
        field::BINDS,
    ] {
        assert!(
            applied(&response).contains(&name.to_owned()),
            "{name} was not reported applied: {response:?}"
        );
    }
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    assert_eq!(fixture.state.world.config().gap, 20);
    assert_eq!(
        fixture.state.appearance.background_color,
        Color::parse("#ff0000").expect("a parsable color")
    );
    assert_eq!(fixture.state.appearance.corner_radius, 12);
    assert_eq!(
        fixture.state.keybindings.match_key(
            crate::compositor::input::keysym_named("n").expect("a named key"),
            Modifiers {
                super_: true,
                ..Modifiers::default()
            }
        ),
        Some((
            Bound::Action(Action::FocusColumn(Horizontal::Right)),
            BindFlags::default(),
        )),
        "the reloaded bind does not fire"
    );
    assert!(
        fixture.state.needs_render,
        "a visible change reloaded without requesting a render"
    );
}

/// A reload that only changes which binds were skipped still reports
/// `binds` as applied: the effective table is unchanged, but the `binds`
/// reply (and its skipped list) changed, so silence would be a lie. The
/// skipped list rides with the table on every swap, and an identical
/// reload still reports nothing.
#[test]
fn a_reload_that_only_changes_skipped_binds_reports_binds_applied() {
    let mut fixture = Fixture::with_config("[binds]\n\"super+notakey\" = \"close\"\n");
    let response = fixture.reload();
    assert!(
        applied(&response).contains(&field::BINDS.to_owned()),
        "a newly-skipped bind must report binds as applied: {response:?}"
    );
    assert_eq!(fixture.state.skipped_binds.len(), 1);
    assert_eq!(fixture.state.skipped_binds[0].bind, "super+notakey");

    // The same file again: nothing differed, so nothing reports.
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty() && refused(&response).is_empty(),
        "an identical reload changed nothing it was asked to: {response:?}"
    );

    // A different broken bind: the table still matches, but the skipped
    // list does not -- applied again, and swapped in.
    fixture.rewrite("[binds]\n\"super+alsonotakey\" = \"close\"\n");
    let response = fixture.reload();
    assert!(
        applied(&response).contains(&field::BINDS.to_owned()),
        "a changed skipped list must report binds as applied: {response:?}"
    );
    assert_eq!(fixture.state.skipped_binds.len(), 1);
    assert_eq!(fixture.state.skipped_binds[0].bind, "super+alsonotakey");
}

/// `focus_ring_inactive_width` is an `[appearance]` field like the others:
/// applied live, reported under its own name, a redraw requested, and a
/// second reload of the same file silent. Unsetting it again follows the
/// active width, and the active width alone moving drags an unset inactive
/// width with it (one effective thickness, reported through the field that
/// actually changed in the file).
#[test]
fn reload_applies_the_inactive_ring_width_live() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    assert_eq!(fixture.state.appearance.ring_width(false), 3);

    fixture.rewrite(
        "[layout]\ngap = 20\n\n[appearance]\nfocus_ring_width = 4\nfocus_ring_inactive_width = 1\n",
    );
    let response = fixture.reload();
    for name in [field::RING_WIDTH, field::RING_INACTIVE_WIDTH] {
        assert!(
            applied(&response).contains(&name.to_owned()),
            "{name} was not reported applied: {response:?}"
        );
    }
    assert_eq!(fixture.state.appearance.focus_ring_width, 4);
    assert_eq!(fixture.state.appearance.focus_ring_inactive_width, Some(1));
    assert!(
        fixture.state.needs_render,
        "a changed ring width reloaded without requesting a render"
    );

    // Same file again: nothing to report.
    fixture.state.needs_render = false;
    let response = fixture.reload();
    assert!(applied(&response).is_empty(), "{response:?}");

    // Only the inactive width moves: it alone is reported and redraws.
    fixture.rewrite(
        "[layout]\ngap = 20\n\n[appearance]\nfocus_ring_width = 4\nfocus_ring_inactive_width = 0\n",
    );
    let response = fixture.reload();
    assert_eq!(applied(&response), [field::RING_INACTIVE_WIDTH.to_owned()]);
    assert_eq!(fixture.state.appearance.ring_width(false), 0);
    assert_eq!(fixture.state.appearance.ring_width(true), 4);
    assert!(fixture.state.needs_render);

    // Unset again: back to following the active width.
    fixture.rewrite("[layout]\ngap = 20\n\n[appearance]\nfocus_ring_width = 4\n");
    let response = fixture.reload();
    assert_eq!(applied(&response), [field::RING_INACTIVE_WIDTH.to_owned()]);
    assert_eq!(fixture.state.appearance.ring_width(false), 4);
}

#[test]
fn reload_applies_column_widths_scale_and_refuses_restart_fields() {
    let mut fixture = Fixture::with_config("");
    // As if the session had started with this `[renderer]` value: the
    // reload diffs request against request, so an unchanged file stays
    // silent here.
    fixture.state.startup_renderer_request = Some(RendererRequest::Cpu);
    fixture.rewrite(
        r#"
        [layout]
        gap = 12
        column_widths = [0.25, 0.75]
        default_column_width = 0

        [output]
        scale = 2.0

        [renderer]
        backend = "cpu"

        [tty]
        gpu = "/dev/dri/card9"

        [autostart]
        commands = ["quit"]

        [binds]
        "super+n" = "close"
        "#,
    );
    let response = fixture.reload();
    // `gap = 12` is the running default, `backend = "cpu"` is the running
    // renderer: agreeing fields stay silent in both lists. `scale = 2.0`
    // applies live now (Phase 3), alongside the widths and the new bind.
    // `quit` is the non-spawn autostart refusal (Phase 4 runs only new
    // spawns, and never a quit); the gpu refusal names restart (Phase 5-6).
    assert_eq!(
        applied(&response),
        &[
            field::COLUMN_WIDTHS.to_owned(),
            field::DEFAULT_COLUMN_WIDTH.to_owned(),
            field::SCALE.to_owned(),
            field::BINDS.to_owned(),
        ],
        "the width and scale fields should apply alongside the new bind: {response:?}"
    );
    for name in [field::GPU, field::AUTOSTART] {
        assert!(
            refused_names(&response).contains(&name),
            "{name} was not refused: {response:?}"
        );
    }
    let gpu = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::GPU))
        .expect("the gpu refusal");
    assert!(
        gpu.contains("takes effect on restart"),
        "the gpu refusal should name restart: {gpu}"
    );
    let autostart = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::AUTOSTART))
        .expect("the autostart refusal");
    assert!(
        autostart.contains("Quit"),
        "the non-spawn autostart entry should be refused by name: {autostart}"
    );
    assert_eq!(fixture.state.world.config().gap, 12);
    assert_eq!(fixture.state.world.config().column_widths, vec![0.25, 0.75]);
    assert_eq!(fixture.state.world.config().default_column_width, 0);
    assert_eq!(fixture.state.default_scale, 2.0);
    assert_eq!(
        fixture
            .state
            .outputs
            .primary()
            .expect("an output")
            .current_scale()
            .integer_scale(),
        2
    );
    assert!(
        fixture.state.needs_render,
        "a width change reloaded without requesting a render"
    );
}

#[test]
fn reload_refuses_an_xwayland_flip_with_restart_named() {
    // The X server starts once at startup (or never): flipping the knob in
    // the file cannot start or stop one, so the reload refuses -- while an
    // agreeing file stays silent in both lists. The fixture never asked
    // (its snapshot is off), so `enabled = true` is the flip and the bare
    // file is the agreement.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[xwayland]\nenabled = true\n");
    let response = fixture.reload();
    let xwayland = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::XWAYLAND))
        .expect("the xwayland refusal");
    assert!(
        xwayland.contains("takes effect on restart"),
        "the xwayland refusal should name restart: {xwayland}"
    );

    fixture.rewrite("");
    let response = fixture.reload();
    assert!(
        !refused_names(&response).contains(&field::XWAYLAND),
        "an agreeing xwayland knob should stay silent: {response:?}"
    );
}

#[test]
fn reload_refuses_a_virtual_input_flip_with_restart_named() {
    // The globals are advertised once at startup (or never): flipping the
    // knob in the file can neither advertise nor un-advertise them, so the
    // reload refuses -- while an agreeing file stays silent in both lists.
    // The fixture never asked (its snapshot is off), so `enabled = true`
    // is the flip and the bare file is the agreement.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[virtual_input]\nenabled = true\n");
    let response = fixture.reload();
    let virtual_input = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::VIRTUAL_INPUT))
        .expect("the virtual-input refusal");
    assert!(
        virtual_input.contains("takes effect on restart"),
        "the virtual-input refusal should name restart: {virtual_input}"
    );

    fixture.rewrite("");
    let response = fixture.reload();
    assert!(
        !refused_names(&response).contains(&field::VIRTUAL_INPUT),
        "an agreeing virtual-input knob should stay silent: {response:?}"
    );
}

#[test]
fn reload_refuses_a_client_gestures_flip_with_restart_named() {
    // The global is advertised once at startup (or never): the file can
    // neither advertise nor withdraw it mid-session, so the reload refuses a
    // disagreement -- both ways -- and stays silent on an agreeing file. The
    // rest of `[gestures]` still applies live beside the refusal.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[gestures]\nclient_gestures = true\nnatural = false\n");
    let response = fixture.reload();
    let refusal = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::GESTURES_CLIENT_GESTURES))
        .expect("the client_gestures refusal");
    assert!(
        refusal.contains("takes effect on restart"),
        "the refusal should name restart: {refusal}"
    );
    assert!(
        applied(&response)
            .iter()
            .any(|name| name == field::GESTURES_NATURAL),
        "the live keys still apply beside the refusal: {response:?}"
    );
    assert!(
        fixture.state.client_gestures.is_none(),
        "a refused reload must not create the global"
    );

    fixture.rewrite("");
    let response = fixture.reload();
    assert!(
        !refused_names(&response).contains(&field::GESTURES_CLIENT_GESTURES),
        "an agreeing file should stay silent: {response:?}"
    );

    // A session that did advertise it refuses the file that drops it.
    crate::compositor::gesture::init_client_gestures(&mut fixture.state, true);
    let response = fixture.reload();
    assert!(
        refused_names(&response).contains(&field::GESTURES_CLIENT_GESTURES),
        "withdrawing the global is refused too: {response:?}"
    );
    fixture.rewrite("[gestures]\nclient_gestures = true\n");
    let response = fixture.reload();
    assert!(
        !refused_names(&response).contains(&field::GESTURES_CLIENT_GESTURES),
        "an agreeing file should stay silent: {response:?}"
    );
}

#[test]
fn reload_refuses_a_virtual_binds_flip_with_restart_named() {
    // The bind gate is fixed at startup with the globals: flipping it in
    // the file changes what a connected remote may do without restarting,
    // so the reload refuses under its own name -- while an agreeing file
    // stays silent in both lists. The fixture never asked (off), so
    // `binds = true` is the flip and the bare file is the agreement.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[virtual_input]\nenabled = true\nbinds = true\n");
    let response = fixture.reload();
    let refused = refused(&response);
    let binds = refused
        .iter()
        .find(|entry| entry.starts_with(field::VIRTUAL_INPUT_BINDS))
        .expect("the virtual-binds refusal");
    assert!(
        binds.contains("takes effect on restart"),
        "the virtual-binds refusal should name restart: {binds}"
    );

    fixture.rewrite("");
    let response = fixture.reload();
    assert!(
        !refused_names(&response).contains(&field::VIRTUAL_INPUT_BINDS),
        "an agreeing virtual-binds knob should stay silent: {response:?}"
    );
}

#[test]
fn reload_applies_output_scale_and_halves_the_logical_geometry() {
    // The Phase 3 pin: `scale = 2.0` moves from the file into the live
    // session under its own applied name, the precomputed integer follows,
    // the 200px headless canvas becomes a 100x100 logical desktop, and the
    // core lays out against the halved area -- with a render requested.
    let mut fixture = Fixture::with_config("");
    // A mapped window, so the arrangement the reload recomputes is a real
    // one, not an empty session's.
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(1),
        info: WindowInfo::default(),
        output: None,
        focus: true,
    });
    let before = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the opened window is placed")
        .rect
        .w;

    fixture.rewrite("[output]\nscale = 2.0\n");
    fixture.state.needs_render = false;
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::SCALE.to_owned()],
        "the new scale should apply: {response:?}"
    );
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    assert_eq!(fixture.state.default_scale, 2.0);
    assert_eq!(
        fixture
            .state
            .outputs
            .primary()
            .expect("an output")
            .current_scale()
            .integer_scale(),
        2
    );
    let output = fixture
        .state
        .outputs
        .primary()
        .expect("the headless output")
        .clone();
    let geometry = fixture
        .state
        .space
        .output_geometry(&output)
        .expect("the mapped output's geometry");
    assert_eq!(
        (geometry.size.w, geometry.size.h),
        (CANVAS / 2, CANVAS / 2),
        "the logical desktop should halve at scale 2"
    );
    let usable = fixture.state.world.usable_areas();
    assert_eq!(usable.len(), 1, "one output, one usable area");
    assert_eq!(
        (usable[0].w, usable[0].h),
        (CANVAS / 2, CANVAS / 2),
        "the core should lay out against the halved area"
    );
    let after = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the window is still placed")
        .rect
        .w;
    assert!(
        after < before,
        "the mapped window should relayout into the smaller desktop: {before} -> {after}"
    );
    assert!(
        fixture.state.needs_render,
        "a scale change reloaded without requesting a render"
    );
}

/// The ticket's pin (`usable-area-shrinks-after-rescale`): 1280 / 1.5 is
/// 853.33, so the `Space` geometry (`ceil`, what `OutputAdded` files at
/// startup) is 854 wide while the layer map's non-exclusive zone (`round`)
/// is 853. A session started at 1.0 and reloaded to 1.5 must file what a
/// session started at 1.5 files: `usable` == `rect` == 854x480, with no bar
/// mapped.
#[test]
fn a_fractional_scale_reload_files_the_startup_usable_area() {
    const WIDTH: i32 = 1280;
    const HEIGHT: i32 = 720;
    const SCALE: &str = "[output]\nscale = 1.5\n";

    fn geometry_and_usable(fixture: &Fixture) -> ((i32, i32), (i32, i32)) {
        let output = fixture
            .state
            .outputs
            .primary()
            .expect("the headless output")
            .clone();
        let geometry = fixture
            .state
            .space
            .output_geometry(&output)
            .expect("the mapped output's geometry");
        let usable = fixture.state.world.usable_areas();
        assert_eq!(usable.len(), 1, "one output, one usable area");
        (
            (geometry.size.w, geometry.size.h),
            (usable[0].w, usable[0].h),
        )
    }

    // A session started at the new scale: `OutputAdded` files the `ceil`
    // geometry before any zone exists, so the two agree.
    let started = Fixture::with_config_scale_size(SCALE, 1.5, WIDTH, HEIGHT);
    let (started_rect, started_usable) = geometry_and_usable(&started);
    assert_eq!(started_rect, (854, 480), "the ceil geometry at 1.5");
    assert_eq!(
        started_usable, started_rect,
        "a fresh session reports usable == rect"
    );

    // Started at 1.0, then reloaded to 1.5: the reload path must file the
    // same rectangles, not the layer map's rounded zone.
    let mut reloaded = Fixture::with_config_scale_size("", 1.0, WIDTH, HEIGHT);
    reloaded.rewrite(SCALE);
    let response = reloaded.reload();
    assert_eq!(
        applied(&response),
        &[field::SCALE.to_owned()],
        "the new scale should apply: {response:?}"
    );
    let (reloaded_rect, reloaded_usable) = geometry_and_usable(&reloaded);
    assert_eq!(
        (reloaded_rect, reloaded_usable),
        (started_rect, started_usable),
        "the reload must file what startup files"
    );
}

#[test]
fn a_second_scale_reload_reports_nothing() {
    // The snapshot rule for the scale pair: the first reload stores exactly
    // what it compared (`output_scale` plus its integer), so the second
    // diffs against what the first applied rather than re-reporting it.
    let mut fixture = Fixture::with_config("[output]\nscale = 2.0\n");
    let first = fixture.reload();
    assert_eq!(
        applied(&first),
        &[field::SCALE.to_owned()],
        "the first reload should apply the scale: {first:?}"
    );
    fixture.state.needs_render = false;
    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "the second reload changed nothing it was asked to -- and says so: {second:?}"
    );
    assert!(
        !fixture.state.needs_render,
        "an idempotent second reload must not request a render"
    );
}

#[test]
fn an_out_of_range_scale_applies_as_its_clamped_self() {
    // Invalid values are clamped per the existing parse rules
    // (`into_scale`), never refused: the file asked for 100, the session
    // runs the 4.0 it clamps to, and says applied.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[output]\nscale = 100.0\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::SCALE.to_owned()],
        "the clamped scale should apply: {response:?}"
    );
    assert!(
        refused(&response).is_empty(),
        "clamping is not a refusal: {response:?}"
    );
    assert_eq!(
        fixture.state.default_scale,
        crate::compositor::output_scale::MAX_SCALE
    );
    assert_eq!(
        fixture
            .state
            .outputs
            .primary()
            .expect("an output")
            .current_scale()
            .integer_scale(),
        4
    );
}

#[test]
fn a_non_finite_scale_falls_back_to_one_silently() {
    // TOML can spell `nan`; it resolves to 1.0 like its absence would, so a
    // session already at 1.0 agrees with it in both lists.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[output]\nscale = nan\n");
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty() && refused(&response).is_empty(),
        "a non-finite scale agreeing with the live 1.0 says nothing: {response:?}"
    );
    assert_eq!(fixture.state.default_scale, 1.0);
}

#[test]
fn scale_reloads_round_trip_through_fractional_and_back() {
    // Fractional to integer to fractional, back to back with no settle in
    // between: every step reports applied against the live value the
    // previous step stored, and the integer companion tracks the `ceil`.
    let mut fixture = Fixture::with_config("");
    for (text, scale, integer) in [
        ("[output]\nscale = 1.5\n", 1.5, 2),
        ("[output]\nscale = 2.0\n", 2.0, 2),
        ("[output]\nscale = 1.5\n", 1.5, 2),
        ("[output]\nscale = 1.0\n", 1.0, 1),
    ] {
        fixture.rewrite(text);
        let response = fixture.reload();
        assert_eq!(
            applied(&response),
            &[field::SCALE.to_owned()],
            "each rescale should apply: {response:?}"
        );
        assert_eq!(fixture.state.default_scale, scale);
        assert_eq!(
            fixture
                .state
                .outputs
                .primary()
                .expect("an output")
                .current_scale()
                .integer_scale(),
            integer
        );
    }
    fixture.state.needs_render = false;
    let settled = fixture.reload();
    assert!(
        applied(&settled).is_empty() && refused(&settled).is_empty(),
        "the round trip should settle silently: {settled:?}"
    );
    assert!(!fixture.state.needs_render);
}

#[test]
fn rescale_recompacts_outputs_like_a_fresh_session() {
    // Review follow-up pin: two 200px outputs at scale 1 sit at x=0 and
    // x=200. A reload to 2.0 must recompact them to x=0 and x=100 -- what a
    // session started at 2.0 builds -- not preserve x=200 behind a gap, and
    // the trip back to 1.0 must not overlap. A window on the second output
    // follows it both ways.
    let mut fixture = Fixture::with_config("");
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(1),
        info: WindowInfo::default(),
        output: Some(second),
        focus: true,
    });
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));
    assert_eq!(origin_of(&fixture.state, second), (CANVAS, 0));
    let placed = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the opened window is placed")
        .rect;
    assert!(
        placed.x >= CANVAS,
        "the window should open on the second output: {placed:?}"
    );

    fixture.rewrite("[output]\nscale = 2.0\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::SCALE.to_owned()],
        "the rescale should apply: {response:?}"
    );
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));
    assert_eq!(
        origin_of(&fixture.state, second),
        (CANVAS / 2, 0),
        "the second output should recompact against the first, like a fresh session at 2.0"
    );
    let moved = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the window is still placed")
        .rect;
    assert!(
        (CANVAS / 2..CANVAS).contains(&moved.x),
        "the window should follow the second output into its new area: {moved:?}"
    );

    fixture.rewrite("[output]\nscale = 1.0\n");
    let back = fixture.reload();
    assert_eq!(
        applied(&back),
        &[field::SCALE.to_owned()],
        "the trip back should apply too: {back:?}"
    );
    assert_eq!(
        origin_of(&fixture.state, second),
        (CANVAS, 0),
        "the trip back must not leave the outputs overlapping"
    );
    let home = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the window is still placed")
        .rect;
    assert!(
        home.x >= CANVAS,
        "the window should follow the second output home: {home:?}"
    );
}

/// Where the `Space` puts `id`'s output -- the position a recompact moves.
fn origin_of(state: &State, id: OutputId) -> (i32, i32) {
    let output = state.outputs.get(id).expect("a known output");
    let geometry = state
        .space
        .output_geometry(output)
        .expect("a mapped output's geometry");
    (geometry.loc.x, geometry.loc.y)
}

#[test]
fn scale_reload_decides_apply_agree_and_nested_refusal() {
    // The pure decision pin: a change applies, an agreement stays silent,
    // and under `--nested` any change refuses (the host owns the scale).
    // Pure so the nested refusal pins without a host connection, which no
    // test harness can fake.
    assert_eq!(scale_reload(2.0, 1.0, false), ScaleReload::Apply);
    assert_eq!(scale_reload(1.5, 1.0, false), ScaleReload::Apply);
    assert_eq!(scale_reload(1.0, 1.0, false), ScaleReload::Agree);
    assert_eq!(scale_reload(2.0, 2.0, false), ScaleReload::Agree);
    assert_eq!(scale_reload(2.0, 1.0, true), ScaleReload::RefuseNested);
    assert_eq!(scale_reload(1.0, 1.0, true), ScaleReload::Agree);
}

#[test]
fn output_refusals_refuse_everything_nested_and_nothing_elsewhere() {
    let entries = EntriesDiff {
        scales: vec!["DP-1".to_owned()],
        modes: vec!["DP-1".to_owned(), "eDP-1".to_owned()],
        positions: vec!["DP-1".to_owned()],
    };
    let nested = output_refusals(&ScaleReload::RefuseNested, &entries, true);
    let names: Vec<&str> = nested
        .iter()
        .map(|refusal| refusal.split(' ').next().unwrap_or_default())
        .collect();
    assert_eq!(
        names,
        [
            "output.scale",
            "outputs.DP-1.scale",
            "outputs.DP-1.mode",
            "outputs.eDP-1.mode",
            "outputs.DP-1.position"
        ]
    );
    assert!(
        nested.iter().all(|refusal| refusal.contains("--nested")),
        "{nested:?}"
    );

    // Elsewhere scales, modes and positions all apply live: nothing refuses.
    let live = output_refusals(&ScaleReload::Apply, &entries, false);
    assert!(live.is_empty(), "{live:?}");
    // Nothing changed, nothing refused, on either.
    let none = EntriesDiff::default();
    assert!(output_refusals(&ScaleReload::Agree, &none, true).is_empty());
    assert!(output_refusals(&ScaleReload::Agree, &none, false).is_empty());
}

#[test]
fn reload_rebuilds_the_cursor_and_reports_each_field() {
    // The Phase 1 pin: all three cursor fields move from the file into the
    // live session, each under its own applied name, with the rendered
    // cursor rebuilt behind them -- and a render requested without a
    // re-arrange (no placement changed, so `apply()` must not run its
    // configure round-trip; `needs_render` witnesses the request).
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(
        r##"
        [appearance]
        cursor_size = 24
        cursor_color = "#ff0000"
        cursor_theme = "Adwaita"
        "##,
    );
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[
            field::CURSOR_SIZE.to_owned(),
            field::CURSOR_COLOR.to_owned(),
            field::CURSOR_THEME.to_owned(),
        ],
        "each changed cursor field reports applied: {response:?}"
    );
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    assert_eq!(fixture.state.appearance.cursor_size, 24);
    assert_eq!(
        fixture.state.appearance.cursor_color,
        Color::parse("#ff0000").expect("a parsable color")
    );
    assert_eq!(
        fixture.state.appearance.cursor_theme.as_deref(),
        Some("Adwaita")
    );
    fixture.settle_cursor("Adwaita", 24);
    assert_eq!(
        fixture.state.cursor.theme().name(),
        "Adwaita",
        "the rebuilt cursor resolves the reloaded theme name"
    );
    assert_eq!(
        fixture.state.cursor.theme().size(),
        24,
        "the rebuilt cursor picks theme images at the reloaded size"
    );
    // A cursor change like any other (`State::cursor_changed`): news for
    // every capture that asked for the pointer, and no scene change. This
    // backend's frames do not draw the cursor, so nothing is re-rendered.
    assert_ne!(fixture.state.cursor_serial, 0, "the cursor serial moved");
    assert!(
        !fixture.state.scene_dirty,
        "a cursor reload is not a scene change"
    );
    assert!(
        !fixture.state.needs_render,
        "headless frames never draw the cursor: nothing to redraw"
    );
}

#[test]
fn a_cursor_reload_redraws_where_frames_draw_the_cursor() {
    // The `--tty` shape (the frame seam): the rebuilt cursor has to reach
    // the screen, through the cursor's own redraw.
    let mut fixture = Fixture::with_config("");
    fixture.state.frame_cursor_for_test = Some(true);
    fixture.rewrite(
        r##"
        [appearance]
        cursor_color = "#ff0000"
        "##,
    );
    let response = fixture.reload();
    assert_eq!(applied(&response), &[field::CURSOR_COLOR.to_owned()]);
    assert!(fixture.state.needs_render, "the rebuilt cursor is redrawn");
    assert!(
        !fixture.state.scene_dirty,
        "as a cursor change, not a scene one"
    );
    assert_ne!(fixture.state.cursor_serial, 0);
}

#[test]
fn a_hide_delay_reload_applies_live_and_re_arms() {
    // The delay is not placement and rebuilds nothing: it only moves the
    // deadline the cursor-hide timer serves. Applying it reports under its
    // own name, stores the live value (so a second reload stays silent),
    // and re-derives the hide without a re-arrange.
    let mut fixture = Fixture::with_config("");
    assert_eq!(fixture.state.appearance.cursor_hide_after_ms, 0);
    fixture.rewrite(
        r##"
        [appearance]
        cursor_hide_after_ms = 1500
        "##,
    );
    let response = fixture.reload();
    assert_eq!(applied(&response), &[field::CURSOR_HIDE.to_owned()]);
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    assert_eq!(fixture.state.appearance.cursor_hide_after_ms, 1_500);
    fixture.state.needs_render = false;
    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "the second reload changed nothing it was asked to -- and says so: {second:?}"
    );
}

#[test]
fn a_gestures_reload_applies_each_key_live_and_a_swipe_in_flight_keeps_its_own() {
    let mut fixture = Fixture::with_config("");
    assert_eq!(fixture.state.gestures.config, GestureConfig::default());
    // A swipe is open and claimed when the file changes under it.
    fixture.state.gesture_swipe_begin(3, 1000);
    assert_eq!(fixture.state.gestures.route, Route::Claimed);
    fixture.rewrite(
        r##"
        [gestures]
        swipe_fingers = 4
        horizontal = "none"
        vertical = "focus-window"
        natural = false
        sensitivity = 2.5
        "##,
    );
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[
            field::GESTURES_SWIPE_FINGERS.to_owned(),
            field::GESTURES_HORIZONTAL.to_owned(),
            field::GESTURES_VERTICAL.to_owned(),
            field::GESTURES_NATURAL.to_owned(),
            field::GESTURES_SENSITIVITY.to_owned(),
        ]
    );
    assert!(refused(&response).is_empty(), "{response:?}");
    let live = fixture.state.gestures.config;
    assert_eq!(live.fingers, 4);
    assert_eq!(live.horizontal, HorizontalMode::None);
    assert_eq!(live.vertical, VerticalMode::FocusWindow);
    assert!(!live.natural);
    assert_eq!(live.sensitivity, 2.5);
    // The open swipe is still the claim it began as: no half sequence.
    assert_eq!(fixture.state.gestures.route, Route::Claimed);
    fixture.state.gesture_swipe_end(true, 1100);
    assert_eq!(fixture.state.gestures.route, Route::Idle);
    // And a second reload with nothing new says so.
    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "{second:?}"
    );
}

#[test]
fn a_second_reload_after_a_cursor_change_reports_nothing() {
    // The snapshot rule for the cursor triple (Phase 0): the first reload
    // writes `State::appearance` alongside the rebuild, so the second diffs
    // against what the first applied rather than re-reporting it.
    let mut fixture = Fixture::with_config(
        r##"
        [appearance]
        cursor_size = 24
        cursor_color = "#ff0000"
        cursor_theme = "Adwaita"
        "##,
    );
    let first = fixture.reload();
    assert!(
        applied(&first).contains(&field::CURSOR_SIZE.to_owned()),
        "the first reload should apply the cursor: {first:?}"
    );
    // Quiet the render the first reload requested, so `needs_render` below
    // witnesses the second reload's own behavior and nothing else.
    fixture.state.needs_render = false;
    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "the second reload changed nothing it was asked to -- and says so: {second:?}"
    );
    assert!(
        !fixture.state.needs_render,
        "an idempotent second reload must not request a render"
    );
}

#[test]
fn reload_to_a_shorter_list_clamps_a_window_on_a_high_preset() {
    // The load-bearing Phase 2 case: a live column holds preset 2 of three,
    // and the reloaded file keeps only one entry. The column must land on
    // the surviving width rather than indexing out of range in `arrange`,
    // and the very next arrangement (read back here, and pushed to windows
    // by the reload's own `apply()`) already uses the new list.
    let mut fixture = Fixture::with_config("");
    // Open a window (it takes the default preset, index 1 of three), then
    // move its column to the top preset, index 2 -- the one a shorter
    // list would leave out of range.
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(1),
        info: WindowInfo::default(),
        output: None,
        focus: true,
    });
    fixture.state.world.handle_action(Action::SetColumnWidth(2));
    let before = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the opened window is placed")
        .rect
        .w;
    // Default list is `[1/3, 1/2, 2/3]`: preset 2 is the widest of the
    // three, so this guards the setup, not just the reload.
    assert!(
        before > 100,
        "the high-preset window should start wide: {before}"
    );

    fixture.rewrite("[layout]\ncolumn_widths = [0.5]\n");
    fixture.state.needs_render = false;
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::COLUMN_WIDTHS.to_owned()],
        "the shorter list should apply: {response:?}"
    );
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    // `arrange` stays in range, and the clamped column fills half the
    // 200px headless canvas minus its gap share -- narrower than the 2/3
    // it held, so the arrangement actually moved.
    let after = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the window is still placed")
        .rect
        .w;
    assert!(
        after < before,
        "the clamped column should narrow: {before} -> {after}"
    );
    assert!(
        fixture.state.needs_render,
        "a width change reloaded without requesting a render"
    );

    // The out-of-range rule for `set-column-width` now runs against the
    // NEW list's length: index 2 is past a one-entry list, so it is
    // ignored without disturbing the column; cycling steps mod 1.
    fixture.state.world.handle_action(Action::SetColumnWidth(2));
    fixture.state.world.handle_action(Action::CycleColumnWidth);
    let settled = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the window is still placed")
        .rect
        .w;
    assert_eq!(
        settled, after,
        "an out-of-range set and a length-1 cycle must not move the column"
    );
}

#[test]
fn reload_to_a_longer_list_keeps_every_preset_and_moves_the_arrangement() {
    // The other direction: growing the list touches no preset, so every
    // column keeps its width choice while the arrangement still recomputes
    // (here through the default column narrowing under the new first entry
    // -- the file replaces the whole list, not one entry).
    let mut fixture = Fixture::with_config("");
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(1),
        info: WindowInfo::default(),
        output: None,
        focus: true,
    });
    let before = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the opened window is placed")
        .rect
        .w;

    fixture.rewrite("[layout]\ncolumn_widths = [0.25, 0.5, 0.75, 1.0]\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::COLUMN_WIDTHS.to_owned()],
        "the longer list should apply: {response:?}"
    );
    // The window opened on the default preset (index 1, the 0.5 entry);
    // under the new list that same index is still 0.5, so its frame holds
    // while the list the session runs grew.
    let after = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the window is still placed")
        .rect
        .w;
    assert_eq!(
        after, before,
        "an untouched preset must keep its frame across a growing reload"
    );
    assert_eq!(
        fixture.state.world.config().column_widths,
        vec![0.25, 0.5, 0.75, 1.0]
    );
    // ...and the new entries are live for stepping immediately: cycling
    // from preset 1 lands on the 0.75 entry, wider than before.
    fixture.state.world.handle_action(Action::CycleColumnWidth);
    let cycled = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the window is still placed")
        .rect
        .w;
    assert!(
        cycled > after,
        "cycling should reach the new 0.75 entry: {after} -> {cycled}"
    );
}

#[test]
fn reload_to_an_empty_list_falls_back_to_the_defaults() {
    // `validated()` repairs an emptied list before the clamp runs, so the
    // session keeps the built-in three instead of a list `arrange` cannot
    // index at all.
    let mut fixture = Fixture::with_config("");
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(1),
        info: WindowInfo::default(),
        output: None,
        focus: true,
    });
    fixture.rewrite("[layout]\ncolumn_widths = []\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::COLUMN_WIDTHS.to_owned()],
        "the emptied list should apply as the fallback: {response:?}"
    );
    assert_eq!(
        fixture.state.world.config().column_widths,
        Config::default().column_widths
    );
    assert!(
        fixture.state.world.arrange().get(WindowId(1)).is_some(),
        "the window must still be placed after the fallback"
    );
}

#[test]
fn a_second_widths_reload_reports_nothing() {
    // The snapshot rule for the width fields: the first reload stores
    // exactly what it compared, so the second diffs against what the first
    // applied rather than re-reporting it.
    let mut fixture =
        Fixture::with_config("[layout]\ncolumn_widths = [0.25, 0.75]\ndefault_column_width = 0\n");
    let first = fixture.reload();
    assert_eq!(
        applied(&first),
        &[
            field::COLUMN_WIDTHS.to_owned(),
            field::DEFAULT_COLUMN_WIDTH.to_owned(),
        ],
        "the first reload should apply the widths: {first:?}"
    );
    fixture.state.needs_render = false;
    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "the second reload changed nothing it was asked to -- and says so: {second:?}"
    );
    assert!(
        !fixture.state.needs_render,
        "an idempotent second reload must not request a render"
    );
}

#[test]
fn a_reloaded_default_column_width_serves_new_windows() {
    // `default_column_width` alone: read only at creation, so live columns
    // hold still while the next opened window takes the new default.
    let mut fixture = Fixture::with_config("");
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(1),
        info: WindowInfo::default(),
        output: None,
        focus: true,
    });
    let before = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the opened window is placed")
        .rect
        .w;

    fixture.rewrite("[layout]\ndefault_column_width = 0\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::DEFAULT_COLUMN_WIDTH.to_owned()],
        "the default alone should apply: {response:?}"
    );
    // The live window keeps its preset-1 frame...
    let held = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the window is still placed")
        .rect
        .w;
    assert_eq!(
        held, before,
        "a default-only reload must not move live columns"
    );
    // ...while a window opened after the reload takes preset 0 (1/3),
    // narrower than the preset-1 (1/2) frame above.
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(2),
        info: WindowInfo::default(),
        output: None,
        focus: true,
    });
    let next = fixture
        .state
        .world
        .arrange()
        .get(WindowId(2))
        .expect("the new window is placed")
        .rect
        .w;
    assert!(
        next < held,
        "the new window should take the narrower default: {held} -> {next}"
    );
}

#[test]
fn reload_with_an_unresolvable_cursor_theme_still_applies() {
    // `Theme::load` never fails: a name that matches nothing installed is
    // an empty theme drawn as the fallback shapes, not an error and not a
    // half-applied session. The config still differs, so it still reports
    // applied -- and the next reload agrees silently.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(
        r#"
        [appearance]
        cursor_theme = "a-theme-that-exists-nowhere"
        "#,
    );
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::CURSOR_THEME.to_owned()],
        "an unresolvable theme still applies: {response:?}"
    );
    assert!(
        !fixture.state.cursor.theme().is_loaded(),
        "nothing installed under that name, so no theme should be loaded"
    );
    assert_eq!(
        fixture.state.appearance.cursor_theme.as_deref(),
        Some("a-theme-that-exists-nowhere")
    );
    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "the missing theme must not re-report on the next reload: {second:?}"
    );
}

#[test]
fn a_malformed_file_keeps_the_running_config() {
    // Fail-first for the load-bearing failure semantic: a typo mid-session
    // must cost nothing, where at startup the same file would fall back to
    // defaults (see `config.rs`'s module doc for why those differ).
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    let first = fixture.reload();
    assert!(applied(&first).contains(&field::GAP.to_owned()));
    assert_eq!(fixture.state.world.config().gap, 20);

    fixture.rewrite("this is not valid toml [[[");
    let response = fixture.reload();
    assert!(
        matches!(response, Response::Error { .. }),
        "a malformed reload should be a loud error: {response:?}"
    );
    assert_eq!(
        fixture.state.world.config().gap,
        20,
        "the failed reload moved the running gap"
    );
}

#[test]
fn an_unknown_field_fails_the_whole_reload_not_just_the_table() {
    // Validate-before-apply at the file level: `deny_unknown_fields`
    // rejects the file before any of it is read, so a typo in `[layout]`
    // cannot half-apply an otherwise-valid `[binds]` from the same file.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(
        r#"
        [layout]
        gaps = 5

        [binds]
        "super+n" = "close"
        "#,
    );
    let response = fixture.reload();
    assert!(
        matches!(response, Response::Error { .. }),
        "an unknown field should fail the reload: {response:?}"
    );
    assert_eq!(
        fixture.state.keybindings.match_key(
            crate::compositor::input::keysym_named("n").expect("a named key"),
            Modifiers {
                super_: true,
                ..Modifiers::default()
            }
        ),
        None,
        "the valid binds table applied despite the file failing validation"
    );
}

#[test]
fn a_vanished_path_keeps_the_running_config() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    assert!(applied(&fixture.reload()).contains(&field::GAP.to_owned()));
    fs::remove_file(&fixture.path).expect("the config file removes");
    let response = fixture.reload();
    assert!(
        matches!(response, Response::Error { .. }),
        "a vanished path should be a loud error: {response:?}"
    );
    assert_eq!(
        fixture.state.world.config().gap,
        20,
        "the failed reload moved the running gap"
    );
}

#[test]
fn no_config_path_is_an_error_not_a_guess() {
    let mut event_loop: EventLoop<'static, State> = EventLoop::try_new().expect("an event loop");
    let display: Display<State> = Display::new().expect("a wayland display");
    let mut state = State::new(
        &mut event_loop,
        display,
        Config::default(),
        Keybindings::default(),
        Appearance::default(),
        1.0,
        test_renderer(),
    )
    .expect("a compositor state");
    // `config_path` stays `None`: nowhere to reload from.
    let response = state.handle_request(Request::Reload);
    assert!(
        matches!(response, Response::Error { .. }),
        "a pathless reload should refuse, not read a default: {response:?}"
    );
}

#[test]
fn a_second_reload_sees_the_first_ones_results() {
    // Two rapid reloads: the second diffs against what the first applied,
    // so it reports two empty lists rather than re-applying.
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    let first = fixture.reload();
    assert!(applied(&first).contains(&field::GAP.to_owned()));
    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "the second reload changed nothing it was asked to -- and says so: {second:?}"
    );
}

#[test]
fn keybindings_for_keeps_the_vt_recovery_path_unstrippable() {
    // The TTY-guard pin, without hardware: a file binding over
    // `Ctrl+Alt+F1` loses to the recovery binding when `vt` is set (the
    // `--tty` session), and wins when it is not (headless/nested never had
    // VT binds to keep).
    let mut binds = std::collections::HashMap::new();
    binds.insert("ctrl+alt+f1".to_owned(), "close".into());
    let (tty, _) = config::keybindings_for(&binds, true);
    assert_eq!(
        tty.match_key(
            crate::compositor::input::keysym_named("F1").expect("a named key"),
            Modifiers {
                ctrl: true,
                alt: true,
                ..Modifiers::default()
            }
        ),
        Some((Bound::ChangeVt(1), BindFlags::default())),
        "a reload must not strip --tty's VT-switch recovery binding"
    );
    let (bare, _) = config::keybindings_for(&binds, false);
    assert_eq!(
        bare.match_key(
            crate::compositor::input::keysym_named("F1").expect("a named key"),
            Modifiers {
                ctrl: true,
                alt: true,
                ..Modifiers::default()
            }
        ),
        Some((Bound::Action(Action::CloseFocused), BindFlags::default(),)),
        "off --tty the user's bind stands (there is no VT path to keep)"
    );
}

// -- Bind repeat ------------------------------------------------------------

/// A `[binds]` reload that swaps the table cancels an in-flight repeat:
/// the repeat's action and flags came from the old table, so it ends
/// rather than re-firing something the file no longer binds. (The held key
/// itself neither wedges nor drops -- release routing never consults the
/// table mid-hold.)
#[test]
fn a_binds_reload_that_swaps_the_table_cancels_an_in_flight_repeat() {
    let mut fixture = Fixture::with_config("[binds]\n\"super+n\" = \"close\"\n");
    fixture.state.keybindings.insert(
        Modifiers::default(),
        crate::compositor::input::keysym_named("XF86AudioRaiseVolume").expect("a named key"),
        Bound::Action(Action::Spawn(vec!["true".into()])),
        BindFlags {
            repeat: true,
            allow_when_locked: false,
        },
    );
    let code = fixture
        .state
        .keycode_for_combo(&scoot_ipc::KeyCombo {
            modifiers: vec![],
            key: "XF86AudioRaiseVolume".into(),
        })
        .expect("the volume key resolves on the test keymap");
    fixture
        .state
        .key(code, smithay::backend::input::KeyState::Pressed);
    assert!(
        fixture.state.bind_repeat.is_some(),
        "the press armed a repeat"
    );

    fixture.rewrite("[binds]\n\"super+m\" = \"close\"\n");
    let response = fixture.reload();
    assert!(
        applied(&response).contains(&field::BINDS.to_owned()),
        "the reload swapped the table: {response:?}"
    );
    assert!(
        fixture.state.bind_repeat.is_none(),
        "the swap cancelled the in-flight repeat"
    );
    fixture
        .state
        .key(code, smithay::backend::input::KeyState::Released);
}

// -- Phase 4: autostart spawn-delta ------------------------------------------

fn spawn_action(command: &[&str]) -> Action {
    Action::Spawn(command.iter().map(|word| (*word).to_owned()).collect())
}

#[test]
fn new_spawn_entries_run_once_and_a_second_reload_is_silent() {
    // The Phase 4 pin: a reload runs exactly the entries the session has
    // not seen (here: one `touch`), reports them under the field name, and
    // advances the snapshot -- so the identical next reload runs nothing
    // and says nothing.
    let marker = marker_path("delta");
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(&format!(
        "[autostart]\ncommands = [\"{}\"]\n",
        touch_entry(&marker)
    ));
    let response = fixture.reload();
    assert!(
        applied(&response).contains(&field::AUTOSTART.to_owned()),
        "the new spawn entry should apply: {response:?}"
    );
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    wait_for_marker(&marker);
    assert_eq!(
        fixture.state.startup_autostart,
        vec![spawn_action(&["touch", &marker.to_string_lossy()])],
        "the reload must advance the snapshot past what it ran"
    );

    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "the second reload changed nothing it was asked to -- and says so: {second:?}"
    );
    assert_marker_never_appears(&marker);
}

#[test]
fn a_reloaded_quit_is_refused_and_applies_nothing() {
    // The policy's sharp edge, pinned before it lands: `quit` parses as a
    // legal autostart entry (startup runs it through `act`), but a reload
    // must never hand it to `act` -- that path ends the session. It is
    // refused by name, applies nothing, and is decided once: the identical
    // next reload is silent.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[autostart]\ncommands = [\"quit\"]\n");
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty(),
        "a reloaded quit must apply nothing: {response:?}"
    );
    assert!(
        refused(&response)
            .iter()
            .any(|entry| entry.starts_with(field::AUTOSTART) && entry.contains("Quit")),
        "the quit entry should be refused by name: {response:?}"
    );
    let second = fixture.reload();
    assert!(
        applied(&second).is_empty() && refused(&second).is_empty(),
        "the refused quit is decided, not re-refused: {second:?}"
    );

    // ...and the session is still alive to serve: a later spawn entry
    // applies on the same state a quit reload just passed through.
    let marker = marker_path("after-quit");
    fixture.rewrite(&format!(
        "[autostart]\ncommands = [\"quit\", \"{}\"]\n",
        touch_entry(&marker)
    ));
    let third = fixture.reload();
    assert!(
        applied(&third).contains(&field::AUTOSTART.to_owned()),
        "the session should still serve after a reloaded quit: {third:?}"
    );
    wait_for_marker(&marker);
}

#[test]
fn device_and_renderer_refusals_name_restart() {
    // Phases 5-6: the two fields that never go live keep refusing, but the
    // refusal now names the remedy (a restart) instead of the opaque
    // "startup-only".
    //
    // The renderer named is whichever one this session is *not* running
    // (see `test_renderer`): naming the running one is no change at all, so
    // under `SCOOT_TEST_RENDERER=gpu` a hardcoded `gpu` would be refused
    // by nothing.
    let mut fixture = Fixture::with_config("");
    let other = match test_renderer() {
        RendererKind::Pixman => RendererRequest::Gpu,
        RendererKind::Gles => RendererRequest::Cpu,
    };
    fixture.rewrite(&format!(
        "[renderer]\nbackend = \"{other}\"\n\n[tty]\ngpu = \"/dev/dri/card9\"\n"
    ));
    let response = fixture.reload();
    assert!(applied(&response).is_empty());
    for name in [field::GPU, field::BACKEND] {
        let entry = refused(&response)
            .iter()
            .find(|entry| entry.starts_with(name))
            .unwrap_or_else(|| panic!("{name} was not refused: {response:?}"))
            .to_owned();
        assert!(
            entry.contains("takes effect on restart"),
            "{name} should name restart as the remedy: {entry}"
        );
    }
}

/// The reload diff is request versus request, not versus the resolved tier.
/// A file naming `auto` on a session that resolved to the GPU renderer is
/// unchanged, so it must not refuse -- the pre-existing false refusal this
/// ticket fixes (it used to compare against the resolved tier).
#[test]
fn an_unchanged_auto_file_is_not_refused_on_a_gpu_session() {
    let mut fixture = Fixture::with_config("[renderer]\nbackend = \"auto\"\n");
    fixture.state.renderer = RendererKind::Gles;
    fixture.state.startup_renderer_request = Some(RendererRequest::Auto);
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty() && refused(&response).is_empty(),
        "an unchanged auto file must not refuse: {response:?}"
    );
}

/// The same false refusal through the fallback shape: a file naming `gpu`
/// on a `--tty` session that fell back to the CPU renderer is unchanged,
/// so it must not refuse either.
#[test]
fn an_unchanged_gpu_file_is_not_refused_after_a_tty_fallback() {
    let mut fixture = Fixture::with_config("[renderer]\nbackend = \"gpu\"\n");
    fixture.state.renderer = RendererKind::Pixman;
    fixture.state.startup_renderer_request = Some(RendererRequest::Gpu);
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty() && refused(&response).is_empty(),
        "an unchanged gpu file must not refuse after a fallback: {response:?}"
    );
}

/// A real change still refuses: `cpu` at startup, `auto` on reload.
#[test]
fn a_cpu_to_auto_change_refuses_with_restart() {
    let mut fixture = Fixture::with_config("[renderer]\nbackend = \"cpu\"\n");
    fixture.state.startup_renderer_request = Some(RendererRequest::Cpu);
    fixture.rewrite("[renderer]\nbackend = \"auto\"\n");
    let response = fixture.reload();
    let entry = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::BACKEND))
        .unwrap_or_else(|| panic!("{} was not refused: {response:?}", field::BACKEND))
        .to_owned();
    assert!(
        entry.contains("takes effect on restart"),
        "a changed backend should name restart as the remedy: {entry}"
    );
}

/// The same refusal from the default: a session started with no flag, no
/// env and no `[renderer]` key (snapshot `None`) that later gains one
/// refuses, whichever value it gains -- `cpu`, `gpu` or `auto` alike.
/// Symmetry pins for the two transitions the suite already covers
/// (`None`->`None` silent above, `Some(cpu)`->`Some(auto)` refusing just
/// above): without them a regression that silenced exactly the
/// default-gains-a-value shape would pass everything else.
#[test]
fn a_default_to_cpu_change_refuses_with_restart() {
    let mut fixture = Fixture::with_config("");
    assert_eq!(fixture.state.startup_renderer_request, None);
    fixture.rewrite("[renderer]\nbackend = \"cpu\"\n");
    let response = fixture.reload();
    let entry = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::BACKEND))
        .unwrap_or_else(|| panic!("{} was not refused: {response:?}", field::BACKEND))
        .to_owned();
    assert!(
        entry.contains("takes effect on restart"),
        "a default session gaining `cpu` should name restart as the remedy: {entry}"
    );
}

/// A default session gaining `backend = "gpu"` refuses the same way.
#[test]
fn a_default_to_gpu_change_refuses_with_restart() {
    let mut fixture = Fixture::with_config("");
    assert_eq!(fixture.state.startup_renderer_request, None);
    fixture.rewrite("[renderer]\nbackend = \"gpu\"\n");
    let response = fixture.reload();
    let entry = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::BACKEND))
        .unwrap_or_else(|| panic!("{} was not refused: {response:?}", field::BACKEND))
        .to_owned();
    assert!(
        entry.contains("takes effect on restart"),
        "a default session gaining `gpu` should name restart as the remedy: {entry}"
    );
}

/// A default session gaining `backend = "auto"` refuses the same way:
///
/// naming the default request explicitly is still a change on the wire
/// (`None` vs `Some(Auto)`), even though it resolves identically.
#[test]
fn a_default_to_auto_change_refuses_with_restart() {
    let mut fixture = Fixture::with_config("");
    assert_eq!(fixture.state.startup_renderer_request, None);
    fixture.rewrite("[renderer]\nbackend = \"auto\"\n");
    let response = fixture.reload();
    let entry = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::BACKEND))
        .unwrap_or_else(|| panic!("{} was not refused: {response:?}", field::BACKEND))
        .to_owned();
    assert!(
        entry.contains("takes effect on restart"),
        "a default session gaining `auto` should name restart as the remedy: {entry}"
    );
}

/// A session started on the default (no flag, no env, no `[renderer]` key)
/// must not refuse a reload of an unchanged file: the snapshot is `None`
/// and so is the fresh parse, so request-versus-request agrees.
#[test]
fn a_default_session_does_not_refuse_an_unchanged_file() {
    let mut fixture = Fixture::with_config("");
    assert_eq!(fixture.state.startup_renderer_request, None);
    let response = fixture.reload();
    assert!(
        !refused_names(&response).contains(&field::BACKEND),
        "an unchanged default file must not refuse: {response:?}"
    );
}

#[test]
fn autostart_delta_runs_only_unseen_spawns() {
    // The decision underneath the reply: multiset difference against the
    // snapshot, split by variant. Seen entries (in any order) stay silent;
    // unseen spawns run; unseen anything-else refuses.
    let seen = vec![spawn_action(&["waybar"]), Action::CloseFocused];
    let delta = autostart_delta(
        &[
            spawn_action(&["waybar"]),
            Action::CloseFocused,
            spawn_action(&["mako"]),
            Action::Quit,
        ],
        &seen,
    );
    assert_eq!(delta.run, vec![spawn_action(&["mako"])]);
    assert_eq!(delta.refuse, vec![Action::Quit]);
}

#[test]
fn autostart_delta_treats_an_edited_entry_as_new() {
    // Diffing is by value, not by position: editing `mako` into `dunst`
    // retires the old entry and runs the new one. Documented, not inferred
    // -- there is no identity subtler than the action itself to key on.
    let seen = vec![spawn_action(&["mako"])];
    let delta = autostart_delta(&[spawn_action(&["dunst"])], &seen);
    assert_eq!(delta.run, vec![spawn_action(&["dunst"])]);
    assert!(delta.refuse.is_empty());
}

#[test]
fn autostart_delta_runs_a_removed_then_readded_entry_again() {
    // Removal advances the snapshot past the entry (the removal reload
    // itself runs nothing); re-adding it is new again, so it runs again.
    // Explicitly the semantics: there is no "ever ran" memory beyond the
    // last unlocked snapshot.
    let full = vec![spawn_action(&["waybar"]), spawn_action(&["mako"])];

    let removal = autostart_delta(&[spawn_action(&["waybar"])], &full);
    assert!(removal.run.is_empty() && removal.refuse.is_empty());

    let readded = autostart_delta(&full, &[spawn_action(&["waybar"])]);
    assert_eq!(readded.run, vec![spawn_action(&["mako"])]);
}

#[test]
fn autostart_delta_runs_duplicate_entries_per_occurrence() {
    // Two identical entries are two runs at startup, so the delta counts
    // occurrences, not membership: one seen `touch` plus two fresh ones is
    // one run, not zero and not two.
    let seen = vec![spawn_action(&["a"])];
    let delta = autostart_delta(&[spawn_action(&["a"]), spawn_action(&["a"])], &seen);
    assert_eq!(delta.run, vec![spawn_action(&["a"])]);
}

#[test]
fn reload_under_lock_skips_new_spawns_without_advancing_the_snapshot() {
    // The lock half of the policy, against a real lock: new spawn entries
    // neither run (a spawned program at lock time could disclose or
    // interfere) nor are dropped -- the snapshot stays, so the first
    // unlocked reload runs them. Deferred, not denied.
    let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), CANVAS);
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("config.toml");
    fs::write(&path, "").expect("a config file");
    harness.state.config_path = Some(path.clone());

    let client = harness.spawn(locker);
    harness.wait_for_ack(client);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !harness.state.session_lock.is_locked() {
        assert!(
            Instant::now() < deadline,
            "the lock request never landed; the reload below would pass unlocked"
        );
        harness
            .event_loop
            .dispatch(Some(Duration::from_millis(5)), &mut harness.state)
            .expect("a compositor dispatch");
    }

    let marker = marker_path("locked");
    fs::write(
        &path,
        format!("[autostart]\ncommands = [\"{}\"]\n", touch_entry(&marker)),
    )
    .expect("a rewritten config file");
    let response = harness.state.handle_request(Request::Reload);
    assert!(
        applied(&response).is_empty(),
        "a locked reload must apply nothing: {response:?}"
    );
    assert!(
        refused(&response)
            .iter()
            .any(|entry| entry.starts_with(field::AUTOSTART) && entry.contains("locked")),
        "the skipped spawn should be refused as locked, not silent: {response:?}"
    );
    harness.settle();
    assert_marker_never_appears(&marker);
    assert!(
        harness.state.startup_autostart.is_empty(),
        "a locked reload must not advance the snapshot -- the entry stays pending"
    );
    assert!(
        harness.state.session_lock.is_locked(),
        "the reload under test must not disturb the lock"
    );
}

// -- Follow-ups: failed-spawn honesty, lock wording, removal cancellation ---

/// A program path no machine provides, so `Command::spawn` fails
/// deterministically (ENOENT) wherever this runs.
const MISSING_PROGRAM: &str = "/nonexistent-scoot-reload-probe";

#[test]
fn a_failed_spawn_is_refused_and_stays_pending_for_the_next_reload() {
    // Finding 1, fail-first: the old code reported `applied` and marked the
    // entry seen, so the failure lived only in the log and no later reload
    // ever retried it. Now the reply refuses the entry by name, the
    // snapshot does not advance past it, and the identical next reload
    // retries (and refuses again) rather than going silent.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(&format!(
        "[autostart]\ncommands = [\"spawn {MISSING_PROGRAM}\"]\n"
    ));
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty(),
        "nothing started, so nothing may report applied: {response:?}"
    );
    assert!(
        refused(&response)
            .iter()
            .any(|entry| entry.starts_with(field::AUTOSTART)
                && entry.contains("Spawn")
                && entry.contains("retried")),
        "the failed entry should be refused by name, still pending: {response:?}"
    );
    assert!(
        fixture.state.startup_autostart.is_empty(),
        "a failed spawn must not advance the snapshot -- it stays pending"
    );

    let second = fixture.reload();
    assert!(
        applied(&second).is_empty(),
        "the retry also started nothing: {second:?}"
    );
    assert!(
        refused(&second)
            .iter()
            .any(|entry| entry.starts_with(field::AUTOSTART) && entry.contains("Spawn")),
        "the still-failing entry is retried, not silently dropped: {second:?}"
    );
    assert!(
        fixture.state.startup_autostart.is_empty(),
        "two failures advance nothing"
    );
}

#[test]
fn a_failed_spawn_runs_once_its_program_appears() {
    // The other half of finding 1: pending really means pending. The entry
    // fails while its program is missing, then runs exactly once after an
    // executable appears at that path -- decided on success, silent after.
    let program = marker_path("late-prog");
    let marker = marker_path("late-marker");
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(&format!(
        "[autostart]\ncommands = [\"spawn {}\"]\n",
        program.display()
    ));
    let first = fixture.reload();
    assert!(
        applied(&first).is_empty()
            && refused(&first)
                .iter()
                .any(|entry| entry.starts_with(field::AUTOSTART)),
        "missing program: refused, not applied: {first:?}"
    );

    fs::write(&program, format!("#!/bin/sh\ntouch {}\n", marker.display()))
        .expect("a probe program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
            .expect("an executable probe program");
    }

    let second = fixture.reload();
    assert!(
        applied(&second).contains(&field::AUTOSTART.to_owned()),
        "with the program present the pending entry should run: {second:?}"
    );
    wait_for_marker(&marker);
    let program_text = program.to_string_lossy().into_owned();
    assert_eq!(
        fixture.state.startup_autostart,
        vec![spawn_action(&[&program_text])],
        "success decides the entry"
    );

    let third = fixture.reload();
    assert!(
        applied(&third).is_empty() && refused(&third).is_empty(),
        "the entry ran once and stays decided: {third:?}"
    );
    let _ = fs::remove_file(&program);
}

#[test]
fn a_spawn_failing_mid_list_does_not_stop_later_entries() {
    // Bug bash: one bad entry must cost only itself. Both neighbours run,
    // the reply mixes applied (for what ran) with a refusal naming the
    // failure, the snapshot advances past exactly the two that ran, and the
    // next reload retries only the failure.
    let first = marker_path("mid-first");
    let last = marker_path("mid-last");
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(&format!(
        "[autostart]\ncommands = [\"{}\", \"spawn {MISSING_PROGRAM}\", \"{}\"]\n",
        touch_entry(&first),
        touch_entry(&last)
    ));
    let response = fixture.reload();
    wait_for_marker(&first);
    wait_for_marker(&last);
    assert!(
        applied(&response).contains(&field::AUTOSTART.to_owned()),
        "the entries that ran should apply: {response:?}"
    );
    assert_eq!(
        refused(&response)
            .iter()
            .filter(|entry| entry.starts_with(field::AUTOSTART))
            .count(),
        1,
        "exactly the failing entry refuses: {response:?}"
    );
    assert_eq!(
        fixture.state.startup_autostart,
        vec![
            spawn_action(&["touch", &first.to_string_lossy()]),
            spawn_action(&["touch", &last.to_string_lossy()]),
        ],
        "the snapshot advances past what ran, not what failed"
    );

    let second = fixture.reload();
    assert!(
        applied(&second).is_empty(),
        "the retry runs nothing new: {second:?}"
    );
    assert_eq!(
        refused(&second)
            .iter()
            .filter(|entry| entry.starts_with(field::AUTOSTART))
            .count(),
        1,
        "only the failure retries: {second:?}"
    );
}

#[test]
fn duplicate_failing_entries_are_each_refused_and_each_retried() {
    // Bug bash: per-occurrence counting cuts both ways. Two identical bad
    // entries are two attempts (matching the duplicate-runs-twice rule the
    // delta pins above), two refusals, and two pending retries -- not one
    // of each, and not a silent second occurrence.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(&format!(
        "[autostart]\ncommands = [\"spawn {MISSING_PROGRAM}\", \"spawn {MISSING_PROGRAM}\"]\n"
    ));
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty(),
        "nothing started: {response:?}"
    );
    assert_eq!(
        refused(&response)
            .iter()
            .filter(|entry| entry.starts_with(field::AUTOSTART))
            .count(),
        2,
        "each failing occurrence refuses: {response:?}"
    );
    assert!(
        fixture.state.startup_autostart.is_empty(),
        "neither occurrence advances the snapshot"
    );

    let second = fixture.reload();
    assert_eq!(
        refused(&second)
            .iter()
            .filter(|entry| entry.starts_with(field::AUTOSTART))
            .count(),
        2,
        "both occurrences retry: {second:?}"
    );
}

#[test]
fn entries_without_a_command_never_reach_the_delta() {
    // Bug bash: `""` has no tokens and bare `spawn` names no command, so
    // both are load-time skips (fail-open, like every malformed entry) --
    // the file loads with no autostart at all and the reload is silent in
    // both lists. No spawn is attempted, so there is nothing to refuse.
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[autostart]\ncommands = [\"\", \"spawn\"]\n");
    let response = fixture.reload();
    assert!(
        applied(&response).is_empty() && refused(&response).is_empty(),
        "command-less entries are skipped at load, never delta entries: {response:?}"
    );
    assert!(
        fixture.state.startup_autostart.is_empty(),
        "nothing parsed, nothing to decide"
    );
}

/// A session-lock client that unlocks on demand. The shared [`locker`]
/// parks holding the lock until the harness ends it (an abandoned lock
/// stays locked by design); these sequences need a real
/// `unlock_and_destroy` mid-test, so they bring their own script on the
/// same `Harness<(), ()>` shape: lock, ack, then park until the test sends
/// a step, at which point unlock, ack, and exit. A dropped step channel
/// (the harness ending the test still locked) is a clean exit too.
struct UnlockingLocker {
    manager: Option<ext_session_lock_manager_v1::ExtSessionLockManagerV1>,
    locked: bool,
}

impl wayland_client::Dispatch<wayland_client::protocol::wl_registry::WlRegistry, ()>
    for UnlockingLocker
{
    fn event(
        client: &mut Self,
        registry: &wayland_client::protocol::wl_registry::WlRegistry,
        event: wayland_client::protocol::wl_registry::Event,
        _: &(),
        _: &wayland_client::Connection,
        qh: &wayland_client::QueueHandle<Self>,
    ) {
        if let wayland_client::protocol::wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
            && interface.as_str() == "ext_session_lock_manager_v1"
        {
            client.manager = Some(registry.bind(name, version.min(1), qh, ()));
        }
    }
}

impl wayland_client::Dispatch<ext_session_lock_manager_v1::ExtSessionLockManagerV1, ()>
    for UnlockingLocker
{
    fn event(
        _: &mut Self,
        _: &ext_session_lock_manager_v1::ExtSessionLockManagerV1,
        _: ext_session_lock_manager_v1::Event,
        _: &(),
        _: &wayland_client::Connection,
        _: &wayland_client::QueueHandle<Self>,
    ) {
    }
}

impl wayland_client::Dispatch<ext_session_lock_v1::ExtSessionLockV1, ()> for UnlockingLocker {
    fn event(
        client: &mut Self,
        _: &ext_session_lock_v1::ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        _: &(),
        _: &wayland_client::Connection,
        _: &wayland_client::QueueHandle<Self>,
    ) {
        if let ext_session_lock_v1::Event::Locked = event {
            client.locked = true;
        }
    }
}

fn unlocking_locker(
    stream: UnixStream,
    steps: Receiver<()>,
    acks: Sender<()>,
) -> Result<(), String> {
    use wayland_client::Connection;
    let conn = Connection::from_socket(stream).map_err(|e| e.to_string())?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let mut client = UnlockingLocker {
        manager: None,
        locked: false,
    };
    queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
    let manager = client
        .manager
        .take()
        .ok_or("no ext_session_lock_manager_v1")?;
    let lock = manager.lock(&qh, ());
    queue.flush().map_err(|e| e.to_string())?;
    acks.send(()).map_err(|e| e.to_string())?;
    // Parked holding the lock until the test sends the unlock step -- or
    // the harness ends the test, which drops the step channel.
    if steps.recv().is_err() {
        return Ok(());
    }
    // Smithay only routes `unlock_and_destroy` once `locked` has been
    // sent, and headless confirms on a drawn frame -- so wait for the
    // confirmation event rather than racing it. The test side requested a
    // render before sending the step; these round trips are what let the
    // compositor draw it.
    wait_for(
        &mut queue,
        &mut client,
        "the session lock confirmation",
        |seen| seen.locked.then_some(()),
    )?;
    lock.unlock_and_destroy();
    queue.flush().map_err(|e| e.to_string())?;
    acks.send(()).map_err(|e| e.to_string())?;
    Ok(())
}

/// Locks the session with a real lock client (the [`unlocking_locker`]
/// script, which the test later unlocks), dispatching until the lock
/// lands -- the same wait the parked-`locker` tests inline.
fn lock_with(harness: &mut Harness<(), ()>) -> usize {
    let client = harness.spawn(unlocking_locker);
    harness.wait_for_ack(client);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !harness.state.session_lock.is_locked() {
        assert!(
            Instant::now() < deadline,
            "the lock request never landed; the reload below would pass unlocked"
        );
        harness
            .event_loop
            .dispatch(Some(Duration::from_millis(5)), &mut harness.state)
            .expect("a compositor dispatch");
    }
    client
}

/// Sends the unlock step and dispatches until the session is unlocked.
///
/// Requests a render first: these sequences map no lock surface, and the
/// lock only confirms (sending `locked`, which Smithay requires before it
/// routes `unlock_and_destroy`) on a drawn frame.
fn unlock(harness: &mut Harness<(), ()>, client: usize) {
    harness.state.request_render();
    harness.send_step(client, ());
    harness.wait_for_ack(client);
    let deadline = Instant::now() + Duration::from_secs(10);
    while harness.state.session_lock.is_locked() {
        assert!(
            Instant::now() < deadline,
            "the unlock never landed; the reload below would pass locked"
        );
        harness
            .event_loop
            .dispatch(Some(Duration::from_millis(5)), &mut harness.state)
            .expect("a compositor dispatch");
    }
}

fn lock_harness() -> (Harness<(), ()>, PathBuf, tempfile::TempDir) {
    let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), CANVAS);
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("config.toml");
    fs::write(&path, "").expect("a config file");
    harness.state.config_path = Some(path.clone());
    (harness, path, dir)
}

#[test]
fn a_quit_only_locked_reload_defers_without_promising_a_run() {
    // Finding 2, fail-first: the old skip message promised "new entries run
    // on the first unlocked reload", which is strictly false for a quit --
    // on unlock it lands in `refuse`, never runs. The reworded message
    // promises only that pending entries are *decided*. Pinned end to end:
    // quit-only delta under lock, unlock, then the quit refuses by name
    // while the session keeps serving.
    let (mut harness, path, _dir) = lock_harness();
    let client = lock_with(&mut harness);

    fs::write(&path, "[autostart]\ncommands = [\"quit\"]\n").expect("a rewritten config file");
    let response = harness.state.handle_request(Request::Reload);
    assert!(
        applied(&response).is_empty(),
        "a locked reload must apply nothing: {response:?}"
    );
    let entry = refused(&response)
        .iter()
        .find(|entry| entry.starts_with(field::AUTOSTART))
        .unwrap_or_else(|| panic!("the skipped delta should be refused as locked: {response:?}"))
        .to_owned();
    assert!(
        entry.contains("locked") && entry.contains("decided"),
        "the skip should name the lock and promise only a decision: {entry}"
    );
    assert!(
        !entry.contains("run on the first"),
        "a quit never runs, so the message must not promise a run: {entry}"
    );
    assert!(
        harness.state.startup_autostart.is_empty(),
        "a locked reload must not advance the snapshot -- the quit stays pending"
    );

    unlock(&mut harness, client);
    let unlocked = harness.state.handle_request(Request::Reload);
    assert!(
        applied(&unlocked).is_empty(),
        "a reloaded quit must apply nothing: {unlocked:?}"
    );
    assert!(
        refused(&unlocked)
            .iter()
            .any(|entry| entry.starts_with(field::AUTOSTART) && entry.contains("Quit")),
        "on unlock the quit is decided as a refusal by name: {unlocked:?}"
    );

    // ...and the session is still alive to serve: a later spawn entry
    // applies on the same state the quit sequence just passed through.
    let marker = marker_path("quit-locked-alive");
    fs::write(
        &path,
        format!(
            "[autostart]\ncommands = [\"quit\", \"{}\"]\n",
            touch_entry(&marker)
        ),
    )
    .expect("a rewritten config file");
    let third = harness.state.handle_request(Request::Reload);
    assert!(
        applied(&third).contains(&field::AUTOSTART.to_owned()),
        "the session should still serve after the quit sequence: {third:?}"
    );
    wait_for_marker(&marker);
}

#[test]
fn a_removed_while_locked_entry_never_runs() {
    // Finding 3: the three-step cancellation the lock-skip exists to
    // protect. Add-while-locked defers (snapshot frozen), remove-while-
    // locked recomputes the delta to nothing (silent, not a skip -- there
    // is nothing actionable left), and after unlock the entry still never
    // runs: nothing was ever queued.
    let (mut harness, path, _dir) = lock_harness();
    let client = lock_with(&mut harness);

    let marker = marker_path("removed-locked");
    fs::write(
        &path,
        format!("[autostart]\ncommands = [\"{}\"]\n", touch_entry(&marker)),
    )
    .expect("a rewritten config file");
    let added = harness.state.handle_request(Request::Reload);
    assert!(
        applied(&added).is_empty(),
        "a locked reload must apply nothing: {added:?}"
    );
    assert!(
        refused(&added)
            .iter()
            .any(|entry| entry.starts_with(field::AUTOSTART) && entry.contains("locked")),
        "the skipped spawn should be refused as locked, not silent: {added:?}"
    );
    assert!(
        harness.state.startup_autostart.is_empty(),
        "a locked reload must not advance the snapshot -- the entry stays pending"
    );

    fs::write(&path, "[autostart]\ncommands = []\n").expect("a rewritten config file");
    let removed = harness.state.handle_request(Request::Reload);
    assert!(
        applied(&removed).is_empty() && refused(&removed).is_empty(),
        "with the entry gone there is nothing actionable to skip: {removed:?}"
    );
    assert!(
        harness.state.startup_autostart.is_empty(),
        "the removal must not mark anything seen"
    );

    unlock(&mut harness, client);
    let after = harness.state.handle_request(Request::Reload);
    assert!(
        applied(&after).is_empty() && refused(&after).is_empty(),
        "after unlock the cancelled entry stays silent: {after:?}"
    );
    harness.settle();
    assert_marker_never_appears(&marker);
    assert!(
        harness.state.startup_autostart.is_empty(),
        "a cancelled entry never enters the snapshot"
    );
    assert!(
        !harness.state.session_lock.is_locked(),
        "the sequence must end unlocked"
    );
}

#[test]
fn a_removed_then_readded_entry_runs_again() {
    // The snapshot tracks the live file, not history: add runs, removal is
    // silent and shrinks the snapshot, and re-adding the identical entry
    // runs it again. Regression pin for a grow-only snapshot (extend
    // without shrink), which made the re-add silent forever: removal
    // memory must never outlive the file.
    let marker = marker_path("readded");
    let entry = touch_entry(&marker);
    let mut fixture = Fixture::with_config("");
    fixture.rewrite(&format!("[autostart]\ncommands = [\"{entry}\"]\n"));
    let added = fixture.reload();
    assert!(
        applied(&added).contains(&field::AUTOSTART.to_owned()),
        "the new entry should apply: {added:?}"
    );
    wait_for_marker(&marker);

    fixture.rewrite("[autostart]\ncommands = []\n");
    let removed = fixture.reload();
    assert!(
        applied(&removed).is_empty() && refused(&removed).is_empty(),
        "removal runs nothing and refuses nothing: {removed:?}"
    );
    assert!(
        fixture.state.startup_autostart.is_empty(),
        "removal must shrink the snapshot -- nothing is remembered past the file"
    );

    fixture.rewrite(&format!("[autostart]\ncommands = [\"{entry}\"]\n"));
    let readded = fixture.reload();
    assert!(
        applied(&readded).contains(&field::AUTOSTART.to_owned()),
        "the re-added entry is new again and must run: {readded:?}"
    );
    wait_for_marker(&marker);
}

#[test]
fn a_floating_modifier_reload_applies_and_a_bad_one_is_refused() {
    let mut fixture = Fixture::with_config("");
    assert_eq!(fixture.state.floating_modifier, scoot_ipc::Modifier::Super);
    fixture.rewrite("[floating]\nmodifier = \"alt\"\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::FLOATING_MODIFIER.to_owned()],
        "{response:?}"
    );
    assert_eq!(fixture.state.floating_modifier, scoot_ipc::Modifier::Alt);
    // Not a modifier: refused by name, and the session keeps Alt.
    fixture.rewrite("[floating]\nmodifier = \"hyper\"\n");
    let response = fixture.reload();
    assert!(applied(&response).is_empty(), "{response:?}");
    assert_eq!(refused(&response).len(), 1, "{response:?}");
    assert!(
        refused(&response)[0].starts_with(field::FLOATING_MODIFIER)
            && refused(&response)[0].contains("hyper"),
        "{response:?}"
    );
    assert_eq!(fixture.state.floating_modifier, scoot_ipc::Modifier::Alt);
    // Back to a real one: applied; then unchanged: silent.
    fixture.rewrite("[floating]\nmodifier = \"ctrl\"\n");
    let response = fixture.reload();
    assert_eq!(applied(&response), &[field::FLOATING_MODIFIER.to_owned()]);
    assert_eq!(fixture.state.floating_modifier, scoot_ipc::Modifier::Ctrl);
    let response = fixture.reload();
    assert!(applied(&response).is_empty() && refused(&response).is_empty());
}

#[test]
fn an_xwayland_fractional_reload_applies_and_a_bad_one_is_refused() {
    use crate::compositor::config::XwaylandFractional;

    let mut fixture = Fixture::with_config("");
    assert_eq!(fixture.state.xwayland_fractional, XwaylandFractional::Sharp);
    fixture.rewrite("[xwayland]\nfractional = \"light\"\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &[field::FRACTIONAL.to_owned()],
        "{response:?}"
    );
    assert_eq!(fixture.state.xwayland_fractional, XwaylandFractional::Light);
    // Not a choice: refused by name, and the session keeps light.
    fixture.rewrite("[xwayland]\nfractional = \"crisp\"\n");
    let response = fixture.reload();
    assert!(applied(&response).is_empty(), "{response:?}");
    assert_eq!(refused(&response).len(), 1, "{response:?}");
    assert!(
        refused(&response)[0].starts_with(field::FRACTIONAL)
            && refused(&response)[0].contains("crisp"),
        "{response:?}"
    );
    assert_eq!(fixture.state.xwayland_fractional, XwaylandFractional::Light);
    // Back to a real one: applied; then unchanged: silent.
    fixture.rewrite("[xwayland]\nfractional = \"sharp\"\n");
    let response = fixture.reload();
    assert_eq!(applied(&response), &[field::FRACTIONAL.to_owned()]);
    assert_eq!(fixture.state.xwayland_fractional, XwaylandFractional::Sharp);
    let response = fixture.reload();
    assert!(applied(&response).is_empty() && refused(&response).is_empty());
}

// -------------------------------------------------------------------------
// Per-output position and live mode changes
// -------------------------------------------------------------------------

/// A reloaded `[[outputs]]` `mode` resizes a headless output live: the
/// render target, the `Space` geometry and the core's area all follow the
/// new size, reported under `outputs.<name>.mode` -- and a second reload
/// of the same file is silent.
#[test]
fn reload_applies_an_output_mode_live_by_resizing() {
    let mut fixture = Fixture::with_config("");
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");
    assert_eq!(origin_of(&fixture.state, second), (CANVAS, 0));

    fixture.rewrite("[[outputs]]\nname = \"headless-2\"\nmode = \"300x150\"\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["outputs.headless-2.mode".to_owned()],
        "the new mode should apply: {response:?}"
    );
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    // The render target follows the mode, like a host resize.
    let backend = fixture
        .state
        .backends
        .get(&second)
        .expect("the second output's target");
    assert_eq!(backend.size(), (300, 150));
    let output = fixture.state.outputs.get(second).expect("the output");
    let geometry = fixture
        .state
        .space
        .output_geometry(output)
        .expect("a mapped output's geometry");
    assert_eq!((geometry.size.w, geometry.size.h), (300, 150));
    // The core lays out against the resized area, at the packed origin.
    let areas = fixture.state.world.outputs();
    let (_, area) = areas
        .iter()
        .find(|(id, _)| *id == second)
        .expect("the core knows the second output");
    assert_eq!((area.x, area.y, area.w, area.h), (CANVAS, 0, 300, 150));

    // Same file again: nothing differed, so nothing reports.
    let again = fixture.reload();
    assert!(
        applied(&again).is_empty() && refused(&again).is_empty(),
        "an identical reload changed nothing it was asked to: {again:?}"
    );
}

/// A reloaded `[[outputs]]` `position` moves a headless output live: the
/// placed output goes exactly to its entry while the primary stays at the
/// origin, reported under `outputs.<name>.position` -- and a second reload
/// is silent.
#[test]
fn reload_applies_an_output_position_live() {
    let mut fixture = Fixture::with_config("");
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");

    fixture.rewrite("[[outputs]]\nname = \"headless-2\"\nposition = [-200, 0]\n");
    fixture.state.needs_render = false;
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["outputs.headless-2.position".to_owned()],
        "the new position should apply: {response:?}"
    );
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));
    assert_eq!(origin_of(&fixture.state, second), (-CANVAS, 0));
    // The core files the moved rectangle, position included.
    let areas = fixture.state.world.outputs();
    let (_, area) = areas
        .iter()
        .find(|(id, _)| *id == second)
        .expect("the core knows the second output");
    assert_eq!(
        (area.x, area.y, area.w, area.h),
        (-CANVAS, 0, CANVAS, CANVAS)
    );
    assert!(
        fixture.state.needs_render,
        "a moved output reloaded without requesting a render"
    );

    fixture.state.needs_render = false;
    let again = fixture.reload();
    assert!(
        applied(&again).is_empty() && refused(&again).is_empty(),
        "an identical reload changed nothing it was asked to: {again:?}"
    );
    assert!(!fixture.state.needs_render);
}

/// Placed outputs hold their entries while unplaced ones repack behind
/// them: the middle output placed far right does not shove the primary
/// aside, and the third output lands past the placed one rather than
/// overlapping it.
#[test]
fn placed_outputs_hold_while_unplaced_repack_behind_them() {
    let mut fixture = Fixture::with_config("");
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");
    let third = headless::add_output(&mut fixture.state, "headless-3", CANVAS, CANVAS)
        .expect("a third headless output");

    fixture.rewrite("[[outputs]]\nname = \"headless-2\"\nposition = [400, 0]\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["outputs.headless-2.position".to_owned()],
        "{response:?}"
    );
    // The primary never moves aside for a later placed output; the
    // unplaced third packs past the placed second's right edge.
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));
    assert_eq!(origin_of(&fixture.state, second), (400, 0));
    assert_eq!(origin_of(&fixture.state, third), (600, 0));
}

/// Overlaps are allowed, not refused or clamped: two outputs on the same
/// origin each keep their own strip, and stepping binds still ring them.
#[test]
fn overlapping_positions_are_allowed_and_announced() {
    let mut fixture = Fixture::with_config("");
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");

    fixture.rewrite("[[outputs]]\nname = \"headless-2\"\nposition = [0, 0]\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["outputs.headless-2.position".to_owned()],
        "an overlapping position applies like any other: {response:?}"
    );
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));
    assert_eq!(origin_of(&fixture.state, second), (0, 0));
    // Both rectangles reach the core, identically.
    let areas = fixture.state.world.outputs();
    assert_eq!(areas.len(), 2);
    assert_eq!((areas[0].1.x, areas[0].1.y), (0, 0));
    assert_eq!((areas[1].1.x, areas[1].1.y), (0, 0));
}

/// A negative origin is a real layout, not a clamp: the monitor left of
/// the primary sits left of it, and the pointer clamp covers the union
/// rather than pinning the pointer to `[0, extent)`.
#[test]
fn a_negative_origin_lays_out_left_of_the_primary() {
    let mut fixture = Fixture::with_config("");
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");

    fixture.rewrite("[[outputs]]\nname = \"headless-2\"\nposition = [-200, -100]\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["outputs.headless-2.position".to_owned()],
        "{response:?}"
    );
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));
    assert_eq!(origin_of(&fixture.state, second), (-CANVAS, -100));
}

/// A replugged placed monitor comes back exactly on its entry while its
/// neighbours stay where they are: adding an output never moves an
/// existing one.
#[test]
fn a_replugged_placed_output_lands_on_its_entry() {
    let mut fixture =
        Fixture::with_config("[[outputs]]\nname = \"headless-2\"\nposition = [-200, 0]\n");
    // The fixture builds its outputs directly, so the entry is stored the
    // way a startup with this file would store it.
    fixture.state.output_entries = crate::compositor::output_config::OutputEntries::from_toml(
        "[[outputs]]\nname = \"headless-2\"\nposition = [-200, 0]\n",
    );
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");
    assert_eq!(origin_of(&fixture.state, second), (-CANVAS, 0));

    // Unplug it: the primary stays, and nothing else moves.
    assert!(fixture.state.remove_output(second));
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));

    // Plug it back: exactly on its entry, neighbours untouched.
    let back = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("the replugged output");
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));
    assert_eq!(origin_of(&fixture.state, back), (-CANVAS, 0));
}

/// A rescale keeps placed outputs exactly on their entries: only the
/// unplaced packing follows the new logical widths.
#[test]
fn rescale_keeps_placed_outputs_on_their_entries() {
    let mut fixture =
        Fixture::with_config("[[outputs]]\nname = \"headless-2\"\nposition = [-200, 0]\n");
    fixture.state.output_entries = crate::compositor::output_config::OutputEntries::from_toml(
        "[[outputs]]\nname = \"headless-2\"\nposition = [-200, 0]\n",
    );
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");
    assert_eq!(origin_of(&fixture.state, second), (-CANVAS, 0));

    fixture.rewrite(
        "[[outputs]]\nname = \"headless-2\"\nposition = [-200, 0]\n\n[output]\nscale = 2.0\n",
    );
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["output.scale".to_owned()],
        "only the scale moved: {response:?}"
    );
    // Halved logical widths, but the placed output never left its entry.
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));
    assert_eq!(origin_of(&fixture.state, second), (-CANVAS, 0));
    let output = fixture.state.outputs.get(second).expect("the output");
    let geometry = fixture
        .state
        .space
        .output_geometry(output)
        .expect("a mapped output's geometry");
    assert_eq!((geometry.size.w, geometry.size.h), (CANVAS / 2, CANVAS / 2));
}

/// A mode for a monitor that is not connected is stored, reported applied,
/// and applies when it is plugged in -- the scale precedent, not a refusal.
#[test]
fn reload_stores_a_mode_for_an_unconnected_output() {
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[[outputs]]\nname = \"DP-1\"\nmode = \"300x150\"\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["outputs.DP-1.mode".to_owned()],
        "an unconnected output's mode stores like a scale does: {response:?}"
    );
    assert!(
        refused(&response).is_empty(),
        "nothing here should refuse: {response:?}"
    );
    assert_eq!(
        fixture.state.output_entries.mode_for("DP-1"),
        Some((300, 150))
    );
    // Plugging it in later sizes it from the stored entry, as startup does.
    let id =
        headless::add_output(&mut fixture.state, "DP-1", 300, 150).expect("the plugged-in output");
    let output = fixture.state.outputs.get(id).expect("the output");
    let mode = output.current_mode().expect("a current mode");
    assert_eq!((mode.size.w, mode.size.h), (300, 150));

    // Same file again: silent -- the stored entry agrees with the file.
    let again = fixture.reload();
    assert!(
        applied(&again).is_empty() && refused(&again).is_empty(),
        "{again:?}"
    );
}

/// Removing an entry's mode resizes back to the session default: the mode
/// the file stops asking for stops applying, the way a removed scale
/// reverts.
#[test]
fn removing_a_mode_reverts_to_the_session_default() {
    let mut fixture =
        Fixture::with_config("[[outputs]]\nname = \"headless\"\nmode = \"300x150\"\n");
    fixture.state.default_size = Some((CANVAS, CANVAS));
    fixture.state.output_entries = crate::compositor::output_config::OutputEntries::from_toml(
        "[[outputs]]\nname = \"headless\"\nmode = \"300x150\"\n",
    );
    assert!(fixture.state.resize_output(300, 150));
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (0, 0));

    fixture.rewrite("");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["outputs.headless.mode".to_owned()],
        "dropping the entry reverts its mode: {response:?}"
    );
    let output = fixture
        .state
        .outputs
        .primary()
        .expect("the headless output")
        .clone();
    let mode = output.current_mode().expect("a current mode");
    assert_eq!((mode.size.w, mode.size.h), (CANVAS, CANVAS));
}

/// A sole output placed away from the origin clamps the pointer to its own
/// rectangle, not to `[0, extent)`: relative motion remembers the origin
/// the layout filed.
#[test]
fn a_placed_sole_output_clamps_the_pointer_to_itself() {
    let mut fixture = Fixture::with_config("");
    fixture.rewrite("[[outputs]]\nname = \"headless\"\nposition = [-200, -100]\n");
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        &["outputs.headless.position".to_owned()],
        "{response:?}"
    );
    assert_eq!(origin_of(&fixture.state, OutputId(1)), (-CANVAS, -100));
    assert_eq!(fixture.state.primary_origin, (-CANVAS, -100));

    // Miles past the far corner: clamped into the placed rectangle.
    fixture
        .state
        .pointer_move_relative(10_000.0, 10_000.0, 10_000.0, 10_000.0);
    let location = fixture
        .state
        .seat
        .get_pointer()
        .expect("a pointer")
        .current_location();
    assert_eq!(
        (location.x, location.y),
        (
            f64::from(-CANVAS + CANVAS - 1),
            f64::from(-100 + CANVAS - 1)
        ),
        "the pointer escaped the placed sole output"
    );
    // And miles back past the origin: clamped to its near corner.
    fixture
        .state
        .pointer_move_relative(-10_000.0, -10_000.0, -10_000.0, -10_000.0);
    let location = fixture
        .state
        .seat
        .get_pointer()
        .expect("a pointer")
        .current_location();
    assert_eq!(
        (location.x, location.y),
        (f64::from(-CANVAS), f64::from(-100)),
        "the pointer escaped the placed sole output"
    );
}

// The look layer end to end: the merge the ticket's evidence requires
// (per-key precedence with a lone user `cursor_size`, the wallpaper unit,
// the derived pair in both directions), the shadowed/invalid reply lists,
// the whole-layer refusal, and the `Look` event firing once per identity
// change.
//
// These tests pass their layer explicitly through `reload_with_state`, so
// none depends on ambient `SCOOT_LOOK_STATE`/`XDG_STATE_HOME` and none can
// leak into another test through process-global environment state.

use super::LookLayerState;
use crate::compositor::look_layer::{Fragment, LookIdentity};
use scoot_ipc::{EventKind, ReloadScope, decode};
use std::io::{BufRead, BufReader};

fn look_fragment(text: &str, name: &str, hash: &str) -> Fragment {
    Fragment {
        text: text.to_owned(),
        identity: LookIdentity {
            name: Some(name.to_owned()),
            source_hash: hash.to_owned(),
        },
    }
}

const LOOK_APPEARANCE: &str = r##"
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
"##;

fn reload_with_look(fixture: &mut Fixture, text: &str) -> Response {
    fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            text, "moonrise", "hash-a",
        )))
}

fn shadowed(response: &Response) -> &[String] {
    match response {
        Response::Reloaded { shadowed, .. } => shadowed,
        other => panic!("expected a reload report, got {other:?}"),
    }
}

fn invalid(response: &Response) -> &[String] {
    match response {
        Response::Reloaded { invalid, .. } => invalid,
        other => panic!("expected a reload report, got {other:?}"),
    }
}

#[test]
fn a_lone_user_cursor_size_keeps_the_look_theme_and_accent() {
    let mut fixture = Fixture::with_config("[appearance]\ncursor_size = 32\n");
    let response = reload_with_look(&mut fixture, LOOK_APPEARANCE);
    assert_eq!(
        fixture.state.appearance.cursor_size, 32,
        "the user's size wins: {response:?}"
    );
    assert_eq!(
        fixture.state.appearance.cursor_theme.as_deref(),
        Some("Mocu"),
        "the look's theme survives a lone user size: {response:?}"
    );
    assert_eq!(
        shadowed(&response),
        ["appearance.cursor_size"],
        "only the overridden key is shadowed: {response:?}"
    );
    assert!(
        applied(&response).contains(&"appearance.cursor_size".to_owned()),
        "the size applied: {response:?}"
    );
}

#[test]
fn a_user_wallpaper_color_wins_the_unit_whole() {
    let mut fixture = Fixture::with_config("[wallpaper]\ncolor = \"#112233\"\n");
    let response = reload_with_look(
        &mut fixture,
        "[wallpaper]\nimage = \"/looks/moonrise.png\"\nmode = \"fill\"\n",
    );
    assert_eq!(
        shadowed(&response),
        ["wallpaper"],
        "the unit reports as one entry: {response:?}"
    );
    match fixture.state.wallpaper.live_section() {
        Some(section) => {
            assert!(
                section.json.contains("#112233"),
                "the user's color is what runs: {}",
                section.json
            );
            assert!(
                !section.json.contains("moonrise.png"),
                "the look's image does not leak in: {}",
                section.json
            );
        }
        None => panic!("the user's section should run: {response:?}"),
    }
}

#[test]
fn a_user_active_width_alone_drops_the_look_inactive_width() {
    let mut fixture = Fixture::with_config("[appearance]\nfocus_ring_width = 5\n");
    let response = reload_with_look(&mut fixture, LOOK_APPEARANCE);
    assert_eq!(
        fixture.state.appearance.focus_ring_width, 5,
        "the user's width wins: {response:?}"
    );
    assert_eq!(
        fixture.state.appearance.focus_ring_inactive_width, None,
        "the look's inactive width is dropped so the unset value follows the user's: {response:?}"
    );
}

#[test]
fn a_user_inactive_width_alone_keeps_the_look_active_width() {
    let mut fixture = Fixture::with_config("[appearance]\nfocus_ring_inactive_width = 4\n");
    let response = reload_with_look(&mut fixture, LOOK_APPEARANCE);
    assert_eq!(
        fixture.state.appearance.focus_ring_width, 2,
        "the look's active width stays: {response:?}"
    );
    assert_eq!(
        fixture.state.appearance.focus_ring_inactive_width,
        Some(4),
        "the user's inactive width wins: {response:?}"
    );
}

#[test]
fn a_forbidden_layer_key_refuses_the_whole_reload() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    let response = reload_with_look(
        &mut fixture,
        "[appearance]\nbackground_color = \"#2B3648\"\n[binds]\n\"super+h\" = \"close\"\n",
    );
    match &response {
        Response::Error { message } => assert!(
            message.contains("look layer") && message.contains("keeping the running config"),
            "the refusal names the layer and keeps the session: {response:?}"
        ),
        other => panic!("a forbidden layer key must refuse the reload: {other:?}"),
    }
    assert_eq!(
        fixture.state.world.config().gap,
        Config::default().gap,
        "everything is kept: the user's own gap never applied"
    );
}

#[test]
fn a_bad_layer_value_refuses_the_whole_reload() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    let response = reload_with_look(&mut fixture, "[appearance]\nbackground_color = \"nope\"\n");
    match &response {
        Response::Error { .. } => {}
        other => panic!("a bad layer value must refuse the reload: {other:?}"),
    }
    assert_eq!(fixture.state.world.config().gap, Config::default().gap);
}

#[test]
fn a_bad_user_color_falls_back_to_the_layer_and_reports_both_lists() {
    let mut fixture = Fixture::with_config("[appearance]\nbackground_color = \"nope\"\n");
    let response = reload_with_look(&mut fixture, LOOK_APPEARANCE);
    assert_eq!(
        invalid(&response),
        ["appearance.background_color"],
        "the bad user value is invalid: {response:?}"
    );
    assert_eq!(
        shadowed(&response),
        ["appearance.background_color"],
        "and shadowing: {response:?}"
    );
}

#[test]
fn a_broken_layer_refuses_the_reload_and_keeps_everything() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    let response = fixture.state.reload_with_state(LookLayerState::Broken(
        "the look layer at /x cannot be read (dangling)".to_owned(),
    ));
    match &response {
        Response::Error { message } => assert!(
            message.contains("keeping the running config"),
            "the refusal keeps the session: {response:?}"
        ),
        other => panic!("a broken layer must refuse the reload: {other:?}"),
    }
    assert_eq!(fixture.state.world.config().gap, Config::default().gap);
}

/// Subscribes a fresh connection to `Look`: the reader carries a timeout,
/// so a missing event fails instead of hanging the suite.
fn look_subscriber(state: &mut State) -> BufReader<UnixStream> {
    let (server, client) = UnixStream::pair().expect("a socket pair");
    let response = state.subscribe(7, server, vec![EventKind::Look]);
    assert!(
        matches!(response, Response::Subscribed { .. }),
        "subscribing answers subscribed, got {response:?}"
    );
    client
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout, so a missing event fails instead of hanging the suite");
    BufReader::new(client)
}

fn next_event(reader: &mut BufReader<UnixStream>) -> Response {
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .expect("the event arrived within the timeout");
    decode(&line).expect("a decodable event")
}

#[test]
fn the_look_event_fires_once_per_identity_change() {
    let mut fixture = Fixture::with_config("");
    let mut reader = look_subscriber(&mut fixture.state);

    fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_APPEARANCE,
            "moonrise",
            "hash-a",
        )));
    match next_event(&mut reader) {
        Response::LookChanged { name, source_hash } => {
            assert_eq!(name.as_deref(), Some("moonrise"));
            assert_eq!(source_hash, "hash-a");
        }
        other => panic!("the first layered reload emits once: {other:?}"),
    }

    // Same identity twice emits nothing.
    fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_APPEARANCE,
            "moonrise",
            "hash-a",
        )));
    reader
        .get_mut()
        .set_nonblocking(true)
        .expect("non-blocking for the silence check");
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
        other => panic!("the same identity emits nothing: {other:?} {line:?}"),
    }
    reader
        .get_mut()
        .set_nonblocking(false)
        .expect("blocking again afterwards");

    // A new hash emits once more; the layer going away emits with no name.
    fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_APPEARANCE,
            "moonrise",
            "hash-b",
        )));
    match next_event(&mut reader) {
        Response::LookChanged { source_hash, .. } => assert_eq!(source_hash, "hash-b"),
        other => panic!("a changed identity emits: {other:?}"),
    }
    fixture.state.reload_with_state(LookLayerState::Absent);
    match next_event(&mut reader) {
        Response::LookChanged { name, .. } => assert_eq!(name, None),
        other => panic!("the layer going away emits: {other:?}"),
    }
}

#[test]
fn a_stale_cursor_answer_is_dropped() {
    use crate::compositor::cursor::{Cursor, CursorBuilt, RebuildInput};

    // Two cursor-changing reloads in quick succession: the older worker's
    // answer must not overwrite the newer one.
    let mut fixture = Fixture::with_config("");
    fixture.state.cursor_generation = 41;
    let input = RebuildInput {
        size: 24,
        color: Color::new(1.0, 0.0, 0.0, 1.0),
        theme_name: None,
        icon: None,
        scales: Vec::new(),
    };
    let stale = CursorBuilt {
        generation: 40,
        rebuilt: Cursor::rebuild_async(input),
    };
    fixture.state.install_cursor(stale);
    assert_eq!(
        fixture.state.cursor.theme().size(),
        16,
        "a stale answer installs nothing: the startup size stands"
    );
}

// -- Look-scoped reload -------------------------------------------------------
//
// `Request::ReloadLook` merges the freshly read layer
// under a snapshot of the user file from the last successful plain load,
// swapping only what the layer supplies. These tests pass both the plain
// and the scoped layers explicitly (`reload_with_state` /
// `reload_scoped_with_state`), so none depends on ambient
// `SCOOT_LOOK_STATE`/`XDG_STATE_HOME`.

/// Two minimal look fragments: the same key, different values, so a scoped
/// reload from one to the other visibly swaps exactly one field.
const LOOK_BG_A: &str = "[appearance]\nbackground_color = \"#111111\"\n";
const LOOK_BG_B: &str = "[appearance]\nbackground_color = \"#222222\"\n";

/// Two minimal look fragments swapping the focus ring colors (the ticket's
/// ginger `#FF9A30` vs music-desk `#3D579A` shape): the compositor's
/// decorations must follow the layer live, not keep the startup snapshot
/// until restart.
const LOOK_FOCUS_A: &str = "[appearance]\nfocus_ring_active_color = \"#FF9A30\"\nfocus_ring_inactive_color = \"#4E2913\"\n";
const LOOK_FOCUS_B: &str = "[appearance]\nfocus_ring_active_color = \"#3D579A\"\nfocus_ring_inactive_color = \"#D5D7DD\"\n";

fn reload_scoped_with_look(fixture: &mut Fixture, text: &str, name: &str, hash: &str) -> Response {
    fixture
        .state
        .reload_scoped_with_state(LookLayerState::Present(look_fragment(text, name, hash)))
}

fn scope_of(response: &Response) -> Option<ReloadScope> {
    match response {
        Response::Reloaded { scope, .. } => *scope,
        other => panic!("expected a reload report, got {other:?}"),
    }
}

fn background_of(fixture: &Fixture) -> Color {
    fixture.state.appearance.background_color
}

fn assert_background(fixture: &Fixture, hex: &str, response: &Response) {
    assert_eq!(
        background_of(fixture),
        Color::parse(hex).expect("a parsable color"),
        "the background is {hex}: {response:?}"
    );
}

#[test]
fn a_scoped_reload_swaps_only_the_look_and_names_its_scope() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    let plain = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_BG_A, "a", "hash-a",
        )));
    assert_eq!(scope_of(&plain), None, "a plain reload omits the scope");
    assert_eq!(fixture.state.world.config().gap, 20);
    assert_background(&fixture, "#111111", &plain);
    assert_eq!(
        fixture.state.user_snapshot.as_deref(),
        Some("[layout]\ngap = 20\n"),
        "the plain load snapshots the file it ran"
    );

    let scoped = reload_scoped_with_look(&mut fixture, LOOK_BG_B, "b", "hash-b");
    assert_eq!(
        scope_of(&scoped),
        Some(ReloadScope::Look),
        "the reply says which scope ran: {scoped:?}"
    );
    assert!(
        applied(&scoped).contains(&field::BACKGROUND.to_owned()),
        "the layer's background applied: {scoped:?}"
    );
    assert_background(&fixture, "#222222", &scoped);
    assert_eq!(
        fixture.state.world.config().gap,
        20,
        "a look swap moves no layout"
    );
    assert_eq!(
        fixture.state.user_snapshot.as_deref(),
        Some("[layout]\ngap = 20\n"),
        "the scoped reload never advances the snapshot"
    );
    assert_eq!(
        fixture
            .state
            .look_identity
            .as_ref()
            .and_then(|identity| identity.name.clone())
            .as_deref(),
        Some("b"),
        "the layer identity commits after the scoped apply"
    );
}

#[test]
fn a_scoped_reload_swaps_focus_ring_colors_live_and_requests_render() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    let plain = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_FOCUS_A,
            "a",
            "hash-a",
        )));
    assert_eq!(
        fixture.state.appearance.focus_ring_active_color,
        Color::parse("#FF9A30").expect("a parsable color"),
        "the plain load applies the layer's focus: {plain:?}"
    );
    // Quiet the render the plain reload requested, so `needs_render` below
    // witnesses the scoped reload's own `request_render` and nothing else.
    fixture.state.needs_render = false;
    fixture.state.scene_dirty = false;

    let scoped = reload_scoped_with_look(&mut fixture, LOOK_FOCUS_B, "b", "hash-b");
    assert_eq!(
        scope_of(&scoped),
        Some(ReloadScope::Look),
        "the reply says which scope ran: {scoped:?}"
    );
    for name in [field::RING_ACTIVE, field::RING_INACTIVE] {
        assert!(
            applied(&scoped).contains(&name.to_owned()),
            "{name} was not reported applied: {scoped:?}"
        );
    }
    assert_eq!(
        fixture.state.appearance.focus_ring_active_color,
        Color::parse("#3D579A").expect("a parsable color"),
        "the focused ring follows the layer live: {scoped:?}"
    );
    assert_eq!(
        fixture.state.appearance.focus_ring_inactive_color,
        Color::parse("#D5D7DD").expect("a parsable color"),
        "the unfocused ring follows the layer live: {scoped:?}"
    );
    assert!(
        fixture.state.needs_render,
        "a ring-color swap requests a render, or the screenshot keeps the old frame: {scoped:?}"
    );
}

#[test]
fn a_scoped_reload_spawns_no_new_autostart_entry() {
    let marker = marker_path("scoped-autostart");
    let mut fixture = Fixture::with_config("");
    fixture.state.reload_with_state(LookLayerState::Absent);

    // A pending edit the user has not reloaded yet: a new spawn entry.
    fixture.rewrite(&format!(
        "[autostart]\ncommands = [\"{}\"]\n",
        touch_entry(&marker)
    ));
    let scoped = reload_scoped_with_look(&mut fixture, LOOK_BG_B, "b", "hash-b");
    assert_eq!(scope_of(&scoped), Some(ReloadScope::Look));
    assert!(
        !applied(&scoped).contains(&field::AUTOSTART.to_owned()),
        "no autostart entry runs on a look swap: {scoped:?}"
    );
    assert_marker_never_appears(&marker);
    assert!(
        fixture.state.startup_autostart.is_empty(),
        "the spawn-delta snapshot freezes on a scoped reload"
    );

    // The plain reload afterwards runs exactly that entry.
    let plain = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_BG_B, "b", "hash-b",
        )));
    assert_eq!(scope_of(&plain), None);
    assert!(
        applied(&plain).contains(&field::AUTOSTART.to_owned()),
        "the pending entry runs on the plain reload: {plain:?}"
    );
    wait_for_marker(&marker);
}

#[test]
fn a_scoped_reload_leaves_a_pending_bind_for_the_plain_reload() {
    let mut fixture = Fixture::with_config("[binds]\n\"super+a\" = \"close\"\n");
    fixture.state.reload_with_state(LookLayerState::Absent);
    let key = |name: &str| crate::compositor::input::keysym_named(name).expect("a named key");
    let super_only = Modifiers {
        super_: true,
        ..Modifiers::default()
    };
    assert!(
        fixture
            .state
            .keybindings
            .match_key(key("a"), super_only)
            .is_some(),
        "bind A runs before the pending edit"
    );

    // A pending edit: one more bind the user has not reloaded yet.
    fixture.rewrite("[binds]\n\"super+a\" = \"close\"\n\"super+b\" = \"close\"\n");
    let scoped = reload_scoped_with_look(&mut fixture, LOOK_BG_B, "b", "hash-b");
    assert_eq!(scope_of(&scoped), Some(ReloadScope::Look));
    assert!(
        !applied(&scoped).contains(&field::BINDS.to_owned()),
        "no bind swaps on a look swap: {scoped:?}"
    );
    assert!(
        fixture
            .state
            .keybindings
            .match_key(key("b"), super_only)
            .is_none(),
        "the pending bind waits for the plain reload"
    );
    assert!(
        fixture
            .state
            .keybindings
            .match_key(key("a"), super_only)
            .is_some(),
        "the applied bind survives the swap"
    );

    let plain = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_BG_B, "b", "hash-b",
        )));
    assert!(
        applied(&plain).contains(&field::BINDS.to_owned()),
        "the pending bind applies on the plain reload: {plain:?}"
    );
    assert!(
        fixture
            .state
            .keybindings
            .match_key(key("b"), super_only)
            .is_some(),
        "the pending bind fires after the plain reload"
    );
}

#[test]
fn a_scoped_reload_applies_despite_a_half_written_user_file() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_BG_A, "a", "hash-a",
        )));
    assert_eq!(fixture.state.world.config().gap, 20);

    // The user is mid-keystroke: the file does not parse at all.
    fixture.rewrite("this is not valid toml [[[");
    let scoped = reload_scoped_with_look(&mut fixture, LOOK_BG_B, "b", "hash-b");
    assert_eq!(scope_of(&scoped), Some(ReloadScope::Look));
    assert!(
        applied(&scoped).contains(&field::BACKGROUND.to_owned()),
        "the swap applies without reading the broken file: {scoped:?}"
    );
    assert_background(&fixture, "#222222", &scoped);
    assert_eq!(
        fixture.state.world.config().gap,
        20,
        "the half-written gap never applied"
    );

    // The plain reload afterwards still refuses the broken file -- and keeps
    // what the swap applied.
    let refused = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_BG_B, "b", "hash-b",
        )));
    assert!(
        matches!(refused, Response::Error { .. }),
        "a broken file refuses the plain reload: {refused:?}"
    );
    assert_background(&fixture, "#222222", &refused);

    // Once the file parses again, the plain reload applies the pending
    // edits (a new gap and a new bind) on top of the swapped look.
    fixture.rewrite("[layout]\ngap = 24\n[binds]\n\"super+n\" = \"close\"\n");
    let plain = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_BG_B, "b", "hash-b",
        )));
    assert!(
        applied(&plain).contains(&field::GAP.to_owned())
            && applied(&plain).contains(&field::BINDS.to_owned()),
        "the pending edits apply on the plain reload: {plain:?}"
    );
    assert_eq!(fixture.state.world.config().gap, 24);
    assert_background(&fixture, "#222222", &plain);
}

#[test]
fn the_snapshot_advances_only_on_a_successful_plain_load() {
    let mut fixture = Fixture::with_config("[appearance]\ncursor_size = 32\n");
    fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            "[appearance]\ncursor_size = 24\nbackground_color = \"#111111\"\n",
            "a",
            "hash-a",
        )));
    assert_eq!(fixture.state.appearance.cursor_size, 32);
    assert_eq!(
        fixture.state.user_snapshot.as_deref(),
        Some("[appearance]\ncursor_size = 32\n")
    );

    // A broken file refuses the plain reload -- and the snapshot keeps the
    // last applied file, not the broken bytes.
    fixture.rewrite("this is not valid toml [[[");
    let refused = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            "[appearance]\ncursor_size = 24\nbackground_color = \"#111111\"\n",
            "a",
            "hash-a",
        )));
    assert!(matches!(refused, Response::Error { .. }));
    assert_eq!(
        fixture.state.user_snapshot.as_deref(),
        Some("[appearance]\ncursor_size = 32\n"),
        "a refused reload advances nothing"
    );

    // Proof it is the old snapshot: the scoped merge still sees the user's
    // size, so the layer's size stays shadowed. Had the snapshot cleared to
    // defaults, the layer's 24 would apply instead.
    let scoped = reload_scoped_with_look(
        &mut fixture,
        "[appearance]\ncursor_size = 24\nbackground_color = \"#222222\"\n",
        "b",
        "hash-b",
    );
    assert_eq!(scope_of(&scoped), Some(ReloadScope::Look));
    assert_eq!(
        fixture.state.appearance.cursor_size, 32,
        "the snapshot still holds the applied file: {scoped:?}"
    );
    assert_background(&fixture, "#222222", &scoped);
}

#[test]
fn a_refused_scoped_reload_leaves_everything_untouched() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    let plain = fixture
        .state
        .reload_with_state(LookLayerState::Present(look_fragment(
            LOOK_BG_A, "a", "hash-a",
        )));
    assert_background(&fixture, "#111111", &plain);

    let refused = fixture
        .state
        .reload_scoped_with_state(LookLayerState::Broken(
            "the look layer cannot be read".to_owned(),
        ));
    match &refused {
        Response::Error { message } => assert!(
            message.contains("keeping the running config"),
            "the refusal keeps the session: {refused:?}"
        ),
        other => panic!("a broken layer must refuse the scoped reload: {other:?}"),
    }
    assert_background(&fixture, "#111111", &refused);
    assert_eq!(fixture.state.world.config().gap, 20);
    assert_eq!(
        fixture.state.user_snapshot.as_deref(),
        Some("[layout]\ngap = 20\n"),
        "a refused scoped reload moves neither the snapshot nor the session"
    );
    assert_eq!(
        fixture
            .state
            .look_identity
            .as_ref()
            .and_then(|identity| identity.name.clone())
            .as_deref(),
        Some("a"),
        "a refused scoped reload never advances the identity past what applied"
    );
}

#[test]
fn a_scoped_reload_with_no_layer_refuses_and_keeps_the_session() {
    let mut fixture = Fixture::with_config("[layout]\ngap = 20\n");
    fixture.state.reload_with_state(LookLayerState::Absent);
    assert_eq!(fixture.state.world.config().gap, 20);

    let refused = fixture
        .state
        .reload_scoped_with_state(LookLayerState::Absent);
    match &refused {
        Response::Error { message } => assert!(
            message.contains("no look layer"),
            "the refusal names the missing layer: {refused:?}"
        ),
        other => panic!("a scoped reload with no layer must refuse: {other:?}"),
    }
    assert_eq!(fixture.state.world.config().gap, 20);
    assert!(
        fixture.state.look_identity.is_none(),
        "nothing applied, so no identity was recorded"
    );
}

// -- corner_radius damage reset -------------------------------------------------

use smithay::backend::renderer::element::{Element, Id};
use smithay::backend::renderer::utils::{CommitCounter, OpaqueRegions};
use smithay::utils::{Buffer as BufferSpace, Physical, Rectangle, Scale};

/// A steady window element: same id, same commit, same geometry, no damage
/// -- what the damage tracker sees across a radius-only reload, when no
/// client commits alongside it.
struct SteadyWindow {
    id: Id,
    geom: Rectangle<i32, Physical>,
}

impl Element for SteadyWindow {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        CommitCounter::default()
    }

    fn src(&self) -> Rectangle<f64, BufferSpace> {
        Rectangle::from_size((f64::from(self.geom.size.w), f64::from(self.geom.size.h)).into())
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geom
    }

    fn opaque_regions(&self, _scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::from_slice(&[Rectangle::new((0, 0).into(), self.geom.size)])
    }
}

/// A runtime `corner_radius` toggle must repaint the margin and corner
/// pixels on a damage-tracked backend, not just ask for a render.
///
/// `Rounded` forwards the inner element's commit counter, so a radius
/// change alone gives the damage tracker nothing new: same id, same
/// commit, same geometry, empty damage since. `finish_reload` therefore
/// forgets every backend's damage history on a radius change, and the next
/// frame repaints the whole output. This drives one backend's tracker at
/// buffer age 1 -- the `--tty` dumb tier's real age, where the stale
/// pixels lived (`--headless` and `--nested` pass age 0 and always repaint
/// fully) -- through the same elements before and after the reload:
/// steady `None`, then full-output damage after. Neuter check: without the
/// reset in `finish_reload` the last `damage_output` reports `None`.
#[test]
fn a_corner_radius_reload_forces_full_damage_on_a_tracked_backend() {
    let mut fixture = Fixture::with_config("[appearance]\ncorner_radius = 0\n");
    let output = fixture
        .state
        .outputs
        .primary_id()
        .expect("a headless harness has an output");
    let window = SteadyWindow {
        id: Id::new(),
        geom: Rectangle::from_size((CANVAS, CANVAS).into()),
    };
    let elements = std::slice::from_ref(&window);
    let damage_of = |fixture: &mut Fixture, age: usize| {
        fixture
            .state
            .backends
            .get_mut(&output)
            .expect("a headless backend")
            .damage_output_for_test(age, elements)
            .expect("an output with a mode")
    };
    assert!(
        damage_of(&mut fixture, 0).is_some(),
        "age 0 always repaints fully"
    );
    assert_eq!(
        damage_of(&mut fixture, 1),
        None,
        "a steady frame at buffer age 1 damages nothing"
    );
    fixture.rewrite("[appearance]\ncorner_radius = 12\n");
    let response = fixture.reload();
    assert!(
        applied(&response).contains(&field::CORNER_RADIUS.to_owned()),
        "the radius change must report: {response:?}"
    );
    let damage = damage_of(&mut fixture, 1);
    let Some(damage) = damage else {
        panic!("a radius-only reload must force full damage at age 1, got None");
    };
    let full = Rectangle::<i32, Physical>::from_size((CANVAS, CANVAS).into());
    let covers = damage.iter().fold(
        Rectangle::<i32, Physical>::new((CANVAS, CANVAS).into(), (0, 0).into()),
        |mut acc, rect| {
            let x0 = acc.loc.x.min(rect.loc.x);
            let y0 = acc.loc.y.min(rect.loc.y);
            let x1 = (acc.loc.x + acc.size.w).max(rect.loc.x + rect.size.w);
            let y1 = (acc.loc.y + acc.size.h).max(rect.loc.y + rect.size.h);
            acc.loc = (x0, y0).into();
            acc.size = (x1 - x0, y1 - y0).into();
            acc
        },
    );
    assert!(
        covers.loc.x <= full.loc.x
            && covers.loc.y <= full.loc.y
            && covers.loc.x + covers.size.w >= full.loc.x + full.size.w
            && covers.loc.y + covers.size.h >= full.loc.y + full.size.h,
        "the forced damage must cover the whole output, got {damage:?}"
    );
}

/// A `corner_profile` reload re-cuts every rounded window with no client
/// commit, exactly like a radius change, so it applies live under its own
/// name and takes the same forced full damage (and scanout arming) on a
/// damage-tracked backend. An unknown value warns and falls back to the
/// default rather than refusing the reload.
#[test]
fn a_corner_profile_reload_applies_live_and_forces_full_damage() {
    let mut fixture =
        Fixture::with_config("[appearance]\ncorner_radius = 12\ncorner_profile = \"circular\"\n");
    // Bring the live appearance up to the file first, so the reload under
    // test changes the profile and nothing else.
    fixture.reload();
    fixture.state.scanout_radius_arms_for_test.clear();
    let output = fixture
        .state
        .outputs
        .primary_id()
        .expect("a headless harness has an output");
    let window = SteadyWindow {
        id: Id::new(),
        geom: Rectangle::from_size((CANVAS, CANVAS).into()),
    };
    let elements = std::slice::from_ref(&window);
    let damage_of = |fixture: &mut Fixture, age: usize| {
        fixture
            .state
            .backends
            .get_mut(&output)
            .expect("a headless backend")
            .damage_output_for_test(age, elements)
            .expect("an output with a mode")
    };
    assert!(damage_of(&mut fixture, 0).is_some());
    assert_eq!(damage_of(&mut fixture, 1), None, "steady at age 1");
    fixture.rewrite("[appearance]\ncorner_radius = 12\ncorner_profile = \"continuous\"\n");
    let response = fixture.reload();
    assert!(
        applied(&response).contains(&field::CORNER_PROFILE.to_owned()),
        "the profile change must report: {response:?}"
    );
    assert!(
        !applied(&response).contains(&field::CORNER_RADIUS.to_owned()),
        "the radius did not change: {response:?}"
    );
    assert_eq!(
        fixture.state.appearance.corner_profile,
        CornerProfile::Continuous
    );
    assert!(
        damage_of(&mut fixture, 1).is_some(),
        "a profile-only reload must force damage at age 1"
    );
    assert!(
        !fixture.state.scanout_radius_arms_for_test.is_empty(),
        "a profile reload arms the scanout presenters like a radius reload"
    );

    // A typo degrades to the default for this key only.
    fixture.rewrite("[appearance]\ncorner_radius = 12\ncorner_profile = \"squircle\"\n");
    let response = fixture.reload();
    assert!(
        refused(&response).is_empty(),
        "an unknown profile must not refuse the reload: {response:?}"
    );
    assert_eq!(
        fixture.state.appearance.corner_profile,
        CornerProfile::Circular
    );
    assert_eq!(fixture.state.appearance.corner_radius, 12);
}

/// A `CORNER_RADIUS` reload also visits every output's scanout presenter.
///
/// `Backend::reset_damage` cannot reach the scanout tier (`DrmCompositor`
/// owns its own damage tracker), so the same reload arms one composite-only
/// frame and drops the swapchain slots on each output's scanout presenter.
/// There is no scanout presenter without hardware -- the headless harness
/// has no `Tty` at all -- so this pins what can be pinned off hardware: the
/// reload's scanout loop visits every output exactly once on a radius
/// change, and never on any other appearance change. The arming itself
/// (`arm_force_composite` buys exactly one composite frame) and the slot
/// drop forcing a full redraw (no buffer age left to trust; age 0 repaints
/// everything) are pinned in `tty::scanout`'s own tests and traced against
/// the pinned fork in the fix. Neuter check: removing the scanout loop in
/// `finish_reload` leaves `scanout_radius_arms_for_test` empty and fails
/// below.
#[test]
fn a_corner_radius_reload_visits_every_outputs_scanout_presenter() {
    let mut fixture = Fixture::with_config("[appearance]\ncorner_radius = 0\n");
    let second = headless::add_output(&mut fixture.state, "headless-2", CANVAS, CANVAS)
        .expect("a second headless output");
    let first = fixture
        .state
        .outputs
        .primary_id()
        .expect("a headless harness has an output");
    assert!(
        fixture.state.scanout_radius_arms_for_test.is_empty(),
        "no reload has run yet"
    );
    fixture.rewrite("[appearance]\ncorner_radius = 12\n");
    let response = fixture.reload();
    assert!(
        applied(&response).contains(&field::CORNER_RADIUS.to_owned()),
        "the radius change must report: {response:?}"
    );
    let mut arms = fixture.state.scanout_radius_arms_for_test.clone();
    arms.sort_by_key(|id| id.0);
    let mut expected = vec![first, second];
    expected.sort_by_key(|id| id.0);
    assert_eq!(
        arms, expected,
        "the radius reload must visit every output's scanout presenter once"
    );
    // A non-radius appearance change visits none: the scanout loop is gated
    // on `CORNER_RADIUS` like the damage reset, not on the outer redraw.
    fixture.state.scanout_radius_arms_for_test.clear();
    fixture.rewrite("[appearance]\ncorner_radius = 12\nbackground_color = \"#ff0000\"\n");
    let response = fixture.reload();
    assert!(
        !applied(&response).contains(&field::CORNER_RADIUS.to_owned()),
        "only the background changed: {response:?}"
    );
    assert!(
        fixture.state.scanout_radius_arms_for_test.is_empty(),
        "only a radius change arms the scanout tier, got {:?}",
        fixture.state.scanout_radius_arms_for_test
    );
}

/// The ring tint applies on a plain reload (and so on a look swap, which
/// reloads the layer through the same path): reported under its own name,
/// and the focused window's ring pixels move from the plain active color
/// to the tinted one on the next frame.
#[test]
fn a_reload_applies_the_ring_app_tint_to_the_focused_ring() {
    const BASE: &str = "[layout]\ngap = 20\n[appearance]\nfocus_ring_width = 4\n\
        focus_ring_active_color = \"#2f5596\"\nbackground_color = \"#f7f2ea\"\n";
    let mut fixture = Fixture::with_config(BASE);
    let first = fixture.reload();
    assert!(refused(&first).is_empty(), "{first:?}");
    assert_eq!(fixture.state.appearance.focus_ring_app_tint, 0.0);
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(1),
        info: WindowInfo {
            app_id: "firefox".into(),
            ..WindowInfo::default()
        },
        output: None,
        focus: true,
    });
    fixture.state.apply();
    let rect = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the opened window is placed")
        .rect;
    // Two pixels into the 4 px ring, left of the window, halfway down.
    let (x, y) = (rect.x - 2, rect.y + rect.h / 2);
    let ring = |fixture: &mut Fixture| {
        fixture.state.request_render();
        fixture.state.render();
        let id = fixture.state.outputs.primary_id().expect("an output");
        let pixels = fixture
            .state
            .backends
            .get_mut(&id)
            .expect("a backend")
            .capture(<[u8]>::to_vec)
            .expect("a framebuffer readback");
        crate::compositor::test_support::pixel(&pixels, CANVAS, x, y)
    };
    // BGRA.
    assert_eq!(
        ring(&mut fixture),
        [0x96, 0x55, 0x2f, 0xff],
        "the plain active color"
    );

    fixture.rewrite(&format!("{BASE}focus_ring_app_tint = 0.25\n"));
    fixture.state.needs_render = false;
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        [field::RING_APP_TINT.to_owned()],
        "the tint applies under its own name: {response:?}"
    );
    assert_eq!(fixture.state.appearance.focus_ring_app_tint, 0.25);
    assert!(
        fixture.state.needs_render,
        "a tint change requests a render"
    );
    let hue = f64::from(scoot_look::app_color::app_hue("firefox"));
    let [r, g, b] = scoot_look::app_color::rotate_toward_hue([0x2f, 0x55, 0x96], hue, 0.25);
    assert_eq!(
        ring(&mut fixture),
        [b, g, r, 0xff],
        "the focused ring's hue turns a quarter of the way toward firefox's"
    );

    // And back: a second identical reload is silent, a reload to 0 restores.
    let silent = fixture.reload();
    assert!(applied(&silent).is_empty(), "{silent:?}");
    fixture.rewrite(BASE);
    let back = fixture.reload();
    assert_eq!(applied(&back), [field::RING_APP_TINT.to_owned()]);
    assert_eq!(ring(&mut fixture), [0x96, 0x55, 0x2f, 0xff]);
}

/// The ring glow applies on a plain reload (and so on a look swap):
/// reported under its own name, and the gap just past the focused ring
/// turns from the background toward the ring color on the next frame, and
/// back on a reload to 0.
#[test]
fn a_reload_applies_the_ring_glow_around_the_focused_ring() {
    const BASE: &str = "[layout]\ngap = 20\n[appearance]\nfocus_ring_width = 4\n\
        focus_ring_active_color = \"#2f5596\"\nbackground_color = \"#f7f2ea\"\n";
    let mut fixture = Fixture::with_config(BASE);
    let first = fixture.reload();
    assert!(refused(&first).is_empty(), "{first:?}");
    assert_eq!(fixture.state.appearance.focus_ring_glow, 0.0);
    fixture.state.world.handle_event(Event::WindowOpened {
        id: WindowId(1),
        info: WindowInfo {
            app_id: "firefox".into(),
            ..WindowInfo::default()
        },
        output: None,
        focus: true,
    });
    fixture.state.apply();
    let rect = fixture
        .state
        .world
        .arrange()
        .get(WindowId(1))
        .expect("the opened window is placed")
        .rect;
    // Two pixels past the 4 px ring, left of the window, halfway down.
    let (x, y) = (rect.x - 4 - 2, rect.y + rect.h / 2);
    let gap = |fixture: &mut Fixture| {
        fixture.state.request_render();
        fixture.state.render();
        let id = fixture.state.outputs.primary_id().expect("an output");
        let pixels = fixture
            .state
            .backends
            .get_mut(&id)
            .expect("a backend")
            .capture(<[u8]>::to_vec)
            .expect("a framebuffer readback");
        crate::compositor::test_support::pixel(&pixels, CANVAS, x, y)
    };
    let background = gap(&mut fixture);
    // BGRA, give or take the renderer's rounding of the clear color.
    assert!(
        background
            .iter()
            .zip([0xea, 0xf2, 0xf7, 0xff])
            .all(|(got, want)| got.abs_diff(want) <= 1),
        "no glow: the plain background, {background:?}"
    );

    fixture.rewrite(&format!("{BASE}focus_ring_glow = 0.5\n"));
    fixture.state.needs_render = false;
    let response = fixture.reload();
    assert_eq!(
        applied(&response),
        [field::RING_GLOW.to_owned()],
        "the glow applies under its own name: {response:?}"
    );
    assert_eq!(fixture.state.appearance.focus_ring_glow, 0.5);
    assert!(
        fixture.state.needs_render,
        "a glow change requests a render"
    );
    let lit = gap(&mut fixture);
    // The ring color is darker and bluer than the background on every
    // channel but blue: the glow pulls red and green down.
    assert!(
        lit[1] < background[1] && lit[2] < background[2],
        "the gap past the ring is tinted toward the ring: {lit:?} over {background:?}"
    );

    // A second identical reload is silent; a reload without it restores.
    let silent = fixture.reload();
    assert!(applied(&silent).is_empty(), "{silent:?}");
    fixture.rewrite(BASE);
    let back = fixture.reload();
    assert_eq!(applied(&back), [field::RING_GLOW.to_owned()]);
    assert_eq!(fixture.state.appearance.focus_ring_glow, 0.0);
    assert_eq!(gap(&mut fixture), background);
}

mod accessibility;
mod chrome_fade;
