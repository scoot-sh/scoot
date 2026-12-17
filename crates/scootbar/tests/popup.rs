//! The volume popup on a headless scoot: a click bound to `popup` opens an
//! `xdg_popup` under the module, drawn from the module's own state (a live
//! PulseAudio-protocol server, `pulse/`), a slider drag moves the server's
//! level, and every way out closes it with the bar still alive and no
//! protocol error.
//!
//! The popup is read from the compositor's screenshot (its frame and
//! background are known colors) and the server's own log of what it was
//! asked. Skipped without a `scoot` binary (see `common`);
//! `SCOOTBAR_REQUIRE_SCOOT` makes that a failure.

// Every test here places the volume module and opens its popup, so this
// file exists only where both do (crates/scootbar/TESTING.md: the feature
// matrix).
#![cfg(all(feature = "volume", feature = "popup"))]

mod common;
mod pulse;
mod vpointer;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use common::{PATIENCE, Reaper, Session, Shot, rgb, wakeups};

const BAR: &str = "#102030";
const FG: &str = "#f0f0f0";
const ACCENT: &str = "#f9e2af";
const DIM: &str = "#506070";
/// The frame every popup and tooltip draws: the default state ladder's
/// hairline (`FG` at 26 of 255) blended over `BAR`. The `dim` token no
/// longer paints it.
const FRAME: &str = "#273544";
const HEIGHT: u32 = 40;
/// The module, centered on the 1600-pixel output.
const MODULE: (u32, u32) = (800, 20);
/// The binding that makes a click open the popup.
const BINDING: &str = "on-click = \"popup\"\n";
/// How long a toast stays after the last request (`toast::HOLD`).
const TOAST_HOLD: Duration = Duration::from_millis(1600);

fn config(extra: &str) -> String {
    config_bar("", extra)
}

/// With `bar_extra` as extra `[bar]` keys (motion) and `extra` as the
/// `[volume]` body.
fn config_bar(bar_extra: &str, extra: &str) -> String {
    format!(
        "[bar]\nheight = {HEIGHT}\nfont-size = 20\ntooltip-delay = 0\n{bar_extra}\
         [colors]\nbackground = \"{BAR}\"\nforeground = \"{FG}\"\naccent = \"{ACCENT}\"\n\
         dim = \"{DIM}\"\n[volume]\n{extra}"
    )
}

struct Rig {
    session: Session,
    bar: Reaper,
    server: pulse::Server,
    file: PathBuf,
    /// While this file exists, no toast goes by itself.
    hold: PathBuf,
    /// A row through the middle of the bar.
    bar_y: u32,
}

impl Rig {
    fn start(tag: &str) -> Option<Self> {
        Self::start_with(tag, BINDING, &[])
    }

    fn start_with(tag: &str, extra: &str, env: &[(&str, &str)]) -> Option<Self> {
        Self::start_placed(tag, extra, env, &["--center", "volume"])
    }

    /// With `bar_extra` as extra `[bar]` keys (a motion entrance), `extra` as
    /// the `[volume]` body.
    fn start_with_bar(
        tag: &str,
        bar_extra: &str,
        extra: &str,
        env: &[(&str, &str)],
    ) -> Option<Self> {
        Self::start_placed_bar(tag, bar_extra, extra, env, &["--center", "volume"])
    }

    /// With `placement` as the bar's own flags (where the module goes, which
    /// edge).
    fn start_placed(
        tag: &str,
        extra: &str,
        env: &[(&str, &str)],
        placement: &[&str],
    ) -> Option<Self> {
        Self::start_placed_bar(tag, "", extra, env, placement)
    }

    /// With `bar_extra` as extra `[bar]` keys, `extra` as the `[volume]` body.
    fn start_placed_bar(
        tag: &str,
        bar_extra: &str,
        extra: &str,
        env: &[(&str, &str)],
        placement: &[&str],
    ) -> Option<Self> {
        let session = Session::scoot(&common::scootbar_bin(), tag, 1, "")?;
        let server = pulse::Server::start(&session.runtime_dir().join("pulse"));
        let file = session.runtime_dir().join("bar.toml");
        fs::write(&file, config_bar(bar_extra, extra)).unwrap();
        let address = server.address();
        let hold = session.runtime_dir().join("hold-toast");
        let mut vars = vec![
            ("PULSE_SERVER", address.as_str()),
            ("SCOOTBAR_DEBUG_HOLD_TOAST", hold.to_str().unwrap()),
        ];
        vars.extend_from_slice(env);
        let mut args = vec!["--config", file.to_str().unwrap()];
        args.extend_from_slice(placement);
        let bar = Reaper(session.bar_with_env(&args, &vars));
        let mut rig = Self {
            session,
            bar,
            server,
            file,
            hold,
            bar_y: if placement.contains(&"bottom") {
                1000 - HEIGHT / 2
            } else {
                HEIGHT / 2
            },
        };
        rig.wait_shown();
        Some(rig)
    }

    /// The 2x rig: the same bar on an output at scale 2, so the toast is
    /// drawn at the scale every popup is.
    fn start_scaled(tag: &str, placement: &[&str]) -> Option<Self> {
        let session = Session::scoot(&common::scootbar_bin(), tag, 1, "[output]\nscale = 2\n")?;
        let server = pulse::Server::start(&session.runtime_dir().join("pulse"));
        let file = session.runtime_dir().join("bar.toml");
        fs::write(&file, config_bar("", BINDING)).unwrap();
        let address = server.address();
        let hold = session.runtime_dir().join("hold-toast");
        let vars = [
            ("PULSE_SERVER", address.as_str()),
            ("SCOOTBAR_DEBUG_HOLD_TOAST", hold.to_str().unwrap()),
        ];
        let mut args = vec!["--config", file.to_str().unwrap()];
        args.extend_from_slice(placement);
        let bar = Reaper(session.bar_with_env(&args, &vars));
        let mut rig = Self {
            session,
            bar,
            server,
            file,
            hold,
            bar_y: HEIGHT * 2,
        };
        // At 2x the bar is 80 device pixels tall and the module's glyphs
        // sit anywhere in it; wait for any of the foreground in that band.
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            let shot = rig.shot();
            if (0..3 * HEIGHT).any(|y| (0..shot.width).any(|x| shot.at(x, y) == rgb(FG))) {
                break;
            }
            if std::time::Instant::now() > deadline {
                rig.save("toast-2x-bar-failure");
                panic!(
                    "never the volume module shown at 2x: {}",
                    rig.session.bar_stderr()
                );
            }
            rig.alive();
            std::thread::sleep(Duration::from_millis(20));
        }
        Some(rig)
    }

    fn shot(&self) -> Shot {
        self.session.scoot_screenshot(1)
    }

    /// The module has drawn (the bar's pixel under it is not the plain
    /// background anywhere in its span).
    fn wait_shown(&mut self) {
        let y = self.bar_y;
        self.session
            .wait_for(&mut self.bar.0, "the volume module shown", |session| {
                let shot = session.scoot_screenshot(1);
                (0..shot.width)
                    .any(|x| shot.at(x, y) == rgb(FG))
                    .then_some(())
            });
    }

    /// Keeps a toast up until [`Rig::release_toast`]: a screenshot can take
    /// longer than a toast lasts when the machine is busy.
    fn hold_toast(&self) {
        fs::write(&self.hold, b"").unwrap();
    }

    fn release_toast(&self) {
        fs::remove_file(&self.hold).unwrap();
    }

    fn ipc(&self, request: &str) {
        let reply = self.session.scoot_ipc(request);
        assert_eq!(reply["type"], "ok", "{request}: {reply}");
    }

    fn click(&self, (x, y): (u32, u32)) {
        self.ipc(&format!(
            r#"{{"type":"click","x":{x},"y":{y},"button":"left"}}"#
        ));
    }

    fn move_to(&self, (x, y): (u32, u32)) {
        self.ipc(&format!(r#"{{"type":"pointer_move","x":{x},"y":{y}}}"#));
    }

    fn button(&self, pressed: bool) {
        self.ipc(&format!(
            r#"{{"type":"pointer_button","button":"left","pressed":{pressed}}}"#
        ));
    }

    fn key(&self, keys: &str) {
        self.ipc(&format!(r#"{{"type":"key","keys":"{keys}"}}"#));
    }

    /// Whether the popup's background is on screen under the module.
    fn popup_shown(&self) -> bool {
        self.shot().at(MODULE.0, HEIGHT + 2) == rgb(BAR)
    }

    /// Waits for the popup under the module to be shown or gone, and
    /// returns the shot that satisfied it: the evidence is the frame the
    /// assertion read, never a later capture that can land after the hold.
    fn wait_popup(&mut self, shown: bool, what: &str) -> Shot {
        let deadline = std::time::Instant::now() + PATIENCE;
        loop {
            let shot = self.shot();
            if (shot.at(MODULE.0, HEIGHT + 2) == rgb(BAR)) == shown {
                return shot;
            }
            if std::time::Instant::now() > deadline {
                self.save("failure");
                panic!("never {what}; scootbar said: {}", self.session.bar_stderr());
            }
            self.alive();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// `shot`, already read, as a PNG at `$SCOOTBAR_POPUP_SHOTS/NAME.png`.
    fn save_shot(&self, name: &str, shot: &Shot) {
        save_shot(name, shot);
    }

    /// The output's screenshot as a PNG at `$SCOOTBAR_POPUP_SHOTS/NAME.png`,
    /// when that directory is set: the evidence for the pixels the
    /// assertions read. A failure path only; successful evidence goes
    /// through [`Self::save_shot`].
    fn save(&self, name: &str) {
        use base64::Engine as _;
        let Some(dir) = std::env::var_os("SCOOTBAR_POPUP_SHOTS") else {
            return;
        };
        let reply = self
            .session
            .scoot_ipc(r#"{"type":"screenshot","output":1,"cursor":false}"#);
        let png = base64::engine::general_purpose::STANDARD
            .decode(reply["png"].as_str().unwrap())
            .unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::write(PathBuf::from(dir).join(format!("{name}.png")), png).unwrap();
    }

    fn alive(&mut self) {
        assert!(
            self.bar.0.try_wait().unwrap().is_none(),
            "scootbar exited: {}",
            self.session.bar_stderr()
        );
    }

    /// The bar's stderr names no error.
    fn clean(&self) {
        let log = self.session.bar_stderr();
        assert!(!log.contains("error"), "{log}");
        assert!(!log.contains("protocol"), "{log}");
    }

    fn msg(&self, args: &[&str]) -> std::process::Output {
        self.session
            .scootbar()
            .arg("msg")
            .args(args)
            .output()
            .unwrap()
    }
}

/// The toast's background at `(x, HEIGHT + 2)`: under the bar, where a
/// popup anchored to it draws.
fn toast_at(shot: &Shot, x: u32) -> bool {
    shot.at(x, HEIGHT + 2) == rgb(BAR)
}

#[test]
fn a_toast_emerges_under_its_module_and_goes_after_its_hold() {
    let Some(mut rig) = Rig::start("toast-module") else {
        return;
    };
    rig.hold_toast();
    let out = rig.msg(&["toast", "volume", "49"]);
    assert!(
        out.status.success(),
        "scootbar msg toast failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let shown = rig.wait_popup(true, "the toast shown under the volume module");
    rig.save_shot("toast-module", &shown);
    rig.release_toast();
    rig.wait_popup(false, "the toast gone after its hold");
    rig.alive();
    rig.clean();
}

#[test]
fn a_burst_keeps_one_toast_and_extends_its_hold() {
    let Some(mut rig) = Rig::start_with("toast-burst", BINDING, &[("WAYLAND_DEBUG", "1")]) else {
        return;
    };
    rig.hold_toast();
    assert!(rig.msg(&["toast", "volume", "49"]).status.success());
    rig.wait_popup(true, "the first toast shown");
    // Past the first request's deadline, so only the second's can keep the
    // toast up once it is let go.
    std::thread::sleep(TOAST_HOLD);
    let asked = std::time::Instant::now();
    assert!(rig.msg(&["toast", "volume", "50"]).status.success());
    rig.release_toast();
    // The bar's own request, not a screenshot: one can take longer than a
    // hold, and a toast that went at once would pass for one that held.
    rig.session.wait_for(
        &mut rig.bar.0,
        "the retargeted toast destroyed",
        |session| {
            session
                .bar_stderr()
                .lines()
                .any(|line| line.contains("-> xdg_popup@") && line.contains(".destroy()"))
                .then_some(())
        },
    );
    assert!(
        asked.elapsed() >= TOAST_HOLD,
        "the retargeted toast went at the first request's deadline"
    );
    assert_eq!(
        popups_in(&rig.session.bar_stderr()),
        1,
        "more than one toast"
    );
    rig.alive();
    rig.clean();
}

#[test]
fn a_burst_across_more_digits_keeps_showing() {
    let Some(mut rig) = Rig::start_with("toast-digits", BINDING, &[("WAYLAND_DEBUG", "1")]) else {
        return;
    };
    rig.hold_toast();
    assert!(rig.msg(&["toast", "volume", "99"]).status.success());
    rig.wait_popup(true, "the 99% toast shown");
    // The popup floors at 13 em and the line at these sizes is narrower,
    // so 99 -> 100 is an in-place retarget (`resized` stays false); the
    // reopen branch is defensive for a longer label. It must not blink.
    assert!(rig.msg(&["toast", "volume", "100"]).status.success());
    rig.wait_popup(true, "the 100% toast still shown");
    rig.release_toast();
    rig.wait_popup(false, "the 100% toast gone after its hold");
    // A screenshot can miss a blink; the bar's requests cannot.
    assert_eq!(popups_in(&rig.session.bar_stderr()), 1, "the toast blinked");
    rig.alive();
    rig.clean();
}

#[test]
fn hiding_the_bar_takes_the_toast_with_it() {
    let Some(mut rig) = Rig::start_with("toast-hide", BINDING, &[("WAYLAND_DEBUG", "1")]) else {
        return;
    };
    // Held for good: only hiding the bar can take it away.
    rig.hold_toast();
    assert!(rig.msg(&["toast", "volume", "49"]).status.success());
    rig.wait_popup(true, "the toast shown");
    assert!(rig.msg(&["hide"]).status.success());
    rig.wait_popup(false, "the toast gone with its bar");
    // scoot unmaps a popup whose bar is gone, so the pixels say nothing of
    // the bar's part: it destroys the toast, and before the surface under it.
    let trace = rig.session.bar_stderr();
    let destroyed = |object: &str| {
        trace
            .lines()
            .position(|line| line.contains(object) && line.contains(".destroy()"))
            .unwrap_or_else(|| panic!("{object} never destroyed"))
    };
    assert!(
        destroyed("-> xdg_popup@") < destroyed("-> zwlr_layer_surface_v1@"),
        "the bar went before its toast"
    );
    rig.alive();
    rig.clean();
}

#[test]
fn a_toast_follows_the_pointer_output_even_over_a_bar_gap() {
    let Some(session) = Session::scoot(&common::scootbar_bin(), "toast-two-outputs", 2, "") else {
        return;
    };
    let file = session.runtime_dir().join("bar.toml");
    fs::write(&file, config_bar("", BINDING)).unwrap();
    let mut bar = Reaper(session.bar_with_env(
        &["--config", file.to_str().unwrap(), "--center", "workspaces"],
        &[],
    ));
    // Both bars are up: the workspaces text is in each output's bar.
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        let one = session.scoot_screenshot(1);
        let two = session.scoot_screenshot(2);
        let drawn = |shot: &Shot| {
            (0..HEIGHT * 3).any(|y| (0..shot.width).any(|x| shot.at(x, y) == rgb(ACCENT)))
        };
        if drawn(&one) && drawn(&two) {
            break;
        }
        if std::time::Instant::now() > deadline {
            save_shot("two-outputs-fail-1", &one);
            save_shot("two-outputs-fail-2", &two);
            panic!(
                "never both bars drawn; scootbar said: {}",
                session.bar_stderr()
            );
        }
        assert!(bar.0.try_wait().unwrap().is_none(), "scootbar exited");
        std::thread::sleep(Duration::from_millis(20));
    }
    // Enter output 2's bar over its workspaces module first, then rest in
    // its empty left stretch (the module is centred): no module under the
    // pointer, but its bar is the output the toast belongs to. Two moves
    // give a loaded compositor two chances to deliver the enter before the
    // request, and a move inside a surface never leaves it.
    session.scoot_ipc(r#"{"type":"pointer_move","x":2400,"y":20}"#);
    std::thread::sleep(Duration::from_millis(400));
    session.scoot_ipc(r#"{"type":"pointer_move","x":1700,"y":20}"#);
    std::thread::sleep(Duration::from_millis(600));
    // A toast holds for 1.6 s from the request (`toast::HOLD`), while one
    // screenshot costs ~0.6 s idle and up to ~2 s on a loaded runner, so a
    // sample can land after the window. Re-issue the toast — a burst extends
    // its hold — and sample only the pointer's output: a second capture per
    // poll would outlast the window.
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let two = loop {
        let out = session
            .scootbar()
            .arg("msg")
            .args(["toast", "missing", "49"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "scootbar msg toast failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let shot = session.scoot_screenshot(2);
        if toast_at(&shot, 1580) {
            break shot;
        }
        if std::time::Instant::now() > deadline {
            save_shot("toast-two-outputs-fail-2", &shot);
            save_shot("toast-two-outputs-fail-1", &session.scoot_screenshot(1));
            panic!(
                "the toast never showed on the pointer's output; scootbar said: {}",
                session.bar_stderr()
            );
        }
        assert!(bar.0.try_wait().unwrap().is_none(), "scootbar exited");
    };
    save_shot("toast-two-outputs", &two);
    // The toast follows the pointer's bar, not the first output.
    let one = session.scoot_screenshot(1);
    assert!(
        !toast_at(&one, 1580),
        "the toast landed on output 1 while the pointer was on output 2"
    );
}

/// Encodes `shot` at `$SCOOTBAR_POPUP_SHOTS/NAME.png`, when that directory
/// is set.
fn save_shot(name: &str, shot: &Shot) {
    let Some(dir) = std::env::var_os("SCOOTBAR_POPUP_SHOTS") else {
        return;
    };
    let mut rgb = Vec::with_capacity((shot.width * shot.height * 3) as usize);
    for y in 0..shot.height {
        for x in 0..shot.width {
            rgb.extend_from_slice(&shot.at(x, y));
        }
    }
    fs::create_dir_all(&dir).unwrap();
    let file = fs::File::create(PathBuf::from(dir).join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), shot.width, shot.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgb)
        .unwrap();
}

#[test]
fn a_toast_with_motion_none_appears_and_goes_without_frames() {
    let Some(mut rig) = Rig::start_placed_bar(
        "toast-none",
        "motion = \"none\"\n",
        "",
        &[],
        &["--center", "volume"],
    ) else {
        return;
    };
    rig.hold_toast();
    assert!(rig.msg(&["toast", "volume", "49"]).status.success());
    rig.wait_popup(true, "the toast shown with no entrance");
    // No room was reserved and no frame callback is owed; the hold alone
    // takes it away.
    rig.release_toast();
    rig.wait_popup(false, "the toast gone with no exit frames");
    rig.alive();
    rig.clean();
}

#[test]
fn a_toast_draws_at_scale_2() {
    let Some(mut rig) = Rig::start_scaled("toast-2x", &["--center", "volume"]) else {
        return;
    };
    rig.hold_toast();
    let out = rig.msg(&["toast", "volume", "49"]);
    assert!(
        out.status.success(),
        "scootbar msg toast failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The popup's fill anywhere under the 2x bar (2 * HEIGHT device
    // pixels down): the toast is drawn at the output's scale, the way
    // every popup is.
    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        let shot = rig.shot();
        let shown = (2 * HEIGHT..2 * HEIGHT + 300).any(|y| {
            (shot.width / 2 - 300..shot.width / 2 + 300).any(|x| shot.at(x, y) == rgb(BAR))
        });
        if shown {
            rig.save_shot("toast-2x", &shot);
            break;
        }
        if std::time::Instant::now() > deadline {
            rig.save("toast-2x-failure");
            panic!(
                "never showed at 2x; scootbar said: {}",
                rig.session.bar_stderr()
            );
        }
        rig.alive();
        std::thread::sleep(Duration::from_millis(20));
    }
    rig.alive();
    rig.clean();
}

#[test]
fn a_toast_without_its_module_at_scale_2_anchors_at_the_right_end() {
    let Some(mut rig) = Rig::start_scaled("toast-corner-2x", &["--center", "clock"]) else {
        return;
    };
    rig.hold_toast();
    let out = rig.msg(&["toast", "volume", "49"]);
    assert!(
        out.status.success(),
        "scootbar msg toast failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The corner is the bar's last logical column at 2x too: the toast's
    // fill is at the right end of the 1600-device-pixel output, never the
    // middle (a logical-width span passed as device pixels lands there).
    let y = 2 * HEIGHT + 2;
    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        let shot = rig.shot();
        let right = (1400..shot.width).any(|x| shot.at(x, y) == rgb(BAR));
        let middle = shot.at(800, y) == rgb(BAR);
        if right && !middle {
            rig.save_shot("toast-corner-2x", &shot);
            break;
        }
        if std::time::Instant::now() > deadline {
            rig.save("toast-corner-2x-failure");
            panic!(
                "never showed at the right end at 2x; scootbar said: {}",
                rig.session.bar_stderr()
            );
        }
        rig.alive();
        std::thread::sleep(Duration::from_millis(20));
    }
    rig.release_toast();
    // And it still goes at its hold: the anchor mismatch this test guards
    // used to rebuild it every turn, so it never drew at all.
    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        let shot = rig.shot();
        if !(1400..shot.width).any(|x| shot.at(x, y) == rgb(BAR)) {
            break;
        }
        if std::time::Instant::now() > deadline {
            rig.save("toast-corner-2x-stuck");
            panic!(
                "the 2x corner toast never went; scootbar said: {}",
                rig.session.bar_stderr()
            );
        }
        rig.alive();
        std::thread::sleep(Duration::from_millis(20));
    }
    rig.alive();
    rig.clean();
}

#[test]
fn a_toast_without_its_module_enters_from_the_bars_corner() {
    let Some(mut rig) = Rig::start_placed("toast-corner", "", &[], &["--center", "clock"]) else {
        return;
    };
    rig.hold_toast();
    let out = rig.msg(&["toast", "volume", "49"]);
    assert!(
        out.status.success(),
        "scootbar msg toast failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Not under the centre where the volume module would be, but at the
    // bar's right end, the usual corner.
    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        let shot = rig.shot();
        if toast_at(&shot, 1580) && !toast_at(&shot, 800) {
            rig.save_shot("toast-corner", &shot);
            break;
        }
        if std::time::Instant::now() > deadline {
            rig.save("toast-corner-failure");
            panic!(
                "never showed at the corner; scootbar said: {}",
                rig.session.bar_stderr()
            );
        }
        rig.alive();
        std::thread::sleep(Duration::from_millis(20));
    }
    rig.alive();
    rig.clean();
}

#[test]
fn a_click_opens_the_popup_under_the_module_and_a_second_click_closes_it() {
    let Some(mut rig) = Rig::start("popup-toggle") else {
        return;
    };
    assert!(!rig.popup_shown());
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown after a click");
    rig.save("popup-open");
    // Idle with it open: nothing is drawn and nothing wakes.
    rig.alive();
    // The second click on the module is the toggle.
    rig.click(MODULE);
    rig.wait_popup(false, "the popup closed by a second click");
    rig.alive();
    rig.clean();
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown again");
}

#[test]
fn escape_and_a_click_outside_close_it() {
    let Some(mut rig) = Rig::start("popup-dismiss") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    rig.key("Escape");
    rig.wait_popup(false, "the popup closed by Escape");
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown again");
    // Far from the bar and the popup.
    rig.click((200, 600));
    rig.wait_popup(false, "the popup closed by a click outside it");
    rig.alive();
    rig.clean();
}

/// Where the slider is on screen: its row's middle, and the rail's ends,
/// found from the pixels (the accent fills the rail up to the knob).
struct Slider {
    y: u32,
    left: u32,
    right: u32,
}

impl Slider {
    fn find(shot: &Shot) -> Option<Self> {
        let (mut top, mut bottom, mut at) = (u32::MAX, 0, 0);
        for y in HEIGHT..HEIGHT + 400 {
            for x in 600..1000 {
                if shot.at(x, y) == rgb(ACCENT) {
                    top = top.min(y);
                    bottom = bottom.max(y);
                    at = x;
                }
            }
        }
        if top == u32::MAX {
            return None;
        }
        let y = (top + bottom) / 2;
        let mut left = at;
        while left > 0 && shot.at(left - 1, y) != rgb(BAR) {
            left -= 1;
        }
        let mut right = at;
        while right + 1 < shot.width && shot.at(right + 1, y) != rgb(BAR) {
            right += 1;
        }
        Some(Self {
            y,
            left,
            right: right + 1,
        })
    }

    /// The x a pointer must be at to mean `percent` of 100.
    fn x(&self, percent: u32) -> u32 {
        let width = self.right - self.left;
        self.left + (width * percent + 50) / 100
    }

    /// Whether the rail is the accent at `percent` of its length.
    fn filled_at(&self, shot: &Shot, percent: u32) -> bool {
        shot.at(self.x(percent), self.y) == rgb(ACCENT)
    }
}

impl Rig {
    fn slider(&mut self) -> Slider {
        self.session
            .wait_for(&mut self.bar.0, "the slider drawn", |session| {
                Slider::find(&session.scoot_screenshot(1))
            })
    }
}

#[test]
fn the_slider_shows_the_level_and_a_drag_sets_it_once_per_value() {
    let Some(mut rig) = Rig::start("popup-slider") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    let slider = rig.slider();
    rig.save("popup-slider-49");
    // 49 percent: filled at 30, not at 70.
    let shot = rig.shot();
    assert!(slider.filled_at(&shot, 30) && !slider.filled_at(&shot, 70));

    // A press sets, a drag follows, a release ends: each new value once.
    rig.move_to((slider.x(80), slider.y));
    rig.button(true);
    // The same place again: no new value, nothing sent.
    rig.move_to((slider.x(80), slider.y));
    rig.move_to((slider.x(20), slider.y));
    // Past the track's ends, still on the popup: clamped to them.
    rig.move_to((slider.right + 6, slider.y));
    rig.move_to((slider.left.saturating_sub(6), slider.y));
    rig.button(false);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while rig.server.sets_percent().last() != Some(&0) {
        assert!(
            std::time::Instant::now() < deadline,
            "the sets never ended at 0: {:?}; scootbar said: {}",
            rig.server.sets_percent(),
            rig.session.bar_stderr()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let sets = rig.server.sets_percent();
    // The press set 80, the drag ended at the left clamp: what lies between
    // may be coalesced by the module (one set in flight, the latest queued),
    // and a value is never sent twice running (a motion to where the
    // pointer already was sent nothing).
    assert_eq!(sets.first(), Some(&80), "{sets:?}");
    assert!(sets.len() <= 4, "{sets:?}");
    assert!(sets.windows(2).all(|pair| pair[0] != pair[1]), "{sets:?}");
    rig.alive();
    rig.clean();
    // The popup follows what the server now says.
    rig.save("popup-slider-dragged-to-0");
    rig.session
        .wait_for(&mut rig.bar.0, "the slider empty", |session| {
            let shot = session.scoot_screenshot(1);
            (!slider.filled_at(&shot, 30)).then_some(())
        });
}

#[test]
fn a_press_past_either_end_of_the_track_is_the_end() {
    let Some(mut rig) = Rig::start("popup-clamp") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    let slider = rig.slider();
    rig.click((slider.right + 6, slider.y));
    rig.session.wait_for(&mut rig.bar.0, "full scale", |_| {
        (rig.server.volume_percent() == 100).then_some(())
    });
    rig.click((slider.left.saturating_sub(6), slider.y));
    rig.session.wait_for(&mut rig.bar.0, "zero", |_| {
        (rig.server.volume_percent() == 0).then_some(())
    });
    rig.alive();
    assert!(rig.popup_shown());
}

#[test]
fn the_slider_follows_a_level_changed_elsewhere() {
    let Some(mut rig) = Rig::start("popup-external") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    let slider = rig.slider();
    rig.server.set_externally(90);
    rig.session
        .wait_for(&mut rig.bar.0, "the slider at 90", |session| {
            slider
                .filled_at(&session.scoot_screenshot(1), 80)
                .then_some(())
        });
    rig.server.set_externally(10);
    rig.session
        .wait_for(&mut rig.bar.0, "the slider at 10", |session| {
            (!slider.filled_at(&session.scoot_screenshot(1), 30)).then_some(())
        });
    rig.alive();
}

#[test]
fn the_button_mutes_on_release_and_a_press_that_slides_off_does_nothing() {
    let Some(mut rig) = Rig::start("popup-button") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    let slider = rig.slider();
    // The button is the row below the slider's.
    let row = (20.0f32 * 1.9).ceil() as u32;
    let (x, y) = (800, slider.y + row);
    rig.move_to((x, y));
    rig.button(true);
    rig.move_to((x, y + 3 * row));
    rig.button(false);
    std::thread::sleep(Duration::from_millis(300));
    assert!(rig.server.mutes().is_empty(), "{:?}", rig.server.mutes());
    rig.click((x, y));
    rig.session.wait_for(&mut rig.bar.0, "the mute", |_| {
        (rig.server.mutes() == [true]).then_some(())
    });
    rig.alive();
    // The popup stays open after the action.
    assert!(rig.popup_shown());
}

#[test]
fn the_keyboard_is_taken_only_while_a_popup_is_open() {
    let Some(mut rig) = Rig::start_with("popup-keyboard", BINDING, &[("WAYLAND_DEBUG", "1")])
    else {
        return;
    };
    let asks = |rig: &Rig| rig.session.bar_stderr().matches(".get_keyboard(").count();
    assert_eq!(asks(&rig), 0, "the bar took a keyboard with no popup open");
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    assert_eq!(asks(&rig), 1);
    // The grab is asked with the press's serial, before the keyboard.
    assert!(rig.session.bar_stderr().contains(".grab("));
    rig.key("Escape");
    rig.wait_popup(false, "the popup closed");
    let log = rig.session.bar_stderr();
    // The keyboard is given back with the popup.
    let keyboard = log
        .lines()
        .find_map(|l| l.split(".get_keyboard(wl_keyboard@").nth(1))
        .and_then(|rest| rest.split(')').next())
        .unwrap()
        .to_owned();
    assert!(
        log.contains(&format!("wl_keyboard@{keyboard}.release()")),
        "the keyboard was not released"
    );
    // And a second popup takes a second, not the first again.
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown again");
    assert_eq!(asks(&rig), 2);
}

#[test]
fn it_is_idle_while_open_and_while_closed() {
    let Some(mut rig) = Rig::start("popup-idle") else {
        return;
    };
    let pid = rig.bar.0.id();
    let settle = |pid: u32| {
        let mut last = wakeups(pid);
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let now = wakeups(pid);
            if now == last {
                return last;
            }
            last = now;
        }
    };
    let closed = settle(pid);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(wakeups(pid), closed, "woke with no popup open");
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    let open = settle(pid);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(wakeups(pid), open, "woke while a popup sat open");
    rig.click(MODULE);
    rig.wait_popup(false, "the popup closed");
    let after = settle(pid);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(wakeups(pid), after, "woke after a popup closed");
}

#[test]
fn the_popup_goes_with_its_module_the_bar_hiding_and_a_reload() {
    let Some(mut rig) = Rig::start("popup-ends") else {
        return;
    };
    // The server going away: the module has nothing, so no popup.
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    rig.server.stop();
    rig.wait_popup(false, "the popup closed with its module");
    rig.alive();
    rig.clean();

    let Some(mut rig) = Rig::start("popup-hide") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    assert!(rig.msg(&["hide"]).status.success());
    rig.wait_popup(false, "the popup closed by hiding the bar");
    rig.alive();
    assert!(rig.msg(&["show"]).status.success());
    rig.session
        .wait_for(&mut rig.bar.0, "the bar back", |session| {
            (session.scoot_screenshot(1).at(5, 5) == rgb(BAR)).then_some(())
        });
    rig.click(MODULE);
    rig.wait_popup(true, "a popup on the bar made again");

    // A reload with the popup open: an unchanged file is style-only, so
    // the popup stays open and the bar lives.
    assert!(rig.msg(&["reload"]).status.success());
    rig.wait_popup(true, "the popup kept across a style-only reload");
    rig.alive();
    // A structural change is still a full reload, and closes the popup.
    fs::write(
        &rig.file,
        config(BINDING).replace(
            &format!("height = {HEIGHT}"),
            &format!("height = {}", HEIGHT + 1),
        ),
    )
    .unwrap();
    assert!(rig.msg(&["reload"]).status.success());
    rig.wait_popup(false, "the popup closed by a full reload");
    rig.alive();
    rig.clean();
}

#[test]
fn a_style_only_reload_keeps_the_popup_open_and_repaints_it() {
    let Some(mut rig) = Rig::start("popup-style") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    // Colors only: the popup stays open and repaints at the new style,
    // with new glyphs at fresh metrics rather than the old ones.
    const NEW: &str = "#ff0000";
    fs::write(&rig.file, config(BINDING).replace(BAR, NEW)).unwrap();
    assert!(rig.msg(&["reload"]).status.success());
    rig.session
        .wait_for(&mut rig.bar.0, "the popup repainted", |session| {
            (session.scoot_screenshot(1).at(MODULE.0, HEIGHT + 2) == rgb(NEW)).then_some(())
        });
    rig.alive();
    rig.clean();
}

/// The `xdg_surface.get_popup` requests in a protocol trace (the layer
/// surface's `get_popup`, which adopts each one, is not another popup).
fn popups_in(trace: &str) -> usize {
    trace
        .lines()
        .filter(|line| line.contains("xdg_surface@") && line.contains(".get_popup("))
        .count()
}

#[test]
fn a_font_size_change_remakes_the_open_popup_and_repaints_it() {
    let Some(mut rig) = Rig::start_with("popup-fontsize", BINDING, &[("WAYLAND_DEBUG", "1")])
    else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    assert_eq!(popups_in(&rig.session.bar_stderr()), 1);
    // A bigger font is style-only, but the popup no longer fits the surface
    // it opened at: made again at once (a second `get_popup`), still open
    // and painting the new style.
    const NEW: &str = "#ff0000";
    fs::write(
        &rig.file,
        config(BINDING)
            .replace(BAR, NEW)
            .replace("font-size = 20", "font-size = 28"),
    )
    .unwrap();
    assert!(rig.msg(&["reload"]).status.success());
    rig.session
        .wait_for(&mut rig.bar.0, "the popup remade", |session| {
            (popups_in(&session.bar_stderr()) == 2).then_some(())
        });
    // Still open and painting the new style (the old surface is gone, so
    // the old color is never asserted past the reload).
    rig.session
        .wait_for(&mut rig.bar.0, "the popup repainted", |session| {
            (session.scoot_screenshot(1).at(MODULE.0, HEIGHT + 2) == rgb(NEW)).then_some(())
        });
    rig.alive();
    rig.clean();
}

#[test]
fn a_refused_style_reload_leaves_the_open_popup_and_the_style_alone() {
    let Some(mut rig) = Rig::start("popup-refused-style") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    // Style-only (a new background) but unusable (a fallback font that is
    // no font): refused with the popup still open and nothing repainted.
    const NEW: &str = "#ff0000";
    fs::write(
        &rig.file,
        config(BINDING).replace(BAR, NEW).replace(
            "tooltip-delay = 0",
            "tooltip-delay = 0\nfallback-fonts = [\"/nonexistent/scootbar-test-font.ttf\"]",
        ),
    )
    .unwrap();
    let out = rig.msg(&["reload"]);
    assert!(
        !out.status.success(),
        "a missing fallback refuses the reload"
    );
    assert!(rig.popup_shown(), "the popup closed on a refused reload");
    assert_eq!(
        rig.shot().at(5, 5),
        rgb(BAR),
        "repainted on a refused reload"
    );
    rig.alive();
    rig.clean();
}

/// `xdg_wm_base` binds in the trace: the requests that bind it, not the
/// registry's listing of it.
fn xdg_binds(log: &str) -> usize {
    log.lines()
        .filter(|line| line.contains(".bind(") && line.contains("\"xdg_wm_base\""))
        .count()
}

#[test]
fn a_bar_with_no_popup_binding_binds_nothing_for_popups_until_invoke_asks() {
    // No `on-click = "popup"`: the module has a popup the config never asked
    // for, so the bar holds no popup global and no keyboard (a user who
    // never opts in pays nothing, not even a global that could be pinged).
    let Some(mut rig) = Rig::start_with("popup-invoke", "", &[("WAYLAND_DEBUG", "1")]) else {
        return;
    };
    assert_eq!(xdg_binds(&rig.session.bar_stderr()), 0);
    // A click does what it always did: mute.
    rig.click(MODULE);
    rig.session.wait_for(&mut rig.bar.0, "the mute", |_| {
        (rig.server.mutes() == [true]).then_some(())
    });
    assert!(!rig.popup_shown());
    assert_eq!(xdg_binds(&rig.session.bar_stderr()), 0);

    // `invoke` opens it anyway, binding the global for it.
    let out = rig.msg(&["invoke", "volume", "popup"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    rig.wait_popup(true, "the popup opened by invoke");
    let log = rig.session.bar_stderr();
    assert_eq!(xdg_binds(&log), 1, "{log}");
    // No input serial to grab with, so no grab and no keyboard.
    assert!(!log.contains(".grab("), "{log}");
    assert!(!log.contains(".get_keyboard("), "{log}");
    let out = rig.msg(&["invoke", "volume", "popup"]);
    assert!(out.status.success());
    rig.wait_popup(false, "the popup closed by a second invoke");
    rig.alive();
    rig.clean();
}

#[test]
fn it_opens_on_the_press_and_the_release_that_follows_does_nothing() {
    let Some(mut rig) = Rig::start("popup-press") else {
        return;
    };
    rig.move_to(MODULE);
    rig.button(true);
    // Open with the button still down: a compositor's grab check needs it.
    rig.wait_popup(true, "the popup shown on the press");
    rig.button(false);
    std::thread::sleep(Duration::from_millis(300));
    assert!(rig.popup_shown(), "the release closed it");
    assert!(rig.server.mutes().is_empty());
    rig.alive();
    rig.clean();
}

#[test]
fn a_click_on_the_bar_beside_the_module_closes_it_without_acting() {
    let Some(mut rig) = Rig::start("popup-bare") else {
        return;
    };
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    rig.click((100, 20));
    rig.wait_popup(false, "the popup closed by a click on bare bar");
    // The dismissal was the click's whole effect: nothing was muted.
    std::thread::sleep(Duration::from_millis(200));
    assert!(rig.server.mutes().is_empty());
    rig.alive();
    rig.clean();
    let _ = &rig.file;
}

/// On sway, the second layer-shell compositor scootbar is checked on: a
/// headless sway has no input device (so no pointer, and no click), which
/// leaves `invoke` as the way to open the popup, with no grab. What it
/// shows is that the `xdg_popup` parented to the layer surface maps there
/// too, and that it goes with its output without a protocol error.
#[test]
fn on_sway_it_opens_and_goes_with_its_output() {
    let Some(session) = Session::sway(&common::scootbar_bin(), "popup-sway", 2) else {
        return;
    };
    let server = pulse::Server::start(&session.runtime_dir().join("pulse"));
    let file = session.runtime_dir().join("bar.toml");
    fs::write(&file, config("")).unwrap();
    let address = server.address();
    let mut bar = Reaper(session.bar_with_env(
        &["--config", file.to_str().unwrap(), "--center", "volume"],
        &[("PULSE_SERVER", address.as_str())],
    ));
    let names = |session: &Session| {
        let mut names: Vec<String> = session
            .sway_usable()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        names.sort();
        names
    };
    let outputs = names(&session);
    assert_eq!(outputs.len(), 2);
    // The popup's background is on screen under the module: the bar's
    // color where sway's backdrop is black.
    let popup_on = |session: &Session, name: &str| {
        let shot = session.screencopy(name);
        shot.at(shot.width / 2, HEIGHT + 2) == rgb(BAR)
    };
    session.wait_for(&mut bar.0, "the volume module shown", |session| {
        let shot = session.screencopy(&outputs[0]);
        (0..shot.width)
            .any(|x| shot.at(x, HEIGHT / 2) == rgb(FG))
            .then_some(())
    });
    let msg = |args: &[&str]| session.scootbar().arg("msg").args(args).output().unwrap();
    let opened = msg(&["invoke", "volume", "popup", "--output", &outputs[0]]);
    assert!(
        opened.status.success(),
        "{}",
        String::from_utf8_lossy(&opened.stderr)
    );
    session.wait_for(&mut bar.0, "the popup on sway", |session| {
        popup_on(session, &outputs[0]).then_some(())
    });
    assert!(!popup_on(&session, &outputs[1]));
    // Unplugged with the popup open: the bar lives, the other bar too.
    session.swaymsg(&["output", &outputs[0], "unplug"]);
    session.wait_for(&mut bar.0, "the output gone", |session| {
        (names(session).len() == 1).then_some(())
    });
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        bar.0.try_wait().unwrap().is_none(),
        "{}",
        session.bar_stderr()
    );
    let log = session.bar_stderr();
    assert!(!log.contains("error") && !log.contains("protocol"), "{log}");
    // The popup can be opened on the one that is left.
    let again = msg(&["invoke", "volume", "popup"]);
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    let left = names(&session).remove(0);
    session.wait_for(&mut bar.0, "the popup on the remaining output", |session| {
        popup_on(session, &left).then_some(())
    });
    drop(server);
}

/// The compositor fits the popup to the output: a module at the right end
/// puts a popup wider than the room to its right back on screen (sliding
/// along the bar), flush with the output's edge.
#[test]
fn at_the_right_edge_it_slides_back_on_screen() {
    let Some(mut rig) = Rig::start_placed("popup-edge", BINDING, &[], &["--right", "volume"])
    else {
        return;
    };
    let desktop = rig.shot().at(800, HEIGHT + 60);
    let out = rig.msg(&["invoke", "volume", "popup"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    rig.session
        .wait_for(&mut rig.bar.0, "the popup shown", |session| {
            (session.scoot_screenshot(1).at(1590, HEIGHT + 2) == rgb(BAR)).then_some(())
        });
    let shot = rig.shot();
    // 262 wide: its frame is the last column and the one 261 columns left of
    // it, and the pixel beyond that is the desktop.
    assert_eq!(shot.at(1599, 100), rgb(FRAME));
    assert_eq!(shot.at(1599 - 261, 100), rgb(FRAME));
    assert_eq!(shot.at(1599 - 262, 100), desktop);
    rig.alive();
    rig.clean();
}

/// A bar along the bottom opens its popup upward, anchored to the bar's top.
#[test]
fn a_bottom_bar_opens_it_above() {
    let Some(mut rig) = Rig::start_placed(
        "popup-bottom",
        BINDING,
        &[],
        &["--center", "volume", "--edge", "bottom"],
    ) else {
        return;
    };
    let out = rig.msg(&["invoke", "volume", "popup"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The bar is rows 960..1000, the popup (124 tall) ends where it starts.
    rig.session
        .wait_for(&mut rig.bar.0, "the popup above the bar", |session| {
            (session.scoot_screenshot(1).at(800, 960 - 3) == rgb(BAR)).then_some(())
        });
    let shot = rig.shot();
    assert_eq!(shot.at(800, 959), rgb(FRAME), "the popup's bottom frame");
    assert_eq!(shot.at(800, 960 - 124), rgb(FRAME), "its top frame");
    assert_ne!(shot.at(800, 960 - 125), rgb(FRAME));
    rig.alive();
}

/// A click on sway: a virtual pointer gives a headless sway the pointer it
/// lacks, and its clicks carry real serials. Opened by the press it grabs,
/// stays open through the release, closes on a press on the module again and
/// on a click outside it (the compositor's `popup_done`).
///
/// What this does **not** show is that the serial is the right one: wlroots
/// does not validate an `xdg_popup` grab's serial (changing the one sent to a
/// bogus number left this test passing, measured), so the press-time open is
/// checked here for the grab and the dismissal, not for the serial.
#[test]
fn on_sway_a_click_opens_it_with_a_grab_and_outside_closes_it() {
    let Some(session) = Session::sway(&common::scootbar_bin(), "popup-sway-click", 1) else {
        return;
    };
    let server = pulse::Server::start(&session.runtime_dir().join("pulse"));
    let file = session.runtime_dir().join("bar.toml");
    fs::write(&file, config(BINDING)).unwrap();
    let address = server.address();
    let mut bar = Reaper(session.bar_with_env(
        &["--config", file.to_str().unwrap(), "--center", "volume"],
        &[("PULSE_SERVER", address.as_str()), ("WAYLAND_DEBUG", "1")],
    ));
    let name = session.sway_usable().remove(0).0;
    session.wait_for(&mut bar.0, "the volume module shown", |session| {
        let shot = session.screencopy(&name);
        (0..shot.width)
            .any(|x| shot.at(x, HEIGHT / 2) == rgb(FG))
            .then_some(())
    });
    let (width, height) = {
        let shot = session.screencopy(&name);
        (shot.width, shot.height)
    };
    let popup_on = |session: &Session| {
        let shot = session.screencopy(&name);
        shot.at(shot.width / 2, HEIGHT + 2) == rgb(BAR)
    };
    let mut pointer = vpointer::VirtualPointer::new(&session.wayland_socket(), (width, height));
    // The device gives the seat its pointer capability, and the bar takes a
    // `wl_pointer` when it hears so: moving before that is an `enter` it
    // never gets.
    session.wait_for(&mut bar.0, "the bar to take the pointer", |session| {
        session.bar_stderr().contains(".get_pointer(").then_some(())
    });
    let module = (width / 2, HEIGHT / 2);
    pointer.move_to(module.0, module.1);
    // The press opens it, with the button still held.
    pointer.button(true);
    session.wait_for(&mut bar.0, "the popup on the press", |session| {
        popup_on(session).then_some(())
    });
    pointer.button(false);
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        popup_on(&session),
        "wlroots dismissed the grab: popup_done in the trace? {}",
        session.bar_stderr().contains("popup_done")
    );
    let log = session.bar_stderr();
    assert!(log.contains(".grab("), "{log}");
    assert!(!log.contains("popup_done"), "{log}");
    // A press on the module again closes it (the toggle), and the release
    // does not open it again.
    pointer.button(true);
    session.wait_for(
        &mut bar.0,
        "the popup closed by a second press",
        |session| (!popup_on(session)).then_some(()),
    );
    pointer.button(false);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!popup_on(&session));
    // Open once more and click outside it: the compositor dismisses it.
    pointer.button(true);
    session.wait_for(&mut bar.0, "the popup shown again", |session| {
        popup_on(session).then_some(())
    });
    pointer.button(false);
    pointer.move_to(width / 2, height / 2 + 200);
    pointer.button(true);
    session.wait_for(
        &mut bar.0,
        "the popup closed by a click outside",
        |session| (!popup_on(session)).then_some(()),
    );
    pointer.button(false);
    assert!(
        bar.0.try_wait().unwrap().is_none(),
        "{}",
        session.bar_stderr()
    );
    drop(server);
}

/// A shadowless popup with a long spring entrance: the default `shadow =
/// "none"` keeps the motion room above the popup (B1), so a mid-flight frame
/// differs from rest and the input region follows every frame.
mod shadowless_motion {
    use super::*;

    /// Extra `[bar]` keys: a 1000 ms spring (the default shadow, `none`).
    const MOTION: &str = "motion = \"spring\"\nmotion-duration-ms = 1000\nmotion-bounce = 0.6\n";

    /// The popup is up when its slider is drawn: with motion room the pixel
    /// just under the bar (`HEIGHT + 2`) is transparent room, so the plain
    /// `popup_shown` check reads false while it is open.
    fn visible(rig: &Rig) -> bool {
        Slider::find(&rig.shot()).is_some()
    }

    fn wait_visible(rig: &mut Rig, shown: bool, what: &str) {
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            if visible(rig) == shown {
                return;
            }
            if std::time::Instant::now() > deadline {
                rig.save("failure");
                panic!("never {what}; scootbar said: {}", rig.session.bar_stderr());
            }
            rig.alive();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// `set_input_region` requests in the protocol trace.
    fn input_regions(rig: &Rig) -> usize {
        rig.session.bar_stderr().matches("set_input_region").count()
    }

    #[test]
    fn a_shadowless_entrance_keeps_its_room_and_updates_per_frame() {
        let Some(mut rig) = Rig::start_with_bar(
            "popup-motion-shadowless",
            MOTION,
            BINDING,
            &[("WAYLAND_DEBUG", "1")],
        ) else {
            return;
        };
        let before = input_regions(&rig);
        rig.click(MODULE);
        // The popup is up: its slider is drawn on the first frame.
        rig.session
            .wait_for(&mut rig.bar.0, "the slider drawn", |session| {
                Slider::find(&session.scoot_screenshot(1)).map(|_| ())
            });
        // Past the entrance: settled at rest.
        std::thread::sleep(Duration::from_millis(1500));
        let rest = rig.shot();
        rig.save("popup-motion-rest");
        assert!(visible(&rig), "the popup is still up at rest");
        // The rest origin keeps the motion room even without a shadow: the
        // rows right under the bar are the desktop showing through the
        // transparent room, not the popup's frame (a frame flush under the bar
        // would clamp every upward slide to the surface edge). The gap holds in
        // every frame, so this needs no mid-flight timing. Headless screenshots
        // alias to the first presented frame, so the trace below carries the
        // per-frame proof.
        let desk = rest.at(100, 500);
        assert_ne!(desk, rgb(BAR), "the desktop sample is the bar");
        for y in HEIGHT..HEIGHT + 4 {
            assert_eq!(
                rest.at(800, y),
                desk,
                "no motion room above the shadowless popup at row {y}"
            );
        }
        // The region followed every frame: the build's send plus frame
        // updates (at rest the same origin sends nothing anew). An origin stuck
        // at (0, 0) sends only the build's one.
        let after = input_regions(&rig);
        assert!(
            after - before >= 3,
            "the region never followed the slide: {} sends",
            after - before
        );
        rig.alive();
        // Closing still works after a full entrance.
        rig.click(MODULE);
        wait_visible(&mut rig, false, "the popup closed by a second click");
        rig.alive();
        rig.clean();
    }

    #[test]
    fn a_mid_entrance_dismissal_closes_at_once_with_nothing_stranded() {
        let Some(mut rig) = Rig::start_with_bar("popup-motion-dismiss", MOTION, BINDING, &[])
        else {
            return;
        };
        // Escape mid-flight (the slider is drawn on the first frame, well
        // inside the 1000 ms entrance).
        rig.click(MODULE);
        rig.session
            .wait_for(&mut rig.bar.0, "the slider drawn", |session| {
                Slider::find(&session.scoot_screenshot(1)).map(|_| ())
            });
        rig.key("Escape");
        wait_visible(&mut rig, false, "the popup closed by mid-entrance Escape");
        rig.alive();
        // And a click outside mid-flight: open again, dismiss at once.
        rig.click(MODULE);
        rig.session
            .wait_for(&mut rig.bar.0, "the slider drawn", |session| {
                Slider::find(&session.scoot_screenshot(1)).map(|_| ())
            });
        rig.click((200, 600));
        wait_visible(
            &mut rig,
            false,
            "the popup closed by a mid-entrance click outside",
        );
        rig.alive();
        // Nothing stranded: it opens and closes again, with no error.
        rig.click(MODULE);
        rig.session
            .wait_for(&mut rig.bar.0, "the slider drawn", |session| {
                Slider::find(&session.scoot_screenshot(1)).map(|_| ())
            });
        assert!(visible(&rig));
        rig.click(MODULE);
        wait_visible(&mut rig, false, "the popup closed by a second click");
        rig.alive();
        rig.clean();
    }
}

/// A state ladder (what a look's `[state]` renders, here written by hand)
/// on a live compositor: reloaded into the bar, the popup's frame is the
/// hairline tint blended over its fill, the first row inside it is lit,
/// and the keyboard cursor's row is the hover tint over the fill, all
/// read back from scoot's screenshot.
#[test]
fn a_state_ladder_draws_the_hairline_the_lit_edge_and_the_hover_fill() {
    // Translucent tints, as a look renders them: white at 0x40, 0x30
    // and 0x20 out of 255, blended over the popup's `BAR` fill.
    const HAIRLINE_TINT: &str = "#ffffff40";
    const HIGHLIGHT_TINT: &str = "#ffffff30";
    const HOVER_TINT: &str = "#ffffff20";
    // What each reads as over `BAR` (#102030), by `Canvas::blend`'s
    // rounding: (c × (255 − a) + 255 × a + 127) / 255 per channel.
    const HAIRLINE: &str = "#4c5864";
    const HIGHLIGHT: &str = "#3d4a57";
    const HOVER: &str = "#2e3c4a";
    let Some(mut rig) = Rig::start("popup-ladder") else {
        return;
    };
    let ladder = format!(
        "hairline = \"{HAIRLINE_TINT}\"\nhighlight = \"{HIGHLIGHT_TINT}\"\nstate-hover = \"{HOVER_TINT}\"\n"
    );
    // A square popup (`popup-radius = 0`; unset it takes the shared
    // radius 8 under this square bar), so the frame's corner rows hold
    // straight edges for the probes below.
    fs::write(
        &rig.file,
        config_bar("popup-radius = 0\n", BINDING).replace("[volume]", &format!("{ladder}[volume]")),
    )
    .unwrap();
    assert!(rig.msg(&["reload"]).status.success());
    rig.click(MODULE);
    rig.wait_popup(true, "the popup shown");
    rig.session
        .wait_for(&mut rig.bar.0, "the hairline frame", |session| {
            (session.scoot_screenshot(1).at(MODULE.0, HEIGHT) == rgb(HAIRLINE)).then_some(())
        });
    let shot = rig.shot();
    assert_eq!(shot.at(MODULE.0, HEIGHT + 1), rgb(HIGHLIGHT), "the lit row");
    assert_eq!(shot.at(MODULE.0, HEIGHT + 2), rgb(BAR), "the fill below it");
    // The popup's right frame column, found along the fill's row.
    let right = (MODULE.0..1600)
        .take_while(|&x| shot.at(x, HEIGHT + 2) == rgb(BAR))
        .last()
        .unwrap()
        + 1;
    assert_eq!(shot.at(right, HEIGHT + 20), rgb(HAIRLINE), "the side frame");
    // The keyboard cursor onto the first button: its row turns the hover
    // fill, a rounded shape inset from the frame (so not at its edge).
    rig.key("Down");
    let hovered = rig
        .session
        .wait_for(&mut rig.bar.0, "the hovered row", |session| {
            let shot = session.scoot_screenshot(1);
            (HEIGHT..HEIGHT + 200).find(|&y| shot.at(right - 12, y) == rgb(HOVER))
        });
    rig.save("popup-ladder");
    let shot = rig.shot();
    assert_ne!(
        shot.at(right - 2, hovered),
        rgb(HOVER),
        "inset from the frame"
    );
    // No legacy `dim` band anywhere along the frame's inside.
    assert!((HEIGHT..HEIGHT + 200).all(|y| shot.at(right - 2, y) != rgb(DIM)));
    rig.alive();
    rig.clean();
}
