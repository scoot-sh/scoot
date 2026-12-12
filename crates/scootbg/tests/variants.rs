//! Wallpaper variants, end to end on a real `scoot --headless`: the
//! variant that matches the time of day shows in place of the base, the
//! switch comes at the next time of day on its own (with no query to wake
//! the daemon), a missing variant file
//! shows the base and the daemon carries on, and a `scootbg set` since
//! wins over the switch.
//!
//! The daemon runs with `TZ=UTC` and the debug build's
//! `SCOOTBG_DEBUG_CLOCK_OFFSET`, which moves its idea of now: to 23:00 for
//! night, or to a few seconds before 20:00 to watch night arrive.

mod common;

use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{Session, wait_exit};
use serde_json::json;

const SMALL: u32 = 64;

/// A solid PNG of `rgb`.
fn solid_png(path: &Path, rgb: [u8; 3]) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), 8, 8);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = (0..64).flat_map(|_| rgb).collect();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
}

/// The offset that puts the daemon's now at `hh:mm:ss` UTC today.
fn offset_to(hour: i64, minute: i64, second: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let midnight = now - now.rem_euclid(86_400);
    (midnight + hour * 3600 + minute * 60 + second - now).to_string()
}

struct Scene {
    session: Session,
    daemon: Child,
    day: PathBuf,
    night: PathBuf,
}

/// A session, a daemon whose now is `at` (`hh, mm, ss` UTC today), a day
/// base and a night variant (written unless `missing_night`). The offset
/// is taken once the session is up, just before the daemon starts, so a
/// slow session start does not eat the seconds a test leaves before 20:00.
fn scene(tag: &str, at: (i64, i64, i64), missing_night: bool) -> Option<Scene> {
    let session = Session::start_sized(tag, SMALL, SMALL)?;
    let day = session.scratch.0.join("day.png");
    let night = session.scratch.0.join("night.png");
    solid_png(&day, [200, 180, 120]);
    if !missing_night {
        solid_png(&night, [10, 12, 40]);
    }
    let offset = offset_to(at.0, at.1, at.2);
    let daemon = session.daemon_logged(&[("TZ", "UTC"), ("SCOOTBG_DEBUG_CLOCK_OFFSET", &offset)]);
    Some(Scene {
        session,
        daemon,
        day,
        night,
    })
}

impl Scene {
    fn section(&self) -> String {
        json!({
            "image": self.day.to_str().unwrap(),
            "scheme": "dark",
            "transition": "fade",
            "duration-ms": "100",
            "variant": {"night": {"image": self.night.to_str().unwrap(), "time": "night"}},
        })
        .to_string()
    }

    fn apply(&self) {
        let out = self
            .session
            .run(&["apply-config", "--profile", "scoot", &self.section()]);
        assert!(
            out.status.success(),
            "apply-config: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn wait_shows(&self, image: &Path, what: &str) {
        self.session.query_until(what, |outputs| {
            !outputs.is_empty()
                && outputs
                    .iter()
                    .all(|o| o["shows"]["image"] == image.to_str().unwrap())
        });
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.session.daemon_log()).unwrap_or_default()
    }

    fn stop(mut self) {
        let out = self.session.run(&["kill"]);
        assert!(out.status.success());
        wait_exit(&mut self.daemon);
    }
}

#[test]
fn the_night_variant_shows_at_night() {
    let Some(scene) = scene("var-night", (23, 0, 0), false) else {
        return;
    };
    scene.apply();
    scene.wait_shows(&scene.night, "the night variant");
    scene.stop();
}

#[test]
fn the_base_shows_by_day() {
    let Some(scene) = scene("var-day", (12, 0, 0), false) else {
        return;
    };
    scene.apply();
    scene.wait_shows(&scene.day, "the base");
    scene.stop();
}

#[test]
fn night_arrives_on_its_own_at_its_time() {
    let Some(scene) = scene("var-step", (19, 59, 56), false) else {
        return;
    };
    scene.apply();
    scene.wait_shows(&scene.day, "the base before night");
    // The timer fires at 20:00 on the daemon's clock, four seconds on.
    scene.wait_shows(&scene.night, "the night variant at 20:00");
    scene.stop();
}

/// The switch reaches the screen with nothing else happening: no query
/// wakes the daemon between the timer and the check, so a switch that
/// waited for some other wakeup to start its image would still show day.
#[test]
fn night_arrives_on_an_idle_desktop_without_a_query_to_wake_it() {
    let Some(scene) = scene("var-idle", (19, 59, 57), false) else {
        return;
    };
    scene.apply();
    scene.wait_shows(&scene.day, "the base before night");
    // 20:00 comes about three seconds on; then time to decode and draw.
    std::thread::sleep(Duration::from_secs(8));
    let reply = scene.session.query();
    let outputs = reply["outputs"].as_array().cloned().unwrap_or_default();
    assert!(
        !outputs.is_empty()
            && outputs
                .iter()
                .all(|o| o["shows"]["image"] == scene.night.to_str().unwrap()),
        "the first query after 20:00 should find night: {reply}\n{}",
        scene.log()
    );
    scene.stop();
}

#[test]
fn a_missing_variant_file_shows_the_base_and_the_daemon_carries_on() {
    let Some(scene) = scene("var-miss", (23, 0, 0), true) else {
        return;
    };
    scene.apply();
    scene.wait_shows(&scene.day, "the base in the missing variant's place");
    assert!(
        scene
            .log()
            .contains("is not a file; showing the base image"),
        "{}",
        scene.log()
    );
    // Still serving.
    scene.session.query();
    scene.stop();
}

#[test]
fn a_set_since_wins_over_the_switch() {
    let Some(scene) = scene("var-set", (19, 59, 56), false) else {
        return;
    };
    scene.apply();
    scene.wait_shows(&scene.day, "the base before night");
    let mine = scene.session.scratch.0.join("mine.png");
    solid_png(&mine, [0, 200, 0]);
    let out = scene.session.run(&["set", mine.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    scene.wait_shows(&mine, "the set");
    // Past 20:00 on the daemon's clock, then a few seconds of checking:
    // a switch would have started at 20:00 and landed within them.
    std::thread::sleep(Duration::from_secs(5));
    let until = std::time::Instant::now() + Duration::from_secs(3);
    while std::time::Instant::now() < until {
        let reply = scene.session.query();
        let outputs = reply["outputs"].as_array().cloned().unwrap_or_default();
        assert!(
            !outputs.is_empty()
                && outputs
                    .iter()
                    .all(|o| o["shows"]["image"] == mine.to_str().unwrap()),
            "the set should be kept past night's start: {reply}\n{}",
            scene.log()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    scene.stop();
}

/// A daemon `apply-config` starts, over a state file saved by day: night
/// has come since, so the unchanged section shows the night variant.
#[test]
fn a_restart_at_night_shows_the_night_variant_over_a_day_saved() {
    let Some(scene) = scene("var-rest", (12, 0, 0), false) else {
        return;
    };
    scene.apply();
    scene.wait_shows(&scene.day, "the base by day");
    let section = scene.section();
    let session_log = scene.session.scratch.0.join("started.log");
    let Scene {
        session,
        mut daemon,
        night,
        ..
    } = scene;
    let out = session.run(&["kill"]);
    assert!(out.status.success());
    wait_exit(&mut daemon);
    // Started by apply-config itself, the section unchanged since.
    let out = session
        .scootbg()
        .env("TZ", "UTC")
        .env("SCOOTBG_DEBUG_CLOCK_OFFSET", offset_to(23, 0, 0))
        .args(["apply-config", "--profile", "scoot", &section])
        .stderr(std::fs::File::create(&session_log).unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        std::fs::read_to_string(&session_log).unwrap_or_default()
    );
    session.query_until("the night variant after the restart", |outputs| {
        !outputs.is_empty()
            && outputs
                .iter()
                .all(|o| o["shows"]["image"] == night.to_str().unwrap())
    });
    let out = session.run(&["kill"]);
    assert!(out.status.success());
}
