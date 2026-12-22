//! Wallpaper aspects, end to end on a real `scoot --headless`: an output
//! shows the section's file nearest its shape (`aspects`), the image
//! itself where that is its own aspect or the file is missing (never an
//! error), and the variant that shows brings its own aspect files.
//! A headless scoot's outputs all have one size, which a scale change
//! keeps, so a mode change and an output plugged in at another shape are
//! checked on a headless sway (skipped without one, as `hotplug.rs` is).
//!
//! Each file is one flat color, so the output's centre pixel says which
//! file it shows.

mod common;

use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use common::{PATIENCE, Session, wait_exit};
use serde_json::json;

const RED: [u8; 3] = [200, 40, 40];
const BLUE: [u8; 3] = [40, 40, 200];
const GREEN: [u8; 3] = [40, 180, 40];
const YELLOW: [u8; 3] = [220, 200, 40];

/// A solid PNG of `rgb`.
fn solid_png(path: &Path, rgb: [u8; 3]) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), 16, 9);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = (0..16 * 9).flat_map(|_| rgb).collect();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
}

/// The offset that puts the daemon's now at 23:00 UTC today: night.
fn offset_to_night() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let midnight = now - now.rem_euclid(86_400);
    (midnight + 23 * 3600 - now).to_string()
}

/// Waits until scoot's first output shows `rgb` at its centre; `log` is
/// the daemon's, shown on failure.
fn wait_scoot_centre(session: &Session, rgb: [u8; 3], what: &str, log: &Path) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let shot = session.scoot_screenshot(1);
        let centre = shot.at(shot.width / 2, shot.height / 2);
        if centre == rgb {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{what}: the centre is {centre:?}, not {rgb:?}\n{}",
            std::fs::read_to_string(log).unwrap_or_default()
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

struct Desk {
    session: Session,
    daemon: Child,
    dir: PathBuf,
}

/// One output of `width` × `height` and a daemon (at night, in UTC).
fn desk(tag: &str, width: u32, height: u32) -> Option<Desk> {
    let session = Session::start_sized(tag, width, height)?;
    let dir = session.scratch.0.clone();
    let daemon = session.daemon_logged(&[
        ("TZ", "UTC"),
        ("SCOOTBG_DEBUG_CLOCK_OFFSET", &offset_to_night()),
    ]);
    Some(Desk {
        session,
        daemon,
        dir,
    })
}

impl Desk {
    fn file(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }

    fn apply(&self, section: &serde_json::Value) {
        let out = self
            .session
            .run(&["apply-config", "--profile", "scoot", &section.to_string()]);
        assert!(
            out.status.success(),
            "apply-config: {}\n{}",
            String::from_utf8_lossy(&out.stderr),
            self.log()
        );
    }

    /// Waits until the output's centre is `rgb`.
    fn wait_centre(&self, rgb: [u8; 3], what: &str) {
        wait_scoot_centre(&self.session, rgb, what, &self.session.daemon_log());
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
fn an_ultrawide_output_shows_its_aspect_file() {
    let Some(desk) = desk("asp-wide", 210, 90) else {
        return;
    };
    solid_png(&desk.dir.join("w.png"), RED);
    solid_png(&desk.dir.join("w.21x9.png"), BLUE);
    solid_png(&desk.dir.join("w.9x16.png"), GREEN);
    desk.apply(&json!({"image": desk.file("w.png"), "aspects": "16:9,21:9,9:16"}));
    desk.wait_centre(BLUE, "21:9 shows w.21x9.png");
    desk.stop();
}

/// A daemon `apply-config` starts with the section unchanged since its
/// last run (every login after the first): the saved choice is restored,
/// and the output still draws its aspect file.
#[test]
fn a_restart_with_the_section_unchanged_keeps_the_aspect_file() {
    let Some(desk) = desk("asp-rest", 210, 90) else {
        return;
    };
    solid_png(&desk.dir.join("w.png"), RED);
    solid_png(&desk.dir.join("w.21x9.png"), BLUE);
    let section = json!({"image": desk.file("w.png"), "aspects": "16:9,21:9"});
    desk.apply(&section);
    desk.wait_centre(BLUE, "21:9 before the restart");
    let Desk {
        session,
        mut daemon,
        ..
    } = desk;
    let out = session.run(&["kill"]);
    assert!(out.status.success());
    wait_exit(&mut daemon);
    // The daemon `apply-config` starts, with the section as its starting
    // point and nothing delivered after: what it shows comes from start-up
    // alone, not from the `apply-config` request that follows a real start.
    let log = session.scratch.0.join("started.log");
    let mut daemon = session
        .scootbg()
        .args([
            "apply-config",
            "--serve",
            "--profile=scoot",
            &section.to_string(),
        ])
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    wait_scoot_centre(
        &session,
        BLUE,
        "21:9 after a restart with the section unchanged",
        &log,
    );
    let out = session.run(&["kill"]);
    assert!(out.status.success());
    wait_exit(&mut daemon);
}

#[test]
fn a_16_9_output_shows_the_image_itself() {
    let Some(desk) = desk("asp-169", 160, 90) else {
        return;
    };
    solid_png(&desk.dir.join("w.png"), RED);
    solid_png(&desk.dir.join("w.21x9.png"), BLUE);
    desk.apply(&json!({"image": desk.file("w.png"), "aspects": "16:9,21:9"}));
    desk.wait_centre(RED, "16:9 shows the image");
    desk.stop();
}

#[test]
fn a_missing_aspect_file_shows_the_image_and_is_not_an_error() {
    let Some(desk) = desk("asp-miss", 210, 90) else {
        return;
    };
    solid_png(&desk.dir.join("w.png"), RED);
    // `apply` asserts the reply is a success.
    desk.apply(&json!({"image": desk.file("w.png"), "aspects": "16:9,21:9"}));
    desk.wait_centre(RED, "the image in the missing file's place");
    assert!(desk.log().contains("aspect file"), "{}", desk.log());
    // Still serving.
    desk.session.query();
    desk.stop();
}

#[test]
fn the_variant_that_shows_brings_its_own_aspect_file() {
    let Some(desk) = desk("asp-night", 210, 90) else {
        return;
    };
    solid_png(&desk.dir.join("day.png"), RED);
    solid_png(&desk.dir.join("day.21x9.png"), BLUE);
    solid_png(&desk.dir.join("night.png"), GREEN);
    solid_png(&desk.dir.join("night.21x9.png"), YELLOW);
    desk.apply(&json!({
        "image": desk.file("day.png"),
        "aspects": "16:9,21:9",
        "scheme": "dark",
        "variant": {"night": {"image": desk.file("night.png"), "time": "night"}},
    }));
    desk.wait_centre(YELLOW, "night at 21:9 shows night.21x9.png");
    desk.stop();
}

/// Waits until `query` lists `count` outputs, each with its name, and
/// returns the names. An output is listed as soon as its global is bound,
/// its `name` `null` until the compositor's `done` for it is handled, so
/// the count alone does not say the names are there.
fn named_outputs(session: &Session, count: usize) -> Vec<String> {
    let what = format!("{count} output(s), each with a name");
    session
        .query_until(&what, |o| {
            o.len() == count && o.iter().all(|o| o["name"].is_string())
        })
        .iter()
        .map(|o| o["name"].as_str().expect("an output's name").to_owned())
        .collect()
}

/// Waits until sway's output `name` shows `rgb` at its centre.
fn wait_sway_centre(session: &Session, name: &str, rgb: [u8; 3], what: &str) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let shot = session.screencopy(name);
        let centre = shot.at(shot.width / 2, shot.height / 2);
        if centre == rgb {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{what}: {name}'s centre is {centre:?}, not {rgb:?}\n{}",
            std::fs::read_to_string(session.daemon_log()).unwrap_or_default()
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn a_mode_change_and_a_new_output_each_draw_their_nearest_file_on_sway() {
    let Some(session) = Session::sway("asp-sway") else {
        return;
    };
    let mut daemon = session.daemon_logged(&[]);
    let dir = session.scratch.0.clone();
    solid_png(&dir.join("w.png"), RED);
    solid_png(&dir.join("w.21x9.png"), BLUE);
    let image = dir.join("w.png").to_str().unwrap().to_owned();
    let section = json!({"image": image, "aspects": "16:9,21:9"}).to_string();
    let out = session.run(&["apply-config", "--profile", "scoot", &section]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let first = named_outputs(&session, 1).remove(0);
    // Sway's headless output starts at 1920x1080: the image itself.
    wait_sway_centre(&session, &first, RED, "16:9 at start");

    // A mode change to 21:9 draws the ultrawide file.
    session.swaymsg(&["--", "output", &first, "mode", "--custom", "2520x1080"]);
    wait_sway_centre(&session, &first, BLUE, "after the mode change to 2520x1080");

    // An output plugged in at 16:9 draws the image itself; the first
    // keeps its own.
    session.swaymsg(&["create_output"]);
    let second = named_outputs(&session, 2)
        .into_iter()
        .find(|n| *n != first)
        .expect("an output named other than the first's");
    wait_sway_centre(&session, &second, RED, "the new 16:9 output");
    wait_sway_centre(&session, &first, BLUE, "the 21:9 output beside it");

    // And back: the first output's mode at 16:9 again.
    session.swaymsg(&["--", "output", &first, "mode", "--custom", "1920x1080"]);
    wait_sway_centre(&session, &first, RED, "back at 1920x1080");

    let out = session.run(&["kill"]);
    assert!(out.status.success());
    wait_exit(&mut daemon);
}
