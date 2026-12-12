//! The eight shipped looks under `looks/`: each validates as a shipped look
//! and renders the first-party fragments plus the greeter's and the launcher's.
//!
//! The gate behind the theming page's "a check renders every look into
//! every target and fails on a missing role": CI runs this on every change
//! under `looks/` (the classify job's path filter). Pure crate calls only:
//! listing, validating and rendering a look is plain files plus this crate,
//! with no Nix helper involved, so this test takes no `PATH` dependency and
//! mutates none (unlike `non_nix.rs`, which scrubs `PATH` to prove the same
//! point for one synthetic look; scrubbing here too would race that test
//! under `cargo test`'s shared process).

use std::collections::BTreeMap;
use std::path::PathBuf;

use scoot_look::{
    Origin, RenderInputs, check_contrast, parse_kv_config, render_bar, render_fuzzel, render_greet,
    render_launch, render_notify, render_scoot, render_swaylock, resolve,
};

/// Every directory under `looks/` with a `look.toml`.
const SHIPPED: &[&str] = &[
    "afterglow",
    "frostline",
    "graphite",
    "hearth",
    "linen",
    "matte-ink",
    "nocturne",
    "sumi",
];

fn looks_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("looks")
}

fn read_raw(name: &str) -> (scoot_look::RawLook, Vec<u8>) {
    let path = looks_dir().join(name).join("look.toml");
    let bytes =
        std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let raw = scoot_look::parse_look_toml(&bytes).unwrap_or_else(|errors| {
        panic!(
            "{name}/look.toml refuses to parse: {}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )
    });
    (raw, bytes)
}

fn resolved(name: &str) -> scoot_look::ResolvedLook {
    let (raw, _) = read_raw(name);
    assert!(
        raw.extends.is_none(),
        "{name}: a shipped look stands alone, never extends another"
    );
    if let Some(e) = scoot_look::check_name_matches_dir(&raw, name) {
        panic!("{name}: {e}");
    }
    assert!(
        scoot_look::validate_for_origin(&raw, Origin::Shipped).is_empty(),
        "{name}: shipped origin adds errors"
    );
    assert!(
        scoot_look::validate_apps_allowlist(&raw.apps).is_empty(),
        "{name}: non-allowlisted [apps.*] key"
    );
    let map = BTreeMap::from([(name.to_string(), (raw, Origin::Shipped))]);
    resolve(&map, name).unwrap_or_else(|e| panic!("{name}: does not resolve: {e}"))
}

#[test]
fn shipped_set_is_exactly_the_eight_looks() {
    let dir = looks_dir();
    let mut found: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot list {}: {e}", dir.display()))
        .map(|entry| {
            entry
                .expect("looks/ entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| dir.join(name).join("look.toml").is_file())
        .collect();
    found.sort();
    let mut expected: Vec<String> = SHIPPED.iter().map(|s| s.to_string()).collect();
    expected.sort();
    assert_eq!(
        found, expected,
        "looks/ holds exactly the eight shipped looks"
    );
}

#[test]
fn every_shipped_look_validates_and_renders() {
    for name in SHIPPED {
        let look = resolved(name);
        // A shipped look is refused below a contrast bar: the gate proves
        // all eight clear it, with the pair and the ratio named on failure.
        let report = check_contrast(&look, Origin::Shipped);
        let refusals = report.refusals();
        assert!(
            refusals.is_empty(),
            "{name}: contrast refusals: {}",
            refusals
                .iter()
                .map(|p| format!(
                    "{} is {} (bar {})",
                    p.name,
                    scoot_look::format_ratio(p.ratio),
                    p.threshold
                ))
                .collect::<Vec<_>>()
                .join("; ")
        );
        let dir = looks_dir().join(name);
        let inputs = RenderInputs {
            wallpaper_abs: look.wallpaper.as_ref().and_then(|w| {
                w.image.as_ref().map(|_| {
                    dir.join("wallpaper.webp")
                        .to_str()
                        .expect("look path is UTF-8")
                        .to_string()
                })
            }),
            ..RenderInputs::default()
        };
        let scoot = render_scoot(&look, &inputs)
            .unwrap_or_else(|e| panic!("{name}: scoot.toml does not render: {e}"));
        let bar = render_bar(&look, &inputs)
            .unwrap_or_else(|e| panic!("{name}: bar.toml does not render: {e}"));
        let scoot: toml::Value =
            toml::from_str(&scoot).unwrap_or_else(|e| panic!("{name}: scoot.toml reparse: {e}"));
        let bar: toml::Value =
            toml::from_str(&bar).unwrap_or_else(|e| panic!("{name}: bar.toml reparse: {e}"));
        // Radius and bar opacity are locked per look. Each was accepted on a
        // pixman benchmark: the radius at ~+5-6% per frame, bar opacity within
        // +10% of opaque with no extra idle wakeups.
        let corners = match *name {
            "afterglow" => 16,
            "frostline" | "hearth" | "linen" => 14,
            "graphite" | "nocturne" => 10,
            "matte-ink" => 0,
            "sumi" => 6,
            _ => panic!("unexpected shipped look {name}"),
        };
        assert_eq!(
            scoot["appearance"]["corner_radius"].as_integer(),
            Some(corners),
            "{name}: corner_radius holds the example value"
        );
        assert_eq!(
            bar["bar"]["radius"].as_integer(),
            Some(corners.min(14)),
            "{name}: bar radius holds the example value (clamped to the bar limit)"
        );
        let opacity = match *name {
            "afterglow" => 0.8,
            "frostline" => 0.68,
            "graphite" | "hearth" | "linen" | "matte-ink" | "nocturne" | "sumi" => 1.0,
            _ => panic!("unexpected shipped look {name}"),
        };
        assert_eq!(
            bar["bar"]["opacity"].as_float(),
            Some(opacity),
            "{name}: bar opacity holds the example value"
        );
        // Without `--ui-font-file` the bar fragment carries no `font` key
        // (scootbar's is a file path, not the family name), so the bar
        // falls back to its well-known paths.
        let table = bar["bar"]
            .as_table()
            .unwrap_or_else(|| panic!("{name}: bar.toml has no [bar]"));
        assert!(
            !table.contains_key("font") && !table.contains_key("fallback-fonts"),
            "{name}: default render emits no font path"
        );
        // The daemon leaves render for every shipped look. linen's pins below
        // match the Nix content checks (`nix/tests.nix` "mako config carries the
        // overlay layer"): the eval-time values and the renderer agree.
        let leaves = scoot_look::render_leaf_files(&look)
            .unwrap_or_else(|e| panic!("{name}: leaves do not render: {e}"));
        let leaf = |file: &str| {
            leaves
                .iter()
                .find(|(path, _)| path == file)
                .unwrap_or_else(|| panic!("{name}: no {file} leaf"))
                .1
                .clone()
        };
        let mako = leaf("mako");
        for line in [
            "layer=overlay",
            "[mode=do-not-disturb]",
            "invisible=1",
            "[urgency=critical]",
        ] {
            assert!(
                mako.lines().any(|l| l == line),
                "{name}: mako leaf misses `{line}`:\n{mako}"
            );
        }
        let wob = leaf("wob.ini");
        assert!(
            wob.lines().any(|l| l == "[style.muted]"),
            "{name}: wob leaf misses the muted style:\n{wob}"
        );
        let theme = leaf("fcitx5/theme.conf");
        assert!(
            theme.contains("[InputPanel/Background]"),
            "{name}: fcitx5 leaf misses its sections:\n{theme}"
        );
        if *name == "linen" {
            for line in [
                "background-color=#f7f2ea",
                "text-color=#1d2433",
                "border-color=#2f5596",
                "progress-color=over #2f5596",
                "border-color=#c0392b",
            ] {
                assert!(
                    mako.lines().any(|l| l == line),
                    "linen: mako leaf misses `{line}`:\n{mako}"
                );
            }
        }
        // The launcher and locker leaves render too, and reparse to the
        // same pairs: the gate behind "a check renders every look into
        // every target" covers the next-launch apps as well.
        let fuzzel = render_fuzzel(&look)
            .unwrap_or_else(|e| panic!("{name}: fuzzel.ini does not render: {e}"));
        let swaylock = render_swaylock(&look)
            .unwrap_or_else(|e| panic!("{name}: swaylock does not render: {e}"));
        let fuzzel =
            parse_kv_config(&fuzzel).unwrap_or_else(|e| panic!("{name}: fuzzel.ini reparse: {e}"));
        let swaylock =
            parse_kv_config(&swaylock).unwrap_or_else(|e| panic!("{name}: swaylock reparse: {e}"));
        let colors = fuzzel
            .get("colors")
            .unwrap_or_else(|| panic!("{name}: fuzzel.ini has no [colors]"));
        assert_eq!(
            colors.len(),
            7,
            "{name}: fuzzel.ini carries the seven CLI leaves"
        );
        let global = swaylock
            .get("")
            .unwrap_or_else(|| panic!("{name}: swaylock has section-less pairs"));
        assert_eq!(
            global.len(),
            14,
            "{name}: swaylock carries the fourteen lockTheme leaves"
        );
        // The overlays keep today's borders: fuzzel's border is the
        // focused ring, the locker's ring the same. (Hex case rides
        // through from the source, as in the TOML fragments.)
        let focus = look.palette.focus.trim_start_matches('#').to_string();
        assert!(
            colors
                .get("border")
                .is_some_and(|border| border.eq_ignore_ascii_case(&format!("{focus}ff"))),
            "{name}: fuzzel border is the focus ring: {:?}",
            colors.get("border")
        );
        assert!(
            global
                .get("ring-color")
                .is_some_and(|ring| ring.eq_ignore_ascii_case(&focus)),
            "{name}: swaylock ring is the focus ring: {:?}",
            global.get("ring-color")
        );
        // The greeter fragment renders for every shipped look too: all
        // thirteen shell-app roles, the UI sans, opaque, with the look's
        // radius. scootgreet reads it at system build time, never live.
        let greet = render_greet(&look, &scoot_look::RenderInputs::default())
            .unwrap_or_else(|e| panic!("{name}: greet.toml does not render: {e}"));
        let greet: toml::Value =
            toml::from_str(&greet).unwrap_or_else(|e| panic!("{name}: greet.toml reparse: {e}"));
        let colors = greet
            .get("colors")
            .and_then(|colors| colors.as_table())
            .unwrap_or_else(|| panic!("{name}: greet.toml has no [colors]"));
        assert_eq!(
            colors.len(),
            13,
            "{name}: greet.toml carries the thirteen shell-app roles"
        );
        assert_eq!(
            greet.get("opacity").and_then(|opacity| opacity.as_float()),
            Some(1.0),
            "{name}: the login screen stays opaque"
        );
        assert_eq!(
            greet.get("font").and_then(|font| font.as_str()),
            Some(look.fonts.sans.as_str()),
            "{name}: the greeter reads the UI sans"
        );
        let launch = render_launch(&look, &RenderInputs::default())
            .unwrap_or_else(|e| panic!("{name}: launch.toml does not render: {e}"));
        let launch: toml::Value =
            toml::from_str(&launch).unwrap_or_else(|e| panic!("{name}: launch.toml reparse: {e}"));
        let colors = launch
            .get("colors")
            .and_then(|colors| colors.as_table())
            .unwrap_or_else(|| panic!("{name}: launch.toml has no [colors]"));
        assert_eq!(
            colors.len(),
            13,
            "{name}: launch.toml carries the thirteen shell-app roles"
        );
        assert_eq!(
            launch.get("font").and_then(|font| font.as_str()),
            Some(look.fonts.ui.as_str()),
            "{name}: the panel reads the UI font"
        );
        let notify = render_notify(&look, &RenderInputs::default())
            .unwrap_or_else(|e| panic!("{name}: notify.toml does not render: {e}"));
        let notify: toml::Value =
            toml::from_str(&notify).unwrap_or_else(|e| panic!("{name}: notify.toml reparse: {e}"));
        let colors = notify
            .get("colors")
            .and_then(|colors| colors.as_table())
            .unwrap_or_else(|| panic!("{name}: notify.toml has no [colors]"));
        assert_eq!(
            colors.len(),
            13,
            "{name}: notify.toml carries the thirteen shell-app roles"
        );
    }
}

#[test]
fn shipped_contrast_warnings_are_the_known_pairs() {
    // Design section 3.5: `dim`, `dim` on `surface`, `border` and `urgent`
    // report but never refuse. `border` is the card rim, lock line and
    // separator, kept deliberately quiet (1.24 to 1.41); every shipped look
    // draws its inactive window edge from `ring-edge` instead (checked by
    // `every_shipped_look_draws_a_faint_edge_on_unfocused_windows`), and matte-ink (3.72)
    // and sumi (4.40) set `dim` on `surface` below the 4.5 text bar by design.
    // Locked here so a retune shows up as a test change.
    let mut below: Vec<(String, String, String)> = Vec::new();
    for name in SHIPPED {
        let look = resolved(name);
        for pair in check_contrast(&look, Origin::Shipped).warnings() {
            below.push((
                name.to_string(),
                pair.name.to_string(),
                scoot_look::format_ratio(pair.ratio),
            ));
        }
    }
    let known = |look: &str, pair: &str, ratio: &str| {
        (look.to_string(), pair.to_string(), ratio.to_string())
    };
    assert_eq!(
        below,
        vec![
            known("afterglow", "border/background", "1.30"),
            known("frostline", "border/background", "1.41"),
            known("graphite", "border/background", "1.24"),
            known("hearth", "border/background", "1.27"),
            known("linen", "border/background", "1.25"),
            known("matte-ink", "dim/surface", "3.72"),
            known("matte-ink", "border/background", "1.30"),
            known("nocturne", "border/background", "1.31"),
            known("sumi", "dim/surface", "4.40"),
            known("sumi", "border/background", "1.24"),
        ]
    );
}

#[test]
fn shipped_border_warnings_name_the_border_color() {
    // The warning names the ring color, so pin per shipped look that the
    // pair's foreground is `border` and its background `background`.
    for name in SHIPPED {
        let look = resolved(name);
        let report = check_contrast(&look, Origin::Shipped);
        if let Some(ring) = report.pairs.iter().find(|p| p.name == "border/background") {
            assert_eq!(
                ring.foreground, look.palette.border,
                "{name}: border pair names its foreground"
            );
            assert_eq!(
                ring.background, look.palette.background,
                "{name}: border pair names its background"
            );
        }
    }
}

#[test]
fn shipped_static_leaves_read_and_shape_check() {
    // The terminal static leaves each shipped look carries: read from
    // `apps/` and shape-checked the way `apply` checks them before
    // writing them into the render. Every shipped look carries all four,
    // so a leaf removed or corrupted shows up as a test failure.
    let all: &[&str] = &[
        "apps/helix.toml",
        "apps/btop.theme",
        "apps/starship.toml",
        "apps/nvim.lua",
    ];
    let expected: Vec<(&str, &[&str])> = SHIPPED.iter().map(|name| (*name, all)).collect();
    for (name, leaves) in &expected {
        let dir = looks_dir().join(name);
        for leaf in scoot_look::STATIC_LEAVES {
            let path = dir.join(leaf.path);
            if leaves.contains(&leaf.path) {
                let bytes = std::fs::read(&path)
                    .unwrap_or_else(|e| panic!("{name}: cannot read {}: {e}", path.display()));
                scoot_look::check_static_leaf(leaf.path, &bytes).unwrap_or_else(|e| {
                    panic!("{name}: {} does not shape-check: {e}", path.display())
                });
                // A Helix theme that loads: the leaf must at least name
                // the selection (an invalid theme falls back to the
                // default with only a log line, proven live against
                // 25.07.1).
                if leaf.path == "apps/helix.toml" {
                    let text = String::from_utf8_lossy(&bytes);
                    assert!(
                        text.contains("ui.selection"),
                        "{name}: helix leaf names no ui.selection"
                    );
                }
                // A Neovim colorscheme that loads: it names the scheme
                // and carries the live-reload watcher (a file watch
                // plus the state-dir watch behind the look link, one
                // guarded set of handles).
                if leaf.path == "apps/nvim.lua" {
                    let text = String::from_utf8_lossy(&bytes);
                    assert!(
                        text.contains("colors_name"),
                        "{name}: nvim leaf never names the scheme"
                    );
                    assert!(
                        text.contains("new_fs_event"),
                        "{name}: nvim leaf carries no file watcher"
                    );
                    assert!(
                        text.contains("scoot_look_nvim_watching"),
                        "{name}: nvim leaf carries no watcher guard"
                    );
                    // The apply-flow leg: the state dir behind the look
                    // link (a repoint fires there, nowhere under the old
                    // render).
                    assert!(
                        text.contains("SCOOT_LOOK_STATE"),
                        "{name}: nvim leaf never watches the state dir"
                    );
                    // The palette is the look's own: every `#rrggbb` the
                    // colorscheme names appears in its Helix leaf (same
                    // hues, same roles — nothing invented, nothing
                    // copied from another scheme).
                    let helix_path = dir.join("apps/helix.toml");
                    let helix = std::fs::read_to_string(&helix_path)
                        .unwrap_or_else(|e| panic!("cannot read {}: {e}", helix_path.display()));
                    let helix_lower = helix.to_lowercase();
                    for (i, _) in text.match_indices('#') {
                        let rest = &text[i + 1..];
                        if rest.len() >= 6 && rest[..6].bytes().all(|b| b.is_ascii_hexdigit()) {
                            let color = rest[..6].to_lowercase();
                            assert!(
                                helix_lower.contains(&format!("#{color}")),
                                "{name}: nvim leaf names #{color}, absent from its helix leaf"
                            );
                        }
                    }
                }
            } else {
                assert!(!path.exists(), "{name}: unexpected {}", path.display());
            }
        }
    }
}

/// The Neovim colorscheme recolors a running nvim with no signal: a
/// headless server sources the shipped leaf through the real wiring (a
/// `colors/` link into the state file, selected by name), an edit behind
/// the look link re-sources it within the bound, and the guard keeps one
/// set of handles across the re-source. Skips (never fails) where `nvim`
/// is not on `PATH`; the shape checks above run everywhere.
#[test]
fn nvim_colorscheme_reloads_live() {
    if !std::process::Command::new("nvim")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
    {
        eprintln!("skipping nvim live-reload: no `nvim` on PATH");
        return;
    }
    // A short scratch prefix: the control socket must fit a Unix socket
    // path (107 bytes) under any CI TMPDIR.
    let scratch = tempfile::Builder::new()
        .prefix("snvim-")
        .tempdir()
        .expect("a scratch dir");
    let root = scratch.path();
    let render1 = root.join("r1");
    let render2 = root.join("r2");
    // Where the leaf's own state-dir watch looks: `$XDG_STATE_HOME/scoot`
    // for the `XDG_STATE_HOME` the server below inherits.
    let state = root.join("scoot");
    let rtp = root.join("rtp").join("colors");
    for dir in [&render1, &render2, &state, &rtp] {
        std::fs::create_dir_all(dir).expect("a scratch dir");
    }
    let leaf = looks_dir().join("sumi").join("apps").join("nvim.lua");
    let bytes = std::fs::read(&leaf).expect("the shipped nvim leaf");
    let text = String::from_utf8(bytes).expect("the leaf is UTF-8");
    assert!(text.contains("colors_name"), "the leaf names the scheme");
    let ink1 = text.replace("#dcd7ba", "#111111");
    let ink2 = text.replace("#dcd7ba", "#222222");
    std::fs::create_dir_all(render1.join("apps")).expect("apps dir");
    std::fs::create_dir_all(render2.join("apps")).expect("apps dir");
    std::fs::write(render1.join("apps").join("nvim.lua"), &ink1).expect("render 1");
    std::fs::write(render2.join("apps").join("nvim.lua"), &ink2).expect("render 2");
    std::os::unix::fs::symlink(&render1, state.join("look")).expect("the look link");
    std::fs::write(state.join("look.json"), "{\"name\":\"sumi\"}").expect("a record");
    std::os::unix::fs::symlink(
        state.join("look").join("apps").join("nvim.lua"),
        rtp.join("scoot-look.lua"),
    )
    .expect("the colorscheme link");
    let sock = root.join("n.sock");
    let mut server = std::process::Command::new("nvim")
        .args(["--headless", "-u", "NONE", "-i", "NONE"])
        .arg("--cmd")
        .arg(format!("set runtimepath+={}", root.join("rtp").display()))
        .args(["-c", "colorscheme scoot-look"])
        .arg("--listen")
        .arg(&sock)
        .env("XDG_STATE_HOME", root)
        .env("HOME", root)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the headless server starts");

    fn query(sock: &std::path::Path, expr: &str) -> Option<String> {
        let out = std::process::Command::new("nvim")
            .arg("--server")
            .arg(sock)
            .arg("--remote-expr")
            .arg(expr)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }
    // The server answers once `--listen` is up; the colorscheme applies
    // at startup, so the first good answer already carries its Normal.
    let fg_expr =
        "luaeval('string.format(\"%06x\", vim.api.nvim_get_hl(0, {name=\"Normal\"}).fg)')";
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while query(&sock, fg_expr).as_deref() != Some("111111") {
        if std::time::Instant::now() >= deadline {
            server.kill().ok();
            panic!("the server never showed the wired colorscheme");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let handles_expr = "luaeval('vim.tbl_count(_G.scoot_look_nvim_watching.handles)')";
    let before = query(&sock, handles_expr).expect("the watcher state reads");
    assert!(
        before.parse::<usize>().unwrap_or(0) >= 2,
        "the file and its directory stay watched: {before}"
    );
    // The apply flow: repoint the look link behind the file (never a
    // signal, never a restart). The state-dir watch fires, the scheme
    // re-sources by name, the guard keeps the handle set.
    std::fs::remove_file(state.join("look")).expect("unlink the look");
    std::os::unix::fs::symlink(&render2, state.join("look")).expect("repoint the look");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while query(&sock, fg_expr).as_deref() != Some("222222") {
        if std::time::Instant::now() >= deadline {
            server.kill().ok();
            panic!("the repoint never recolored the running nvim");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let after = query(&sock, handles_expr).expect("the watcher state reads");
    assert_eq!(
        before, after,
        "re-sourcing stacks no watchers (before {before}, after {after})"
    );
    // The watch flow: swap the slot directory itself (rename aside,
    // rename in), the way `scoot look watch` re-renders. The file and
    // directory watches orphan without firing on every platform; the
    // render-cache watch above them announces the swap.
    let ink3 = text.replace("#dcd7ba", "#333333");
    let render_new = root.join("r-new");
    std::fs::create_dir_all(render_new.join("apps")).expect("apps dir");
    std::fs::write(render_new.join("apps").join("nvim.lua"), &ink3).expect("render new");
    std::fs::rename(&render2, root.join("r-old")).expect("move the slot aside");
    std::fs::rename(&render_new, &render2).expect("move the new slot in");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while query(&sock, fg_expr).as_deref() != Some("333333") {
        if std::time::Instant::now() >= deadline {
            server.kill().ok();
            panic!("the slot swap never recolored the running nvim");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let swapped = query(&sock, handles_expr).expect("the watcher state reads");
    assert_eq!(
        before, swapped,
        "re-sourcing stacks no watchers (before {before}, after swap {swapped})"
    );
    server.kill().ok();
    server.wait().ok();
}

/// The depth and motion keys a shell-app fragment may carry.
const SHELL_EFFECT_KEYS: &[&str] = &[
    "shadow",
    "fill",
    "motion",
    "motion-duration-ms",
    "motion-bounce",
    "card",
    "title",
];

/// One look's depth and motion as its fragments render them: shadow,
/// then `(motion, duration ms, bounce)` when it moves.
type Effects = (&'static str, Option<(&'static str, i64, f64)>);

#[test]
fn each_look_renders_exactly_its_depth_and_motion() {
    // Locked per look so a retune shows up as a test change. The notifier
    // reads the look's `[effects]`, the launcher the same plus its own
    // `[apps.scootlaunch] shadow` (hearth, afterglow, frostline and
    // graphite lift the panel to `deep`). Cards slide in and fade out
    // where the look moves them; nothing else reaches `[card]` or
    // `[title]`, and the greeter's fragment carries only the curve and
    // its bounce, for the lock screen's field.
    let spring = |ms, bounce| Some(("spring", ms, bounce));
    for name in SHIPPED {
        let (notify_fx, launch_shadow, slides): (Effects, &str, bool) = match *name {
            "afterglow" => (("soft", spring(240, 0.15)), "deep", true),
            "frostline" => (("soft", spring(260, 0.2)), "deep", false),
            "graphite" => (("soft", None), "deep", false),
            "hearth" => (("soft", spring(240, 0.15)), "deep", true),
            "linen" => (("soft", spring(240, 0.15)), "soft", true),
            "matte-ink" => (("none", None), "none", false),
            "nocturne" => (("none", spring(220, 0.1)), "none", true),
            "sumi" => (("soft", None), "soft", false),
            _ => panic!("unexpected shipped look {name}"),
        };
        let look = resolved(name);
        let notify = render_notify(&look, &RenderInputs::default())
            .unwrap_or_else(|e| panic!("{name}: notify.toml: {e}"));
        let notify: toml::Table = toml::from_str(&notify).expect("notify.toml reparses");
        let launch = render_launch(&look, &RenderInputs::default())
            .unwrap_or_else(|e| panic!("{name}: launch.toml: {e}"));
        let launch: toml::Table = toml::from_str(&launch).expect("launch.toml reparses");
        let (shadow, motion) = notify_fx;
        assert_eq!(
            notify["shadow"].as_str(),
            Some(shadow),
            "{name}: notify shadow"
        );
        assert_eq!(
            launch["shadow"].as_str(),
            Some(launch_shadow),
            "{name}: launch shadow"
        );
        for table in [&notify, &launch] {
            assert!(
                !table.contains_key("fill"),
                "{name}: every look keeps a solid fill"
            );
            assert!(!table.contains_key("title"), "{name}: no title style");
            match motion {
                Some((kind, ms, bounce)) => {
                    assert_eq!(table["motion"].as_str(), Some(kind), "{name}");
                    assert_eq!(table["motion-duration-ms"].as_integer(), Some(ms), "{name}");
                    assert_eq!(table["motion-bounce"].as_float(), Some(bounce), "{name}");
                }
                None => {
                    for key in ["motion", "motion-duration-ms", "motion-bounce"] {
                        assert!(!table.contains_key(key), "{name}: `{key}` without motion");
                    }
                }
            }
        }
        assert!(
            !launch.contains_key("card"),
            "{name}: launch.toml has `card`"
        );
        if slides {
            let card = notify["card"].as_table().expect("a [card] table");
            assert_eq!(card.len(), 2, "{name}: {card:?}");
            assert_eq!(card["enter"].as_str(), Some("slide"));
            assert_eq!(card["exit"].as_str(), Some("fade"));
        } else {
            assert!(
                !notify.contains_key("card"),
                "{name}: `card` without an opt-in"
            );
        }
        // The lock reads the curve and its bounce from `greet.toml`, and
        // no other effect.
        let greet = render_greet(&look, &scoot_look::RenderInputs::default()).expect("renders");
        let table: toml::Table = toml::from_str(&greet).expect("TOML");
        for key in SHELL_EFFECT_KEYS {
            let lock_reads = matches!(*key, "motion" | "motion-bounce");
            assert!(
                lock_reads || !table.contains_key(*key),
                "{name}: greet.toml carries `{key}`"
            );
        }
        match motion {
            Some((kind, _, bounce)) => {
                assert_eq!(table["motion"].as_str(), Some(kind), "{name}");
                assert_eq!(table["motion-bounce"].as_float(), Some(bounce), "{name}");
            }
            None => {
                assert!(!table.contains_key("motion"), "{name}");
                assert!(!table.contains_key("motion-bounce"), "{name}");
            }
        }
    }
}

/// `#rrggbb` or `#rrggbbaa` as straight sRGB bytes and an alpha byte.
fn rgba_of(hex: &str) -> ([f64; 3], f64) {
    let byte = |i: usize| f64::from(u8::from_str_radix(&hex[1 + 2 * i..3 + 2 * i], 16).unwrap());
    let alpha = if hex.len() == 9 { byte(3) } else { 255.0 };
    ([byte(0), byte(1), byte(2)], alpha)
}

fn linear(c: f64) -> f64 {
    let c = c / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// OKLCH lightness and chroma of `#rrggbb` (Björn Ottosson's matrices).
fn oklch(hex: &str) -> (f64, f64) {
    let ([r, g, b], _) = rgba_of(hex);
    let (r, g, b) = (linear(r), linear(g), linear(b));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let big_l = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let bb = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    (big_l, a.hypot(bb))
}

/// `color` (`#rrggbbaa`) composited over the opaque `under`, as `#rrggbb`.
fn over(color: &str, under: &str) -> String {
    let (c, a) = rgba_of(color);
    let (u, _) = rgba_of(under);
    let k = a / 255.0;
    let mix = |i: usize| (c[i] * k + u[i] * (1.0 - k)).round() as u8;
    format!("#{:02x}{:02x}{:02x}", mix(0), mix(1), mix(2))
}

fn wcag(a: &str, b: &str) -> f64 {
    let lum = |hex: &str| {
        let ([r, g, b], _) = rgba_of(hex);
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn rendered_appearance(name: &str) -> toml::Table {
    let look = resolved(name);
    let inputs = RenderInputs {
        wallpaper_abs: Some("/cache/wallpaper.webp".to_string()),
        ..RenderInputs::default()
    };
    let scoot = render_scoot(&look, &inputs).expect("scoot.toml renders");
    let mut parsed: toml::Table = toml::from_str(&scoot).expect("scoot.toml reparses");
    let appearance = match parsed.remove("appearance") {
        Some(toml::Value::Table(t)) => t,
        _ => panic!("{name}: no [appearance]"),
    };
    // The compositor checks its look layer key by key through this same
    // allowlist and refuses the whole layer on one bad value, so every
    // rendered key must pass it (a translucent edge included).
    for (key, value) in &appearance {
        if let Some(e) = scoot_look::check_app_value("scoot", &format!("appearance.{key}"), value) {
            panic!("{name}: the compositor would refuse the look layer: {e}");
        }
    }
    appearance
}

#[test]
fn every_shipped_look_draws_a_faint_edge_on_unfocused_windows() {
    // Every look outlines an unfocused window with a 1 px edge of its
    // foreground at a low alpha: faint (about 1.4 to 1.6:1 over the look's
    // own background, quieter than any text), but there, so a window
    // never dissolves into a wallpaper of its own tone. The edge is
    // translucent, so over a busy picture it takes the picture's tone.
    for name in SHIPPED {
        let look = resolved(name);
        let a = rendered_appearance(name);
        assert_eq!(
            a["focus_ring_inactive_width"].as_integer(),
            Some(1),
            "{name}: a 1 px edge"
        );
        let edge = a["focus_ring_inactive_color"].as_str().expect("a color");
        assert_eq!(edge.len(), 9, "{name}: the edge carries an alpha: {edge}");
        assert_eq!(
            &edge[..7],
            look.palette.foreground,
            "{name}: the edge is the foreground"
        );
        let shown = wcag(
            &over(edge, &look.palette.background),
            &look.palette.background,
        );
        assert!(
            (1.4..=1.6).contains(&shown),
            "{name}: the edge reads {shown:.2}:1 on the background, outside 1.4 to 1.6"
        );
    }
}

#[test]
fn every_shipped_focused_ring_holds_three_to_one_and_the_hue_rings_are_calmer() {
    // The focused ring stays obvious: 2 px against the 1 px edge, and at
    // least 3:1 on the background (refused below it, `ring/background`).
    // Looks whose ring is a hue draw it at lower chroma than the accent
    // (`ring-chroma`), at the accent's lightness, its glow carrying focus;
    // matte-ink keeps its one amber and sumi's paper ring has no hue to
    // calm.
    const FULL_CHROMA: &[&str] = &["matte-ink", "sumi"];
    for name in SHIPPED {
        let look = resolved(name);
        let a = rendered_appearance(name);
        assert_eq!(
            a["focus_ring_width"].as_integer(),
            Some(2),
            "{name}: 2 px focus"
        );
        let ring = a["focus_ring_active_color"].as_str().expect("a color");
        let ratio = wcag(ring, &look.palette.background);
        assert!(ratio >= 3.0, "{name}: the focused ring is {ratio:.2}:1");
        let report = check_contrast(&look, Origin::Shipped);
        let (focus_l, focus_c) = oklch(&look.palette.focus);
        let (ring_l, ring_c) = oklch(ring);
        if FULL_CHROMA.contains(name) {
            assert_eq!(ring, look.palette.focus, "{name}: the ring is focus itself");
            assert!(report.pairs.iter().all(|p| p.name != "ring/background"));
        } else {
            assert!(
                ring_c <= focus_c * 0.75,
                "{name}: ring chroma {ring_c:.3} against focus {focus_c:.3}"
            );
            assert!(
                (ring_l - focus_l).abs() < 0.01,
                "{name}: ring lightness {ring_l:.3} against focus {focus_l:.3}"
            );
            let pair = report
                .pairs
                .iter()
                .find(|p| p.name == "ring/background")
                .unwrap_or_else(|| panic!("{name}: the calmed ring is measured"));
            assert_eq!(pair.foreground, ring);
            assert!(pair.refuses, "{name}: a shipped ring below 3:1 refuses");
        }
    }
}
