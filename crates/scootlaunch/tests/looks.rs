//! The look picker against a live headless scoot: it opens on the
//! recorded look and wallpaper, previews a settled focus through `scoot
//! look apply` (a stub here, recording its arguments), keeps with the full
//! apply, puts back exactly what it opened on (after a preview still
//! running at Escape has ended), answers its socket, stays
//! quiet at idle, and toggles closed on a second `--looks`.

#[path = "harness.rs"]
mod harness;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use harness::{Panel, launch_bin, session_with_apps, wait_for};

fn look_toml(name: &str, color: &str, image: Option<&str>) -> String {
    let wallpaper = match image {
        Some(image) => format!("image = \"{image}\"\nmode = \"fill\"\nfill = \"{color}\"\n"),
        None => format!("color = \"{color}\"\n"),
    };
    format!(
        "schema = 1\nname = \"{name}\"\ntitle = \"Look {name}\"\ndescription = \"The {name} test look.\"\npolarity = \"dark\"\nlicense = \"MIT\"\n\n[palette]\nbackground = \"#2B3648\"\nforeground = \"#F6EEDC\"\ndim = \"#9C8B95\"\naccent = \"#FFA45C\"\nurgent = \"#E87F6A\"\n\n[fonts]\nui = \"DejaVu Sans\"\nsans = \"DejaVu Sans\"\nmono = \"DejaVu Sans Mono\"\nsize = 10\n\n[shape]\nradius = 14\nring-width = 2\n\n[cursor]\ntheme = \"Mocu\"\nsize = 24\n\n[wallpaper]\n{wallpaper}"
    )
}

/// The fixture: three looks (one naming a wallpaper file that is not
/// there), a recorded choice, and a stub `scoot` on PATH that logs each
/// apply's arguments and fails any apply of a look named in `fail`.
struct Fixture {
    looks: PathBuf,
    state: PathBuf,
    bin: PathBuf,
    log: PathBuf,
}

fn fixture(root: &Path, record: Option<(&str, Option<&str>)>, fail: &str) -> Fixture {
    let looks = root.join("looks");
    for (name, color, image) in [
        ("look-a", "#112233", None),
        ("look-b", "#445566", None),
        ("look-c", "#778899", Some("gone.webp")),
    ] {
        let dir = looks.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("look.toml"), look_toml(name, color, image)).unwrap();
    }
    let state = root.join("look-state");
    fs::create_dir_all(&state).unwrap();
    if let Some((name, wallpaper)) = record {
        let wallpaper = wallpaper.map_or(String::new(), |w| format!(",\"wallpaper\":\"{w}\""));
        fs::write(
            state.join("look.json"),
            format!("{{\"name\":\"{name}\",\"rendered\":\"/nonexistent/render\",\"generation\":1{wallpaper}}}"),
        )
        .unwrap();
    }
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = root.join("applies.log");
    scoot_rt::test_support::write_executable(
        bin.join("scoot"),
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\ncase \" $* \" in *\" {fail} \"*) echo \"error: cannot apply \\`$3\\`: refused\" >&2; exit 1 ;; esac\nexit 0\n",
            log.display()
        ),
    )
    .unwrap();
    Fixture {
        looks,
        state,
        bin,
        log,
    }
}

/// The `sleep` the holding stubs wait with, by full path. The fixture's
/// PATH is the stub directory and the FHS ones, and NixOS has no `sleep`
/// in either: a bare `sleep` there fails at once and the stub's wait loop
/// runs out in milliseconds instead of holding. Taken from this test's own
/// PATH; finding none is a failure, never a stub that stops waiting.
fn sleep_bin() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join("sleep"))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| {
            panic!("no `sleep` on the test's PATH ({path:?}): the holding stubs cannot wait")
        })
}

/// One step of a holding stub's wait: a tenth of a second, through
/// [`sleep_bin`]. A `sleep` that fails ends the stub with status 97 and
/// says so on stderr, rather than letting the loop spin through its cap.
fn nap() -> String {
    let sleep = sleep_bin();
    format!(
        "'{0}' 0.1 || {{ echo \"stub: '{0}' failed\" >&2; exit 97; }}",
        sleep.display()
    )
}

fn env(f: &Fixture) -> Vec<(String, String)> {
    vec![
        ("SCOOT_LOOKS_DIR".into(), f.looks.display().to_string()),
        ("SCOOT_LOOK_STATE".into(), f.state.display().to_string()),
        ("PATH".into(), format!("{}:/usr/bin:/bin", f.bin.display())),
    ]
}

fn open(
    session: scootui::test_support::Session,
    data_home: PathBuf,
    f: &Fixture,
    extra: &[(&str, &str)],
) -> Option<Panel> {
    let owned = env(f);
    let mut pairs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    pairs.extend_from_slice(extra);
    Panel::start_on(session, data_home, &["--looks"], &pairs)
}

/// `scootlaunch --looks-msg REQUEST` against the panel's session.
fn msg(panel: &Panel, request: &str) -> serde_json::Value {
    let out = Command::new(launch_bin())
        .env("XDG_RUNTIME_DIR", &panel.session.scratch.0)
        .env("WAYLAND_DISPLAY", &panel.session.wayland_display)
        .args(["--looks-msg", request])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(text.lines().next().unwrap_or("null")).unwrap_or(serde_json::Value::Null)
}

fn wait_shown(panel: &Panel) -> serde_json::Value {
    let mut state = serde_json::Value::Null;
    wait_for("the picker shown", Duration::from_secs(15), || {
        state = msg(panel, "state");
        state["shown"] == true
    });
    state
}

fn applies(f: &Fixture) -> Vec<String> {
    fs::read_to_string(&f.log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn it_previews_the_settled_focus_and_escape_puts_back_exactly_what_it_opened_on() {
    let Some((session, data_home)) = session_with_apps("looks-cancel", &[]) else {
        return;
    };
    let f = fixture(
        &session.scratch.0.clone(),
        Some(("look-b", Some("look-a"))),
        "never",
    );
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    let state = wait_shown(&panel);
    assert_eq!(state["focus"]["look"], "look-b", "{state}");
    assert_eq!(state["focus"]["wallpaper"], "look-a");
    assert_eq!(state["original"]["look"], "look-b");
    assert_eq!(state["live"], true);
    assert_eq!(state["looks"].as_array().map(Vec::len), Some(3));
    assert_eq!(state["wallpapers"][0]["from"], "look-b");
    assert_eq!(state["wallpapers"][0]["own"], true);
    assert!(state["looks"][1]["rect"][2].as_i64() > Some(0));
    // A focus that moves twice inside the settle window previews once.
    msg(&panel, "move right");
    msg(&panel, "move down");
    wait_for("the preview", Duration::from_secs(10), || {
        !applies(&f).is_empty()
    });
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(
        applies(&f),
        [
            "look apply look-c --wallpaper look-a --no-toolkit --no-helix --no-btop --no-leaves --only-if-generation 1"
        ]
    );
    msg(&panel, "cancel");
    let status = panel.wait_exit();
    assert_eq!(status.code(), Some(1));
    assert_eq!(panel.stdout().trim(), r#"{"cancelled":true}"#);
    assert_eq!(
        applies(&f).last().map(String::as_str),
        Some(
            "look apply look-b --wallpaper look-a --no-toolkit --no-helix --no-btop --no-leaves --only-if-generation 1"
        )
    );
    panel.clean();
}

#[test]
fn enter_keeps_the_focus_with_the_full_apply() {
    let Some((session, data_home)) = session_with_apps("looks-keep", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    wait_shown(&panel);
    let reply = msg(&panel, "focus look-b");
    assert_eq!(reply["focus"]["look"], "look-b");
    let reply = msg(&panel, "wallpaper look-c");
    assert_eq!(reply["focus"]["wallpaper"], "look-c");
    let refused = msg(&panel, "wallpaper nobody");
    assert_eq!(refused["ok"], false);
    panel.key("Return");
    assert_eq!(panel.wait_exit().code(), Some(0));
    let out: serde_json::Value = serde_json::from_str(panel.stdout().trim()).unwrap();
    assert_eq!(out["kept"]["look"], "look-b");
    assert_eq!(out["kept"]["wallpaper"], "look-c");
    assert_eq!(
        applies(&f).last().map(String::as_str),
        Some("look apply look-b --wallpaper look-c")
    );
}

/// Past the preview's settle time (150 ms), with room for a loaded box.
const SETTLED: Duration = Duration::from_millis(400);

#[test]
fn typing_filters_and_escape_clears_before_it_cancels() {
    let Some((session, data_home)) = session_with_apps("looks-filter", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    wait_shown(&panel);
    panel.type_text("zz");
    wait_for("the filter", Duration::from_secs(5), || {
        msg(&panel, "state")["query"] == "zz"
    });
    let state = msg(&panel, "state");
    assert_eq!(state["looks"].as_array().map(Vec::len), Some(0));
    assert!(state["focus"].is_null());
    assert_eq!(msg(&panel, "keep")["ok"], false, "nothing to keep");
    panel.key("Escape");
    wait_for("the filter cleared", Duration::from_secs(5), || {
        msg(&panel, "state")["query"] == ""
    });
    let state = msg(&panel, "state");
    assert_eq!(
        state["open"], true,
        "the first Escape only cleared: {state}"
    );
    // The cleared filter lands on look-a, the look the desktop shows: once
    // that focus has settled, nothing was applied.
    assert_eq!(state["focus"]["look"], "look-a", "{state}");
    std::thread::sleep(SETTLED);
    assert!(applies(&f).is_empty(), "{:?}", applies(&f));
    // A filtered focus on another look is previewed once it settles. Wait
    // for that preview before Escape: racing it against the settle time is
    // what made this test flaky.
    panel.type_text("c");
    wait_for("one match", Duration::from_secs(5), || {
        msg(&panel, "state")["looks"].as_array().map(Vec::len) == Some(1)
    });
    wait_for("the look-c preview", Duration::from_secs(10), || {
        !applies(&f).is_empty()
    });
    panel.key("Escape");
    wait_for("the filter cleared", Duration::from_secs(5), || {
        msg(&panel, "state")["query"] == ""
    });
    panel.key("Escape");
    assert_eq!(panel.wait_exit().code(), Some(1));
    // Cancel puts back exactly what the picker opened on, once.
    assert_eq!(
        applies(&f),
        [
            "look apply look-c --wallpaper own --no-toolkit --no-helix --no-btop --no-leaves --only-if-generation 1",
            "look apply look-a --wallpaper own --no-toolkit --no-helix --no-btop --no-leaves --only-if-generation 1",
        ]
    );
}

#[test]
fn a_failed_preview_stays_open_and_says_why() {
    let Some((session, data_home)) = session_with_apps("looks-fail", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "look-b");
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    wait_shown(&panel);
    msg(&panel, "focus look-b");
    let mut state = serde_json::Value::Null;
    wait_for("the refusal", Duration::from_secs(10), || {
        state = msg(&panel, "state");
        !state["error"].is_null()
    });
    assert!(
        state["error"].as_str().unwrap_or("").contains("refused"),
        "{state}"
    );
    assert_eq!(
        state["applied"]["look"], "look-a",
        "the desktop stayed on look-a"
    );
    assert_eq!(state["open"], true);
    msg(&panel, "cancel");
    assert_eq!(panel.wait_exit().code(), Some(1));
    // Nothing moved, so nothing is put back.
    assert_eq!(applies(&f).len(), 1, "{:?}", applies(&f));
}

#[test]
fn with_no_look_recorded_nothing_previews_and_enter_applies() {
    let Some((session, data_home)) = session_with_apps("looks-fresh", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), None, "never");
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    let state = wait_shown(&panel);
    assert_eq!(state["live"], false);
    assert!(state["original"]["look"].is_null());
    msg(&panel, "move right");
    std::thread::sleep(Duration::from_millis(600));
    assert!(applies(&f).is_empty(), "no preview without a recorded look");
    msg(&panel, "keep");
    assert_eq!(panel.wait_exit().code(), Some(0));
    assert_eq!(applies(&f), ["look apply look-b --wallpaper own"]);
}

#[test]
fn a_second_open_closes_the_first() {
    let Some((session, data_home)) = session_with_apps("looks-toggle", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    wait_shown(&panel);
    let second = Command::new(launch_bin())
        .env("XDG_RUNTIME_DIR", &panel.session.scratch.0)
        .env("WAYLAND_DISPLAY", &panel.session.wayland_display)
        .arg("--looks")
        .output()
        .unwrap();
    assert!(second.status.success(), "the toggle exits 0");
    assert_eq!(
        String::from_utf8_lossy(&second.stdout).trim(),
        r#"{"toggled":true}"#,
        "the toggle says it toggled, so `scoot look pick` reports no failure"
    );
    assert_eq!(panel.wait_exit().code(), Some(1), "the first one cancelled");
    assert!(msg(&panel, "state").is_null(), "the socket is gone");
}

#[test]
fn an_open_picker_at_rest_commits_nothing_and_barely_wakes() {
    let Some((session, data_home)) = session_with_apps("looks-idle", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let Some(mut panel) = open(session, data_home, &f, &[("WAYLAND_DEBUG", "1")]) else {
        return;
    };
    wait_shown(&panel);
    let commits = |panel: &Panel| {
        panel
            .stderr()
            .lines()
            .filter(|l| l.contains("-> wl_surface@") && l.contains(".commit("))
            .count()
    };
    std::thread::sleep(Duration::from_millis(1500));
    let pid = panel.child.id();
    let (c0, w0) = (commits(&panel), scootui::test_support::wakeups(pid));
    std::thread::sleep(Duration::from_secs(3));
    let (c1, w1) = (commits(&panel), scootui::test_support::wakeups(pid));
    eprintln!("idle 3 s: {} commits, {} wakeups", c1 - c0, w1 - w0);
    assert_eq!(c1, c0, "commits at rest");
    assert!(w1 - w0 <= 2, "wakeups at rest: {}", w1 - w0);
    // A key is one frame, then quiet again.
    msg(&panel, "move right");
    std::thread::sleep(Duration::from_secs(2));
    let c2 = commits(&panel);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(commits(&panel), c2, "quiet again after a move");
    assert!(c2 - c1 <= 3, "a move is a frame or two: {}", c2 - c1);
    msg(&panel, "cancel");
    panel.wait_exit();
}

#[test]
fn it_opens_on_the_output_the_user_is_on() {
    let Some(session) = scootui::test_support::Session::scoot_requiring(
        &launch_bin(),
        "looks-two",
        2,
        "",
        harness::REQUIRE,
    ) else {
        return;
    };
    let data_home = session.scratch.0.join("data-home");
    fs::create_dir_all(data_home.join("applications")).unwrap();
    fs::create_dir_all(session.scratch.0.join("empty-dirs")).unwrap();
    // The user is on the second output: focus and pointer there, as after
    // working in a window on it. A surface with no output asked for opens
    // where the pointer is (scoot's rule for the launcher too).
    let outputs = session.scoot_outputs();
    assert_eq!(outputs.len(), 2);
    let second = outputs[1]["name"].as_str().unwrap().to_owned();
    let rect = &outputs[1]["rect"];
    let (x, y) = (
        rect["x"].as_i64().unwrap() + 100,
        rect["y"].as_i64().unwrap() + 100,
    );
    let reply = session.scoot_ipc(r#"{"type":"action","action":"focus_output_index","index":1}"#);
    assert_eq!(reply["type"], "ok", "{reply}");
    let reply = session.scoot_ipc(&format!(r#"{{"type":"pointer_move","x":{x},"y":{y}}}"#));
    assert_eq!(reply["type"], "ok", "{reply}");
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    let state = wait_shown(&panel);
    assert_eq!(state["output"].as_str(), Some(second.as_str()), "{state}");
    msg(&panel, "cancel");
    panel.wait_exit();
}

/// Gives `look-a` a wallpaper file and puts a stub `scootbg` on the
/// fixture's PATH whose `sample-image` waits for `release` to exist (at
/// most 20 s), then writes a 2×2 pixel map, or fails when `refuse` is set.
fn slow_sampler(f: &Fixture, refuse: bool) -> PathBuf {
    let dir = f.looks.join("look-a");
    fs::write(dir.join("wall.png"), b"not decoded by the stub").unwrap();
    fs::write(
        dir.join("look.toml"),
        look_toml("look-a", "#112233", Some("wall.png")),
    )
    .unwrap();
    let release = f.bin.join("release");
    let tail = if refuse {
        "exit 1".to_owned()
    } else {
        "printf 'P6\\n2 2\\n255\\n'; printf '\\001\\002\\003\\001\\002\\003\\001\\002\\003\\001\\002\\003'".to_owned()
    };
    scoot_rt::test_support::write_executable(
        f.bin.join("scootbg"),
        format!(
            "#!/bin/sh\ni=0\nwhile [ ! -e '{}' ] && [ $i -lt 200 ]; do i=$((i + 1)); {nap}; done\n{tail}\n",
            release.display(),
            nap = nap(),
        ),
    )
    .unwrap();
    release
}

fn wait_thumbs_drawn(panel: &Panel) -> serde_json::Value {
    let mut state = serde_json::Value::Null;
    wait_for("the thumbnails drawn", Duration::from_secs(15), || {
        state = msg(panel, "state");
        state["thumbs_drawn"] == true
    });
    state
}

#[test]
fn shown_is_not_thumbnails_drawn_until_a_slow_decode_lands() {
    let Some((session, data_home)) = session_with_apps("looks-thumbs-slow", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let release = slow_sampler(&f, false);
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    let state = wait_shown(&panel);
    assert_eq!(state["thumbs_drawn"], false, "{state}");
    assert_eq!(state["thumbs_pending"], 1, "{state}");
    fs::write(&release, b"").unwrap();
    let state = wait_thumbs_drawn(&panel);
    assert_eq!(state["thumbs_pending"], 0, "{state}");
    msg(&panel, "cancel");
    panel.wait_exit();
}

#[test]
fn a_focus_move_is_not_thumbnails_drawn_until_its_frame_is_committed() {
    let Some((session, data_home)) = session_with_apps("looks-thumbs-move", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    wait_shown(&panel);
    wait_thumbs_drawn(&panel);
    // The reply to a move is built before the frame showing it is drawn.
    let moved = msg(&panel, "move right");
    assert_eq!(moved["thumbs_drawn"], false, "{moved}");
    assert_eq!(moved["thumbs_pending"], 0, "{moved}");
    let state = wait_thumbs_drawn(&panel);
    assert_eq!(state["focus"]["look"], "look-b", "{state}");
    msg(&panel, "cancel");
    panel.wait_exit();
}

#[test]
fn a_refused_wallpaper_still_counts_as_drawn() {
    let Some((session, data_home)) = session_with_apps("looks-thumbs-refused", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let release = slow_sampler(&f, true);
    fs::write(&release, b"").unwrap();
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    wait_shown(&panel);
    let state = wait_thumbs_drawn(&panel);
    assert_eq!(state["thumbs_pending"], 0, "{state}");
    msg(&panel, "cancel");
    panel.wait_exit();
}

#[test]
fn with_no_sampler_or_no_image_the_thumbnails_are_drawn_at_once() {
    let Some((session, data_home)) = session_with_apps("looks-thumbs-none", &[]) else {
        return;
    };
    // The plain fixture: no `scootbg` on PATH, and look-c's image is missing.
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let Some(mut panel) = open(session, data_home, &f, &[]) else {
        return;
    };
    wait_shown(&panel);
    let state = wait_thumbs_drawn(&panel);
    assert_eq!(state["thumbs_pending"], 0, "{state}");
    msg(&panel, "cancel");
    panel.wait_exit();
}

/// Replaces the fixture's stub `scoot` with one that holds any apply of
/// `look`: it logs the apply, creates `held`, waits for `release` to
/// exist (at most 20 s), then logs `done LOOK`. Other applies log and
/// return at once. Answers `(held, release)`.
fn holding_apply(f: &Fixture, look: &str) -> (PathBuf, PathBuf) {
    let held = f.bin.join("held");
    let release = f.bin.join("release");
    scoot_rt::test_support::write_executable(
        f.bin.join("scoot"),
        format!(
            "#!/bin/sh\necho \"$*\" >> '{log}'\ncase \" $* \" in *\" {look} \"*)\n: > '{held}'\ni=0\nwhile [ ! -e '{release}' ] && [ $i -lt 200 ]; do i=$((i + 1)); {nap}; done\necho \"done $3\" >> '{log}' ;;\nesac\nexit 0\n",
            log = f.log.display(),
            held = held.display(),
            release = release.display(),
            nap = nap(),
        ),
    )
    .unwrap();
    (held, release)
}

/// The picker's own layer surface destroys in its wire log: `finish`
/// sends one as it closes, before it waits on a running preview.
fn layer_destroys(panel: &Panel) -> usize {
    panel
        .stderr()
        .lines()
        .filter(|l| l.contains("-> zwlr_layer_surface_v1@") && l.contains(".destroy("))
        .count()
}

#[test]
fn escape_during_a_running_preview_waits_for_it_then_puts_back_the_original_once() {
    let Some((session, data_home)) = session_with_apps("looks-escape-mid", &[]) else {
        return;
    };
    let f = fixture(&session.scratch.0.clone(), Some(("look-a", None)), "never");
    let (held, release) = holding_apply(&f, "look-c");
    let Some(mut panel) = open(session, data_home, &f, &[("WAYLAND_DEBUG", "1")]) else {
        return;
    };
    wait_shown(&panel);
    msg(&panel, "focus look-c");
    // The look-c preview has started and is blocked in the stub.
    wait_for("the look-c preview held", Duration::from_secs(10), || {
        held.exists()
    });
    let preview = "look apply look-c --wallpaper own --no-toolkit --no-helix --no-btop --no-leaves --only-if-generation 1";
    assert_eq!(applies(&f), [preview]);
    let before = layer_destroys(&panel);
    panel.key("Escape");
    // Escape landed: the picker closed its surface while the preview
    // still runs.
    wait_for("the picker surface closed", Duration::from_secs(10), || {
        layer_destroys(&panel) > before
    });
    assert!(!release.exists());
    assert!(
        panel.child.try_wait().unwrap().is_none(),
        "the picker waits for the running preview instead of exiting"
    );
    assert_eq!(
        applies(&f),
        [preview],
        "nothing is put back while the preview still runs"
    );
    fs::write(&release, b"").unwrap();
    assert_eq!(panel.wait_exit().code(), Some(1));
    assert_eq!(panel.stdout().trim(), r#"{"cancelled":true}"#);
    // The restore ran after the preview ended, exactly once.
    assert_eq!(
        applies(&f),
        [
            preview,
            "done look-c",
            "look apply look-a --wallpaper own --no-toolkit --no-helix --no-btop --no-leaves --only-if-generation 1",
        ]
    );
}
