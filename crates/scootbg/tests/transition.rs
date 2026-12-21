//! Transitions end to end: `set --transition` against a real
//! `scoot --headless`, checked by the reply (which waits for the last
//! frame), by `query` (which reports the running kind mid-flight) and by
//! real pixels (scoot's own screenshot mid-transition and at the end).
//!
//! Nothing here waits a fixed time for a moving picture. A test that must
//! see the middle of a transition runs one far longer than a screenshot
//! takes ([`MID_FLIGHT_MS`]), shoots until a shot shows the middle, and
//! fails once the transition is over without one ([`wait_mid_flight`]).
//! It then replaces the transition instead of sitting it out: completion
//! has its own tests, with short durations, which wait for the reply.

mod common;

use std::process::Child;
use std::time::{Duration, Instant};

use common::{PATIENCE, Session, rgb, wait_exit};
use serde_json::{Value, json};

const RED: &str = "#c03020";
const BLUE: &str = "#101014";
const GREEN: &str = "#1e5c2e";

/// How long a transition whose middle is looked at runs. A screenshot of a
/// debug scoot takes a second or more, several on a busy machine, so the
/// middle must last for many of them.
const MID_FLIGHT_MS: &str = "30000";

/// Every output listed and configured.
fn configured(session: &Session, count: usize) -> Vec<Value> {
    session.query_until("all configured", |o| {
        o.len() == count
            && o.iter()
                .all(|o| o["surface"]["state"] == "configured" && o["surface"]["size"].is_object())
    })
}

/// `scootbg ARGS`, asserting it succeeds silently.
fn ok(session: &Session, args: &[&str]) {
    let out = session.run(args);
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty(), "{args:?} printed {:?}", out.stdout);
}

/// What each output shows and runs, by name, from `query`.
fn shows(session: &Session) -> Vec<(String, Value, Value)> {
    session.query()["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["name"].as_str().unwrap().to_owned(),
                o["shows"].clone(),
                o["transition"].clone(),
            )
        })
        .collect()
}

fn color(hex: &str) -> Value {
    json!({ "color": hex })
}

/// scoot's outputs as `(id, name)`, for screenshots.
fn scoot_ids(session: &Session) -> Vec<(u64, String)> {
    let reply = session.scoot_ipc(r#"{"type":"outputs"}"#);
    reply["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["id"].as_u64().unwrap(),
                o["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// Shoots scoot output `id` until `mixed` holds, and returns that shot: it
/// shows the transition part-way. Fails as soon as the transition is over
/// and no shot has shown that, however long the shots took.
fn wait_mid_flight(
    session: &Session,
    id: u64,
    what: &str,
    mixed: impl Fn(&common::Shot) -> bool,
) -> common::Shot {
    // Only for a transition that never ends.
    let hang = Duration::from_millis(MID_FLIGHT_MS.parse().unwrap()) + PATIENCE;
    let deadline = Instant::now() + hang;
    loop {
        // Asked before the shot: one taken after the end shows the end.
        let running = shows(session).iter().any(|(_, _, t)| !t.is_null());
        let shot = session.scoot_screenshot(id);
        if mixed(&shot) {
            return shot;
        }
        assert!(
            running,
            "{what}: over, and no shot showed its middle; samples {:?}",
            shot.samples()
        );
        assert!(
            Instant::now() < deadline,
            "{what}: never over, and never mixed; samples {:?}",
            shot.samples()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Replaces the transition `changing` waits for with an instant `set` of
/// `hex`: both are answered, and `hex` is what every output shows, by
/// `query` and on screen.
fn cut_short(session: &Session, changing: &mut Child, hex: &str) {
    ok(session, &["set", hex]);
    assert!(changing.wait().unwrap().success());
    for (name, shown, transition) in shows(session) {
        assert_eq!(shown, color(hex), "{name}");
        assert_eq!(transition, Value::Null, "{name}");
    }
    on_screen(session, hex, "cut short");
}

/// Every output's pixels are `hex` and nothing else: no frame of a
/// transition is left on screen. Asked after a reply, which comes once
/// the commit is with the compositor, so the shot shows it.
fn on_screen(session: &Session, hex: &str, what: &str) {
    for (id, name) in scoot_ids(session) {
        let shot = session.scoot_screenshot(id);
        assert_eq!(
            shot.colors(),
            vec![rgb(hex)],
            "{what}: {name} shows {:?}",
            shot.samples()
        );
    }
}

fn stop(session: &Session, daemon: &mut Child) {
    assert!(session.run(&["kill"]).status.success());
    assert!(wait_exit(daemon).success());
}

/// A transition completes: the reply waits for the last frame, and
/// afterwards the output shows the target with nothing running.
#[test]
fn a_fade_between_colors_completes() {
    let Some(session) = Session::start("trans-fade") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    ok(
        &session,
        &["set", BLUE, "--transition", "fade", "--duration-ms", "300"],
    );
    for (name, shown, transition) in shows(&session) {
        assert_eq!(shown, color(BLUE), "{name}");
        assert_eq!(transition, Value::Null, "{name}");
    }
    stop(&session, &mut daemon);
}

/// Every kind lands on its target, and `none` lands at once.
#[test]
fn each_kind_lands_on_its_target() {
    for (kind, extra) in [
        ("none", &[][..]),
        ("fade", &[]),
        ("wipe", &["--angle", "90"][..]),
        ("grow", &["--position", "0,0"][..]),
    ] {
        let Some(session) = Session::start(&format!("trans-{kind}")) else {
            return;
        };
        let mut daemon = session.daemon();
        configured(&session, 2);
        ok(&session, &["set", RED]);
        let mut args = vec!["set", BLUE, "--transition", kind, "--duration-ms", "300"];
        args.extend(extra);
        ok(&session, &args);
        for (name, shown, transition) in shows(&session) {
            assert_eq!(shown, color(BLUE), "{kind} on {name}");
            assert_eq!(transition, Value::Null, "{kind} on {name}");
        }
        let name = &shows(&session)[0].0;
        let mut args = vec!["set", GREEN, "--output", name, "--transition", kind];
        args.extend(extra);
        ok(&session, &args);
        stop(&session, &mut daemon);
    }
}

/// The field kinds land on their target too, with their parameters, from
/// a color and into an image, and a hard wipe and a feathered, glowing
/// grow.
#[test]
fn the_field_kinds_land_on_their_target() {
    let image = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/quadrants.jpg");
    for (kind, extra) in [
        ("bloom", &[][..]),
        ("bloom", &["--position", "0.2,0.8", "--glow", "#fd8c60"][..]),
        ("curtain", &[][..]),
        ("curtain", &["--angle", "270"][..]),
        ("dawn", &[][..]),
        ("dusk", &["--glow", "#7da6ff"][..]),
        ("wipe", &["--feather", "0"][..]),
        ("grow", &["--feather", "40", "--glow", "#ffffff"][..]),
    ] {
        let Some(session) = Session::start(&format!("trans-field-{kind}")) else {
            return;
        };
        let mut daemon = session.daemon();
        configured(&session, 2);
        ok(&session, &["set", RED]);
        let mut args = vec!["set", BLUE, "--transition", kind, "--duration-ms", "300"];
        args.extend(extra);
        ok(&session, &args);
        for (name, shown, transition) in shows(&session) {
            assert_eq!(shown, color(BLUE), "{kind} {extra:?} on {name}");
            assert_eq!(transition, Value::Null, "{kind} {extra:?} on {name}");
        }
        // Into an image, whose light the field reads.
        let mut args = vec!["set", image, "--transition", kind, "--duration-ms", "300"];
        args.extend(extra);
        ok(&session, &args);
        session.query_until("an image", |o| {
            o.iter()
                .all(|o| o["shows"]["image"].is_string() && o["transition"].is_null())
        });
        stop(&session, &mut daemon);
    }
}

/// A wipe is soft by default: mid-flight it shows blended pixels between
/// the endpoints. With `--feather 0` it is the hard edge it always was:
/// only the two endpoints, never a blend.
#[test]
fn a_wipe_is_soft_by_default_and_hard_with_feather_0() {
    let Some(session) = Session::start("trans-feather") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let (id, _) = &scoot_ids(&session)[0];
    let id = *id;
    let red = rgb(RED);
    let blue = rgb(BLUE);
    let mut soft = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "wipe",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    session.query_until("wiping", |o| o.iter().all(|o| o["transition"] == "wipe"));
    wait_mid_flight(&session, id, "a soft wipe", |shot| {
        let colors = shot.colors();
        colors.contains(&red)
            && colors.contains(&blue)
            && colors.iter().any(|c| *c != red && *c != blue)
    });
    cut_short(&session, &mut soft, RED);
    let mut hard = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "wipe",
            "--feather",
            "0",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    session.query_until("wiping hard", |o| {
        o.iter().all(|o| o["transition"] == "wipe")
    });
    let shot = wait_mid_flight(&session, id, "a hard wipe", |shot| {
        let colors = shot.colors();
        colors.contains(&red) && colors.contains(&blue)
    });
    assert!(
        shot.colors().iter().all(|c| *c == red || *c == blue),
        "a hard edge blends nothing: {:?}",
        shot.samples()
    );
    cut_short(&session, &mut hard, GREEN);
    stop(&session, &mut daemon);
}

/// A bloom mid-flight: `query` reports it, the screen holds both endpoints
/// and the soft front between them, and a newer request mid-bloom starts
/// from what is on screen and lands on its own target.
#[test]
fn a_bloom_is_visible_mid_flight_and_restarts() {
    let Some(session) = Session::start("trans-mid-bloom") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let (id, _) = &scoot_ids(&session)[0];
    let id = *id;
    let mut blooming = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "bloom",
            "--position",
            "0.3,0.3",
            "--glow",
            "#ffffff",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    session.query_until("blooming", |o| o.iter().all(|o| o["transition"] == "bloom"));
    let red = rgb(RED);
    let blue = rgb(BLUE);
    wait_mid_flight(&session, id, "a bloom", |shot| {
        let colors = shot.colors();
        colors.contains(&red)
            && colors.contains(&blue)
            && colors.iter().any(|c| *c != red && *c != blue)
    });
    // Restarted mid-flight into a curtain: it runs from what is on screen.
    assert!(blooming.try_wait().unwrap().is_none(), "still blooming");
    ok(
        &session,
        &[
            "set",
            GREEN,
            "--transition",
            "curtain",
            "--duration-ms",
            "300",
        ],
    );
    assert!(blooming.wait().unwrap().success());
    for (name, shown, transition) in shows(&session) {
        assert_eq!(shown, color(GREEN), "{name}");
        assert_eq!(transition, Value::Null, "{name}");
    }
    stop(&session, &mut daemon);
}

/// A restart back to what was on screen before the transition lands on
/// it: the screen shows exactly the old wallpaper again, not the last
/// frame drawn. One millisecond long, it ends before it draws a frame, so
/// only the final draw can put the old wallpaper back.
#[test]
fn a_restart_back_to_the_old_wallpaper_lands_on_it() {
    let Some(session) = Session::start("trans-back") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let (id, _) = &scoot_ids(&session)[0];
    let id = *id;
    let red = rgb(RED);
    let blue = rgb(BLUE);
    let mut wiping = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "wipe",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    session.query_until("wiping", |o| o.iter().all(|o| o["transition"] == "wipe"));
    wait_mid_flight(&session, id, "a wipe", |shot| {
        let colors = shot.colors();
        colors.contains(&red) && colors.contains(&blue)
    });
    ok(
        &session,
        &["set", RED, "--transition", "fade", "--duration-ms", "1"],
    );
    assert!(wiping.wait().unwrap().success());
    for (name, shown, transition) in shows(&session) {
        assert_eq!(shown, color(RED), "{name}");
        assert_eq!(transition, Value::Null, "{name}");
    }
    on_screen(&session, RED, "restarted back");
    stop(&session, &mut daemon);
}

/// A profile adopted mid-transition by an unchanged section, which
/// requests no transition, replaces the transition at once: both replies
/// come, and every output shows the adopted choice, not a frame of the
/// transition, which nobody wants any more.
#[test]
fn a_profile_adopted_mid_transition_lands_at_once() {
    let Some(session) = Session::start("trans-adopt") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    let section = format!(r#"{{"color":"{RED}"}}"#);
    ok(&session, &["apply-config", "--profile", "p2", &section]);
    common::wait_for_saver_idle(daemon.id());
    ok(&session, &["apply-config", "--profile", "p1", &section]);
    common::wait_for_saver_idle(daemon.id());
    let (id, _) = &scoot_ids(&session)[0];
    let id = *id;
    let red = rgb(RED);
    let blue = rgb(BLUE);
    let mut wiping = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "wipe",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    session.query_until("wiping", |o| o.iter().all(|o| o["transition"] == "wipe"));
    wait_mid_flight(&session, id, "a wipe", |shot| {
        let colors = shot.colors();
        colors.contains(&red) && colors.contains(&blue)
    });
    // p2's saved choice is red: adopted with the section unchanged.
    let asked = Instant::now();
    ok(&session, &["apply-config", "--profile", "p2", &section]);
    assert!(wiping.wait().unwrap().success());
    assert!(
        asked.elapsed() < PATIENCE,
        "the replies took {:?}",
        asked.elapsed()
    );
    for (name, shown, transition) in shows(&session) {
        assert_eq!(shown, color(RED), "{name}");
        assert_eq!(transition, Value::Null, "{name}");
    }
    on_screen(&session, RED, "adopted");
    stop(&session, &mut daemon);
}

/// The cut short and the restart back to the old wallpaper on the
/// full-size buffer path (`SCOOTBG_DEBUG_PATH=full-shm`, debug builds
/// only), where a color is an shm buffer the canvas keeps, not a
/// single-pixel one: both land on the old wallpaper's pixels.
#[test]
fn a_cut_short_lands_on_the_full_size_buffer_path_too() {
    if !cfg!(debug_assertions) {
        eprintln!("skipped -- SCOOTBG_DEBUG_PATH exists only in debug builds");
        return;
    }
    let Some(session) = Session::start("trans-fullshm") else {
        return;
    };
    let mut daemon = session.daemon_logged(&[("SCOOTBG_DEBUG_PATH", "full-shm")]);
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let (id, _) = &scoot_ids(&session)[0];
    let id = *id;
    let red = rgb(RED);
    let blue = rgb(BLUE);
    let wipe = || {
        let child = session
            .scootbg()
            .args([
                "set",
                BLUE,
                "--transition",
                "wipe",
                "--duration-ms",
                MID_FLIGHT_MS,
            ])
            .spawn()
            .unwrap();
        session.query_until("wiping", |o| o.iter().all(|o| o["transition"] == "wipe"));
        wait_mid_flight(&session, id, "a wipe", |shot| {
            let colors = shot.colors();
            colors.contains(&red) && colors.contains(&blue)
        });
        child
    };
    let mut wiping = wipe();
    cut_short(&session, &mut wiping, RED);
    let mut wiping = wipe();
    ok(
        &session,
        &["set", RED, "--transition", "fade", "--duration-ms", "1"],
    );
    assert!(wiping.wait().unwrap().success());
    on_screen(&session, RED, "restarted back");
    stop(&session, &mut daemon);
}

/// Mid-flight, `query` reports the running kind, and the pixels are
/// between the endpoints: blended for a fade.
#[test]
fn a_fade_is_visible_mid_flight() {
    let Some(session) = Session::start("trans-mid-fade") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let (id, _) = &scoot_ids(&session)[0];
    let id = *id;
    let mut changing = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "fade",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    // The reply waits for the last frame: still running here.
    assert!(changing.try_wait().unwrap().is_none());
    session.query_until("fading", |o| o.iter().all(|o| o["transition"] == "fade"));
    let red = rgb(RED);
    let blue = rgb(BLUE);
    let shot = wait_mid_flight(&session, id, "a fade", |shot| {
        shot.colors().iter().any(|c| *c != red && *c != blue)
    });
    assert!(
        shot.colors().iter().any(|c| *c != red && *c != blue),
        "blended pixels: {:?}",
        shot.samples()
    );
    cut_short(&session, &mut changing, GREEN);
    stop(&session, &mut daemon);
}

/// Mid-flight, a wipe shows the old wallpaper ahead of its edge and the
/// new one behind it.
#[test]
fn a_wipe_is_visible_mid_flight() {
    let Some(session) = Session::start("trans-mid-wipe") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let (id, _) = &scoot_ids(&session)[0];
    let id = *id;
    let mut changing = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "wipe",
            "--angle",
            "0",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    assert!(changing.try_wait().unwrap().is_none());
    session.query_until("wiping", |o| o.iter().all(|o| o["transition"] == "wipe"));
    let red = rgb(RED);
    let blue = rgb(BLUE);
    // A hard edge: both endpoints on screen at once.
    let first = wait_mid_flight(&session, id, "a wipe", |shot| {
        let colors = shot.colors();
        colors.contains(&red) && colors.contains(&blue)
    });
    let second = wait_mid_flight(&session, id, "a moving wipe", |shot| {
        let colors = shot.colors();
        colors.contains(&red) && colors.contains(&blue) && shot.pixels() != first.pixels()
    });
    assert_ne!(first.pixels(), second.pixels());
    cut_short(&session, &mut changing, GREEN);
    stop(&session, &mut daemon);
}

/// Mid-flight, a grow shows the new wallpaper inside its disc and the old
/// one outside it.
#[test]
fn a_grow_is_visible_mid_flight() {
    let Some(session) = Session::start("trans-mid-grow") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let (id, _) = &scoot_ids(&session)[0];
    let id = *id;
    let mut changing = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "grow",
            "--position",
            "0.5,0.5",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    assert!(changing.try_wait().unwrap().is_none());
    session.query_until("growing", |o| o.iter().all(|o| o["transition"] == "grow"));
    let red = rgb(RED);
    let blue = rgb(BLUE);
    wait_mid_flight(&session, id, "a grow", |shot| {
        let colors = shot.colors();
        colors.contains(&red) && colors.contains(&blue)
    });
    cut_short(&session, &mut changing, GREEN);
    stop(&session, &mut daemon);
}

/// A new request mid-transition starts from what is on screen now: no
/// queue, no flash of an endpoint. The first reply waits for what
/// replaced it.
#[test]
fn a_new_request_mid_transition_replaces_it() {
    let Some(session) = Session::start("trans-restart") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let mut first = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "fade",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    session.query_until("fading", |o| o.iter().all(|o| o["transition"] == "fade"));
    // Still running: the reply waits for the last frame.
    assert!(first.try_wait().unwrap().is_none());
    ok(
        &session,
        &["set", GREEN, "--transition", "wipe", "--duration-ms", "300"],
    );
    // The first reply arrives once what replaced it is on screen, like a
    // superseded color's.
    assert!(first.wait().unwrap().success());
    for (name, shown, transition) in shows(&session) {
        assert_eq!(shown, color(GREEN), "{name}");
        assert_eq!(transition, Value::Null, "{name}");
    }
    // An instant request mid-transition aborts it and lands at once.
    let mut fading = session
        .scootbg()
        .args([
            "set",
            BLUE,
            "--transition",
            "fade",
            "--duration-ms",
            MID_FLIGHT_MS,
        ])
        .spawn()
        .unwrap();
    session.query_until("fading again", |o| {
        o.iter().all(|o| o["transition"] == "fade")
    });
    ok(&session, &["set", RED]);
    assert!(fading.wait().unwrap().success());
    for (name, shown, transition) in shows(&session) {
        assert_eq!(shown, color(RED), "{name}");
        assert_eq!(transition, Value::Null, "{name}");
    }
    stop(&session, &mut daemon);
}

/// An image fades in from a color: endpoints need not both be colors.
#[test]
fn an_image_fades_in_from_a_color() {
    let Some(session) = Session::start("trans-image") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    let image = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/quadrants.jpg");
    ok(
        &session,
        &["set", image, "--transition", "fade", "--duration-ms", "300"],
    );
    session.query_until("an image", |o| {
        o.iter().all(|o| o["shows"]["image"].is_string())
    });
    stop(&session, &mut daemon);
}

/// Refusals change nothing: a bad kind, a bad value, and a transition on
/// a `clear` are usage errors, and the wallpaper stays.
#[test]
fn bad_transitions_change_nothing() {
    let Some(session) = Session::start("trans-bad") else {
        return;
    };
    let mut daemon = session.daemon();
    configured(&session, 2);
    ok(&session, &["set", RED]);
    for args in [
        vec!["set", BLUE, "--transition", "dissolve"],
        vec![
            "set",
            BLUE,
            "--transition",
            "fade",
            "--duration-ms",
            "99999",
        ],
        vec!["set", BLUE, "--duration-ms", "300"],
        vec!["clear", "--transition", "fade"],
        vec!["set", BLUE, "--transition", "wipe", "--feather", "-1"],
        vec!["set", BLUE, "--transition", "wipe", "--feather", "9000"],
        vec!["set", BLUE, "--transition", "bloom", "--glow", "orange"],
        vec!["set", BLUE, "--glow", "#ffffff"],
        vec!["set", BLUE, "--transition", "focus"],
    ] {
        let out = session.run(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
    for (name, shown, _) in shows(&session) {
        assert_eq!(shown, color(RED), "{name}");
    }
    stop(&session, &mut daemon);
}

/// scoot's `[wallpaper]` section carries transitions: a reload that
/// changes the section animates through its keys, and an unchanged one
/// replays nothing.
#[test]
fn the_section_animates_reloads() {
    let command = common::scootbg_bin();
    let config = |color: &str| {
        format!(
            "[wallpaper]\ncommand = \"{}\"\ncolor = \"{color}\"\n\
             transition = \"fade\"\nduration-ms = \"300\"\n",
            command.display()
        )
    };
    let Some(session) = Session::start_with("trans-section", 1, &config(RED)) else {
        return;
    };
    let config_path = session.runtime_dir().join("config.toml");
    // At start-up scoot runs `apply-config`, which starts the daemon:
    // wait for it before querying, the way `daemon()` does.
    let deadline = Instant::now() + PATIENCE;
    while !common::answers(&session.socket()) {
        assert!(
            Instant::now() < deadline,
            "apply-config never started a daemon"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    session.query_until("the section at start-up", |o| {
        o.len() == 1 && o[0]["shows"] == color(RED)
    });
    // A reload that changes the section: the reply waits out the fade.
    std::fs::write(&config_path, config(BLUE)).unwrap();
    let reply = session.scoot_ipc(r#"{"type":"reload"}"#);
    assert_eq!(reply["type"], "reloaded", "{reply}");
    session.query_until("the changed section", |o| {
        o.len() == 1 && o[0]["shows"] == color(BLUE) && o[0]["transition"].is_null()
    });
    // An unchanged reload replays nothing: nothing runs.
    std::fs::write(&config_path, config(BLUE)).unwrap();
    let reply = session.scoot_ipc(r#"{"type":"reload"}"#);
    assert_eq!(reply["type"], "reloaded", "{reply}");
    session.query_until("still settled", |o| {
        o.len() == 1 && o[0]["shows"] == color(BLUE) && o[0]["transition"].is_null()
    });
    stop_daemon(&session);
}

fn stop_daemon(session: &Session) {
    assert!(session.run(&["kill"]).status.success());
}
