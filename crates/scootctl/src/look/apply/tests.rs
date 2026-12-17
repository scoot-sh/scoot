//! Swap tests: the transaction against scripted peers. Hermetic: scratch
//! catalogs, state dirs, caches and config homes, never the environment.
//! `apply_with` takes the config home explicitly (pinned to a tempdir in
//! every test); the `None` fallback resolves it from the live environment
//! for production only, and `toolkit_files_follow_the_injected_config_home`
//! re-runs an apply in a child process under a sandboxed HOME and
//! XDG_CONFIG_HOME to prove nothing lands outside it.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use scoot_look::state::{LINK_NAME, RecordRead, read_record};

use super::{
    ApplyOptions, ApplyReport, Availability, BuildTarget, Checks, RenderedFragments, apply_with,
    apply_with_live, build_to_out, cached_complete, collect_chain, foot_needs_legacy,
    is_foot_check_missing, is_foot_version_refusal, joinable_output, parse_foot_version,
    shadowed_from_files_in, validate_dir, validate_entry, write_render_dir,
};
use scoot_look::Origin;

use super::super::leaves::ScriptedLeaves;
use super::super::reload::{BarReload, CompositorReload, ReloadError, Reloaded};
use super::super::toolkit::Dconf;
use scoot_look::catalog::{Catalog, discover_ordered};

static FIXTURE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A scratch dir unique to this test process and call, removed on drop.
fn scratch(tag: &str) -> tempfile::TempDir {
    let id = FIXTURE_COUNTER.fetch_add(1, Ordering::SeqCst);
    tempfile::Builder::new()
        .prefix(&format!(
            "scoot-look-apply-{tag}-{}-{id}-",
            std::process::id()
        ))
        .tempdir()
        .expect("a scratch dir")
}

/// A minimal valid look: the moonrise palette (which clears the contrast
/// bars), a color wallpaper (no image binary needed), and a license (so it
/// validates under every origin).
fn look_toml(name: &str) -> String {
    format!(
        r##"
schema = 1
name = "{name}"
title = "Test {name}"
description = "A test look."
polarity = "dark"
license = "MIT"

[palette]
background = "#2B3648"
foreground = "#F6EEDC"
dim = "#9C8B95"
accent = "#FFA45C"
urgent = "#E87F6A"

[fonts]
ui = "DejaVu Sans"
sans = "DejaVu Sans"
mono = "DejaVu Sans Mono"
size = 10

[shape]
radius = 14
ring-width = 2

[cursor]
theme = "Mocu"
size = 24

[wallpaper]
color = "#2B3648"
mode = "fill"
"##
    )
}

/// Writes a source look `dir/<name>/look.toml`, with `extra` appended.
fn write_look(dir: &Path, name: &str, extra: &str) -> PathBuf {
    let look = dir.join(name);
    std::fs::create_dir_all(&look).expect("a look dir");
    let mut text = look_toml(name);
    text.push_str(extra);
    std::fs::write(look.join("look.toml"), text).expect("a look.toml");
    look
}

struct Fixture {
    catalog: Catalog,
    cache: PathBuf,
    state: PathBuf,
    config: PathBuf,
    _scratch: tempfile::TempDir,
    _root: PathBuf,
}

/// Two looks (`look-a` ring width 2, `look-b` ring width 3), a cache, a
/// state dir and a config home, all scratch. The `TempDir` guard removes
/// the tree on drop, so the suite leaves no `/tmp/scoot-look-catalog-*`
/// dirs behind.
fn fixture(tag: &str) -> Fixture {
    let scratch = scratch(tag);
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    write_look(&sources, "look-a", "");
    let b = look_toml("look-b").replace("ring-width = 2", "ring-width = 3");
    let bdir = sources.join("look-b");
    std::fs::create_dir_all(&bdir).expect("a look dir");
    std::fs::write(bdir.join("look.toml"), b).expect("a look.toml");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    assert_eq!(catalog.entries.len(), 2, "notes: {:?}", catalog.notes);
    let cache = root.join("cache");
    let state = root.join("state");
    let config = root.join("config");
    Fixture {
        catalog,
        cache,
        state,
        config,
        _scratch: scratch,
        _root: root,
    }
}

fn options() -> ApplyOptions {
    ApplyOptions {
        lock_wait: Duration::from_millis(500),
        no_toolkit: false,
        trust: false,
        no_helix: false,
        no_btop: false,
        no_leaves: false,
        from_compositor: false,
        preview: false,
        only_if_generation: None,
        wallpaper: Default::default(),
        nix_claims: Vec::new(),
        stylix_targets: Vec::new(),
    }
}

#[derive(Default)]
struct FakeCompositor {
    script: RefCell<VecDeque<Result<Reloaded, ReloadError>>>,
    calls: Cell<usize>,
}

impl FakeCompositor {
    fn ok(applied: &[&str], shadowed: &[&str]) -> Self {
        Self::with_script(vec![Ok(Reloaded {
            applied: applied.iter().map(|s| (*s).to_owned()).collect(),
            refused: Vec::new(),
            shadowed: shadowed.iter().map(|s| (*s).to_owned()).collect(),
            invalid: Vec::new(),
            fade: None,
        })])
    }

    fn not_running() -> Self {
        Self::with_script(vec![Err(ReloadError::NotRunning(
            "no compositor answers".to_owned(),
        ))])
    }

    fn with_script(script: Vec<Result<Reloaded, ReloadError>>) -> Self {
        Self {
            script: RefCell::new(script.into()),
            calls: Cell::new(0),
        }
    }
}

impl CompositorReload for FakeCompositor {
    fn reload_look(&mut self) -> Result<Reloaded, ReloadError> {
        self.calls.set(self.calls.get() + 1);
        self.script
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Err(ReloadError::Refused("no scripted reply left".to_owned())))
    }
}

struct FakeBar {
    display: String,
    script: RefCell<VecDeque<Result<bool, ReloadError>>>,
    calls: Cell<usize>,
    /// The fade each reload carried, in order.
    fades: RefCell<Vec<Option<scoot_ipc::LookFade>>>,
}

impl FakeBar {
    fn with_script(display: &str, script: Vec<Result<bool, ReloadError>>) -> Self {
        Self {
            display: display.to_owned(),
            script: RefCell::new(script.into()),
            calls: Cell::new(0),
            fades: RefCell::new(Vec::new()),
        }
    }
}

impl BarReload for FakeBar {
    fn display(&self) -> &str {
        &self.display
    }

    fn reload_look(&self, fade: Option<&scoot_ipc::LookFade>) -> Result<bool, ReloadError> {
        self.calls.set(self.calls.get() + 1);
        self.fades.borrow_mut().push(fade.cloned());
        self.script
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Err(ReloadError::Refused("no scripted reply left".to_owned())))
    }
}

#[derive(Default)]
struct FakeChecks {
    font_dir: Option<PathBuf>,
    font_refuse: Option<String>,
    bar_refuse: Option<String>,
    foot_refuse: Option<String>,
    /// The `foot --version` answer the probe reports, if any.
    foot_version: Option<String>,
    /// Models a pre-1.26 foot: refuses fragments carrying the themed keys
    /// (`initial-color-theme`, `[colors-dark]`) with the refusal shape a
    /// real 1.21.0 answers with, and accepts the legacy fragment.
    old_foot: bool,
    /// Models a bar built `--no-default-features`: refuses only fragments
    /// carrying `popup-radius`, recording every fragment seen.
    popup_only: bool,
    /// Models a minimal bar (no `popup`, no `workspaces` module): refuses
    /// fragments carrying `popup-radius` or a `[workspaces]` table, with
    /// the whole-stderr shapes a real minimal binary answers with.
    minimal_bar: bool,
    bar_seen: RefCell<Vec<String>>,
    foot_seen: RefCell<Vec<String>>,
}

impl FakeChecks {
    fn with_fonts(dir: &Path) -> Self {
        for family in ["DejaVu Sans", "DejaVu Sans Mono"] {
            std::fs::write(dir.join(format!("{family}.otf")), b"font").expect("a font file");
        }
        Self {
            font_dir: Some(dir.to_owned()),
            font_refuse: None,
            bar_refuse: None,
            foot_refuse: None,
            foot_version: None,
            old_foot: false,
            popup_only: false,
            minimal_bar: false,
            bar_seen: RefCell::new(Vec::new()),
            foot_seen: RefCell::new(Vec::new()),
        }
    }
}

impl Checks for FakeChecks {
    fn font_file(&self, family: &str) -> Result<Availability<String>, String> {
        if let Some(refusal) = &self.font_refuse {
            return Err(refusal.clone());
        }
        match &self.font_dir {
            Some(dir) => Ok(Availability::Available(
                dir.join(format!("{family}.otf")).display().to_string(),
            )),
            None => Ok(Availability::Unavailable(
                "no `fc-match` on PATH: font files unchecked".to_owned(),
            )),
        }
    }

    fn wallpaper(&self, path: &Path) -> Result<Availability<()>, String> {
        assert!(path.is_file(), "wallpaper resolves to a file");
        Ok(Availability::Available(()))
    }

    fn bar_fragment(&self, fragment: &Path) -> Result<Availability<()>, String> {
        let text = std::fs::read_to_string(fragment).unwrap_or_default();
        self.bar_seen.borrow_mut().push(text.clone());
        // The 1-based line of the first fragment line holding `needle`
        // (what the real parser's `TOML parse error at line N` names).
        let line_of = |needle: &str| {
            text.lines()
                .position(|line| line.contains(needle))
                .map(|index| index + 1)
                .unwrap_or(1)
        };
        if self.popup_only {
            // The shape a real `--no-default-features` bar answers with:
            // a TOML parse summary line plus the unknown-field detail naming
            // `popup-radius` (captured from a real binary; the CLI keys its
            // popup-less re-render off that name in the whole stderr). The
            // line number is the fragment's own `popup-radius` line, the
            // way the real parser reports it.
            if text.contains("popup-radius") {
                return Err(format!(
                    "scootbar: bar.toml: TOML parse error at line {}, column 1\nunknown field `popup-radius`, expected `radius`",
                    line_of("popup-radius")
                ));
            }
            return Ok(Availability::Available(()));
        }
        if self.minimal_bar {
            // The shapes a real minimal bar answers with: the popup refusal
            // above, plus the module-table refusal (an empty
            // `WorkspacesFile` denies every key: `there are no fields`).
            // Captured from a real `--no-default-features` binary; the CLI
            // keys its section drop off the error's line (the table header
            // at or before the span), so the line numbers are the
            // fragment's own, like the real parser's.
            if text.contains("popup-radius") {
                return Err(format!(
                    "scootbar: bar.toml: TOML parse error at line {}, column 1\nunknown field `popup-radius`, expected `radius`",
                    line_of("popup-radius")
                ));
            }
            if text.contains("[workspaces]") {
                return Err(format!(
                    "scootbar: bar.toml: TOML parse error at line {}, column 1\nunknown field `inactive-color`, there are no fields",
                    line_of("inactive-color")
                ));
            }
            return Ok(Availability::Available(()));
        }
        if let Some(refusal) = &self.bar_refuse {
            return Err(refusal.clone());
        }
        assert!(fragment.is_file(), "the bar fragment renders");
        Ok(Availability::Available(()))
    }

    fn foot_fragment(&self, fragment: &Path) -> Result<Availability<()>, String> {
        let text = std::fs::read_to_string(fragment).unwrap_or_default();
        self.foot_seen.borrow_mut().push(text.clone());
        if self.old_foot && (text.contains("initial-color-theme") || text.contains("colors-dark")) {
            // The shape a real foot 1.21.0 answers with (captured from
            // Debian 13): the themed key is not a valid option there.
            return Err(format!(
                "foot fragment refused by foot --check-config: err: config.c:1099: {}:5: [main].initial-color-theme: dark: not a valid option: initial-color-theme",
                fragment.display()
            ));
        }
        if let Some(refusal) = &self.foot_refuse {
            return Err(refusal.clone());
        }
        assert!(fragment.is_file(), "the foot fragment renders");
        Ok(Availability::Available(()))
    }

    fn foot_version(&self) -> Option<String> {
        self.foot_version.clone()
    }
}

#[derive(Default)]
struct FakeDconf {
    live: std::collections::HashMap<String, String>,
    writes: RefCell<Vec<(String, String)>>,
    missing: bool,
}

impl FakeDconf {
    fn absent() -> Self {
        Self {
            live: std::collections::HashMap::new(),
            writes: RefCell::new(Vec::new()),
            missing: true,
        }
    }
}

impl Dconf for FakeDconf {
    fn available(&self) -> bool {
        !self.missing
    }

    fn read(&self, key: &str) -> Result<Option<String>, String> {
        Ok(self.live.get(key).cloned())
    }

    fn write(&self, key: &str, value: &str) -> Result<(), String> {
        self.writes
            .borrow_mut()
            .push((key.to_owned(), value.to_owned()));
        Ok(())
    }

    fn reset(&self, key: &str) -> Result<(), String> {
        self.writes
            .borrow_mut()
            .push((format!("reset {key}"), String::new()));
        Ok(())
    }
}

fn record_of(state: &Path) -> scoot_look::state::Record {
    match read_record(state) {
        RecordRead::Present(record) => record,
        other => panic!("a record reads: {other:?}"),
    }
}

fn link_of(state: &Path) -> PathBuf {
    std::fs::read_link(state.join(LINK_NAME)).expect("a link")
}

#[test]
fn an_offline_apply_records_repoints_and_renders() {
    let fixture = fixture("offline");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    assert_eq!(report.name, "look-a");
    assert_eq!(report.generation, 1);
    assert!(report.reloaded.is_empty());
    assert!(
        !report.skipped.is_empty(),
        "the missing compositor is skipped"
    );
    let record = record_of(&fixture.state);
    assert_eq!(record.name, "look-a");
    assert_eq!(record.generation, 1);
    assert_eq!(record.chosen_by.as_deref(), Some("apply"));
    let rendered = PathBuf::from(&record.rendered);
    assert_eq!(link_of(&fixture.state), rendered);
    for file in [
        "scoot.toml",
        "bar.toml",
        "render.json",
        "mako",
        "wob.ini",
        "fcitx5/theme.conf",
        "fuzzel.ini",
        "swaylock",
        "greet.toml",
        "launch.toml",
        "notify.toml",
    ] {
        let text = std::fs::read_to_string(rendered.join(file)).expect("a rendered file");
        assert!(!text.is_empty(), "{file} renders");
    }
    // The catalog test look names no `[night]`: no temperature file.
    assert!(
        !rendered.join("nightlight").exists(),
        "a nightlight file renders without a temperature"
    );
    // The launcher and locker leaves carry the look's roles: fuzzel's
    // border is the focus ring, the locker's ring the same.
    let fuzzel = std::fs::read_to_string(rendered.join("fuzzel.ini")).expect("fuzzel.ini");
    assert!(
        fuzzel.contains("border=FFA45Cff"),
        "fuzzel border is the focus ring:\n{fuzzel}"
    );
    let swaylock = std::fs::read_to_string(rendered.join("swaylock")).expect("swaylock");
    assert!(
        swaylock.contains("ring-color=FFA45C"),
        "swaylock ring is the focus ring:\n{swaylock}"
    );
    let cache_name = rendered.file_name().expect("a dir name").to_string_lossy();
    assert!(
        cache_name.starts_with("look-a-") && cache_name.len() == "look-a-".len() + 16,
        "the cache dir carries the key: {cache_name}"
    );
}

#[test]
fn the_render_carries_the_greeter_fragment() {
    // Every render carries the login-screen fragment scootgreet reads at
    // system build time (never live). The fixture look's defaults resolve
    // surface to the background and hover/focus/selection to the accent; the
    // app size defaults to 12 pt (16 px by the bar's rule).
    let fixture = fixture("greeter-fragment");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    let greet = std::fs::read_to_string(rendered.join("greet.toml")).expect("greet.toml");
    for line in [
        "background = \"#2B3648\"",
        "foreground = \"#F6EEDC\"",
        "accent = \"#FFA45C\"",
        "surface = \"#2B3648\"",
        "focus = \"#FFA45C\"",
        "font = \"DejaVu Sans\"",
        "font-size = 16",
        "opacity = 1.0",
        "radius = 14",
    ] {
        assert!(greet.contains(line), "missing {line}:\n{greet}");
    }
    let parsed: toml::Table = toml::from_str(&greet).expect("greet.toml parses");
    assert_eq!(parsed["colors"].as_table().expect("colors").len(), 13);
}

#[test]
fn the_render_carries_the_launcher_fragment() {
    // Every render carries the panel fragment scootlaunch reads at every open.
    // The fixture look's defaults resolve surface to the background and
    // hover/focus/selection to the accent; the popup size defaults to the 10 pt
    // size (13 px); the UI font is the look's `fonts.ui`.
    let fixture = fixture("launcher-fragment");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    let launch = std::fs::read_to_string(rendered.join("launch.toml")).expect("launch.toml");
    for line in [
        "background = \"#2B3648\"",
        "foreground = \"#F6EEDC\"",
        "accent = \"#FFA45C\"",
        "surface = \"#2B3648\"",
        "focus = \"#FFA45C\"",
        "selection = \"#FFA45C\"",
        "match = \"#FFA45C\"",
        "font = \"DejaVu Sans\"",
        "font-size = 13",
        "opacity = 1.0",
        "radius = 14",
    ] {
        assert!(launch.contains(line), "missing {line}:\n{launch}");
    }
    let parsed: toml::Table = toml::from_str(&launch).expect("launch.toml parses");
    assert_eq!(parsed["colors"].as_table().expect("colors").len(), 13);
    // The notification fragment renders beside the launcher's, from the
    // same roles: the daemon reads it at start and on re-theme.
    let notify = std::fs::read_to_string(rendered.join("notify.toml")).expect("notify.toml");
    for line in [
        "surface =",
        "focus =",
        "border =",
        "font-size =",
        "opacity =",
    ] {
        assert!(notify.contains(line), "missing {line}:\n{notify}");
    }
    let parsed: toml::Table = toml::from_str(&notify).expect("notify.toml parses");
    assert_eq!(parsed["colors"].as_table().expect("colors").len(), 13);
}

#[test]
fn a_live_swap_never_reaches_the_greeter() {
    // The login screen reads the greeter's look at system build time only. A
    // swap runs entirely inside the session's own roots (state, cache, config
    // home): the catalog sources the greeter's build-time resolution reads stay
    // byte-identical across two swaps, and no swap writes outside the roots.
    // The Nix half of this pin is `nix/tests.nix`, which asserts the
    // explicit-greeter evaluation equals the session-default one file for file.
    let fixture = fixture("greeter-isolation");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    // A ReGreet CSS leaf in one source look, shaped like the greeter's
    // build-time CSS input (planted after discovery: the pin hashes the
    // files on disk, which is what the build-time resolution reads).
    let apps = fixture._root.join("looks/look-a/apps");
    std::fs::create_dir_all(&apps).expect("an apps dir");
    std::fs::write(
        apps.join("regreet.css"),
        "frame.background { color: #FFA45C; }\n",
    )
    .expect("a greeter CSS leaf");
    let before_tree = tree_snapshot(&fixture._root);
    let before_sources = dir_file_contents(&fixture._root.join("looks"));
    let mut compositor = FakeCompositor::with_script(vec![
        Err(ReloadError::NotRunning("no compositor answers".to_owned())),
        Err(ReloadError::NotRunning("no compositor answers".to_owned())),
    ]);
    for name in ["look-a", "look-b"] {
        apply_with_live(
            name,
            &options(),
            &fixture.catalog,
            &fixture.cache,
            &fixture.state,
            Some(&fixture.config),
            &mut compositor,
            &[],
            &checks,
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
        .expect("a swap succeeds");
    }
    assert_eq!(record_of(&fixture.state).name, "look-b");
    assert_eq!(
        dir_file_contents(&fixture._root.join("looks")),
        before_sources,
        "a live swap rewrote the greeter's build-time inputs"
    );
    // Only the cache, the state dir, the config home and the fonts stub gain
    // entries: the catalog sources the greeter reads gain nothing, so a live
    // swap writes no build-time location.
    let after = tree_snapshot(&fixture._root);
    let fresh: Vec<&String> = after
        .iter()
        .filter(|rel| !before_tree.contains(rel))
        .collect();
    let stray: Vec<&&String> = fresh
        .iter()
        .filter(|rel| {
            !rel.starts_with("cache/")
                && !rel.starts_with("state/")
                && !rel.starts_with("config/")
                && !rel.starts_with("fonts/")
        })
        .collect();
    assert!(
        stray.is_empty(),
        "a live swap wrote outside its roots: {stray:?}"
    );
}

#[test]
fn a_from_compositor_apply_records_its_provenance() {
    let fixture = fixture("provenance");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let mut flagged = options();
    flagged.from_compositor = true;
    apply_with_live(
        "look-a",
        &flagged,
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("a compositor-driven apply succeeds");
    assert_eq!(
        record_of(&fixture.state).chosen_by.as_deref(),
        Some("compositor")
    );
}

#[test]
fn a_second_apply_bumps_the_generation() {
    let fixture = fixture("generation");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the second apply succeeds");
    assert_eq!(report.generation, 2);
    assert_eq!(record_of(&fixture.state).name, "look-b");
}

/// A committed swap renders the daemon leaves beside the first-party
/// fragments and runs the leaf signals: `makoctl reload`, the fcitx5
/// reload, and both unit restarts. A look without `[night]` writes no
/// temperature file and restarts no night-light unit.
#[test]
fn a_committed_swap_renders_and_runs_the_daemon_leaves() {
    let fixture = fixture("leaves-run");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let leaves = ScriptedLeaves::ok();
    // The catalog test look names no `[night]`: give this apply one.
    let night =
        look_toml("look-a").replace("[wallpaper]", "[night]\ntemperature = 3400\n\n[wallpaper]");
    std::fs::write(fixture._root.join("looks/look-a/look.toml"), night)
        .expect("a look.toml with night");
    let catalog = discover_ordered(&[(fixture._root.join("looks"), Origin::User)]);
    let report = apply_with_live(
        "look-a",
        &options(),
        &catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &leaves,
        &[],
    )
    .expect("the apply succeeds");
    assert!(report.reloaded.contains(&"mako".to_owned()), "{report:?}");
    assert!(report.reloaded.contains(&"fcitx5".to_owned()), "{report:?}");
    assert!(
        report.reloaded.iter().any(|r| r == "scoot-osd unit"),
        "{report:?}"
    );
    assert!(
        report
            .reloaded
            .iter()
            .any(|r| r == "scoot-nightlight unit (3400K)"),
        "{report:?}"
    );
    assert_eq!(
        leaves.restarted().as_slice(),
        &["scoot-osd", "scoot-nightlight"]
    );
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    let mako = std::fs::read_to_string(rendered.join("mako")).expect("a mako fragment");
    assert!(
        mako.contains("background-color=#2B3648"),
        "look colors reach mako:\n{mako}"
    );
    let wob = std::fs::read_to_string(rendered.join("wob.ini")).expect("a wob fragment");
    assert!(
        wob.contains("bar_color = FFA45Cff"),
        "look colors reach wob:\n{wob}"
    );
    let theme =
        std::fs::read_to_string(rendered.join("fcitx5/theme.conf")).expect("an fcitx5 fragment");
    assert!(
        theme.contains("HighlightColor=#FFA45C"),
        "look colors reach fcitx5:\n{theme}"
    );
    let nightlight =
        std::fs::read_to_string(rendered.join("nightlight")).expect("a nightlight fragment");
    assert!(
        nightlight.contains("temperature=3400"),
        "the temperature reaches the unit:\n{nightlight}"
    );
}

/// A refused reload rolls back before the leaf signals run: the daemons
/// never hear about a swap that did not commit.
#[test]
fn a_rolled_back_swap_runs_no_leaf_signal() {
    let fixture = fixture("leaves-rollback");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor =
        FakeCompositor::with_script(vec![Err(ReloadError::Refused("no".to_owned()))]);
    let leaves = ScriptedLeaves::ok();
    let _ = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &leaves,
        &[],
    )
    .expect_err("the refused reload fails the swap");
    assert!(
        leaves.restarted().is_empty(),
        "a unit restarted on rollback"
    );
}

#[test]
fn an_unknown_look_refuses_and_touches_nothing() {
    let fixture = fixture("unknown");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "nope",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("an unknown look refuses");
    assert!(
        failure.message.contains("unknown look `nope`"),
        "{}",
        failure.message
    );
    assert!(failure.message.contains("look-a"), "{}", failure.message);
    assert!(failure.rolled_back_to.is_none());
    assert!(!fixture.state.join("look.json").exists());
    assert!(!fixture.state.join(LINK_NAME).exists());
}

#[test]
fn a_retired_shipped_name_applies_its_replacement_with_a_note() {
    // The looks built on agent-generated wallpapers left the shipped
    // catalog, as `vinyl-sunset` did before them; a config, script, `scoot
    // msg look-apply` or `look auto` unit that still names one applies the
    // default look, afterglow, and says so.
    for retired in [
        "frostline",
        "graphite",
        "hearth",
        "matte-ink",
        "nocturne",
        "sumi",
        "vinyl-sunset",
    ] {
        let scratch = scratch("retired");
        let root = scratch.path();
        let sources = root.join("looks");
        write_look(&sources, "afterglow", "");
        write_look(&sources, "linen", "");
        let catalog = discover_ordered(&[(sources, Origin::Shipped)]);
        let fonts = root.join("fonts");
        std::fs::create_dir_all(&fonts).expect("a fonts dir");
        let checks = FakeChecks::with_fonts(&fonts);
        let mut compositor = FakeCompositor::not_running();
        let report = apply_with_live(
            retired,
            &options(),
            &catalog,
            &root.join("cache"),
            &root.join("state"),
            Some(&root.join("config")),
            &mut compositor,
            &[],
            &checks,
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
        .unwrap_or_else(|failure| panic!("{retired}: {}", failure.message));
        assert_eq!(report.name, "afterglow", "{retired}");
        assert_eq!(record_of(&root.join("state")).name, "afterglow");
        assert!(
            report.notes.iter().any(|note| {
                note.contains(&format!("`{retired}`")) && note.contains("`afterglow`")
            }),
            "{retired}: {:?}",
            report.notes
        );
    }
}

#[test]
fn a_user_look_named_like_a_retired_one_applies_as_itself() {
    let scratch = scratch("retired-own");
    let root = scratch.path();
    let sources = root.join("looks");
    write_look(&sources, "afterglow", "");
    write_look(&sources, "hearth", "");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let fonts = root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "hearth",
        &options(),
        &catalog,
        &root.join("cache"),
        &root.join("state"),
        Some(&root.join("config")),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the user's own look applies");
    assert_eq!(report.name, "hearth");
    assert!(
        !report
            .notes
            .iter()
            .any(|note| note.contains("is retired from")),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_user_look_extending_a_retired_base_applies_over_its_replacement() {
    let scratch = scratch("retired-base");
    let root = scratch.path();
    let shipped = root.join("shipped");
    write_look(&shipped, "afterglow", "");
    let user = root.join("user");
    let child = user.join("mine");
    std::fs::create_dir_all(&child).expect("a look dir");
    std::fs::write(
        child.join("look.toml"),
        "schema = 1\nname = \"mine\"\ntitle = \"Mine\"\nextends = \"hearth\"\n",
    )
    .expect("a child look");
    let catalog = discover_ordered(&[(user, Origin::User), (shipped, Origin::Shipped)]);
    let fonts = root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "mine",
        &options(),
        &catalog,
        &root.join("cache"),
        &root.join("state"),
        Some(&root.join("config")),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("a child of a retired base applies");
    assert_eq!(report.name, "mine");
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("extends `hearth`") && note.contains("`afterglow`")),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_look_extending_its_retired_predecessor_names_the_retirement() {
    // A user `afterglow` that extends `sumi`: sumi now means afterglow, so
    // the chain is itself. The refusal says why and how to fix it.
    let scratch = scratch("retired-self");
    let root = scratch.path();
    let user = root.join("user");
    let own = user.join("afterglow");
    std::fs::create_dir_all(&own).expect("a look dir");
    std::fs::write(
        own.join("look.toml"),
        "schema = 1\nname = \"afterglow\"\ntitle = \"Mine\"\nextends = \"sumi\"\n",
    )
    .expect("a look");
    let catalog = discover_ordered(&[(user, Origin::User)]);
    let checks = FakeChecks::default();
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "afterglow",
        &options(),
        &catalog,
        &root.join("cache"),
        &root.join("state"),
        Some(&root.join("config")),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a self-extension refuses");
    assert!(
        failure
            .message
            .contains("`sumi` is retired and now means `afterglow`"),
        "{}",
        failure.message
    );
}

#[test]
fn an_invalid_name_refuses_before_any_path_join() {
    let fixture = fixture("badname");
    let checks = FakeChecks::default();
    let mut compositor = FakeCompositor::not_running();
    for bad in ["../evil", "LOUD", "", "a/b"] {
        let failure = apply_with_live(
            bad,
            &options(),
            &fixture.catalog,
            &fixture.cache,
            &fixture.state,
            Some(&fixture.config),
            &mut compositor,
            &[],
            &checks,
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
        .expect_err("an invalid name refuses");
        assert!(
            failure.message.contains("not a look name"),
            "{}",
            failure.message
        );
    }
}

#[test]
fn a_corrupt_record_refuses_and_keeps_the_link() {
    let fixture = fixture("corrupt");
    std::fs::create_dir_all(&fixture.state).expect("a state dir");
    std::fs::write(fixture.state.join("look.json"), "{oops").expect("a corrupt record");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a corrupt record refuses");
    assert!(failure.message.contains("corrupt"), "{}", failure.message);
}

#[test]
fn an_unwritable_state_dir_refuses_loudly() {
    let fixture = fixture("unwritable");
    std::fs::create_dir_all(&fixture._root).expect("the root");
    std::fs::write(&fixture.state, b"not a dir").expect("a blocking file");
    let checks = FakeChecks::default();
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("an unwritable state dir refuses");
    assert!(
        failure.message.contains("cannot use state dir"),
        "{}",
        failure.message
    );
}

#[test]
fn a_compositor_refusal_rolls_back_to_the_previous_look() {
    let fixture = fixture("rollback");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&["appearance.background_color"], &[]);
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let first_rendered = link_of(&fixture.state);
    let mut compositor = FakeCompositor::with_script(vec![
        Ok(Reloaded {
            applied: vec!["appearance.background_color".to_owned()],
            refused: vec!["appearance.background_color (no live output)".to_owned()],
            shadowed: Vec::new(),
            invalid: Vec::new(),
            fade: None,
        }),
        Ok(Reloaded::default()),
    ]);
    let failure = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a refused swap fails");
    assert!(failure.message.contains("refused"), "{}", failure.message);
    assert_eq!(failure.rolled_back_to.as_deref(), Some("look-a"));
    assert!(failure.rollback_errors.is_empty());
    // The swap and its rollback both reload: the refused app may hold
    // the new layer, so the rollback re-runs the scoped reload against
    // the restored choice.
    assert_eq!(compositor.calls.get(), 2);
    let record = record_of(&fixture.state);
    assert_eq!(record.name, "look-a");
    assert_eq!(record.generation, 3, "apply, failed swap, rollback");
    assert_eq!(record.chosen_by.as_deref(), Some("rollback"));
    assert_eq!(link_of(&fixture.state), first_rendered);
}

#[test]
fn an_older_compositor_is_a_refusal_never_a_plain_retry() {
    // The wire shape an older compositor answers to the unknown
    // `reload_look` tag: an ordinary error, which refuses the swap rather
    // than retrying as a plain reload (a plain reload would apply the
    // pending edits the scope exists to skip). The peer never accepted the
    // request, so the rollback skips re-running it (one call, not two).
    let fixture = fixture("older");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&[], &[]);
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let mut compositor = FakeCompositor::with_script(vec![Err(ReloadError::Refused(
        "unknown variant `reload_look`, expected `reload`".to_owned(),
    ))]);
    let failure = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("an older compositor refuses");
    assert_eq!(failure.rolled_back_to.as_deref(), Some("look-a"));
    assert!(
        failure.message.contains("unknown variant"),
        "{}",
        failure.message
    );
    assert_eq!(compositor.calls.get(), 1);
}

#[test]
fn a_rollback_that_also_refuses_reports_both_errors() {
    // The compositor applies the swap, then a bar refuses it: the rollback
    // re-runs the compositor, which refuses too. The link stays at the
    // previous look, and both errors are reported.
    let fixture = fixture("rollback-errors");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&[], &[]);
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let mut compositor = FakeCompositor::with_script(vec![
        Ok(Reloaded::default()),
        Err(ReloadError::Refused("the old layer is bad too".to_owned())),
    ]);
    let bar = FakeBar::with_script(
        "wayland-0",
        vec![Err(ReloadError::Refused("the new layer is bad".to_owned()))],
    );
    let bars: Vec<&dyn BarReload> = vec![&bar];
    let failure = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &bars,
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a double refusal fails");
    assert_eq!(failure.rolled_back_to.as_deref(), Some("look-a"));
    assert_eq!(failure.rollback_errors.len(), 1);
    assert!(
        failure.to_string().contains("ROLLED BACK WITH ERRORS"),
        "{}",
        failure
    );
    assert!(
        failure.to_string().contains("the new layer is bad"),
        "{}",
        failure
    );
    assert!(
        failure.to_string().contains("the old layer is bad too"),
        "{}",
        failure
    );
    assert_eq!(record_of(&fixture.state).name, "look-a");
    assert_eq!(
        compositor.calls.get(),
        2,
        "the swap and its rollback both reload"
    );
}

#[test]
fn a_failed_first_apply_removes_what_it_wrote() {
    let fixture = fixture("first-rollback");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    // Nothing to restore to and nothing positively reloaded (the compositor
    // refused): what the failed swap wrote is removed, no rollback reload runs,
    // and the message is the refusal alone, with no split-brain note.
    let mut compositor =
        FakeCompositor::with_script(vec![Err(ReloadError::Refused("nope".to_owned()))]);
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("the first apply fails");
    assert!(failure.rolled_back_to.is_none());
    assert_eq!(failure.message, "nope");
    assert!(failure.rollback_errors.is_empty());
    assert!(
        !failure.to_string().contains("still show the new look"),
        "{}",
        failure
    );
    assert_eq!(compositor.calls.get(), 1);
    assert!(!fixture.state.join("look.json").exists());
    assert!(!fixture.state.join(LINK_NAME).exists());
}

#[test]
fn a_failed_first_apply_names_only_what_actually_reloaded() {
    // The compositor positively reloaded, then a bar refused: the
    // compositor still shows the new look while nothing is recorded, and
    // the note names the compositor only. The bar merely refused — it
    // never left its old layer — so it is not counted.
    let fixture = fixture("first-split");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&[], &[]);
    let bar = FakeBar::with_script(
        "wayland-0",
        vec![Err(ReloadError::Refused("bad layer".to_owned()))],
    );
    let bars: Vec<&dyn BarReload> = vec![&bar];
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &bars,
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("the first apply fails");
    assert!(failure.rolled_back_to.is_none());
    assert!(
        failure
            .to_string()
            .contains("the compositor still shows the new look"),
        "{}",
        failure
    );
    assert!(
        !failure.to_string().contains("wayland-0 still shows"),
        "{}",
        failure
    );
    assert_eq!(bar.calls.get(), 1, "a refusing bar is never re-run");
    assert!(!fixture.state.join("look.json").exists());
    assert!(!fixture.state.join(LINK_NAME).exists());
}

#[test]
fn a_partially_applied_compositor_is_re_run_on_rollback() {
    // A `Reloaded` reply with a non-empty `refused` is partially applied:
    // per-field refusals do not hold back the applied fields, so the peer may
    // hold the new layer and the rollback re-runs it (two calls: the swap and
    // its rollback), restoring the previous look.
    let fixture = fixture("partial-rerun");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&[], &[]);
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let mut compositor = FakeCompositor::with_script(vec![
        Ok(Reloaded {
            applied: vec!["appearance.background_color".to_owned()],
            refused: vec!["output:scale".to_owned()],
            shadowed: Vec::new(),
            invalid: Vec::new(),
            fade: None,
        }),
        Ok(Reloaded::default()),
    ]);
    let failure = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a partial apply refuses the swap");
    assert_eq!(failure.rolled_back_to.as_deref(), Some("look-a"));
    assert!(
        failure.message.contains("output:scale"),
        "{}",
        failure.message
    );
    assert_eq!(
        compositor.calls.get(),
        2,
        "the swap and its rollback both reload"
    );
    assert_eq!(record_of(&fixture.state).name, "look-a");
}

#[test]
fn a_sent_but_unanswered_compositor_is_re_run_on_rollback() {
    // A 30 s timeout (or a connection closed after the write) is
    // sent-but-unanswered: it may have applied before hanging or dying,
    // so the rollback re-runs it (two calls), like a positive receipt.
    // Only an explicit error reply, the "predates" wall or a never-sent
    // request means "never accepted" (one call: no re-run).
    let fixture = fixture("unanswered-rerun");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&[], &[]);
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let mut compositor = FakeCompositor::with_script(vec![
        Err(ReloadError::Unanswered(
            "the compositor did not answer: timed out".to_owned(),
        )),
        Ok(Reloaded::default()),
    ]);
    let failure = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("an unanswered apply refuses the swap");
    assert_eq!(failure.rolled_back_to.as_deref(), Some("look-a"));
    assert_eq!(
        compositor.calls.get(),
        2,
        "the swap and its rollback both reload"
    );
    assert_eq!(record_of(&fixture.state).name, "look-a");
}

/// The compositor's look-change timing goes on to every bar, so the
/// bar's palette fades beside the wallpaper and the chrome; an older
/// compositor's reply (no fade) lands the bars at once.
#[test]
fn the_compositors_fade_is_handed_to_every_bar() {
    let fade = scoot_ipc::LookFade {
        duration_ms: 700,
        easing: "smooth".to_owned(),
    };
    for given in [Some(fade), None] {
        let fixture = fixture("fade-bars");
        let fonts = fixture._root.join("fonts");
        std::fs::create_dir_all(&fonts).expect("a fonts dir");
        let checks = FakeChecks::with_fonts(&fonts);
        let mut compositor = FakeCompositor::with_script(vec![Ok(Reloaded {
            fade: given.clone(),
            ..Reloaded::default()
        })]);
        let (a, b) = (
            FakeBar::with_script("wayland-1", vec![Ok(true)]),
            FakeBar::with_script("wayland-2", vec![Ok(true)]),
        );
        let bars: Vec<&dyn BarReload> = vec![&a, &b];
        apply_with_live(
            "look-a",
            &options(),
            &fixture.catalog,
            &fixture.cache,
            &fixture.state,
            Some(&fixture.config),
            &mut compositor,
            &bars,
            &checks,
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
        .expect("the swap applies");
        for bar in [&a, &b] {
            assert_eq!(*bar.fades.borrow(), vec![given.clone()], "{}", bar.display);
        }
    }
}

#[test]
fn an_absent_bar_is_skipped_not_rolled_back() {
    let fixture = fixture("absent-bar");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&["appearance.background_color"], &[]);
    // A stale socket the bar already left: nothing listens, so the swap
    // skips it with a note and completes without it.
    let bar = FakeBar::with_script("wayland-9", vec![Ok(false)]);
    let bars: Vec<&dyn BarReload> = vec![&bar];
    let report = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &bars,
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an absent bar skips");
    assert_eq!(report.reloaded, vec!["compositor".to_owned()]);
    assert!(
        report
            .skipped
            .iter()
            .any(|skipped| skipped.contains("wayland-9")),
        "{:?}",
        report.skipped
    );
    assert_eq!(
        bar.calls.get(),
        1,
        "an absent bar runs once, never in a rollback"
    );
    assert_eq!(record_of(&fixture.state).name, "look-a");
}

#[test]
fn a_bar_refusal_rolls_back_the_compositor_too() {
    let fixture = fixture("bar-rollback");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&[], &[]);
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let mut compositor =
        FakeCompositor::with_script(vec![Ok(Reloaded::default()), Ok(Reloaded::default())]);
    let bar0 = FakeBar::with_script("wayland-0", vec![Ok(true), Ok(true)]);
    // A refusing bar never accepted the new layer, so the rollback never
    // re-runs it (one call, not two): no second refusal, no retry as a
    // plain reload.
    let bar1 = FakeBar::with_script(
        "wayland-1",
        vec![Err(ReloadError::Refused("bad layer".to_owned()))],
    );
    let bars: Vec<&dyn BarReload> = vec![&bar0, &bar1];
    let failure = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &bars,
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a bar refusal fails the swap");
    assert!(failure.message.contains("wayland-1"), "{}", failure.message);
    assert_eq!(failure.rolled_back_to.as_deref(), Some("look-a"));
    assert_eq!(compositor.calls.get(), 2, "the compositor rolls back too");
    assert_eq!(bar0.calls.get(), 2, "the reloaded bar rolls back");
    assert_eq!(bar1.calls.get(), 1, "a refusing bar is never re-run");
    assert_eq!(record_of(&fixture.state).name, "look-a");
}

#[test]
fn a_sent_but_unanswered_bar_is_re_run_on_rollback() {
    // A bar that closes without a reply after a successful write is
    // sent-but-unanswered: it may hold the new layer, so the rollback re-runs
    // it (two calls: the swap and its rollback), like a positive receipt. Only
    // an explicit error reply, the "predates" wall or a never-sent request
    // means "never accepted" (one call: no re-run).
    let fixture = fixture("bar-unanswered-rerun");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(&[], &[]);
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let mut compositor =
        FakeCompositor::with_script(vec![Ok(Reloaded::default()), Ok(Reloaded::default())]);
    let bar = FakeBar::with_script(
        "wayland-0",
        vec![
            Err(ReloadError::Unanswered(
                "the bar on wayland-0 closed the connection without replying".to_owned(),
            )),
            Ok(true),
        ],
    );
    let bars: Vec<&dyn BarReload> = vec![&bar];
    let failure = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &bars,
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("an unanswered bar fails the swap");
    assert_eq!(failure.rolled_back_to.as_deref(), Some("look-a"));
    assert_eq!(
        bar.calls.get(),
        2,
        "the swap and its rollback both reload the bar"
    );
    assert_eq!(compositor.calls.get(), 2, "the compositor rolls back too");
    assert_eq!(record_of(&fixture.state).name, "look-a");
}

#[test]
fn a_failed_first_apply_names_an_unanswered_bar() {
    // No previous look to restore to, and the bar may hold the new layer
    // while nothing is recorded: the split-brain note names the bar (a
    // refusing bar is never named: it never left its old layer).
    let fixture = fixture("first-bar-unanswered");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let bar = FakeBar::with_script(
        "wayland-0",
        vec![Err(ReloadError::Unanswered(
            "the bar on wayland-0 did not answer: timed out".to_owned(),
        ))],
    );
    let bars: Vec<&dyn BarReload> = vec![&bar];
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &bars,
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("the first apply fails");
    assert!(failure.rolled_back_to.is_none());
    assert!(
        failure
            .to_string()
            .contains("bar wayland-0 still shows the new look"),
        "{}",
        failure
    );
    assert_eq!(bar.calls.get(), 1, "nothing exists to roll back to");
    assert!(!fixture.state.join("look.json").exists());
}

#[test]
fn a_held_lock_refuses_the_second_writer() {
    use scoot_look::state::acquire_lock;
    let fixture = fixture("lock");
    std::fs::create_dir_all(&fixture.state).expect("a state dir");
    let _held = acquire_lock(&fixture.state, Duration::from_secs(10)).expect("the first lock");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let mut brief = options();
    brief.lock_wait = Duration::from_millis(100);
    let failure = apply_with_live(
        "look-a",
        &brief,
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a held lock refuses");
    assert!(
        failure.message.contains("another writer"),
        "{}",
        failure.message
    );
    assert!(!fixture.state.join("look.json").exists());
}

#[test]
fn a_disagreeing_link_heals_from_the_record() {
    let fixture = fixture("heal");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    // A simulated crash between the record and the link: the link dangles
    // at a removed directory.
    std::fs::remove_file(fixture.state.join(LINK_NAME)).expect("the link goes");
    std::os::unix::fs::symlink("/nonexistent-crash-target", fixture.state.join(LINK_NAME))
        .expect("a dangling link");
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the next apply heals first");
    assert!(
        report.notes.iter().any(|note| note.contains("repointed")),
        "notes: {:?}",
        report.notes
    );
    assert_eq!(record_of(&fixture.state).name, "look-b");
}

#[test]
fn shadowed_keys_come_from_the_reload_reply() {
    let fixture = fixture("reply-shadowed");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::ok(
        &["appearance.background_color"],
        &["appearance.background_color", "wallpaper"],
    );
    let report = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the apply succeeds");
    assert_eq!(
        report.shadowed,
        vec!["appearance.background_color", "wallpaper"]
    );
}

#[test]
fn offline_shadowed_keys_come_from_the_files() {
    let fixture = fixture("file-shadowed");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    // The user's own files override the look: a color (per key) and the
    // whole wallpaper section (as one unit).
    let scoot_dir = fixture.config.join("scoot");
    std::fs::create_dir_all(&scoot_dir).expect("a config dir");
    std::fs::write(
        scoot_dir.join("config.toml"),
        "[appearance]\nbackground_color = \"#000000\"\n[wallpaper]\ncolor = \"#000000\"\n",
    )
    .expect("a user config");
    std::fs::write(
        scoot_dir.join("bar.toml"),
        "[colors]\naccent = \"#000000\"\n",
    )
    .expect("a user bar");
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the offline apply succeeds");
    assert!(
        report
            .shadowed
            .contains(&"appearance.background_color".to_owned()),
        "{:?}",
        report.shadowed
    );
    assert!(
        report.shadowed.contains(&"wallpaper".to_owned()),
        "{:?}",
        report.shadowed
    );
    assert!(
        !report
            .shadowed
            .iter()
            .any(|key| key.starts_with("wallpaper.")),
        "{:?}",
        report.shadowed
    );
    // The hermetic core agrees with the file reader over this config home.
    let target = PathBuf::from(&record_of(&fixture.state).rendered);
    let (keys, _) = shadowed_from_files_in(&target, Some(&fixture.config));
    assert_eq!(keys, report.shadowed);
}

#[test]
fn the_toolkit_write_lands_in_the_record() {
    let fixture = fixture("toolkit-record");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let dconf = FakeDconf::default();
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &dconf,
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the apply succeeds");
    assert_eq!(
        dconf.writes.borrow().len(),
        super::super::toolkit::TOOL_KEYS.len()
    );
    let record = record_of(&fixture.state);
    assert_eq!(
        record.dconf_wrote.get("color-scheme").map(String::as_str),
        Some("'prefer-dark'")
    );
    assert_eq!(
        record.dconf_wrote.len(),
        super::super::toolkit::TOOL_KEYS.len()
    );
    // A key someone else changed since is left alone and named, while the
    // keys the tool still owns rewrite: every key reads back what the
    // first apply wrote, except `color-scheme`, which reads `prefer-light`
    // against the recorded `prefer-dark`.
    let mut live = record.dconf_wrote.clone();
    live.insert("color-scheme".to_owned(), "'prefer-light'".to_owned());
    let live = live
        .into_iter()
        .map(|(short, value)| {
            let path = super::super::toolkit::TOOL_KEYS
                .iter()
                .find(|(name, _)| name == &short)
                .map(|(_, path)| (*path).to_owned())
                .expect("a toolkit key");
            (path, value)
        })
        .collect();
    let dconf = FakeDconf {
        live,
        ..FakeDconf::default()
    };
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-b",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &dconf,
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the second apply succeeds");
    let writes = dconf.writes.borrow();
    assert!(
        writes
            .iter()
            .all(|(key, _)| key != super::super::toolkit::COLOR_SCHEME_KEY),
        "the foreign key was written: {writes:?}"
    );
    assert_eq!(writes.len(), super::super::toolkit::TOOL_KEYS.len() - 1);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("outside `scoot look`")),
        "{:?}",
        report.notes
    );
}

#[test]
fn no_toolkit_skips_without_persisting() {
    let fixture = fixture("no-toolkit");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let dconf = FakeDconf::default();
    let mut brief = options();
    brief.no_toolkit = true;
    let report = apply_with_live(
        "look-a",
        &brief,
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut FakeCompositor::not_running(),
        &[],
        &checks,
        &dconf,
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the apply succeeds");
    assert!(dconf.writes.borrow().is_empty());
    assert!(
        record_of(&fixture.state).toolkit.is_none(),
        "per-apply means per-apply"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("--no-toolkit")),
        "{:?}",
        report.notes
    );
}

#[test]
fn readers_racing_a_swap_see_old_or_new_never_half() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let fixture = fixture("race");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let done = Arc::new(AtomicBool::new(false));
    let state = fixture.state.clone();
    let mut readers = Vec::new();
    for _ in 0..4 {
        let done = done.clone();
        let state = state.clone();
        readers.push(std::thread::spawn(move || {
            while !done.load(Ordering::SeqCst) {
                if let RecordRead::Present(record) = read_record(&state) {
                    let rendered = PathBuf::from(&record.rendered);
                    // A recorded choice always names a complete render.
                    for file in [
                        "scoot.toml",
                        "bar.toml",
                        "fuzzel.ini",
                        "swaylock",
                        "greet.toml",
                        "launch.toml",
                        "notify.toml",
                        "render.json",
                    ] {
                        assert!(rendered.join(file).is_file(), "half a swap: {record:?}");
                    }
                }
                if let Ok(target) = std::fs::read_link(state.join(LINK_NAME)) {
                    // A link always names a complete render too.
                    assert!(
                        target.join("scoot.toml").is_file(),
                        "half a link: {}",
                        target.display()
                    );
                }
            }
        }));
    }
    let checks = FakeChecks::with_fonts(&fonts);
    for round in 0..10 {
        let name = if round % 2 == 0 { "look-a" } else { "look-b" };
        apply_with_live(
            name,
            &options(),
            &fixture.catalog,
            &fixture.cache,
            &fixture.state,
            Some(&fixture.config),
            &mut FakeCompositor::not_running(),
            &[],
            &checks,
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
        .expect("each swap succeeds");
    }
    done.store(true, Ordering::SeqCst);
    for reader in readers {
        reader.join().expect("no reader saw half a swap");
    }
}

#[test]
fn the_cache_keeps_active_previous_and_four_recent() {
    let fixture = fixture("prune");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    std::fs::create_dir_all(&fixture.cache).expect("a cache dir");
    // Six stale renders, oldest first (sleeps keep the mtimes ordered).
    let mut stale = Vec::new();
    for index in 0..6 {
        let dir = fixture.cache.join(format!("stale-{index:016x}"));
        std::fs::create_dir(&dir).expect("a stale render");
        std::fs::write(dir.join("scoot.toml"), "[appearance]\n").expect("a fragment");
        stale.push(dir);
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the apply succeeds");
    // Active + four most recent survive; the two oldest are pruned.
    assert!(!stale[0].exists(), "the oldest render is pruned");
    assert!(!stale[1].exists(), "the second-oldest render is pruned");
    for dir in &stale[2..] {
        assert!(dir.exists(), "a recent render survives: {}", dir.display());
    }
}

#[test]
fn pruning_never_touches_state_names() {
    let fixture = fixture("prune-names");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    std::fs::create_dir_all(&fixture.cache).expect("a cache dir");
    std::fs::create_dir(fixture.cache.join("look")).expect("a look dir");
    std::fs::write(fixture.cache.join("look.json"), "{}").expect("a look.json");
    std::fs::write(fixture.cache.join("look.lock"), "").expect("a look.lock");
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the apply succeeds");
    assert!(fixture.cache.join("look").is_dir());
    assert!(fixture.cache.join("look.json").is_file());
    assert!(fixture.cache.join("look.lock").is_file());
}

#[test]
fn build_refuses_a_foreign_nonempty_out() {
    let fixture = fixture("build-foreign");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let out = fixture._root.join("foreign-out");
    std::fs::create_dir_all(&out).expect("an out dir");
    std::fs::write(out.join("notes.txt"), b"mine").expect("a foreign file");
    let error = build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect_err("a foreign out refuses");
    assert!(error.contains("holds files"), "{error}");
    assert!(out.join("notes.txt").is_file(), "the foreign file survives");
    assert!(!out.join("scoot.toml").exists());
}

#[test]
fn build_refuses_a_symlinked_out_and_a_symlinked_fragment() {
    let fixture = fixture("build-symlink");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let target = fixture._root.join("real-out");
    std::fs::create_dir_all(&target).expect("a target");
    let link = fixture._root.join("link-out");
    std::os::unix::fs::symlink(&target, &link).expect("a link");
    let error = build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &link,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect_err("a symlinked out refuses");
    assert!(error.contains("symlink"), "{error}");
    let out = fixture._root.join("out-symfrag");
    std::fs::create_dir_all(&out).expect("an out");
    std::os::unix::fs::symlink("/etc/hostname", out.join("scoot.toml")).expect("a link");
    let error = build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect_err("a symlinked fragment refuses");
    assert!(error.contains("symlink"), "{error}");
}

#[test]
fn build_into_an_out_holding_only_our_files_overwrites() {
    let fixture = fixture("build-ours");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let out = fixture._root.join("ours-out");
    build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("the first build succeeds");
    // A second build into the same dir (only our five files) succeeds.
    build_to_out(
        &BuildTarget::Name("look-b".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("rebuilding over our own files succeeds");
}

#[test]
fn build_leaves_a_sibling_build_tmp_alone() {
    // `--out dist` with a pre-existing `dist.build-tmp` (or any sibling)
    // must not delete it: the stage is uniquely named.
    let fixture = fixture("build-sibling");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let out = fixture._root.join("dist");
    let sibling = fixture._root.join("dist.build-tmp");
    std::fs::create_dir_all(&sibling).expect("a sibling");
    std::fs::write(sibling.join("keep.txt"), b"mine").expect("a file");
    build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("the build succeeds");
    assert!(sibling.join("keep.txt").is_file(), "the sibling survives");
}

#[test]
fn validate_names_a_bad_wallpaper_instead_of_blank() {
    for (tag, setup) in [
        ("symlink", "symlink"),
        ("fifo", "fifo"),
        ("missing", "missing"),
    ] {
        let _scratch = scratch(&format!("badwall-{tag}"));
        let root = _scratch.path();
        let sources = root.join("looks");
        std::fs::create_dir_all(sources.join("badlook")).expect("a look dir");
        let base = look_toml("badlook");
        let with_wall = base.replace("color = \"#2B3648\"", "image = \"wallpaper.png\"");
        assert_ne!(with_wall, base, "the fixture carries a wallpaper color");
        std::fs::write(sources.join("badlook").join("look.toml"), with_wall).expect("a manifest");
        let wall = sources.join("badlook").join("wallpaper.png");
        match setup {
            "symlink" => {
                std::os::unix::fs::symlink("/etc/passwd", &wall).expect("a link");
            }
            "fifo" => {
                let rc = std::process::Command::new("mkfifo")
                    .arg(&wall)
                    .status()
                    .expect("mkfifo runs");
                assert!(rc.success());
            }
            _ => {}
        }
        let catalog = discover_ordered(&[(sources, Origin::User)]);
        let checks = FakeChecks::default();
        // The look may be skipped from the catalog (invalid); validate the
        // dir directly so the wallpaper check runs.
        let dir = root.join("looks").join("badlook");
        match validate_dir(&dir, Origin::User, &catalog, &checks, false, None) {
            Ok(validation) => {
                assert!(
                    !validation.errors.is_empty(),
                    "{tag}: expected errors, got {validation:?}"
                );
                for error in &validation.errors {
                    assert!(!error.trim().is_empty(), "{tag}: blank error");
                }
            }
            Err(message) => {
                assert!(!message.trim().is_empty(), "{tag}: blank refusal");
            }
        }
        if catalog.find("badlook").is_some() {
            let cache = root.join("cache");
            let state = root.join("state");
            // Refused before the toolkit step, but still pinned: every
            // apply test points its config home at a tempdir.
            let config = root.join("config");
            let mut compositor = FakeCompositor::not_running();
            let failure = apply_with_live(
                "badlook",
                &options(),
                &catalog,
                &cache,
                &state,
                Some(&config),
                &mut compositor,
                &[],
                &checks,
                &FakeDconf::absent(),
                &ScriptedLeaves::failing(),
                &[],
            )
            .expect_err("a bad wallpaper refuses the apply");
            assert!(!failure.message.trim().is_empty(), "blank apply message");
            assert!(
                !failure.message.ends_with("`badlook`: "),
                "blank detail: {}",
                failure.message
            );
        }
    }
}

#[test]
fn a_missing_font_family_refuses_despite_a_fallback_file() {
    use super::ProdChecks;
    // A stub `fc-match` that answers every query with a fallback file but
    // reports the real matched family: an installed family passes, a
    // missing one refuses even though a file was answered. A `TempDir`
    // guard, so the run leaves no `/tmp/scoot-fc-stub-*` dirs behind.
    let _stub_dir = tempfile::Builder::new()
        .prefix("scoot-fc-stub-")
        .tempdir()
        .expect("a stub dir");
    let dir = _stub_dir.path();
    let stub = dir.join("fc-match");
    scoot_rt::test_support::write_executable(
        &stub,
        "#!/bin/sh\nif [ \"$1\" = \"--format=%{file}\\n\" ]; then echo \"/fonts/fallback.otf\"; else echo \"Fallback Family\"; fi\n",
    )
    .expect("a stub");
    let checks = ProdChecks::with_fc_match(stub);
    let _ = checks;
    let refusal = checks
        .font_file("ZZNoSuchFontFamilyQ")
        .expect_err("a missing family refuses");
    assert!(refusal.contains("not installed"), "{refusal}");
}

#[test]
fn without_fc_match_the_note_says_font_files_go_unchecked() {
    // scripts/promo-shots.sh stops on these words: pictures in the wrong
    // fonts are no use.
    use super::ProdChecks;
    let checks = ProdChecks::none();
    for answer in [checks.font_file("Inter"), checks.fallback_font_file()] {
        let Ok(Availability::Unavailable(note)) = answer else {
            panic!("no resolver, so no answer");
        };
        assert!(note.contains("font files unchecked"), "{note}");
    }
}

/// The `font` and `font-file` values of a rendered shell-app fragment.
fn font_keys(fragment: &Path) -> (Option<String>, Option<String>) {
    let text = std::fs::read_to_string(fragment).expect("a fragment");
    let table: toml::Table = text.parse().expect("a TOML fragment");
    let get = |key: &str| table.get(key).and_then(|v| v.as_str()).map(str::to_owned);
    (get("font"), get("font-file"))
}

#[test]
fn launch_and_notify_carry_the_file_the_bar_font_resolved_to() {
    // A family only fontconfig knows (the fake answers any name with a
    // file): the shell apps get the same file as the bar, and read a path
    // instead of walking the font directories.
    let fixture = fixture("font-file");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let out = fixture._root.join("out");
    build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("buildable");
    let bar: toml::Table = std::fs::read_to_string(out.join("bar.toml"))
        .expect("a bar fragment")
        .parse()
        .expect("TOML");
    let bar_font = bar["bar"]["font"].as_str().expect("a bar font").to_owned();
    assert!(bar_font.ends_with("DejaVu Sans.otf"), "{bar_font}");
    for file in ["launch.toml", "notify.toml"] {
        let (family, resolved) = font_keys(&out.join(file));
        assert_eq!(family.as_deref(), Some("DejaVu Sans"), "{file}");
        assert_eq!(resolved.as_deref(), Some(bar_font.as_str()), "{file}");
    }
}

#[test]
fn a_font_the_look_carries_reaches_launch_and_notify() {
    // `[fonts.files] ui` lives in the look directory, in no font
    // directory: only the apply-time resolution can hand it to the apps.
    let fixture = fixture("font-carried");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let sources = fixture._root.join("carried-looks");
    let dir = write_look(
        &sources,
        "look-carried",
        "\n[fonts.files]\nui = \"fonts/Carried.ttf\"\n",
    );
    std::fs::create_dir_all(dir.join("fonts")).expect("a fonts dir");
    std::fs::write(dir.join("fonts/Carried.ttf"), b"font").expect("a font");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let out = fixture._root.join("out-carried");
    build_to_out(
        &BuildTarget::Name("look-carried".to_owned()),
        &out,
        &catalog,
        &checks,
        false,
        None,
    )
    .expect("buildable");
    for file in ["launch.toml", "notify.toml"] {
        let (_, resolved) = font_keys(&out.join(file));
        let resolved = resolved.expect("a resolved font file");
        assert!(
            resolved.ends_with("fonts/Carried.ttf"),
            "{file}: {resolved}"
        );
    }
}

#[test]
fn without_a_resolver_launch_and_notify_carry_no_font_file() {
    // No `fc-match`: the look applies with a note and the apps keep walking
    // the font directories.
    let fixture = fixture("font-none");
    let checks = FakeChecks::default();
    let out = fixture._root.join("out");
    build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("buildable");
    for file in ["launch.toml", "notify.toml"] {
        let (family, resolved) = font_keys(&out.join(file));
        assert_eq!(family.as_deref(), Some("DejaVu Sans"), "{file}");
        assert_eq!(resolved, None, "{file}");
    }
}

#[test]
fn validate_and_build_cover_a_directory_and_a_name() {
    let fixture = fixture("validate");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let validation =
        validate_entry(&fixture.catalog, "look-a", &checks, false, None).expect("validatable");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    assert!(validate_entry(&fixture.catalog, "nope", &checks, false, None).is_err());
    let dir = fixture._root.join("looks").join("look-a");
    let validation = validate_dir(&dir, Origin::User, &fixture.catalog, &checks, false, None)
        .expect("validatable");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    let out = fixture._root.join("out");
    let report = build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("buildable");
    assert_eq!(report.name, "look-a");
    for file in [
        "scoot.toml",
        "bar.toml",
        "fuzzel.ini",
        "swaylock",
        "greet.toml",
        "launch.toml",
        "notify.toml",
        "render.json",
    ] {
        assert!(out.join(file).is_file(), "{file} builds");
    }
    assert!(!fixture.state.join("look.json").exists());
}

#[test]
fn a_font_refusal_refuses_before_anything_is_touched() {
    let fixture = fixture("font-refusal");
    let checks = FakeChecks {
        font_dir: None,
        font_refuse: Some("font `DejaVu Sans` resolves to nothing".to_owned()),
        bar_refuse: None,
        foot_refuse: None,
        foot_version: None,
        old_foot: false,
        popup_only: false,
        minimal_bar: false,
        bar_seen: RefCell::new(Vec::new()),
        foot_seen: RefCell::new(Vec::new()),
    };
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a refused font refuses the swap");
    assert!(
        failure.message.contains("DejaVu Sans"),
        "{}",
        failure.message
    );
    assert!(!fixture.state.join("look.json").exists());
}

#[test]
fn a_missing_ui_family_falls_back_to_a_sibling_with_a_note() {
    struct SiblingFallback {
        sans: String,
        mono: String,
    }
    impl Checks for SiblingFallback {
        fn font_file(&self, family: &str) -> Result<Availability<String>, String> {
            match family {
                "DejaVu Sans" => Ok(Availability::Available(self.sans.clone())),
                "DejaVu Sans Mono" => Ok(Availability::Available(self.mono.clone())),
                _ => Err(format!(
                    "font `{family}` is not installed (fc-match resolves it to `Fallback`)"
                )),
            }
        }
        fn wallpaper(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
        fn bar_fragment(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
        fn foot_fragment(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
    }
    // A look whose ui family is missing but whose sans/mono resolve: the
    // Nix case (DejaVu uninstalled, Nerd families present, or vice versa).
    let scratch = scratch("font-sibling");
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    let mut text = look_toml("look-a");
    text = text.replace("ui = \"DejaVu Sans\"", "ui = \"ZZNoSuchUIFont\"");
    let dir = sources.join("look-a");
    std::fs::create_dir_all(&dir).expect("a look dir");
    std::fs::write(dir.join("look.toml"), text).expect("a look.toml");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let cache = root.join("cache");
    let state = root.join("state");
    let config = root.join("config");
    let checks = SiblingFallback {
        sans: "/fonts/DejaVuSans.otf".to_owned(),
        mono: "/fonts/DejaVuSansMono.otf".to_owned(),
    };
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-a",
        &options(),
        &catalog,
        &cache,
        &state,
        Some(&config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("a missing ui family falls back, never refuses");
    assert_eq!(report.name, "look-a");
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("ZZNoSuchUIFont")
                && note.contains("another of the look's families")),
        "fallback note names the missing family: {:?}",
        report.notes
    );
    assert!(state.join("look.json").is_file());
}

#[test]
fn all_missing_families_fall_back_to_fontconfig_generic() {
    struct GenericFallback {
        path: String,
    }
    impl Checks for GenericFallback {
        fn font_file(&self, family: &str) -> Result<Availability<String>, String> {
            Err(format!(
                "font `{family}` is not installed (fc-match resolves it to `Fallback`)"
            ))
        }
        fn fallback_font_file(&self) -> Result<Availability<String>, String> {
            Ok(Availability::Available(self.path.clone()))
        }
        fn wallpaper(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
        fn bar_fragment(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
        fn foot_fragment(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
    }
    // Every named family missing (a bare Nix box with no DejaVu): the
    // generic fontconfig answer carries the apply with a note.
    let scratch = scratch("font-generic");
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    let mut text = look_toml("look-a");
    text = text.replace("ui = \"DejaVu Sans\"", "ui = \"ZZNoSuchUIFont\"");
    text = text.replace("sans = \"DejaVu Sans\"", "sans = \"ZZNoSuchSans\"");
    text = text.replace("mono = \"DejaVu Sans Mono\"", "mono = \"ZZNoSuchMono\"");
    let dir = sources.join("look-a");
    std::fs::create_dir_all(&dir).expect("a look dir");
    std::fs::write(dir.join("look.toml"), text).expect("a look.toml");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let cache = root.join("cache");
    let state = root.join("state");
    let config = root.join("config");
    let checks = GenericFallback {
        path: "/fonts/generic-fallback.otf".to_owned(),
    };
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-a",
        &options(),
        &catalog,
        &cache,
        &state,
        Some(&config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("a generic fallback carries the apply");
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("/fonts/generic-fallback.otf")),
        "generic fallback noted: {:?}",
        report.notes
    );
    assert!(state.join("look.json").is_file());
}

#[test]
fn no_usable_font_at_all_still_refuses() {
    struct NoFonts;
    impl Checks for NoFonts {
        fn font_file(&self, family: &str) -> Result<Availability<String>, String> {
            Err(format!(
                "font `{family}` is not installed (fc-match resolves it to `Fallback`)"
            ))
        }
        fn fallback_font_file(&self) -> Result<Availability<String>, String> {
            Err("fc-match timed out".to_owned())
        }
        fn wallpaper(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
        fn bar_fragment(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
        fn foot_fragment(&self, _: &Path) -> Result<Availability<()>, String> {
            Ok(Availability::Available(()))
        }
    }
    let scratch = scratch("font-none");
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    let mut text = look_toml("look-a");
    text = text.replace("ui = \"DejaVu Sans\"", "ui = \"ZZNoSuchUIFont\"");
    let dir = sources.join("look-a");
    std::fs::create_dir_all(&dir).expect("a look dir");
    std::fs::write(dir.join("look.toml"), text).expect("a look.toml");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let cache = root.join("cache");
    let state = root.join("state");
    let config = root.join("config");
    let checks = NoFonts;
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &catalog,
        &cache,
        &state,
        Some(&config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("no usable font at all refuses");
    assert_eq!(
        failure.message,
        format!(
            "cannot apply `look-a`: no usable font file was found: `ZZNoSuchUIFont`, `DejaVu Sans`, `DejaVu Sans Mono` are not installed and no fallback font file exists (fc-match timed out); {}",
            super::INSTALL_A_FONT
        )
    );
    assert!(!state.join("look.json").exists());
}

/// What `scootbar daemon --check` prints when no font can be used; the
/// text is pinned on the bar's side by scootui's font tests.
const BAR_HAS_NO_FONT: &str = "scootbar: no font: none of the usual font files is usable; give one with `--font PATH` (a .ttf or .otf file, such as DejaVuSans.ttf)";

/// Production checks whose `scootbar` is a stand-in that prints `stderr`
/// and refuses.
fn checks_with_refusing_bar(dir: &Path, stderr: &str) -> super::ProdChecks {
    let said = dir.join("stderr");
    std::fs::write(&said, stderr).expect("the stand-in's words");
    let bar = dir.join("scootbar");
    scoot_rt::test_support::write_executable(
        &bar,
        format!("#!/bin/sh\ncat '{}' >&2\nexit 1\n", said.display()),
    )
    .expect("a stand-in bar");
    super::ProdChecks {
        scootbar: Some(bar),
        ..super::ProdChecks::none()
    }
}

#[test]
fn a_look_refused_for_want_of_a_font_says_so_and_what_to_install() {
    let fixture = fixture("bar-no-font");
    let checks = checks_with_refusing_bar(&fixture._root, BAR_HAS_NO_FONT);
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a bar with no font refuses the look");
    assert_eq!(
        failure.message,
        format!(
            "cannot apply `look-a`: no usable font file was found, and the bar cannot start without one; {}",
            super::INSTALL_A_FONT
        )
    );
    assert!(!fixture.state.join("look.json").exists());
    // `validate` gives the same reason.
    let validation =
        validate_entry(&fixture.catalog, "look-a", &checks, false, None).expect("validatable");
    assert_eq!(validation.errors.len(), 1, "{:?}", validation.errors);
    assert!(
        failure.message.ends_with(&validation.errors[0]),
        "{:?}",
        validation.errors
    );
}

#[test]
fn each_way_a_bar_has_no_font_says_what_was_wrong_and_what_to_do() {
    let scratch = scratch("bar-refusals");
    // Written out, not the constant: every name in it is one to check. The
    // site's page on looks says the same.
    let install = "install or reinstall DejaVu Sans (`fonts-dejavu-core` on Debian and Ubuntu, `dejavu-sans-fonts` on Fedora, `dejavu-fonts` on openSUSE, `ttf-dejavu` on Arch), or on NixOS set `fonts.packages = [ pkgs.dejavu_fonts ];` and `fonts.fontDir.enable = true;`";
    // The bar's words are pinned in scootui's font tests.
    for (stderr, refusal) in [
        // No file given, and none in the usual places.
        (
            BAR_HAS_NO_FONT.to_owned(),
            format!(
                "no usable font file was found, and the bar cannot start without one; {install}"
            ),
        ),
        // No file given, and the one in a usual place is broken.
        (
            format!("{BAR_HAS_NO_FONT}; /usr/share/fonts/TTF/DejaVuSans.ttf: empty"),
            format!(
                "no usable font file was found (/usr/share/fonts/TTF/DejaVuSans.ttf: empty), and the bar cannot start without one; {install}"
            ),
        ),
        // The file the look gave it (fontconfig's answer, or the look's own).
        (
            "scootbar: cannot use the font /f/fixed.bdf: not a TrueType or OpenType font"
                .to_owned(),
            format!(
                "the bar cannot use the font /f/fixed.bdf: not a TrueType or OpenType font, and cannot start without one; if the look brings that file, replace it, or remove its `[fonts.files]` entry to use an installed font; otherwise uninstall it, then {install}"
            ),
        ),
        // Anything else the bar refuses still names the bar.
        (
            "scootbar: bar.toml: bad radius".to_owned(),
            "bar fragment refused by scootbar daemon --check: scootbar: bar.toml: bad radius"
                .to_owned(),
        ),
    ] {
        let said = checks_with_refusing_bar(scratch.path(), &stderr)
            .bar_fragment(Path::new("bar.toml"))
            .expect_err("the stand-in refuses");
        assert_eq!(said, refusal);
    }
}

#[test]
fn relative_dirs_resolve_absolute_before_anything_is_recorded() {
    use super::absolutize;
    // A relative cache must never reach the record: the next read would
    // refuse it as corrupt, and the link would dangle.
    let absolute = absolutize(Path::new("/already/absolute")).expect("absolute stays");
    assert_eq!(absolute, PathBuf::from("/already/absolute"));
    let joined = absolutize(Path::new("rel/dir")).expect("relative joins");
    assert!(joined.is_absolute());
    assert!(
        !joined
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    );
    let dotted = absolutize(Path::new("/a/b/../c")).expect("dot-dot normalizes");
    assert_eq!(dotted, PathBuf::from("/a/c"));
}

#[test]
fn a_directory_builds_itself_never_the_catalog_collision() {
    let fixture = fixture("collision");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let copy = fixture._root.join("copy");
    let tweaked = look_toml("look-a").replace("ring-width = 2", "ring-width = 9");
    let copydir = copy.join("look-a");
    std::fs::create_dir_all(&copydir).expect("a copy dir");
    std::fs::write(copydir.join("look.toml"), tweaked).expect("a tweaked look.toml");
    let out = fixture._root.join("out-collision");
    let report = build_to_out(
        &BuildTarget::Dir {
            path: copydir,
            origin: Origin::User,
        },
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("the copy builds");
    assert_eq!(report.name, "look-a");
    let scoot = std::fs::read_to_string(out.join("scoot.toml")).expect("a fragment");
    assert!(
        scoot.contains("focus_ring_width = 9"),
        "the copy's ring width renders, not the catalog's:\n{scoot}"
    );
}

#[test]
fn effectful_refusals_are_structured_not_bare_errors() {
    // `validate --json` always prints a document: effectful refusals land
    // in `errors`, only catalog failures refuse the command. With no
    // usable font file at all (every family refuses, no fallback probed),
    // one error covers every missing family, each named once.
    let fixture = fixture("structured");
    let checks = FakeChecks {
        font_dir: None,
        font_refuse: Some("font `DejaVu Sans` resolves to nothing".to_owned()),
        bar_refuse: None,
        foot_refuse: None,
        foot_version: None,
        old_foot: false,
        popup_only: false,
        minimal_bar: false,
        bar_seen: RefCell::new(Vec::new()),
        foot_seen: RefCell::new(Vec::new()),
    };
    let validation =
        validate_entry(&fixture.catalog, "look-a", &checks, false, None).expect("validatable");
    assert_eq!(validation.errors.len(), 1, "{:?}", validation.errors);
    assert_eq!(
        validation.errors[0],
        format!(
            "no usable font file was found: `DejaVu Sans`, `DejaVu Sans Mono` are not installed and no fallback font file exists; {}",
            super::INSTALL_A_FONT
        )
    );
}

#[test]
fn helpers_run_with_a_timeout() {
    use super::run_with_timeout;
    let echo = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("echo"))
        .find(|candidate| candidate.is_file())
        .expect("echo on PATH");
    let out = run_with_timeout(&echo, &["hello"]).expect("echo runs");
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).expect("UTF-8"), "hello\n");
    let error =
        run_with_timeout(Path::new("/nonexistent-helper-xyz"), &[]).expect_err("missing refuses");
    assert!(error.contains("cannot run"), "{error}");
}

#[test]
fn validate_accepts_a_nameless_dir_path() {
    // `scoot look validate .`: a path with no file name (`.`, `./`,
    // `..`) falls back to the canonical basename for the
    // name-matches-directory check. (`dir/.` still has a file name —
    // Rust ignores the trailing dot — so the probe below ends in `..`,
    // the same `None` case.) A symlink's own entry name still wins (see
    // the catalog's entry-name test); this is only the no-name case.
    let _scratch = scratch("dotdir");
    let root = _scratch.path();
    // `<root>/wd/look.toml`, manifest name `wd`: the probe path
    // `<root>/wd/inner/..` has no file name, reads `<root>/wd/look.toml`,
    // and canonicalizes to `<root>/wd`.
    let wd = root.join("wd");
    std::fs::create_dir_all(wd.join("inner")).expect("a look dir");
    std::fs::write(wd.join("look.toml"), look_toml("wd")).expect("a look.toml");
    let probe = wd.join("inner").join("..");
    assert!(
        probe.file_name().is_none(),
        "the probe path has no file name"
    );
    // No `extends`: the catalog is only the base lookup.
    let catalog = Catalog::default();
    let fonts = root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let validation =
        validate_dir(&probe, Origin::User, &catalog, &checks, false, None).expect("validatable");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
}

#[test]
fn validate_inside_a_symlinked_look_prefers_the_entry_name() {
    // `scoot look validate .` inside `user-looks/linked -> abc-mine-src`:
    // the probe path has no file name, and the canonical basename is the
    // store target's (`abc-mine-src`), but `$PWD`'s basename (`linked`)
    // names the catalog entry resolving here, so the manifest name
    // (`linked`) matches. A `$PWD` naming nothing, or naming an entry
    // elsewhere, falls back to the canonical basename.
    let _scratch = scratch("pwdlink");
    let root = _scratch.path();
    let looks = root.join("user-looks");
    std::fs::create_dir_all(&looks).expect("a looks dir");
    let target = root.join("abc-mine-src");
    std::fs::create_dir_all(&target).expect("a store dir");
    std::fs::write(target.join("look.toml"), look_toml("linked")).expect("a look.toml");
    std::os::unix::fs::symlink(&target, looks.join("linked")).expect("a look link");
    let catalog = discover_ordered(&[(looks.clone(), Origin::User)]);
    assert!(catalog.find("linked").is_some(), "{:?}", catalog.notes);
    let canonical = std::fs::canonicalize(looks.join("linked")).expect("a canonical dir");
    let pwd = looks.join("linked");
    assert_eq!(
        super::pwd_basename_for(Some(pwd.as_os_str()), &canonical, &catalog).as_deref(),
        Some("linked")
    );
    assert!(
        super::pwd_basename_for(
            Some(std::ffi::OsStr::new("/elsewhere/nosuch")),
            &canonical,
            &catalog
        )
        .is_none()
    );
    let elsewhere = std::fs::canonicalize(&looks).expect("a canonical looks dir");
    assert_ne!(elsewhere, canonical);
    assert!(super::pwd_basename_for(Some(pwd.as_os_str()), &elsewhere, &catalog).is_none());
}

#[test]
fn validate_and_apply_agree_on_the_bar_fragment() {
    // A bar fragment its own bar refuses must not validate: `validate`
    // runs the same bar-fragment check `apply` does (against the installed
    // binary's features), instead of printing valid while `apply` refuses.
    let fixture = fixture("bar-agree");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    // For font files the fake dir stands in: write what it resolves.
    for family in ["DejaVu Sans", "DejaVu Sans Mono"] {
        std::fs::write(fonts.join(format!("{family}.otf")), b"font").expect("a font file");
    }
    let checks = FakeChecks {
        font_dir: Some(fonts),
        font_refuse: None,
        bar_refuse: Some("bar fragment refused by scootbar daemon --check: bad radius".to_owned()),
        popup_only: false,
        minimal_bar: false,
        bar_seen: RefCell::new(Vec::new()),
        foot_refuse: None,
        foot_version: None,
        old_foot: false,
        foot_seen: RefCell::new(Vec::new()),
    };
    let validation =
        validate_entry(&fixture.catalog, "look-a", &checks, false, None).expect("validatable");
    assert!(
        validation
            .errors
            .iter()
            .any(|error| error.contains("bad radius")),
        "{:?}",
        validation.errors
    );
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("apply refuses too");
    assert!(
        failure.message.contains("bad radius"),
        "{}",
        failure.message
    );
}

#[test]
fn validate_retries_a_popup_refusal_without_popup_keys() {
    // A bar built `--no-default-features` refuses `popup-radius`: like
    // `apply` and `build`, `validate` re-renders without the popup keys
    // instead of refusing every look. The fake models that bar faithfully:
    // it refuses only fragments carrying `popup-radius`.
    let fixture = fixture("bar-popup");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    for family in ["DejaVu Sans", "DejaVu Sans Mono"] {
        std::fs::write(fonts.join(format!("{family}.otf")), b"font").expect("a font file");
    }
    let checks = FakeChecks {
        font_dir: Some(fonts),
        font_refuse: None,
        bar_refuse: None,
        popup_only: true,
        minimal_bar: false,
        bar_seen: RefCell::new(Vec::new()),
        foot_refuse: None,
        foot_version: None,
        old_foot: false,
        foot_seen: RefCell::new(Vec::new()),
    };
    let validation =
        validate_entry(&fixture.catalog, "look-a", &checks, false, None).expect("validatable");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    let seen = checks.bar_seen.borrow();
    assert_eq!(
        seen.len(),
        2,
        "the check ran, then ran again without popup keys"
    );
    assert!(
        seen[0].contains("popup-radius"),
        "the first render carries popup-radius"
    );
    assert!(
        !seen[1].contains("popup-radius"),
        "the retry renders without popup-radius"
    );
    assert!(
        validation
            .notes
            .iter()
            .any(|note| note.contains("without popup-radius")),
        "{:?}",
        validation.notes
    );
}

#[test]
fn a_minimal_bar_drops_module_tokens_with_a_note() {
    // A `--no-default-features` bar refuses most shipped looks outright:
    // ginger-night, music-desk, moonrise and vinyl-sunset carry
    // `[apps.scootbar] "workspaces.inactive-color"`, which renders a
    // `[workspaces]` table the minimal bar answers `unknown field
    // inactive-color, there are no fields` to. Like the popup keys, those
    // tokens are dropped (with a note saying what was dropped), so the
    // shipped looks apply on the lightest bar. The fake models that bar
    // faithfully: it refuses `popup-radius` and any `[workspaces]` table.
    let _scratch = scratch("bar-minimal");
    let root = _scratch.path();
    let sources = root.join("looks");
    write_look(
        &sources,
        "look-ws",
        "[apps.scootbar]\n\"workspaces.inactive-color\" = \"#B595AD\"\n",
    );
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    assert!(catalog.find("look-ws").is_some(), "{:?}", catalog.notes);
    let fonts = root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let new_checks = || FakeChecks {
        font_dir: Some({
            for family in ["DejaVu Sans", "DejaVu Sans Mono"] {
                std::fs::write(fonts.join(format!("{family}.otf")), b"font").expect("a font file");
            }
            fonts.clone()
        }),
        font_refuse: None,
        bar_refuse: None,
        popup_only: false,
        minimal_bar: true,
        bar_seen: RefCell::new(Vec::new()),
        foot_refuse: None,
        foot_version: None,
        old_foot: false,
        foot_seen: RefCell::new(Vec::new()),
    };
    let checks = new_checks();
    let validation =
        validate_entry(&catalog, "look-ws", &checks, false, None).expect("validatable");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    let seen = checks.bar_seen.borrow();
    assert!(
        seen.len() >= 3,
        "popup, then workspaces, then clean: {seen:?}"
    );
    assert!(seen[0].contains("popup-radius"), "{seen:?}");
    assert!(seen[0].contains("[workspaces]"), "{seen:?}");
    assert!(
        !seen.last().expect("a last check").contains("[workspaces]"),
        "{seen:?}"
    );
    assert!(
        validation
            .notes
            .iter()
            .any(|note| note.contains("without popup-radius")),
        "{:?}",
        validation.notes
    );
    assert!(
        validation
            .notes
            .iter()
            .any(|note| note.contains("without `workspaces`") && note.contains("inactive-color")),
        "{:?}",
        validation.notes
    );
    let checks = new_checks();
    let cache = root.join("cache");
    let state = root.join("state");
    let config = root.join("config");
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-ws",
        &options(),
        &catalog,
        &cache,
        &state,
        Some(&config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("a minimal bar applies a shipped-shaped look");
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("without `workspaces`")),
        "{:?}",
        report.notes
    );
    let rendered_bar = std::path::Path::new(&report.rendered).join("bar.toml");
    let bar = std::fs::read_to_string(&rendered_bar).expect("a rendered bar fragment");
    assert!(!bar.contains("[workspaces]"), "{bar}");
    assert!(!bar.contains("popup-radius"), "{bar}");
    let checks = new_checks();
    let out = root.join("out");
    std::fs::create_dir_all(&out).expect("an out dir");
    let _ = build_to_out(
        &BuildTarget::Name("look-ws".to_owned()),
        &out,
        &catalog,
        &checks,
        false,
        None,
    )
    .expect("a minimal bar builds a shipped-shaped look");
    let bar = std::fs::read_to_string(out.join("bar.toml")).expect("a bar fragment");
    assert!(!bar.contains("[workspaces]"), "{bar}");
    assert!(!bar.contains("popup-radius"), "{bar}");
}

#[test]
fn bar_downgrade_names_what_the_refusal_names() {
    // The popup shape first, even past the summary line.
    assert_eq!(
        super::bar_downgrade(
            "bar fragment refused: TOML parse error at line 8, column 1\nunknown field `popup-radius`, expected `radius`",
            "[bar]\nradius = 14\npopup-radius = 14\n"
        ),
        Some(super::BarDrop::Popup)
    );
    // A module table refusal names its section through the field.
    assert_eq!(
        super::bar_downgrade(
            "bar fragment refused: TOML parse error at line 10, column 1\nunknown field `inactive-color`, there are no fields",
            "[colors]\nbackground = \"#000000\"\n\n[workspaces]\ninactive-color = \"#111111\"\n"
        ),
        Some(super::BarDrop::Section {
            section: "workspaces".to_owned(),
            field: "inactive-color".to_owned(),
        })
    );
    // A refusal naming a table the build lacks drops the table itself.
    assert_eq!(
        super::bar_downgrade(
            "unknown field `volume`, expected `bar`",
            "[colors]\nbackground = \"#000000\"\n\n[volume]\nicon = \"x\"\n"
        ),
        Some(super::BarDrop::Section {
            section: "volume".to_owned(),
            field: "volume".to_owned(),
        })
    );
    // `[colors]` and `[bar]` are never dropped: a refusal naming one of
    // their keys is genuine.
    assert_eq!(
        super::bar_downgrade(
            "unknown field `radius`, expected `height`",
            "[bar]\nradius = 99999\n"
        ),
        None
    );
    // A refusal naming nothing in the fragment is genuine too.
    assert_eq!(
        super::bar_downgrade("the bar is on fire", "[bar]\nradius = 14\n"),
        None
    );
}

#[test]
fn bar_downgrade_drops_the_section_the_error_points_at() {
    // Allowlisted `*.icon` keys collide across sections, so the first
    // BTreeMap holder is the wrong answer. The stderr shape below is
    // byte-exact from a real `scootbar --no-default-features --features
    // clock` binary (`daemon --check` over a fragment carrying both
    // `clock.icon` and `window-title.icon`): the span (`12 | icon = "W"`)
    // names `[window-title]`, never the `clock` section that sorts first.
    let fragment = "[bar]\nfont-size = 14\nradius = 14\n\n[clock]\nicon = \"C\"\n\n[colors]\nbackground = \"#000000\"\n\n[window-title]\nicon = \"W\"\n";
    let message = "bar fragment refused by scootbar daemon --check: scootbar: /tmp/bar.toml: TOML parse error at line 12, column 1\n   |\n12 | icon = \"W\"\n   | ^^^^\nunknown field `icon`, there are no fields";
    assert_eq!(
        super::bar_downgrade(message, fragment),
        Some(super::BarDrop::Section {
            section: "window-title".to_owned(),
            field: "icon".to_owned(),
        })
    );
    // The mirror: a window-title-only bar refusing `clock`'s `icon` drops
    // `clock`, keeping `window-title`.
    let mirror = "bar fragment refused by scootbar daemon --check: scootbar: /tmp/bar.toml: TOML parse error at line 6, column 1\n   |\n6 | icon = \"C\"\n   | ^^^^\nunknown field `icon`, there are no fields";
    assert_eq!(
        super::bar_downgrade(mirror, fragment),
        Some(super::BarDrop::Section {
            section: "clock".to_owned(),
            field: "icon".to_owned(),
        })
    );
    // The unknown-table shape points at the header itself (`8 | [volume]`
    // from the same real binary): the section is the header on that line.
    let table_fragment = "[bar]\nradius = 14\nfont-size = 14\n\n[colors]\nbackground = \"#000000\"\n\n[volume]\nicon = \"V\"\n";
    let table_message = "bar fragment refused by scootbar daemon --check: scootbar: /tmp/bar.toml: TOML parse error at line 8, column 2\n  |\n8 | [volume]\n  |  ^^^^^^\nunknown field `volume`, expected one of `bar`, `left`, `center`, `right`, `colors`, `clock`, `workspaces`, `window-title`, `network`, `brightness`, `tray`, `media`, `bluetooth`, `power`, `outputs`, `output`, `look`";
    assert_eq!(
        super::bar_downgrade(table_message, table_fragment),
        Some(super::BarDrop::Section {
            section: "volume".to_owned(),
            field: "volume".to_owned(),
        })
    );
    // The line helpers themselves: the header at or before the span wins.
    assert_eq!(super::error_line(message), Some(12));
    assert_eq!(
        super::section_at(fragment, 12).as_deref(),
        Some("window-title")
    );
    assert_eq!(super::section_at(fragment, 6).as_deref(), Some("clock"));
    assert_eq!(
        super::section_at(table_fragment, 8).as_deref(),
        Some("volume")
    );
}

#[test]
fn symlinked_user_configs_still_report_shadowed_keys() {
    // Home-manager/stow link the user's own config files into the store:
    // following those links for the offline shadow detection is correct
    // (the no-follow policy is for look-dir inputs, not the user's files).
    let _scratch = scratch("shadow-link");
    let root = _scratch.path();
    let render = root.join("render");
    std::fs::create_dir_all(&render).expect("a render dir");
    std::fs::write(
        render.join("scoot.toml"),
        "[appearance]\nbackground_color = \"#2B3648\"\n",
    )
    .expect("a fragment");
    std::fs::write(render.join("bar.toml"), "[colors]\n").expect("a bar fragment");
    let store = root.join("store");
    std::fs::create_dir_all(&store).expect("a store dir");
    std::fs::write(
        store.join("config.toml"),
        "[appearance]\nbackground_color = \"#000000\"\n",
    )
    .expect("a user file");
    let config = root.join("config");
    std::fs::create_dir_all(config.join("scoot")).expect("a config dir");
    std::os::unix::fs::symlink(store.join("config.toml"), config.join("scoot/config.toml"))
        .expect("a config link");
    let (shadowed, _) = shadowed_from_files_in(&render, Some(&config));
    assert!(
        shadowed.contains(&"appearance.background_color".to_owned()),
        "{shadowed:?}"
    );
}

#[test]
fn build_into_an_empty_out_writes_five_files_and_leaves_no_litter() {
    // The stage lives in a tool-owned temp dir, not `out`'s parent, so an
    // empty dir (what `--out .` is from a clean cwd) builds, and neither
    // success nor failure litters.
    let fixture = fixture("build-clean");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let out = fixture._root.join("out");
    std::fs::create_dir_all(&out).expect("an out dir");
    let report = build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("an empty out builds");
    assert_eq!(report.name, "look-a");
    for file in [
        "scoot.toml",
        "bar.toml",
        "fuzzel.ini",
        "swaylock",
        "greet.toml",
        "launch.toml",
        "notify.toml",
        "render.json",
    ] {
        assert!(out.join(file).is_file(), "{file} renders");
    }
    assert_no_build_litter(&fixture._root);
    // A refused build leaves no stage behind either.
    let failing = fixture._root.join("failing-out");
    std::fs::create_dir_all(&failing).expect("an out dir");
    std::fs::write(failing.join("notes.txt"), b"mine").expect("a foreign file");
    build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &failing,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect_err("a foreign out refuses");
    assert_no_build_litter(&fixture._root);
}

#[test]
fn the_stage_is_private_and_dead_stages_are_swept() {
    // A signal (SIGTERM/SIGINT) never runs `Drop`, so a killed run leaks
    // its stage: `ScratchDir::new` sweeps other dead pids' stages at
    // start, and every stage is created 0700.
    use super::ScratchDir;
    let stage = ScratchDir::new("sweep-test").expect("a stage dir");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            std::fs::metadata(stage.path())
                .expect("a stage")
                .permissions()
                .mode()
                & 0o777,
            0o700,
            "the stage is private"
        );
    }
    // A dead pid's stage is swept by the next staging; a live pid's (and
    // this process's own) never is.
    let tmp = std::env::temp_dir();
    let dead = tmp.join("scoot-look-sweep-test.999999999-0-0");
    let _ = std::fs::remove_dir_all(&dead);
    std::fs::create_dir(&dead).expect("a dead stage");
    let live = tmp.join(format!("scoot-look-sweep-test.{}-0-0", std::process::id()));
    let live_existed = live.exists();
    if !live_existed {
        std::fs::create_dir(&live).expect("a live stage");
    }
    let _next = ScratchDir::new("sweep-test").expect("a second stage");
    #[cfg(target_os = "linux")]
    assert!(!dead.exists(), "a dead pid's stage is swept");
    assert!(live.exists(), "a live pid's stage is kept");
    if !live_existed {
        std::fs::remove_dir_all(&live).ok();
    }
    let _ = std::fs::remove_dir_all(&dead);
}

/// No `.X.build-tmp.*` stage dir survives anywhere under `root`.
fn assert_no_build_litter(root: &Path) {
    let mut litter = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.filter_map(|entry| entry.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains("build-tmp") {
                litter.push(entry.path());
            }
            if entry.path().is_dir() {
                dirs.push(entry.path());
            }
        }
    }
    assert!(litter.is_empty(), "stage litter survives: {litter:?}");
}

/// The six owned toolkit files, relative to the config home.
const TOOLKIT_RELS: [&str; 6] = [
    "gtk-3.0/gtk.css",
    "gtk-4.0/gtk.css",
    "gtk-3.0/settings.ini",
    "gtk-4.0/settings.ini",
    "qt6ct/qt6ct.conf",
    "fontconfig/conf.d/10-scoot-look.conf",
];

/// Every file under `root`, as sorted `/`-separated paths relative to it.
fn tree_snapshot(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(_) => return,
        };
        for entry in entries.filter_map(|entry| entry.ok()) {
            let path = entry.path();
            if path.is_dir() && !path.is_symlink() {
                walk(root, &path, out);
            } else if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// Every file under `dir` as `(relative path, bytes)`, sorted: a
/// byte-for-byte comparison of a build-time input tree across swaps.
fn dir_file_contents(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("a readable dir")
            .filter_map(|entry| entry.ok())
            .collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            if path.is_dir() && !path.is_symlink() {
                walk(base, &path, out);
            } else if let Ok(rel) = path.strip_prefix(base) {
                out.push((
                    rel.to_string_lossy().replace('\\', "/"),
                    std::fs::read(&path).unwrap_or_default(),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

/// Asserts `dir` holds exactly the six owned toolkit files, each carrying
/// the managed marker, and that the report says they were written.
fn assert_toolkit_files(dir: &Path, report: &ApplyReport) {
    for rel in TOOLKIT_RELS {
        let text =
            std::fs::read_to_string(dir.join(rel)).unwrap_or_else(|_| panic!("{rel} written"));
        assert!(
            text.contains(super::super::toolkit::MANAGED_MARK),
            "{rel} carries no marker"
        );
    }
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("wrote gtk-3.0/gtk.css")),
        "no toolkit write notes: {:?}",
        report.notes
    );
    let mut expected: Vec<String> = TOOLKIT_RELS.iter().map(|rel| (*rel).to_owned()).collect();
    expected.sort();
    assert_eq!(tree_snapshot(dir), expected, "extra files beside the six");
}

/// One snapshotted toolkit file: its size plus its mtime (secs, nanos),
/// or nothing when absent.
type FileStamp = Option<(u64, u64, u32)>;

/// The developer's real toolkit files, as (rel, stamp), read-only and
/// never mutated: the parent guard compares these across the sandboxed
/// child run.
fn real_toolkit_snapshot() -> Vec<(String, FileStamp)> {
    let mut out = Vec::new();
    let home = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    for rel in TOOLKIT_RELS {
        let data = home
            .as_deref()
            .map(|home| home.join(".config").join(rel))
            .and_then(|path| {
                std::fs::metadata(&path).ok().and_then(|meta| {
                    meta.modified().ok().and_then(|mtime| {
                        mtime
                            .duration_since(std::time::UNIX_EPOCH)
                            .ok()
                            .map(|age| (meta.len(), age.as_secs(), age.subsec_nanos()))
                    })
                })
            });
        out.push((rel.to_owned(), data));
    }
    out
}

#[test]
fn toolkit_files_follow_the_injected_config_home() {
    // `apply_with` must honor its injected config home and never consult the
    // environment for the toolkit files. The child runs one apply per path
    // under a sandboxed HOME (a nonexistent path, so any consult fails loudly)
    // and XDG_CONFIG_HOME; the parent asserts the sandbox holds exactly those
    // files and the real `~/.config` is unchanged. A child process, not
    // in-process `set_var` (`unsafe` in a shared test process), keeps this
    // hermetic under both test runners.
    let sandbox = scratch("guard-sandbox");
    let root = sandbox.path().to_owned();
    let missing_home = root.join("missing-home");
    let xdg_config = root.join("config");
    let before = real_toolkit_snapshot();
    let exe = std::env::current_exe().expect("the test binary");
    // The child helper's libtest path (no crate name in harness paths).
    let child = format!(
        "{}::guard_child_applies_inside_a_sandboxed_home",
        module_path!()
            .split_once("::")
            .map(|(_, rest)| rest)
            .unwrap_or(module_path!())
    );
    let out = std::process::Command::new(exe)
        .arg("--exact")
        .arg(&child)
        .env("HOME", &missing_home)
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_CACHE_HOME", root.join("cache-home"))
        .env("XDG_STATE_HOME", root.join("state-home"))
        .env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env("SCOOT_LOOK_GUARD", "1")
        .env_remove("SCOOT_LOOK_STATE")
        .env_remove("SCOOT_SOCKET")
        .env_remove("SCOOT_LOOKS_DIR")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("the guard child runs");
    assert!(
        out.status.success(),
        "the sandboxed apply failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // The nonexistent HOME was never consulted (it would exist now), and
    // every file the child wrote sits under the sandboxed config home.
    assert!(!missing_home.exists(), "the child created $HOME");
    let stray: Vec<String> = tree_snapshot(&root)
        .into_iter()
        .filter(|rel| !rel.starts_with("config/"))
        .collect();
    assert!(
        stray.is_empty(),
        "files outside the sandboxed config home: {stray:?}"
    );
    assert_eq!(
        real_toolkit_snapshot(),
        before,
        "the real ~/.config changed under a sandboxed run"
    );
}

#[test]
fn guard_child_applies_inside_a_sandboxed_home() {
    // The working half of `toolkit_files_follow_the_injected_config_home`:
    // runs only in the re-exec child (marker env set by the parent), where
    // HOME is a nonexistent path and XDG_CONFIG_HOME is a tempdir. A
    // direct run without the marker returns immediately, so the normal
    // suite never touches the process environment.
    if std::env::var_os("SCOOT_LOOK_GUARD").is_none() {
        return;
    }
    let home = PathBuf::from(std::env::var_os("HOME").expect("a sandboxed HOME"));
    assert!(
        !home.exists(),
        "the sandbox HOME must not exist: {}",
        home.display()
    );
    let xdg =
        PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").expect("a sandboxed XDG_CONFIG_HOME"));
    // The production path (`config: None`): resolves from the sandboxed
    // environment and succeeds without ever consulting the missing HOME.
    let first = fixture("guard-fallback");
    let fonts = first._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with(
        "look-a",
        &options(),
        &first.catalog,
        &first.cache,
        &first.state,
        None,
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::default(),
        &ScriptedLeaves::failing(),
    )
    .expect("the sandboxed fallback apply succeeds");
    assert_toolkit_files(&xdg, &report);
    assert!(
        !home.exists(),
        "the fallback consulted $HOME: {}",
        home.display()
    );
    let xdg_before = tree_snapshot(&xdg);
    // The injected path wins over the environment: with the sandbox still
    // on XDG_CONFIG_HOME, a pinned config home takes every file and the
    // sandbox gains nothing.
    let second = fixture("guard-injected");
    let fonts = second._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let pinned = second._root.join("config");
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with(
        "look-b",
        &options(),
        &second.catalog,
        &second.cache,
        &second.state,
        Some(&pinned),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::default(),
        &ScriptedLeaves::failing(),
    )
    .expect("the pinned apply succeeds");
    assert_toolkit_files(&pinned, &report);
    assert_eq!(
        tree_snapshot(&xdg),
        xdg_before,
        "the pinned apply leaked into XDG_CONFIG_HOME"
    );
    assert!(
        !home.exists(),
        "the pinned apply consulted $HOME: {}",
        home.display()
    );
}

/// Moonrise's 16 ANSI hues, the order foot reads as `regular0-7` then
/// `bright0-7`.
const TERMINAL_EXTRA: &str = r##"
[terminal]
colors = ["#1a2230", "#c96a63", "#8fa382", "#e8a34c", "#7c8fb0", "#9a7b94", "#7e9bb0", "#c9bfae", "#5e6b7f", "#e87f6a", "#a9bd9b", "#ffd54a", "#93a8c8", "#b595ad", "#a8c4d8", "#f6eedc"]
"##;

/// One look with a `[terminal]` table, a cache, a state dir and a config
/// home, all scratch.
fn terminal_fixture(tag: &str) -> Fixture {
    let scratch = scratch(tag);
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    write_look(&sources, "look-t", TERMINAL_EXTRA);
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    assert_eq!(catalog.entries.len(), 1, "notes: {:?}", catalog.notes);
    let cache = root.join("cache");
    let state = root.join("state");
    let config = root.join("config");
    Fixture {
        catalog,
        cache,
        state,
        config,
        _scratch: scratch,
        _root: root,
    }
}

#[test]
fn build_writes_foot_ini_for_a_terminal_look() {
    let fixture = terminal_fixture("build-foot");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let out = fixture._root.join("out");
    build_to_out(
        &BuildTarget::Name("look-t".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("a terminal look builds");
    let foot = std::fs::read_to_string(out.join("foot.ini")).expect("a foot.ini");
    assert!(foot.contains("[colors-dark]"), "wrong section:\n{foot}");
    assert!(foot.contains("[colors-light]"), "missing mirror:\n{foot}");
    assert!(
        foot.contains("initial-color-theme=dark"),
        "wrong theme:\n{foot}"
    );
    assert!(foot.contains("regular0=1a2230"), "ansi order lost:\n{foot}");
    assert!(foot.contains("bright7=f6eedc"), "bright hues lost:\n{foot}");
    assert!(foot.contains("alpha=1.00"), "alpha lost:\n{foot}");
}

#[test]
fn build_removes_a_stale_foot_ini_when_the_look_has_none() {
    let fixture = terminal_fixture("build-foot-stale");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let out = fixture._root.join("out");
    build_to_out(
        &BuildTarget::Name("look-t".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        None,
    )
    .expect("a terminal look builds");
    assert!(out.join("foot.ini").is_file(), "no foot.ini to go stale");
    // `look-p` has no `[terminal]` table: rebuilding over the same dir
    // must not leave the other look's colors behind.
    let sources = fixture._root.join("plain");
    write_look(&sources, "look-p", "");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    build_to_out(
        &BuildTarget::Name("look-p".to_owned()),
        &out,
        &catalog,
        &checks,
        false,
        None,
    )
    .expect("a plain look builds over the dir");
    assert!(
        !out.join("foot.ini").exists(),
        "a stale foot.ini survives the rebuild"
    );
}

#[test]
fn apply_renders_foot_ini_into_the_cached_render() {
    let fixture = terminal_fixture("apply-foot");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    assert_eq!(report.name, "look-t");
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    let foot = std::fs::read_to_string(rendered.join("foot.ini")).expect("a foot.ini");
    assert!(foot.contains("regular0=1a2230"), "ansi order lost:\n{foot}");
}

#[test]
fn a_foot_check_refusal_refuses_before_anything_is_touched() {
    let fixture = terminal_fixture("apply-foot-refused");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let mut checks = FakeChecks::with_fonts(&fonts);
    checks.foot_refuse = Some("foot says no".to_owned());
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a refused foot fragment applies");
    assert!(
        failure.message.contains("foot says no"),
        "{}",
        failure.message
    );
    assert_eq!(compositor.calls.get(), 0, "a reload ran before the refusal");
    assert!(
        !fixture.state.join("look.json").exists(),
        "a record was written before the refusal"
    );
}

#[test]
fn validate_reports_a_foot_refusal() {
    let fixture = terminal_fixture("validate-foot");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let mut checks = FakeChecks::with_fonts(&fonts);
    checks.foot_refuse = Some("foot says no".to_owned());
    let validation =
        validate_entry(&fixture.catalog, "look-t", &checks, false, None).expect("a validation");
    assert!(
        validation.errors.iter().any(|e| e.contains("foot says no")),
        "errors: {:?}",
        validation.errors
    );
}

/// look-apply-older-foot-refuses: foot 1.21.0 (Debian 13, newest in
/// trixie) rejects the renderer's `initial-color-theme` key, so every
/// shipped look refused the whole swap with foot installed. A refusal
/// shaped like version skew downgrades to the legacy fragment (with a
/// note) and applies everything else, never refuses the look.
#[test]
fn an_older_foot_downgrades_the_fragment_instead_of_refusing_the_look() {
    let fixture = terminal_fixture("apply-foot-older");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let mut checks = FakeChecks::with_fonts(&fonts);
    checks.old_foot = true;
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an older foot downgrades the fragment instead of refusing the look");
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("initial-color-theme")),
        "no downgrade note names the dropped key: {:?}",
        report.notes
    );
    // Both shapes were checked: the themed fragment refused, the legacy
    // one passed.
    // Fragments only: the session default (it carries `pad=`) is checked
    // after them, in the shape that passed.
    let fragments = |seen: &[String]| seen.iter().filter(|text| !text.contains("\npad=")).count();
    assert_eq!(
        fragments(&checks.foot_seen.borrow()),
        2,
        "the downgrade never re-checked: {:?}",
        checks.foot_seen.borrow().len()
    );
    assert!(
        checks
            .foot_seen
            .borrow()
            .last()
            .is_some_and(|text| text.contains("\npad=") && !text.contains("initial-color-theme")),
        "the legacy session default was checked last"
    );
    assert!(
        checks.foot_seen.borrow()[0].contains("initial-color-theme"),
        "the first check was not the themed fragment"
    );
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    let foot = std::fs::read_to_string(rendered.join("foot.ini")).expect("a foot.ini");
    assert!(
        !foot.contains("initial-color-theme"),
        "the downgraded fragment keeps the refused key:\n{foot}"
    );
    assert!(foot.contains("[colors]"), "no legacy section:\n{foot}");
    assert!(
        foot.contains("regular0=1a2230"),
        "the downgraded fragment loses the look's hues:\n{foot}"
    );
}

/// The version probe renders legacy up front: a foot reporting 1.21.0
/// never sees the themed fragment, and the note names its version.
#[test]
fn a_probed_old_foot_renders_legacy_up_front() {
    let fixture = terminal_fixture("apply-foot-probed");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let mut checks = FakeChecks::with_fonts(&fonts);
    checks.old_foot = true;
    checks.foot_version = Some("1.21.0".to_owned());
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("a probed old foot applies");
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("1.21.0") && n.contains("[colors]")),
        "no probe note names the version: {:?}",
        report.notes
    );
    let fragments = |seen: &[String]| seen.iter().filter(|text| !text.contains("\npad=")).count();
    assert_eq!(
        fragments(&checks.foot_seen.borrow()),
        1,
        "the probe rendered modern first: {:?}",
        checks.foot_seen.borrow().len()
    );
    assert!(
        !checks.foot_seen.borrow()[0].contains("initial-color-theme"),
        "the probe rendered the themed fragment"
    );
}

/// A fragment broken beyond version skew still refuses: the legacy
/// re-check fails too, so the whole look refuses before anything is
/// touched.
#[test]
fn a_foot_refusal_past_version_skew_still_refuses() {
    let fixture = terminal_fixture("apply-foot-broken");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let mut checks = FakeChecks::with_fonts(&fonts);
    checks.old_foot = true;
    checks.foot_refuse = Some("foot fragment refused by foot --check-config: bad alpha".to_owned());
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a broken foot fragment applies");
    assert!(failure.message.contains("bad alpha"), "{}", failure.message);
    assert!(
        !fixture.state.join("look.json").exists(),
        "a record was written before the refusal"
    );
}

/// `validate` agrees with `apply`: an older foot notes the downgrade,
/// never an error.
#[test]
fn validate_downgrades_for_an_older_foot() {
    let fixture = terminal_fixture("validate-foot-older");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let mut checks = FakeChecks::with_fonts(&fonts);
    checks.old_foot = true;
    let validation =
        validate_entry(&fixture.catalog, "look-t", &checks, false, None).expect("a validation");
    assert!(
        validation.errors.is_empty(),
        "errors: {:?}",
        validation.errors
    );
    assert!(
        validation
            .notes
            .iter()
            .any(|n| n.contains("initial-color-theme")),
        "no downgrade note: {:?}",
        validation.notes
    );
}

#[test]
fn foot_version_shapes() {
    assert_eq!(
        parse_foot_version("foot version: 1.28.0 +pgo +ime +graphemes"),
        Some((1, 28, 0))
    );
    assert_eq!(parse_foot_version("foot version: 1.21.0"), Some((1, 21, 0)));
    assert_eq!(parse_foot_version("1.26"), Some((1, 26, 0)));
    assert_eq!(parse_foot_version(""), None);
    assert_eq!(parse_foot_version("foot version: unknown"), None);
    // The themed fragment needs 1.26+: older renders legacy, current
    // renders modern, and an unparseable answer renders modern (the
    // `--check-config` refusal downgrades instead).
    assert!(foot_needs_legacy(Some("1.21.0")));
    assert!(foot_needs_legacy(Some("1.25.3")));
    assert!(!foot_needs_legacy(Some("1.26.0")));
    assert!(!foot_needs_legacy(Some("1.28.0")));
    assert!(!foot_needs_legacy(Some("2.0.0")));
    assert!(!foot_needs_legacy(None));
    assert!(!foot_needs_legacy(Some("unknown")));
    // Only the skew shape downgrades: the themed keys named as unknown
    // (or mis-valued on 1.23-1.25, which spell them `1`/`2`).
    assert!(is_foot_version_refusal(
        "foot fragment refused by foot --check-config: err: config.c:1099: foot.ini:5: [main].initial-color-theme: dark: not a valid option: initial-color-theme"
    ));
    assert!(is_foot_version_refusal(
        "err: config.c:3283: foot.ini:8: [colors-dark]: invalid section name: colors-dark"
    ));
    assert!(is_foot_version_refusal(
        "err: config.c:689: foot.ini:2: [main].initial-color-theme: dark: not one of '1', '2'"
    ));
    assert!(!is_foot_version_refusal("foot says no"));
    assert!(!is_foot_version_refusal(
        "err: config.c:1187: foot.ini:2: [main].bogus-key: 1: not a valid option: bogus-key"
    ));
    assert!(!is_foot_check_missing("foot says no"));
}

#[test]
fn apply_notes_name_the_foot_include_setup_until_it_exists() {
    let fixture = terminal_fixture("apply-foot-notes");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    // No foot.ini at all: the session default applies, and the reply
    // still names the include a foot.ini of the user's would need.
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    let link_path = fixture.state.join("look/foot.ini");
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains(&*link_path.to_string_lossy())),
        "no setup hint names the link path: {:?}",
        report.notes
    );
    // A commented-out include is still absent.
    let foot_home = fixture.config.join("foot");
    std::fs::create_dir_all(&foot_home).expect("a foot dir");
    std::fs::write(
        foot_home.join("foot.ini"),
        format!("#include={}\n", link_path.display()),
    )
    .expect("a foot.ini");
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains(&*link_path.to_string_lossy())),
        "a commented include counts: {:?}",
        report.notes
    );
    // A live include: the reply says new terminals follow the look and
    // running ones keep their palette, with no setup hint.
    std::fs::write(
        foot_home.join("foot.ini"),
        format!("[main]\ninclude={}\n", link_path.display()),
    )
    .expect("a foot.ini");
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("new terminals") && n.contains("running")),
        "no follow note: {:?}",
        report.notes
    );
    assert!(
        report
            .notes
            .iter()
            .all(|n| !n.contains("once foot.ini includes")),
        "a setup hint survives the include: {:?}",
        report.notes
    );
}

#[test]
fn a_second_apply_reuses_the_cached_foot_ini() {
    let fixture = terminal_fixture("apply-foot-reuse");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the first apply succeeds");
    let first = PathBuf::from(&record_of(&fixture.state).rendered);
    let mut compositor = FakeCompositor::not_running();
    let report = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("the second apply succeeds");
    let second = PathBuf::from(&record_of(&fixture.state).rendered);
    assert_eq!(first, second, "the same look re-renders instead of reusing");
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("reusing cached render")),
        "no reuse note: {:?}",
        report.notes
    );
    assert!(second.join("foot.ini").is_file(), "reuse loses foot.ini");
    // foot's session default rides beside it, reached through the state
    // link the session's XDG_CONFIG_DIRS names.
    let default =
        std::fs::read_to_string(second.join(super::FOOT_DEFAULT)).expect("the foot default");
    assert!(default.contains("\npad=12x12\n"), "{default}");
    assert!(default.contains("[colors-dark]"), "{default}");
    let linked = fixture
        .state
        .join(scoot_look::state::XDG_DIR)
        .join("foot/foot.ini");
    assert_eq!(std::fs::read_to_string(linked).ok(), Some(default));
}

const HELIX_LEAF: &str =
    "\"ui.background\" = {}\n\"ui.text\" = \"#FF0000\"\n\"ui.selection\" = \"#FF0000\"\n";
const BTOP_LEAF: &str = "# a theme\ntheme[main_fg]=\"#FF0000\"\n";
const STARSHIP_LEAF: &str = "add_newline = false\nformat = \"$directory$character\"\n";
const NVIM_LEAF: &str = "vim.g.colors_name = \"scoot-look\"\n";

/// Writes `apps/` static leaves into the source look `sources/<name>`.
fn write_static(sources: &Path, name: &str, leaves: &[(&str, &str)]) {
    for (file, contents) in leaves {
        let path = sources.join(name).join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("apps parents");
        std::fs::write(&path, contents).expect("a static leaf");
    }
}

const ALL_LEAVES: &[(&str, &str)] = &[
    ("apps/helix.toml", HELIX_LEAF),
    ("apps/btop.theme", BTOP_LEAF),
    ("apps/starship.toml", STARSHIP_LEAF),
    ("apps/nvim.lua", NVIM_LEAF),
];

/// A fixture whose `look-a` carries static leaves, scanned as `origin`.
fn static_fixture(tag: &str, origin: Origin, leaves: &[(&str, &str)]) -> Fixture {
    let scratch = scratch(tag);
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    write_look(&sources, "look-a", "");
    write_static(&sources, "look-a", leaves);
    let catalog = discover_ordered(&[(sources, origin)]);
    assert_eq!(catalog.entries.len(), 1, "notes: {:?}", catalog.notes);
    let cache = root.join("cache");
    let state = root.join("state");
    let config = root.join("config");
    Fixture {
        catalog,
        cache,
        state,
        config,
        _scratch: scratch,
        _root: root,
    }
}

fn trust_options() -> ApplyOptions {
    ApplyOptions {
        trust: true,
        ..options()
    }
}

fn opt_out_options() -> ApplyOptions {
    ApplyOptions {
        no_helix: true,
        no_btop: true,
        ..options()
    }
}

fn offline_apply(
    fixture: &Fixture,
    name: &str,
    options: &ApplyOptions,
    leaves: &ScriptedLeaves,
) -> ApplyReport {
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        name,
        options,
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &FakeChecks::default(),
        &FakeDconf::absent(),
        leaves,
        &[],
    )
    .expect("an offline apply succeeds")
}

#[test]
fn static_leaves_render_verbatim_and_signal() {
    let fixture = static_fixture("static-render", Origin::User, ALL_LEAVES);
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "look-a", &options(), &leaves);
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    for (file, contents) in ALL_LEAVES {
        let read = std::fs::read(rendered.join(file)).expect("a rendered static leaf");
        assert_eq!(read, contents.as_bytes(), "{file} copies verbatim");
    }
    assert_eq!(
        leaves.signaled(),
        vec!["helix".to_owned(), "btop".to_owned()]
    );
    assert!(report.reloaded.contains(&"helix".to_owned()), "{report:?}");
    assert!(report.reloaded.contains(&"btop".to_owned()), "{report:?}");
    // The one-time wiring for each leaf, starship's next prompt, and
    // nvim's live colorscheme note (no signal: it watches itself).
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("scoot-look.toml")),
        "{report:?}"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("scoot-look.theme")),
        "{report:?}"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("STARSHIP_CONFIG")),
        "{report:?}"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("scoot-look.lua")),
        "{report:?}"
    );
}

#[test]
fn installed_look_drops_static_leaves_without_trust() {
    let fixture = static_fixture("static-drop", Origin::Installed, ALL_LEAVES);
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "look-a", &options(), &leaves);
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    assert!(
        !rendered.join("apps").exists(),
        "no static leaf renders untrusted"
    );
    assert!(leaves.signaled().is_empty(), "no signal attempted");
    assert!(!report.reloaded.contains(&"helix".to_owned()), "{report:?}");
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("dropping apps/btop.theme")
                && note.contains("apps/helix.toml")
                && note.contains("apps/starship.toml")
                && note.contains("--trust")),
        "{report:?}"
    );
}

#[test]
fn trusted_installed_look_keeps_and_prints_static_leaves() {
    let fixture = static_fixture("static-trust", Origin::Installed, ALL_LEAVES);
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "look-a", &trust_options(), &leaves);
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    for (file, contents) in ALL_LEAVES {
        let read = std::fs::read(rendered.join(file)).expect("a rendered static leaf");
        assert_eq!(read, contents.as_bytes(), "{file} copies verbatim");
    }
    // `--trust` prints each kept leaf first: the contents ride the reply.
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("trusted static leaf apps/helix.toml")
                && note.contains("\"ui.text\"")),
        "{report:?}"
    );
    assert_eq!(
        leaves.signaled(),
        vec!["helix".to_owned(), "btop".to_owned()]
    );
}

#[test]
fn trusted_non_installed_look_prints_no_trust_notes() {
    let fixture = static_fixture("static-notrust", Origin::User, ALL_LEAVES);
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "look-a", &trust_options(), &leaves);
    assert!(
        report
            .notes
            .iter()
            .all(|note| !note.contains("trusted static leaf")),
        "{report:?}"
    );
}

#[test]
fn static_leaves_inherit_unless_the_child_names_its_own() {
    let scratch = scratch("static-inherit");
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    write_look(&sources, "base-a", "");
    write_static(&sources, "base-a", &[("apps/helix.toml", HELIX_LEAF)]);
    // `extends` is a top-level key: appended text would land inside
    // `[wallpaper]`, so the child's manifest is edited in place.
    let child = look_toml("child-b").replacen(
        "name = \"child-b\"",
        "name = \"child-b\"\nextends = \"base-a\"",
        1,
    );
    let child_dir = sources.join("child-b");
    std::fs::create_dir_all(&child_dir).expect("a look dir");
    std::fs::write(child_dir.join("look.toml"), child).expect("a look.toml");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let cache = root.join("cache");
    let state = root.join("state");
    let config = root.join("config");
    let fixture = Fixture {
        catalog,
        cache,
        state,
        config,
        _scratch: scratch,
        _root: root,
    };
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "child-b", &options(), &leaves);
    let _ = report;
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    let read = std::fs::read_to_string(rendered.join("apps/helix.toml")).expect("inherited leaf");
    assert_eq!(read, HELIX_LEAF, "the base's leaf renders under the child");
    // The child names its own: the file changes, the render follows (the
    // cache keys the leaf bytes, so no stale directory is reused).
    let own = "\"ui.background\" = {}\n\"ui.text\" = \"#00FF00\"\n\"ui.selection\" = \"#00FF00\"\n";
    write_static(
        &fixture._root.join("looks"),
        "child-b",
        &[("apps/helix.toml", own)],
    );
    let first = rendered.clone();
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "child-b", &options(), &leaves);
    let _ = report;
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    assert_ne!(rendered, first, "an edited leaf re-renders elsewhere");
    let read = std::fs::read_to_string(rendered.join("apps/helix.toml")).expect("own leaf");
    assert_eq!(read, own, "the child's own leaf wins");
}

#[test]
fn broken_static_leaf_refuses_before_anything() {
    let fixture = static_fixture(
        "static-broken",
        Origin::User,
        &[("apps/helix.toml", "\"ui.text\" = ")],
    );
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &FakeChecks::default(),
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a broken static leaf refuses");
    assert!(
        failure.message.contains("apps/helix.toml"),
        "the refusal names the leaf: {}",
        failure.message
    );
    assert!(
        !fixture.state.join("look.json").exists(),
        "nothing is recorded"
    );
}

#[test]
fn opt_outs_skip_signals_but_keep_leaves_and_notes() {
    let fixture = static_fixture("static-optout", Origin::User, ALL_LEAVES);
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "look-a", &opt_out_options(), &leaves);
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    for (file, _) in ALL_LEAVES {
        assert!(rendered.join(file).is_file(), "{file} still renders");
    }
    assert!(leaves.signaled().is_empty(), "no signal attempted");
    assert!(
        !report.reloaded.contains(&"helix".to_owned())
            && !report.reloaded.contains(&"btop".to_owned()),
        "{report:?}"
    );
    assert!(
        report.notes.iter().any(|note| note.contains("--no-helix")),
        "{report:?}"
    );
    assert!(
        report.notes.iter().any(|note| note.contains("--no-btop")),
        "{report:?}"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("scoot-look.toml")),
        "the setup hint still prints: {report:?}"
    );
}

#[test]
fn look_without_static_leaves_signals_nothing() {
    let fixture = fixture("static-absent");
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "look-a", &options(), &leaves);
    assert!(leaves.signaled().is_empty(), "no signal attempted");
    assert!(
        !report.reloaded.contains(&"helix".to_owned())
            && !report.reloaded.contains(&"btop".to_owned()),
        "{report:?}"
    );
    assert!(
        report
            .notes
            .iter()
            .all(|note| !note.contains("helix") && !note.contains("btop")),
        "{report:?}"
    );
}

#[test]
fn build_out_writes_static_leaves_and_clears_stale_ones() {
    let fixture = static_fixture("static-build", Origin::User, ALL_LEAVES);
    let out = fixture._root.join("out");
    let report = build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &FakeChecks::default(),
        false,
        None,
    )
    .expect("a build succeeds");
    let _ = report;
    for (file, contents) in ALL_LEAVES {
        let read = std::fs::read(out.join(file)).expect("a built static leaf");
        assert_eq!(read, contents.as_bytes(), "{file} builds verbatim");
    }
    // A rebuild for a look that no longer carries the leaf removes the
    // stale file, so `--out` never carries them.
    std::fs::remove_dir_all(fixture._root.join("looks/look-a/apps")).expect("leaves removed");
    let report = build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &FakeChecks::default(),
        false,
        None,
    )
    .expect("a rebuild succeeds");
    let _ = report;
    assert!(
        !out.join("apps/helix.toml").exists(),
        "the stale leaf is gone"
    );
}

#[test]
fn build_dir_target_honors_origin_and_trust() {
    let fixture = static_fixture("static-builddir", Origin::Installed, ALL_LEAVES);
    let dir = fixture._root.join("looks/look-a");
    let out = fixture._root.join("out");
    // A directory built as installed drops the leaves, like apply.
    let report = build_to_out(
        &BuildTarget::Dir {
            path: dir.clone(),
            origin: Origin::Installed,
        },
        &out,
        &fixture.catalog,
        &FakeChecks::default(),
        false,
        None,
    )
    .expect("an untrusted build succeeds");
    assert!(
        report.notes.iter().any(|note| note.contains("dropping")),
        "{report:?}"
    );
    assert!(!out.join("apps/helix.toml").exists(), "no leaf builds");
    // With `--trust` they build and print first.
    let out = fixture._root.join("out-trusted");
    let report = build_to_out(
        &BuildTarget::Dir {
            path: dir,
            origin: Origin::Installed,
        },
        &out,
        &fixture.catalog,
        &FakeChecks::default(),
        true,
        None,
    )
    .expect("a trusted build succeeds");
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("trusted static leaf")),
        "{report:?}"
    );
    assert!(out.join("apps/helix.toml").is_file(), "the leaf builds");
}

/// One way a static leaf can be a link; the same table drives
/// `scoot-look`'s `build` test (`crates/scoot-look/tests/leaf_symlinks.rs`),
/// so both tools face the same cases and must give the same answer.
#[derive(Clone, Copy, Debug)]
enum LeafLink {
    ToFileInLook,
    ToDirInLook,
    ToFileOutside,
    Dangling,
    Loop,
    SymlinkedApps,
}

const LEAF_LINKS: &[LeafLink] = &[
    LeafLink::ToFileInLook,
    LeafLink::ToDirInLook,
    LeafLink::ToFileOutside,
    LeafLink::Dangling,
    LeafLink::Loop,
    LeafLink::SymlinkedApps,
];

/// Turns `look-a`'s `apps/helix.toml` into the link `case` describes.
fn plant_leaf_link(look: &Path, outside: &Path, case: LeafLink) {
    use std::os::unix::fs::symlink;
    let leaf = look.join("apps/helix.toml");
    match case {
        LeafLink::ToFileInLook => {
            std::fs::write(look.join("real.toml"), HELIX_LEAF).expect("a real file");
            symlink(look.join("real.toml"), &leaf).expect("a link");
        }
        LeafLink::ToDirInLook => symlink(look.join("apps"), &leaf).expect("a link"),
        LeafLink::ToFileOutside => {
            std::fs::write(outside.join("helix.toml"), HELIX_LEAF).expect("an outside file");
            symlink(outside.join("helix.toml"), &leaf).expect("a link");
        }
        LeafLink::Dangling => symlink(look.join("missing"), &leaf).expect("a link"),
        LeafLink::Loop => symlink(&leaf, &leaf).expect("a link"),
        LeafLink::SymlinkedApps => {
            std::fs::create_dir_all(outside.join("apps")).expect("outside apps");
            std::fs::write(outside.join("apps/helix.toml"), HELIX_LEAF).expect("a leaf");
            std::fs::remove_dir_all(look.join("apps")).expect("drop apps");
            symlink(outside.join("apps"), look.join("apps")).expect("a link");
        }
    }
}

#[test]
fn a_symlinked_static_leaf_refuses_in_every_shape_and_nothing_renders() {
    for &case in LEAF_LINKS {
        let fixture = static_fixture("static-link", Origin::User, &[("apps/helix.toml", "x")]);
        let outside = fixture._root.join("outside");
        std::fs::create_dir_all(&outside).expect("outside");
        let look = fixture._root.join("looks/look-a");
        std::fs::remove_file(look.join("apps/helix.toml")).expect("replace the leaf");
        plant_leaf_link(&look, &outside, case);
        let mut compositor = FakeCompositor::not_running();
        let failure = apply_with_live(
            "look-a",
            &options(),
            &fixture.catalog,
            &fixture.cache,
            &fixture.state,
            Some(&fixture.config),
            &mut compositor,
            &[],
            &FakeChecks::default(),
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
        .expect_err("a symlinked leaf refuses");
        assert!(
            failure.message.contains("is a symlink"),
            "{case:?}: {}",
            failure.message
        );
        assert!(
            !fixture.state.join("look.json").exists(),
            "{case:?}: nothing is recorded"
        );
        assert!(
            !fixture.cache.exists()
                || std::fs::read_dir(&fixture.cache)
                    .expect("cache")
                    .all(|entry| {
                        let rendered = entry.expect("entry").path().join("apps/helix.toml");
                        !rendered.exists()
                    }),
            "{case:?}: no rendered leaf copy"
        );
    }
}

#[test]
fn validate_reports_a_symlinked_static_leaf_like_apply() {
    let fixture = static_fixture("static-link-validate", Origin::User, ALL_LEAVES);
    let outside = fixture._root.join("outside");
    std::fs::create_dir_all(&outside).expect("outside");
    let look = fixture._root.join("looks/look-a");
    std::fs::remove_file(look.join("apps/helix.toml")).expect("replace the leaf");
    plant_leaf_link(&look, &outside, LeafLink::ToFileInLook);
    let report = validate_entry(
        &fixture.catalog,
        "look-a",
        &FakeChecks::default(),
        false,
        None,
    )
    .expect("validate runs");
    assert!(
        report.errors.iter().any(|e| e.contains("is a symlink")),
        "{report:?}"
    );
}

#[test]
fn an_untrusted_look_names_a_symlinked_leaf_among_the_dropped() {
    // Dropping without --trust never reads the leaf, so a link there is
    // dropped with the rest rather than refused or silently missing.
    let fixture = static_fixture("static-link-drop", Origin::Installed, &[]);
    let outside = fixture._root.join("outside");
    std::fs::create_dir_all(&outside).expect("outside");
    let look = fixture._root.join("looks/look-a");
    std::fs::create_dir_all(look.join("apps")).expect("apps");
    plant_leaf_link(&look, &outside, LeafLink::ToFileOutside);
    let leaves = ScriptedLeaves::ok();
    let report = offline_apply(&fixture, "look-a", &options(), &leaves);
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("dropping apps/helix.toml")),
        "{report:?}"
    );
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    assert!(!rendered.join("apps/helix.toml").exists());
}

#[test]
fn a_childs_own_leaf_hides_a_symlink_in_its_base() {
    // The nearest look to carry the file decides, in apply as in build.
    let scratch = scratch("static-link-base");
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    write_look(&sources, "base-b", "");
    write_static(&sources, "base-b", &[("apps/helix.toml", "x")]);
    std::fs::remove_file(sources.join("base-b/apps/helix.toml")).expect("drop");
    std::os::unix::fs::symlink("/nonexistent", sources.join("base-b/apps/helix.toml"))
        .expect("a link");
    write_look(&sources, "child-b", "");
    write_static(&sources, "child-b", &[("apps/helix.toml", HELIX_LEAF)]);
    let manifest = std::fs::read_to_string(sources.join("child-b/look.toml")).expect("manifest");
    std::fs::write(
        sources.join("child-b/look.toml"),
        manifest.replacen("[palette]", "extends = \"base-b\"\n\n[palette]", 1),
    )
    .expect("extends");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let fixture = Fixture {
        catalog,
        cache: root.join("cache"),
        state: root.join("state"),
        config: root.join("config"),
        _scratch: scratch,
        _root: root,
    };
    let leaves = ScriptedLeaves::ok();
    let _ = offline_apply(&fixture, "child-b", &options(), &leaves);
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    assert_eq!(
        std::fs::read_to_string(rendered.join("apps/helix.toml")).expect("the child's leaf"),
        HELIX_LEAF
    );
}

#[test]
fn a_symlinked_look_directory_still_applies_its_leaves() {
    // A home-manager catalog links the look dir itself into the store.
    let scratch = scratch("static-link-dir");
    let root: PathBuf = scratch.path().to_owned();
    let store = root.join("store");
    write_look(&store, "look-a", "");
    write_static(&store, "look-a", &[("apps/helix.toml", HELIX_LEAF)]);
    let sources = root.join("looks");
    std::fs::create_dir_all(&sources).expect("sources");
    std::os::unix::fs::symlink(store.join("look-a"), sources.join("look-a")).expect("a link");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let fixture = Fixture {
        catalog,
        cache: root.join("cache"),
        state: root.join("state"),
        config: root.join("config"),
        _scratch: scratch,
        _root: root,
    };
    let _ = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    assert!(rendered.join("apps/helix.toml").is_file());
}

/// Writes a user target into the fixture config home: `target.toml`
/// naming `output` plus `colors.tmpl`, with an optional `[reload]` block.
fn write_target(config: &Path, name: &str, output: &str, template: &str, reload: Option<&str>) {
    let dir = config.join("scoot/look-targets").join(name);
    std::fs::create_dir_all(&dir).expect("a target dir");
    let mut toml =
        format!("name = \"{name}\"\noutput = \"{output}\"\ntemplate = \"colors.tmpl\"\n");
    if let Some(reload) = reload {
        toml.push_str(reload);
    }
    std::fs::write(dir.join("target.toml"), toml).expect("a target.toml");
    std::fs::write(dir.join("colors.tmpl"), template).expect("a template");
}

const KITTY_TEMPLATE: &str = "# kitty colors from the look\nbackground {{ palette.background }}\nforeground {{ palette.foreground }}\naccent {{ palette.accent | nohash }}\n";

#[test]
fn user_targets_render_into_the_swap_validate_and_build() {
    let fixture = fixture("targets-render");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        None,
    );
    let checks = FakeChecks::default();
    let validation = validate_entry(
        &fixture.catalog,
        "look-a",
        &checks,
        false,
        Some(&fixture.config),
    )
    .expect("validatable");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let rendered = PathBuf::from(&report.rendered);
    let colors = rendered.join("targets/kitty/colors.conf");
    assert!(colors.is_file(), "the target renders under targets/");
    let text = std::fs::read_to_string(&colors).expect("target contents");
    assert!(text.contains("background #2B3648"), "{text}");
    assert!(text.contains("accent FFA45C"), "{text}");
    let out = fixture._root.join("out");
    let report = build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        Some(&fixture.config),
    )
    .expect("buildable");
    assert!(report.warnings.is_empty(), "{report:?}");
    let built =
        std::fs::read_to_string(out.join("targets/kitty/colors.conf")).expect("built target");
    assert_eq!(built, text, "build renders what apply renders");
    // No stray writes outside the render and `--out`: the user's own
    // config home holds only the target sources.
    assert!(
        !fixture.config.join("kitty/colors.conf").exists(),
        "apply never writes the output path itself"
    );
}

/// A fixture whose only look (`look-a`) carries `extra` appended to its
/// `look.toml`: for the `[targets.<name>]` override tests.
fn fixture_with_look(tag: &str, extra: &str) -> Fixture {
    let scratch = scratch(tag);
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    write_look(&sources, "look-a", extra);
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    assert_eq!(catalog.entries.len(), 1, "notes: {:?}", catalog.notes);
    Fixture {
        catalog,
        cache: root.join("cache"),
        state: root.join("state"),
        config: root.join("config"),
        _scratch: scratch,
        _root: root,
    }
}

const KITTY_OVERRIDE: &str = "\n[targets.kitty-colors]\n\"palette.background\" = \"#010203\"\n\"terminal.color1\" = \"#0a0b0c\"\n";

const KITTY_OVERRIDE_TEMPLATE: &str =
    "bg {{ palette.background }}\nfg {{ palette.foreground }}\nc1 {{ terminal.color1 }}\n";

#[test]
fn look_overrides_render_identically_in_validate_build_and_apply() {
    let fixture = fixture_with_look("targets-override", KITTY_OVERRIDE);
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_OVERRIDE_TEMPLATE,
        None,
    );
    let checks = FakeChecks::default();
    let validation = validate_entry(
        &fixture.catalog,
        "look-a",
        &checks,
        false,
        Some(&fixture.config),
    )
    .expect("validatable");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let text =
        std::fs::read_to_string(PathBuf::from(&report.rendered).join("targets/kitty/colors.conf"))
            .expect("target contents");
    assert_eq!(
        text, "bg #010203\nfg #F6EEDC\nc1 #0a0b0c\n",
        "the look's data replaces the palette color and adds the missing one"
    );
    let out = fixture._root.join("out");
    build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        Some(&fixture.config),
    )
    .expect("buildable");
    let built =
        std::fs::read_to_string(out.join("targets/kitty/colors.conf")).expect("built target");
    assert_eq!(built, text, "build renders what apply renders");
    // The override never reaches the look's own fragments: only the
    // target sees it.
    let scoot = std::fs::read_to_string(PathBuf::from(&report.rendered).join("scoot.toml"))
        .expect("the scoot fragment");
    assert!(
        scoot.contains("#2B3648") || scoot.contains("#2b3648"),
        "{scoot}"
    );
    assert!(!scoot.contains("#010203"), "{scoot}");
}

#[test]
fn an_override_for_a_target_the_user_has_not_enabled_does_nothing() {
    // The look names `kitty-colors`; the user only has `tmux-theme`. The
    // other target renders as if the table were absent, and with no
    // targets at all nothing is written under `targets/`.
    let with = fixture_with_look("targets-override-other", KITTY_OVERRIDE);
    let without = fixture_with_look("targets-override-none", "");
    for fixture in [&with, &without] {
        write_target(
            &fixture.config,
            "tmux-theme",
            "tmux/theme.conf",
            "bg {{ palette.background }}\n",
            None,
        );
    }
    let a = offline_apply(&with, "look-a", &options(), &ScriptedLeaves::ok());
    let b = offline_apply(&without, "look-a", &options(), &ScriptedLeaves::ok());
    let read = |r: &ApplyReport| {
        std::fs::read(PathBuf::from(&r.rendered).join("targets/tmux/theme.conf")).expect("tmux")
    };
    assert_eq!(read(&a), read(&b), "a foreign override changes nothing");
    assert_eq!(read(&a), b"bg #2B3648\n");

    let bare = fixture_with_look("targets-override-no-targets", KITTY_OVERRIDE);
    let report = offline_apply(&bare, "look-a", &options(), &ScriptedLeaves::ok());
    assert!(
        !PathBuf::from(&report.rendered).join("targets").exists(),
        "no user target, so nothing is rendered from the override"
    );
}

#[test]
fn a_look_without_the_table_renders_a_target_byte_identically() {
    let fixture = fixture_with_look("targets-override-absent", "");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        None,
    );
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let text = std::fs::read(PathBuf::from(&report.rendered).join("targets/kitty/colors.conf"))
        .expect("target contents");
    assert_eq!(
        text,
        b"# kitty colors from the look\nbackground #2B3648\nforeground #F6EEDC\naccent FFA45C\n"
    );
}

#[test]
fn changing_an_override_re_renders_instead_of_reusing_the_cache() {
    let fixture = fixture_with_look("targets-override-cache", KITTY_OVERRIDE);
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_OVERRIDE_TEMPLATE,
        None,
    );
    let first = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let look = fixture._root.join("looks/look-a/look.toml");
    let edited = std::fs::read_to_string(&look)
        .expect("look.toml")
        .replace("#010203", "#111213");
    std::fs::write(&look, edited).expect("edit");
    let catalog = discover_ordered(&[(fixture._root.join("looks"), Origin::User)]);
    let second_fixture = Fixture {
        catalog,
        cache: fixture.cache.clone(),
        state: fixture.state.clone(),
        config: fixture.config.clone(),
        _scratch: scratch("targets-override-cache-guard"),
        _root: fixture._root.clone(),
    };
    let second = offline_apply(&second_fixture, "look-a", &options(), &ScriptedLeaves::ok());
    assert_ne!(first.rendered, second.rendered, "a new key, a new render");
    let text =
        std::fs::read_to_string(PathBuf::from(&second.rendered).join("targets/kitty/colors.conf"))
            .expect("target");
    assert!(text.starts_with("bg #111213\n"), "{text}");
}

const KITTY_FONT_OVERRIDE: &str = "\n[targets.kitty-colors]\n\"fonts.mono\" = \"Iosevka Term\"\n\"fonts.ui\" = \"UiOverride\"\n\"fonts.sans\" = \"SansOverride\"\n\"fonts.terminal-size\" = 13\n\"fonts.size\" = 10.5\n\"fonts.popup-size\" = 21\n\"fonts.app-size\" = 22\n";

const KITTY_FONT_TEMPLATE: &str = "font_family {{ fonts.mono }}\nfont_size {{ fonts.terminal-size }}\nui {{ fonts.size }}\nsans {{ fonts.sans }}\n";

/// Every regular file under `dir` outside `targets/`, as text.
fn fragments_outside_targets(dir: &std::path::Path) -> Vec<(PathBuf, String)> {
    fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(dir).expect("readable") {
            let path = entry.expect("entry").path();
            if path
                .strip_prefix(root)
                .is_ok_and(|p| p.starts_with("targets"))
            {
                continue;
            }
            if path.is_dir() {
                walk(&path, root, out);
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                out.push((path, text));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn font_overrides_render_identically_in_validate_build_and_apply() {
    let fixture = fixture_with_look("targets-font-override", KITTY_FONT_OVERRIDE);
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_FONT_TEMPLATE,
        None,
    );
    let checks = FakeChecks::default();
    let validation = validate_entry(
        &fixture.catalog,
        "look-a",
        &checks,
        false,
        Some(&fixture.config),
    )
    .expect("validatable");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let rendered = PathBuf::from(&report.rendered);
    let text = std::fs::read_to_string(rendered.join("targets/kitty/colors.conf"))
        .expect("target contents");
    assert!(
        text.starts_with("font_family Iosevka Term\nfont_size 13\nui 10.5\nsans "),
        "{text}"
    );
    assert!(
        !text.contains("DejaVu Sans Mono"),
        "the override replaced the look's mono: {text}"
    );
    let out = fixture._root.join("out");
    build_to_out(
        &BuildTarget::Name("look-a".to_owned()),
        &out,
        &fixture.catalog,
        &checks,
        false,
        Some(&fixture.config),
    )
    .expect("buildable");
    let built =
        std::fs::read_to_string(out.join("targets/kitty/colors.conf")).expect("built target");
    assert_eq!(built, text, "build renders what apply renders");
    // The look's own fragments never see any of the overrides: every file
    // outside `targets/` is byte-identical to the same look rendered
    // without the `[targets]` table.
    let plain = fixture_with_look("targets-font-override-plain", "");
    write_target(
        &plain.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_FONT_TEMPLATE,
        None,
    );
    let plain_report = offline_apply(&plain, "look-a", &options(), &ScriptedLeaves::ok());
    let plain_dir = PathBuf::from(&plain_report.rendered);
    let strip = |dir: &std::path::Path| {
        fragments_outside_targets(dir)
            .into_iter()
            .map(|(path, body)| (path.strip_prefix(dir).expect("under dir").to_owned(), body))
            // `render.json` records the hash of the look.toml bytes, which
            // differ by construction (the table is in one of them).
            .filter(|(path, _)| path != std::path::Path::new("render.json"))
            .collect::<Vec<_>>()
    };
    let (with_table, without_table) = (strip(&rendered), strip(&plain_dir));
    // Not vacuous: the fragments really carry the look's own UI font,
    // and its size in pixels (10 pt is 13 px). No fragment in this fixture
    // renders the mono or sans family; those are guarded on the resolved
    // look in scoot-look.
    // If a fragment stopped rendering one, this guard would say so.
    let carries = |needle: &str| without_table.iter().any(|(_, body)| body.contains(needle));
    assert!(carries("DejaVu Sans"), "no fragment renders fonts.ui");
    assert!(carries("font-size = 13"), "no fragment renders fonts.size");
    assert!(
        carries("font = \"DejaVu Sans\""),
        "no fragment renders fonts.ui as a font key"
    );
    assert_eq!(
        with_table, without_table,
        "an override leaked into a fragment"
    );
    for (path, body) in &with_table {
        for leaked in ["Iosevka", "UiOverride", "SansOverride"] {
            assert!(
                !body.contains(leaked),
                "{} carries {leaked}",
                path.display()
            );
        }
    }
}

#[test]
fn a_hostile_font_override_makes_the_look_refuse_to_load() {
    // The same parse pipeline `validate`, `build`, `install`, `watch` and
    // every swap load through: the look never reaches a catalog entry, so
    // nothing can render or record from it.
    let scratch = scratch("targets-font-hostile");
    let sources = scratch.path().join("looks");
    write_look(
        &sources,
        "look-a",
        "\n[targets.kitty-colors]\n\"fonts.mono\" = \"Fira\\nmap ctrl+x launch sh\"\n",
    );
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    assert!(catalog.entries.is_empty(), "the look must not load");
    assert!(
        catalog
            .notes
            .iter()
            .any(|n| n.contains("targets.kitty-colors[fonts.mono]")),
        "{:?}",
        catalog.notes
    );
}

#[test]
fn changing_a_font_override_re_renders_instead_of_reusing_the_cache() {
    let fixture = fixture_with_look("targets-font-cache", KITTY_FONT_OVERRIDE);
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_FONT_TEMPLATE,
        None,
    );
    let first = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let look = fixture._root.join("looks/look-a/look.toml");
    let edited = std::fs::read_to_string(&look)
        .expect("look.toml")
        .replace("Iosevka Term", "Hack");
    std::fs::write(&look, edited).expect("edit");
    let catalog = discover_ordered(&[(fixture._root.join("looks"), Origin::User)]);
    let second_fixture = Fixture {
        catalog,
        cache: fixture.cache.clone(),
        state: fixture.state.clone(),
        config: fixture.config.clone(),
        _scratch: scratch("targets-font-cache-guard"),
        _root: fixture._root.clone(),
    };
    let second = offline_apply(&second_fixture, "look-a", &options(), &ScriptedLeaves::ok());
    assert_ne!(first.rendered, second.rendered, "a new key, a new render");
    let text =
        std::fs::read_to_string(PathBuf::from(&second.rendered).join("targets/kitty/colors.conf"))
            .expect("target");
    assert!(text.starts_with("font_family Hack\n"), "{text}");
}

#[test]
fn unknown_token_refuses_validate_and_records_nothing() {
    let fixture = fixture("targets-unknown");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        "background {{ palette.backround }}\n",
        None,
    );
    let validation = validate_entry(
        &fixture.catalog,
        "look-a",
        &FakeChecks::default(),
        false,
        Some(&fixture.config),
    )
    .expect("validate runs");
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.contains("unknown token")),
        "{:?}",
        validation.errors
    );
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &FakeChecks::default(),
        &FakeDconf::absent(),
        &ScriptedLeaves::ok(),
        &[],
    )
    .expect_err("one failing target refuses the swap");
    assert!(failure.message.contains("unknown token"), "{failure}");
    assert_eq!(compositor.calls.get(), 0, "no reload ran");
    assert!(
        !fixture.state.join("look.json").exists(),
        "a failing target records nothing: the swap never started"
    );
    assert!(
        fixture.state.join("look").symlink_metadata().is_err(),
        "a failing target repoints nothing"
    );
}

#[test]
fn missing_reload_app_is_a_note_never_an_error() {
    let fixture = fixture("targets-missing-app");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        Some("[reload]\nargv = [\"scoot-test-no-such-app-xyz\", \"--all\"]\n"),
    );
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("not run")
                && (n.contains("not installed") || n.contains("not be run"))),
        "a missing app is a note: {:?}",
        report.notes
    );
    assert!(
        !report.reloaded.iter().any(|r| r.contains("kitty-colors")),
        "a missing reload never counts as reloaded: {:?}",
        report.reloaded
    );
    assert_eq!(report.name, "look-a", "the swap stands");
}

#[test]
fn failing_reload_command_does_not_roll_the_swap_back() {
    let fixture = fixture("targets-false");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        Some("[reload]\nargv = [\"false\"]\n"),
    );
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    assert!(
        report.notes.iter().any(|n| n.contains("the swap stands")),
        "a failing reload says the swap stands: {:?}",
        report.notes
    );
    assert_eq!(report.name, "look-a");
    assert_eq!(record_of(&fixture.state).name, "look-a");
}

#[test]
fn successful_reload_command_counts_as_reloaded() {
    let fixture = fixture("targets-true");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        Some("[reload]\nargv = [\"true\"]\n"),
    );
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    assert!(
        report.reloaded.iter().any(|r| r == "target kitty-colors"),
        "{:?}",
        report.reloaded
    );
}

#[test]
fn duplicate_outputs_refuse() {
    let fixture = fixture("targets-duplicate");
    write_target(
        &fixture.config,
        "kitty-a",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        None,
    );
    write_target(
        &fixture.config,
        "kitty-b",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        None,
    );
    let validation = validate_entry(
        &fixture.catalog,
        "look-a",
        &FakeChecks::default(),
        false,
        Some(&fixture.config),
    )
    .expect("validate runs");
    assert!(
        validation.errors.iter().any(|e| e.contains("same output")),
        "{:?}",
        validation.errors
    );
}

#[test]
fn duplicate_outputs_refuse_case_insensitively() {
    // The duplicate check compares case-insensitively (`Kitty/x` and
    // `kitty/x` are one file on a case-insensitive filesystem): pin it
    // with a case-only difference, not just byte-identical outputs.
    let fixture = fixture("targets-duplicate-case");
    write_target(
        &fixture.config,
        "kitty-a",
        "Kitty/colors.conf",
        KITTY_TEMPLATE,
        None,
    );
    write_target(
        &fixture.config,
        "kitty-b",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        None,
    );
    let validation = validate_entry(
        &fixture.catalog,
        "look-a",
        &FakeChecks::default(),
        false,
        Some(&fixture.config),
    )
    .expect("validate runs");
    assert!(
        validation.errors.iter().any(|e| e.contains("same output")),
        "{:?}",
        validation.errors
    );
}

#[test]
fn forking_reload_is_bounded_by_its_timeout() {
    // `sleep 8 & exec sleep 0` forks a grandchild holding the pipes: a runner
    // that waits for pipe EOF would block past the 2 s deadline for 8 s.
    let fixture = fixture("targets-fork-timeout");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        Some(
            "[reload]\nargv = [\"/bin/sh\", \"-c\", \"sleep 8 & exec sleep 0\"]\ntimeout_secs = 2\n",
        ),
    );
    let start = Instant::now();
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let elapsed = start.elapsed();
    assert!(
        report.notes.iter().any(|n| n.contains("timed out")),
        "the forked reload is killed and noted: {:?}",
        report.notes
    );
    assert_eq!(report.name, "look-a", "the swap stands");
    assert!(
        elapsed < Duration::from_secs(6),
        "the 2 s timeout bounds the call: took {elapsed:?}, not 8 s",
    );
}

#[test]
fn lurking_grandchild_is_killed_with_its_group() {
    // A fix that merely stopped waiting at the deadline would return fast and
    // orphan the grandchild. The script's path is a unique marker, so a `ps`
    // scan proves the whole process group died. The script must not `exec`
    // into `sleep`: that would erase the marker from `ps` and make the scan
    // pass whether or not anything was killed.
    let fixture = fixture("targets-group-kill");
    let marker = format!("scoot-reload-probe-{}-group.sh", std::process::id());
    let script = fixture._root.join(&marker);
    scoot_rt::test_support::write_executable(&script, "#!/bin/sh\nsleep 8\n")
        .expect("a probe script");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        Some(&format!(
            "[reload]\nargv = [\"/bin/sh\", \"-c\", \"\\\"{}\\\" & exec sleep 0\"]\ntimeout_secs = 2\n",
            script.display()
        )),
    );
    let start = Instant::now();
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let elapsed = start.elapsed();
    assert!(
        report.notes.iter().any(|n| n.contains("timed out")),
        "the reload is killed and noted: {:?}",
        report.notes
    );
    assert!(
        elapsed < Duration::from_secs(6),
        "the 2 s timeout bounds the call: took {elapsed:?}, not 8 s",
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let ps = std::process::Command::new("ps")
            .args(["-e", "-o", "command="])
            .output()
            .expect("`ps` runs");
        let table = String::from_utf8_lossy(&ps.stdout);
        let lurking = table.lines().any(|line| line.contains(&marker));
        if !lurking {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the grandchild survived its process group being killed: {table}",
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn chatty_reload_output_is_capped_and_noted() {
    // A `yes`-style reload must not be captured without bound: the run keeps
    // at most one cap of bytes per stream, then kills the child and says the
    // output was truncated.
    let fixture = fixture("targets-chatty");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        Some("[reload]\nargv = [\"/bin/sh\", \"-c\", \"yes | head -c 1000000\"]\n"),
    );
    let start = Instant::now();
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let elapsed = start.elapsed();
    assert!(
        report.notes.iter().any(|n| n.contains("truncated")),
        "the flooding reload says its output was truncated: {:?}",
        report.notes
    );
    assert!(
        report.notes.iter().any(|n| n.contains("the swap stands")),
        "the swap stands: {:?}",
        report.notes
    );
    assert!(
        !report.reloaded.iter().any(|r| r == "target kitty-colors"),
        "a truncated reload never counts as reloaded: {:?}",
        report.reloaded
    );
    assert!(
        elapsed < Duration::from_secs(20),
        "the cap kills fast instead of draining 1 MB: took {elapsed:?}",
    );
}

#[test]
fn helper_output_past_the_cap_is_killed_and_reported() {
    // `run_with_timeout` uses the same bounded runner, so a helper flooding
    // stdout is killed at the cap instead of buffered without bound.
    let error = super::run_with_timeout(Path::new("/bin/sh"), &["-c", "yes | head -c 1000000"])
        .expect_err("a flooding helper refuses");
    assert!(
        error.contains("65536"),
        "the refusal names the byte cap: {error}"
    );
}

/// Bare fragments for the write-site tests: every built-in fragment
/// empty, only the hand-built targets carried.
fn empty_fragments(targets: Vec<crate::look::targets::TargetFile>) -> RenderedFragments {
    RenderedFragments {
        scoot: String::new(),
        bar: String::new(),
        gtk3: String::new(),
        gtk4: String::new(),
        qt: String::new(),
        foot: None,
        fuzzel: String::new(),
        swaylock: String::new(),
        greet: String::new(),
        launch: String::new(),
        notify: String::new(),
        rendered_json: String::new(),
        foot_default: None,
        leaves: Vec::new(),
        static_files: Vec::new(),
        targets,
    }
}

#[test]
fn joinable_output_rejects_absolute_and_dotdot() {
    assert!(joinable_output("kitty/colors.conf"));
    assert!(!joinable_output("/etc/kitty.conf"));
    assert!(!joinable_output("../escape.conf"));
    assert!(!joinable_output("a/../../b.conf"));
}

#[test]
fn write_render_dir_refuses_escaping_outputs() {
    // A hand-built target bypasses `discover` validation, so the join itself
    // refuses absolute and `..` outputs. The absolute path sits inside
    // scratch, so a vulnerable join writes it (failing this test) instead of
    // erroring on permissions.
    let scratch = scratch("targets-join-guard");
    let tmp = scratch.path().join("render");
    std::fs::create_dir_all(&tmp).expect("a tmp dir");
    let absolute = tmp.join("abs-x.conf").to_string_lossy().into_owned();
    let fragments = empty_fragments(vec![crate::look::targets::TargetFile {
        output: absolute,
        bytes: b"x".to_vec(),
    }]);
    write_render_dir(&tmp, &fragments).expect_err("absolute output refuses at the join");
    let fragments = empty_fragments(vec![crate::look::targets::TargetFile {
        output: "../escape.conf".to_owned(),
        bytes: b"x".to_vec(),
    }]);
    write_render_dir(&tmp, &fragments).expect_err("`..` output refuses at the join");
    assert!(
        !tmp.join("escape.conf").exists(),
        "nothing escapes `targets/`",
    );
}

#[test]
fn cached_complete_distrusts_escaping_outputs() {
    // An absolute output naming a file that really is in the render still
    // never counts as complete.
    let fixture = fixture("targets-join-cache");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        None,
    );
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let rendered = PathBuf::from(&report.rendered);
    let chain = collect_chain(&fixture.catalog, "look-a").expect("a chain");
    let merged = scoot_look::resolve(&fixture.catalog.sources(), "look-a").expect("resolves");
    let real = rendered
        .join("targets/kitty/colors.conf")
        .to_string_lossy()
        .into_owned();
    let hostile = vec![crate::look::targets::TargetFile {
        output: real,
        bytes: b"stale".to_vec(),
    }];
    assert!(
        !cached_complete(&rendered, "look-a", &chain, &merged, false, &hostile),
        "an absolute output never counts as complete",
    );
}

#[test]
fn absolute_dotdot_and_hidden_outputs_refuse() {
    for output in ["/etc/kitty.conf", "../escape.conf", ".hidden/colors.conf"] {
        let fixture = fixture("targets-bad-output");
        write_target(
            &fixture.config,
            "kitty-colors",
            output,
            KITTY_TEMPLATE,
            None,
        );
        let validation = validate_entry(
            &fixture.catalog,
            "look-a",
            &FakeChecks::default(),
            false,
            Some(&fixture.config),
        )
        .expect("validate runs");
        assert!(
            !validation.errors.is_empty(),
            "output `{output}` must refuse: {:?}",
            validation.errors
        );
    }
}

#[test]
fn symlinked_output_prefix_refuses() {
    // `kitty/` points outside the config home: the output would land
    // through the link, so the target refuses instead of rendering
    // through it.
    let fixture = fixture("targets-symlink");
    let outside = fixture._root.join("outside");
    std::fs::create_dir_all(&outside).expect("an outside dir");
    std::fs::create_dir_all(&fixture.config).expect("a config dir");
    std::os::unix::fs::symlink(&outside, fixture.config.join("kitty")).expect("a link");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        None,
    );
    let validation = validate_entry(
        &fixture.catalog,
        "look-a",
        &FakeChecks::default(),
        false,
        Some(&fixture.config),
    )
    .expect("validate runs");
    assert!(
        validation.errors.iter().any(|e| e.contains("symlink")),
        "{:?}",
        validation.errors
    );
    let mut compositor = FakeCompositor::not_running();
    let failure = apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &FakeChecks::default(),
        &FakeDconf::absent(),
        &ScriptedLeaves::ok(),
        &[],
    )
    .expect_err("the symlinked output refuses the swap");
    assert!(failure.message.contains("symlink"), "{failure}");
}

#[test]
fn symlinked_template_refuses() {
    // Templates are read `O_NOFOLLOW` like every other look input: a
    // symlinked template refuses instead of rendering through it.
    let fixture = fixture("targets-template-link");
    let dir = fixture.config.join("scoot/look-targets/kitty-colors");
    std::fs::create_dir_all(&dir).expect("a target dir");
    std::fs::write(
        dir.join("target.toml"),
        "name = \"kitty-colors\"\noutput = \"kitty/colors.conf\"\ntemplate = \"colors.tmpl\"\n",
    )
    .expect("a target.toml");
    std::os::unix::fs::symlink("/etc/hostname", dir.join("colors.tmpl")).expect("a link");
    let validation = validate_entry(
        &fixture.catalog,
        "look-a",
        &FakeChecks::default(),
        false,
        Some(&fixture.config),
    )
    .expect("validate runs");
    assert!(!validation.errors.is_empty(), "{:?}", validation.errors);
}

#[test]
fn edited_template_renders_fresh_instead_of_a_stale_cache() {
    let fixture = fixture("targets-cache");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        "background {{ palette.background }}\n",
        None,
    );
    let first = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    let text = |rendered: &str| {
        std::fs::read_to_string(PathBuf::from(rendered).join("targets/kitty/colors.conf"))
            .expect("target contents")
    };
    assert!(text(&first.rendered).contains("#2B3648"));
    std::fs::write(
        fixture
            .config
            .join("scoot/look-targets/kitty-colors/colors.tmpl"),
        "background {{ palette.foreground }}\n",
    )
    .expect("an edited template");
    let second = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    assert_ne!(first.rendered, second.rendered, "the key moved");
    assert!(
        text(&second.rendered).contains("#F6EEDC"),
        "the edited template renders"
    );
}

#[test]
fn target_reload_timeout_kills_and_notes() {
    let fixture = fixture("targets-timeout");
    write_target(
        &fixture.config,
        "kitty-colors",
        "kitty/colors.conf",
        KITTY_TEMPLATE,
        Some("[reload]\nargv = [\"sleep\", \"30\"]\ntimeout_secs = 1\n"),
    );
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    assert!(
        report.notes.iter().any(|n| n.contains("timed out")),
        "the hung reload is killed and noted: {:?}",
        report.notes
    );
    assert_eq!(report.name, "look-a", "the swap stands");
}

#[test]
fn the_in_tree_kitty_example_renders_against_a_terminal_look() {
    // Dogfood: the shipped example target must render against any look
    // carrying a `[terminal]` table, or the docs example rots. Reads the
    // real files under `docs/examples/look-targets/kitty-colors`.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = root.join("docs/examples/look-targets/kitty-colors");
    let toml = std::fs::read(example.join("target.toml")).expect("the example target.toml");
    let raw = scoot_look::parse_target_toml(&toml).expect("the example parses");
    assert_eq!(raw.output, "kitty/colors.conf");
    let template =
        std::fs::read_to_string(example.join("colors.tmpl")).expect("the example template");
    let scratch = scratch("targets-example");
    write_look(scratch.path(), "look", TERMINAL_EXTRA);
    let catalog =
        scoot_look::catalog::discover_ordered(&[(scratch.path().to_owned(), Origin::User)]);
    let merged = scoot_look::resolve(&catalog.sources(), "look").expect("resolves");
    let tokens = scoot_look::target_tokens(&merged);
    let rendered = scoot_look::render_template(&template, &tokens).expect("the example renders");
    for i in 0..16 {
        assert!(
            rendered.contains(&format!("color{i} ")),
            "color{i} missing:\n{rendered}"
        );
    }
    assert!(rendered.contains("background #"), "{rendered}");
}

#[test]
fn the_in_tree_starter_targets_render_against_a_terminal_look() {
    // Dogfood: every starter-pack target must render against any look
    // carrying a `[terminal]` table, or the docs example rots. Reads the
    // real files under `docs/examples/look-targets/<name>`: the
    // `target.toml` (name, output, template file, and the deliberate lack
    // of a `[reload]`) plus a format check over the rendered bytes where
    // a real parser exists in the workspace.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let starters = [
        ("alacritty", "colors.tmpl", "alacritty/colors.toml"),
        ("wezterm", "colors.tmpl", "wezterm/colors.lua"),
        ("ghostty", "theme.tmpl", "ghostty/theme"),
        ("tmux", "theme.tmpl", "tmux/theme.conf"),
        ("zathura", "theme.tmpl", "zathura/theme"),
        ("rofi", "colors.tmpl", "rofi/colors.rasi"),
    ];
    let scratch = scratch("targets-starters");
    write_look(scratch.path(), "look", TERMINAL_EXTRA);
    let catalog =
        scoot_look::catalog::discover_ordered(&[(scratch.path().to_owned(), Origin::User)]);
    let merged = scoot_look::resolve(&catalog.sources(), "look").expect("resolves");
    let tokens = scoot_look::target_tokens(&merged);
    for (name, template_file, output) in starters {
        let example = root.join("docs/examples/look-targets").join(name);
        let toml = std::fs::read(example.join("target.toml")).expect("the example target.toml");
        let raw = scoot_look::parse_target_toml(&toml).expect("the example parses");
        assert_eq!(raw.name, name, "the target.toml name matches its directory");
        assert_eq!(raw.output, output, "the pinned output for {name}");
        assert_eq!(
            raw.template, template_file,
            "the pinned template file for {name}"
        );
        assert!(
            raw.reload.is_none(),
            "{name} declares no reload (see the docs for why)"
        );
        let template =
            std::fs::read_to_string(example.join(template_file)).expect("the example template");
        let rendered =
            scoot_look::render_template(&template, &tokens).expect("the example renders");
        assert!(
            !rendered.contains("{{"),
            "{name}: no unresolved tokens:\n{rendered}"
        );
        match name {
            "alacritty" => {
                let table: toml::Table = rendered.parse().expect("TOML renders");
                let colors = &table["colors"];
                for section in ["primary", "normal", "bright"] {
                    assert!(
                        colors.get(section).is_some(),
                        "{name}: [{section}] renders:\n{rendered}"
                    );
                }
                for key in [
                    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
                ] {
                    for section in ["normal", "bright"] {
                        let value = colors[section][key].as_str().expect("a #rrggbb string");
                        assert!(
                            value.starts_with('#'),
                            "{name}: [{section}] {key} is a color, not {value}"
                        );
                    }
                }
            }
            "wezterm" => {
                // No Lua parser in the workspace: brace balance plus the
                // tables WezTerm reads (`colors`, `ansi`, `brights`).
                assert_eq!(
                    rendered.chars().filter(|c| *c == '{').count(),
                    rendered.chars().filter(|c| *c == '}').count(),
                    "{name}: balanced braces:\n{rendered}"
                );
                for key in [
                    "config.colors",
                    "ansi = {",
                    "brights = {",
                    "apply_to_config",
                ] {
                    assert!(rendered.contains(key), "{name}: {key} renders:\n{rendered}");
                }
            }
            "ghostty" => {
                for line in rendered.lines() {
                    let line = line.trim();
                    assert!(
                        line.is_empty() || line.starts_with('#') || line.contains('='),
                        "{name}: every line is a comment or a `key = value` pair:\n{rendered}"
                    );
                }
                for i in 0..16 {
                    assert!(
                        rendered.contains(&format!("palette = {i}=#")),
                        "{name}: palette {i} renders:\n{rendered}"
                    );
                }
            }
            "tmux" => {
                for line in rendered.lines() {
                    let line = line.trim();
                    assert!(
                        line.is_empty() || line.starts_with('#') || line.starts_with("set -g "),
                        "{name}: every line is a comment or a `set -g` option:\n{rendered}"
                    );
                }
                assert!(
                    rendered.contains("status-style"),
                    "{name}: the status line themes:\n{rendered}"
                );
            }
            "zathura" => {
                for line in rendered.lines() {
                    let line = line.trim();
                    assert!(
                        line.is_empty() || line.starts_with('#') || line.starts_with("set "),
                        "{name}: every line is a comment or a `set` option:\n{rendered}"
                    );
                }
                assert!(
                    rendered.contains("set default-bg \"#"),
                    "{name}: the page themes:\n{rendered}"
                );
            }
            "rofi" => {
                // No rasi parser in the workspace: brace balance plus the
                // widgets rofi reads (`window`, `listview`, `element`).
                assert_eq!(
                    rendered.chars().filter(|c| *c == '{').count(),
                    rendered.chars().filter(|c| *c == '}').count(),
                    "{name}: balanced braces:\n{rendered}"
                );
                for key in ["* {", "window {", "listview {", "element-text {"] {
                    assert!(rendered.contains(key), "{name}: {key} renders:\n{rendered}");
                }
            }
            _ => unreachable!("the starter list above"),
        }
    }
}

#[test]
fn symlinked_target_dir_renders_like_a_plain_one() {
    // Stow-style: the target entry links into another tree, but keeps
    // its own name; the template inside must still be a regular file.
    let fixture = fixture("targets-stow");
    let store = fixture._root.join("store/kitty-colors");
    std::fs::create_dir_all(&store).expect("a store dir");
    std::fs::write(
        store.join("target.toml"),
        "name = \"kitty-colors\"\noutput = \"kitty/colors.conf\"\ntemplate = \"colors.tmpl\"\n",
    )
    .expect("a target.toml");
    std::fs::write(store.join("colors.tmpl"), KITTY_TEMPLATE).expect("a template");
    let root = fixture.config.join("scoot/look-targets");
    std::fs::create_dir_all(&root).expect("a targets root");
    std::os::unix::fs::symlink(&store, root.join("kitty-colors")).expect("a stow link");
    let report = offline_apply(&fixture, "look-a", &options(), &ScriptedLeaves::ok());
    assert!(
        PathBuf::from(&report.rendered)
            .join("targets/kitty/colors.conf")
            .is_file(),
        "the stowed target renders"
    );
}

#[test]
fn nix_dir_symlink_shape_succeeds_but_per_file_symlinks_refuse() {
    // The Nix module exposes one directory symlink per target
    // (`scoot/look-targets/<name>` -> a store dir of regular files
    // `target.toml` + `template`): that shape validates and applies. Per-file
    // symlinks (what `xdg.configFile` per-file entries produce) refuse via
    // `O_NOFOLLOW`.
    let ok = fixture("targets-nix-dir");
    let store = ok._root.join("store/kitty-colors");
    std::fs::create_dir_all(&store).expect("a store dir");
    std::fs::write(
        store.join("target.toml"),
        "name = \"kitty-colors\"\noutput = \"kitty/colors.conf\"\ntemplate = \"template\"\n",
    )
    .expect("a target.toml");
    std::fs::write(store.join("template"), KITTY_TEMPLATE).expect("a template");
    assert!(
        !std::fs::symlink_metadata(store.join("target.toml"))
            .expect("a manifest meta")
            .file_type()
            .is_symlink(),
        "the store manifest is a regular file"
    );
    assert!(
        !std::fs::symlink_metadata(store.join("template"))
            .expect("a template meta")
            .file_type()
            .is_symlink(),
        "the store template is a regular file"
    );
    let root = ok.config.join("scoot/look-targets");
    std::fs::create_dir_all(&root).expect("a targets root");
    std::os::unix::fs::symlink(&store, root.join("kitty-colors")).expect("a dir link");
    let validation = validate_entry(
        &ok.catalog,
        "look-a",
        &FakeChecks::default(),
        false,
        Some(&ok.config),
    )
    .expect("validate runs");
    assert!(validation.errors.is_empty(), "{:?}", validation.errors);
    let report = offline_apply(&ok, "look-a", &options(), &ScriptedLeaves::ok());
    assert!(
        PathBuf::from(&report.rendered)
            .join("targets/kitty/colors.conf")
            .is_file(),
        "the directory-symlinked target renders"
    );

    // Per-file symlinks refuse: the manifest symlink refuses before the
    // template is even read.
    let bad = fixture("targets-nix-per-file");
    let dir = bad.config.join("scoot/look-targets/kitty-colors");
    std::fs::create_dir_all(&dir).expect("a target dir");
    let bad_store = bad._root.join("store/kitty-colors");
    std::fs::create_dir_all(&bad_store).expect("a store dir");
    std::fs::write(
        bad_store.join("target.toml"),
        "name = \"kitty-colors\"\noutput = \"kitty/colors.conf\"\ntemplate = \"template\"\n",
    )
    .expect("a target.toml");
    std::fs::write(bad_store.join("template"), KITTY_TEMPLATE).expect("a template");
    std::os::unix::fs::symlink(bad_store.join("target.toml"), dir.join("target.toml"))
        .expect("a manifest link");
    std::os::unix::fs::symlink(bad_store.join("template"), dir.join("template"))
        .expect("a template link");
    let validation = validate_entry(
        &bad.catalog,
        "look-a",
        &FakeChecks::default(),
        false,
        Some(&bad.config),
    )
    .expect("validate runs");
    assert!(
        validation.errors.iter().any(|e| e.contains("is a symlink")),
        "per-file symlinks refuse: {:?}",
        validation.errors
    );
}

/// foot's session default names the look's mono family only when the font
/// check found it, else fontconfig's `monospace`; and the whole default
/// goes through `foot --check-config`, not only the fragment.
#[test]
fn the_foot_default_names_an_installed_mono_or_monospace_and_is_checked_whole() {
    for (tag, installed) in [
        ("foot-default-mono", true),
        ("foot-default-fallback", false),
    ] {
        let fixture = terminal_fixture(tag);
        let fonts = fixture._root.join("fonts");
        std::fs::create_dir_all(&fonts).expect("a fonts dir");
        let mut checks = FakeChecks::with_fonts(&fonts);
        if !installed {
            // No fontconfig answer by name: the family is not known installed.
            checks.font_dir = None;
        }
        let mut compositor = FakeCompositor::not_running();
        apply_with_live(
            "look-t",
            &options(),
            &fixture.catalog,
            &fixture.cache,
            &fixture.state,
            Some(&fixture.config),
            &mut compositor,
            &[],
            &checks,
            &FakeDconf::absent(),
            &ScriptedLeaves::failing(),
            &[],
        )
        .expect("an offline apply succeeds");
        let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
        let default =
            std::fs::read_to_string(rendered.join(super::FOOT_DEFAULT)).expect("the foot default");
        let want = if installed {
            "\nfont=DejaVu Sans Mono:size="
        } else {
            "\nfont=monospace:size="
        };
        assert!(default.contains(want), "{tag}: {default}");
        assert!(
            checks
                .foot_seen
                .borrow()
                .iter()
                .any(|seen| seen == &default),
            "{tag}: the whole default was checked"
        );
    }
}

/// A foot that refuses the session default refuses the swap, naming it.
#[test]
fn a_refused_foot_default_refuses_the_swap() {
    let fixture = terminal_fixture("foot-default-refused");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    // The fragment passes; only a file with `pad=` (the default) refuses.
    struct PadRefuses(FakeChecks);
    impl Checks for PadRefuses {
        fn font_file(&self, family: &str) -> Result<Availability<String>, String> {
            self.0.font_file(family)
        }
        fn wallpaper(&self, path: &Path) -> Result<Availability<()>, String> {
            self.0.wallpaper(path)
        }
        fn bar_fragment(&self, path: &Path) -> Result<Availability<()>, String> {
            self.0.bar_fragment(path)
        }
        fn foot_fragment(&self, path: &Path) -> Result<Availability<()>, String> {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            if text.contains("\npad=") {
                return Err("foot --check-config: [main].pad: refused".to_owned());
            }
            self.0.foot_fragment(path)
        }
    }
    let mut compositor = FakeCompositor::not_running();
    let error = apply_with_live(
        "look-t",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &PadRefuses(checks),
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect_err("a refused default refuses");
    assert!(error.message.contains("foot's session default"), "{error}");
}

/// A mono family the look carries in `[fonts.files]` is not installed for
/// foot (it reads fontconfig by name): its session default takes
/// `monospace`.
#[test]
fn a_carried_mono_font_is_not_named_in_the_foot_default() {
    let fixture = terminal_fixture("foot-default-carried");
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    let sources = fixture._root.join("carried-looks");
    let extra = format!("{TERMINAL_EXTRA}\n[fonts.files]\nmono = \"fonts/Carried.ttf\"\n");
    let dir = write_look(&sources, "look-c", &extra);
    std::fs::create_dir_all(dir.join("fonts")).expect("a fonts dir");
    std::fs::write(dir.join("fonts/Carried.ttf"), b"font").expect("a font");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-c",
        &options(),
        &catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    let default =
        std::fs::read_to_string(rendered.join(super::FOOT_DEFAULT)).expect("the foot default");
    assert!(default.contains("\nfont=monospace:size="), "{default}");
}

#[test]
fn a_washed_out_translucent_bar_refuses_a_shipped_look_and_warns_every_other() {
    // The over-any-wallpaper pairs refuse shipped looks only: an installed,
    // declared or user look whose bar text a bright photo would wash out
    // still validates (and so applies, installs and syncs) with a warning
    // that names the opacity to raise to.
    for (origin, refuses) in [
        (Origin::Shipped, true),
        (Origin::Installed, false),
        (Origin::Declared, false),
        (Origin::User, false),
    ] {
        let scratch = scratch("glass-bar");
        let root = scratch.path();
        let sources = root.join("looks");
        write_look(&sources, "look-glass", "\n[opacity]\nbar = 0.3\n");
        let catalog = discover_ordered(&[(sources, origin)]);
        assert!(catalog.find("look-glass").is_some(), "{:?}", catalog.notes);
        let fonts = root.join("fonts");
        std::fs::create_dir_all(&fonts).expect("a fonts dir");
        let checks = FakeChecks::with_fonts(&fonts);
        let validation =
            validate_entry(&catalog, "look-glass", &checks, false, None).expect("validatable");
        let pair = "foreground/bar over any wallpaper";
        let (hit, other) = if refuses {
            (&validation.errors, &validation.warnings)
        } else {
            (&validation.warnings, &validation.errors)
        };
        let line = hit
            .iter()
            .find(|line| line.contains(pair))
            .unwrap_or_else(|| panic!("{origin:?}: {pair} missing from {hit:?}"));
        assert!(
            line.contains(": raise [opacity] bar to at least 0."),
            "{origin:?}: {line}"
        );
        assert!(
            !other.iter().any(|line| line.contains(pair)),
            "{origin:?}: {other:?}"
        );
        if !refuses {
            assert!(
                validation.errors.is_empty(),
                "{origin:?}: {:?}",
                validation.errors
            );
        }
    }
}

mod wallpaper_files_tests;
mod wallpaper_tests;

/// Applies `look-a` of a fixture whose wallpaper is `wallpaper.png` with
/// `scene` (if any) beside it, and returns the rendered `greet.toml`.
fn greet_with_scene(fixture: &Fixture, scene: Option<&str>) -> toml::Table {
    let dir = fixture._root.join("looks").join("look-a");
    let scene_path = dir.join("wallpaper.scene.json");
    match scene {
        Some(text) => std::fs::write(&scene_path, text).expect("a scene"),
        None => {
            let _ = std::fs::remove_file(&scene_path);
        }
    }
    let fonts = fixture._root.join("fonts");
    std::fs::create_dir_all(&fonts).expect("a fonts dir");
    let checks = FakeChecks::with_fonts(&fonts);
    // The font files' mtimes ride the cache key: pin them, or the rewrite
    // above would key every apply apart whatever the scene.
    for entry in std::fs::read_dir(&fonts).expect("the fonts") {
        let path = entry.expect("a font").path();
        let file = std::fs::File::options()
            .write(true)
            .open(path)
            .expect("a font file");
        file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1))
            .expect("a pinned mtime");
    }
    let mut compositor = FakeCompositor::not_running();
    apply_with_live(
        "look-a",
        &options(),
        &fixture.catalog,
        &fixture.cache,
        &fixture.state,
        Some(&fixture.config),
        &mut compositor,
        &[],
        &checks,
        &FakeDconf::absent(),
        &ScriptedLeaves::failing(),
        &[],
    )
    .expect("an offline apply succeeds");
    let rendered = PathBuf::from(&record_of(&fixture.state).rendered);
    let greet = std::fs::read_to_string(rendered.join("greet.toml")).expect("greet.toml");
    toml::from_str(&greet).expect("greet.toml parses")
}

/// A fixture whose `look-a` wears `wallpaper.png`, with `extra` appended.
fn fixture_with_image(tag: &str, extra: &str) -> Fixture {
    let scratch = scratch(tag);
    let root: PathBuf = scratch.path().to_owned();
    let sources = root.join("looks");
    let dir = sources.join("look-a");
    std::fs::create_dir_all(&dir).expect("a look dir");
    let text = look_toml("look-a").replace("color = \"#2B3648\"", "image = \"wallpaper.png\"");
    std::fs::write(dir.join("look.toml"), format!("{text}{extra}")).expect("a look.toml");
    std::fs::write(dir.join("wallpaper.png"), b"not decoded by the fake checks").expect("an image");
    let catalog = discover_ordered(&[(sources, Origin::User)]);
    assert_eq!(catalog.entries.len(), 1, "notes: {:?}", catalog.notes);
    Fixture {
        catalog,
        cache: root.join("cache"),
        state: root.join("state"),
        config: root.join("config"),
        _scratch: scratch,
        _root: root,
    }
}

fn text_side(greet: &toml::Table) -> Option<&str> {
    greet.get("text-side").and_then(toml::Value::as_str)
}

#[test]
fn the_lock_text_follows_the_scene_beside_the_worn_wallpaper() {
    let fixture = fixture_with_image("lock-scene", "");
    assert_eq!(text_side(&greet_with_scene(&fixture, None)), None);
    assert_eq!(
        text_side(&greet_with_scene(
            &fixture,
            Some(r#"{"composition":"left"}"#)
        )),
        Some("right")
    );
    // An edited scene re-renders: the composition keys the cache.
    assert_eq!(
        text_side(&greet_with_scene(
            &fixture,
            Some(r#"{"composition":"center"}"#)
        )),
        Some("center")
    );
    assert_eq!(
        text_side(&greet_with_scene(&fixture, Some(r#"{"layers":[]}"#))),
        Some("left")
    );
    // A scene that does not read names no subject.
    assert_eq!(text_side(&greet_with_scene(&fixture, Some("{"))), None);
}

#[test]
fn the_scenes_composition_keys_the_cached_render() {
    // The same look, image and files: only the scene beside the image
    // changes, so only the composition in the cache key can tell the
    // renders apart.
    let fixture = fixture_with_image("lock-scene-cache", "");
    let mut dirs = Vec::new();
    for scene in [
        None,
        Some(r#"{"composition":"left"}"#),
        Some(r#"{"composition":"center"}"#),
        Some(r#"{"composition":"right"}"#),
    ] {
        greet_with_scene(&fixture, scene);
        dirs.push(PathBuf::from(&record_of(&fixture.state).rendered));
    }
    for (i, a) in dirs.iter().enumerate() {
        for b in &dirs[i + 1..] {
            assert_ne!(a, b, "two compositions shared a cached render");
        }
    }
    // Back to the first scene: the same key, so the same directory.
    greet_with_scene(&fixture, Some(r#"{"composition":"left"}"#));
    assert_eq!(PathBuf::from(&record_of(&fixture.state).rendered), dirs[1]);
}

#[test]
fn the_looks_text_side_wins_over_its_scene() {
    let fixture = fixture_with_image(
        "lock-scene-key",
        "\n[apps.scootlock]\ntext-side = \"left\"\n",
    );
    assert_eq!(
        text_side(&greet_with_scene(
            &fixture,
            Some(r#"{"composition":"left"}"#)
        )),
        Some("left")
    );
}

#[test]
fn a_color_wallpaper_puts_no_side_in_the_render() {
    let fixture = fixture("lock-scene-color");
    let dir = fixture._root.join("looks").join("look-a");
    // A scene file with no image to paint names nothing.
    std::fs::write(
        dir.join("wallpaper.scene.json"),
        r#"{"composition":"left"}"#,
    )
    .expect("a scene");
    let greet = greet_with_scene(&fixture, Some(r#"{"composition":"left"}"#));
    assert_eq!(text_side(&greet), None);
}
