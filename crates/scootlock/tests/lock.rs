//! scootlock against a headless scoot: it locks every output, unlocks on
//! the right password only, and leaves the session locked whatever
//! happens to it (a wrong password, SIGKILL in the middle of a check,
//! SIGTERM, a refused lock).
//!
//! The locker runs as a child process: this test binary re-executed into
//! its own `child` test, which calls `scootlock::run_with` with an
//! authenticator defined **here**, in the test executable. The shipped
//! binary cannot run these authenticators: they are not in the crate,
//! `main` builds PAM only, and nothing reads a variable or flag to pick
//! one. `SCOOTLOCK_CHILD` is read by this test binary alone.
//!
//! Without a `scoot` binary beside the locker (build `-p scoot`) the
//! tests skip; `SCOOTLOCK_REQUIRE_SCOOT=1` makes that a failure.

use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use scootui::test_support::{ClockWatch, PATIENCE, Reaper, Session, wait_exit};

const REQUIRE: &str = "SCOOTLOCK_REQUIRE_SCOOT";

mod common;

use common::wait;

/// The re-executed locker (`common::child`). A no-op in a normal run.
#[test]
fn child() {
    common::child();
}

fn session(tag: &str, outputs: u32) -> Option<Session> {
    Session::scoot_requiring(
        Path::new(env!("CARGO_BIN_EXE_scootlock")),
        tag,
        outputs,
        "",
        REQUIRE,
    )
}

/// Start a locker in `mode` against `session`.
fn locker(session: &Session, mode: &str) -> Child {
    locker_command(session, mode).spawn().unwrap()
}

/// The command [`locker`] runs, to add to.
fn locker_command(session: &Session, mode: &str) -> Command {
    let exe = std::env::current_exe().unwrap();
    let mut command: Command = session.scratch.command(&exe);
    command
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("SCOOTLOCK_CHILD", mode)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            common::no_session_bus(&session.scratch.0),
        )
        .env("SCOOTLOCK_CHILD_FONT", session.scratch.font())
        .env(common::KEEP_TYPED, "1")
        .stdout(Stdio::null())
        .stderr(
            std::fs::File::create(session.scratch.0.join(format!(
                "locker-{}.log",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            )))
            .unwrap(),
        );
    command
}

fn locked(session: &Session) -> bool {
    session.scoot_ipc(r#"{"type":"locked"}"#)["locked"] == true
}

fn ipc_ok(session: &Session, request: &str) {
    let reply = session.scoot_ipc(request);
    assert_eq!(reply["type"], "ok", "{request}: {reply}");
}

fn type_text(session: &Session, text: &str) {
    ipc_ok(
        session,
        &format!(
            r#"{{"type":"type","text":{}}}"#,
            serde_json::to_string(text).unwrap()
        ),
    );
}

fn key(session: &Session, keys: &str) {
    ipc_ok(session, &format!(r#"{{"type":"key","keys":"{keys}"}}"#));
}

/// The lock screen's flat background (the built-in look, afterglow's
/// `background`; the scrim over it is the same color).
const LOCK_BG: [u8; 3] = [0x14, 0x16, 0x15];
const ABANDONED: [u8; 3] = [255, 0, 0];
/// Afterglow's `accent` and `urgent`.
const ACCENT: [u8; 3] = [0xfd, 0x8c, 0x60];
const URGENT: [u8; 3] = [0xff, 0x5f, 0x6d];

/// A pixel on the field's ring halfway along, on the harness's 1600x1000
/// output: the kit's 2 px ring sits 2 px outside the field, which lifts
/// 4 px while it is active.
fn ring_probe() -> (u32, u32) {
    ring_probe_on(scootlock::layout::Side::Left)
}

/// [`ring_probe`] with the text column on `side`.
fn ring_probe_on(side: scootlock::layout::Side) -> (u32, u32) {
    let layout = scootlock::layout::layout(1600, 1000, 1, side, true);
    let field = layout.card.unwrap().field;
    (field.x + field.w / 2, field.y - 4 - 2 - 1)
}

/// Wait until output `id`'s corner shows `rgb`.
fn wait_corner(session: &Session, id: u64, rgb: [u8; 3], what: &str) {
    wait(what, || session.scoot_screenshot(id).at(2, 2) == rgb);
}

/// Wait until the locker has drawn its card on some output (pixels
/// that are neither the plain backdrop nor the compositor's black).
fn wait_drawn(session: &Session, outputs: u64) {
    for id in 1..=outputs {
        wait_corner(
            session,
            id,
            LOCK_BG,
            "the lock screen drawn on every output",
        );
    }
}

#[test]
fn it_locks_every_output_and_only_the_right_password_unlocks() {
    let Some(session) = session("every", 2) else {
        return;
    };
    let before = session.scoot_screenshot(1).at(2, 2);
    assert_ne!(before, LOCK_BG, "the desktop must differ from the lock");
    let mut child = Reaper(locker(&session, "password:hunter2"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 2);
    // Typing lights the field's ring with the look's accent; a wrong
    // password turns it `urgent`, and the session stays locked.
    let (x, y) = ring_probe();
    type_text(&session, "nope");
    wait("the accent ring", || {
        session.scoot_screenshot(1).at(x, y) == ACCENT
    });
    key(&session, "Return");
    wait("the failure ring", || {
        session.scoot_screenshot(1).at(x, y) == URGENT
    });
    assert!(locked(&session));
    assert!(child.0.try_wait().unwrap().is_none(), "the locker exited");
    // Escape clears whatever was typed after; the right password unlocks.
    type_text(&session, "garbage");
    key(&session, "Escape");
    type_text(&session, "hunter2");
    key(&session, "Return");
    let status = wait_exit(&mut child.0);
    assert_eq!(status.code(), Some(0));
    assert!(!locked(&session));
}

#[test]
fn a_sigkill_in_the_middle_of_a_check_leaves_the_session_locked() {
    let Some(session) = session("kill", 2) else {
        return;
    };
    let marker = session.scratch.0.join("checking");
    let child = locker(&session, &format!("block:{}", marker.display()));
    let pid = child.id();
    let mut child = Reaper(child);
    wait("locked", || locked(&session));
    wait_drawn(&session, 2);
    type_text(&session, "hunter2");
    key(&session, "Return");
    wait("the check to start", || marker.is_file());
    // The auth thread is inside the check: kill the whole process.
    rustix::process::kill_process(
        rustix::process::Pid::from_raw(pid as i32).unwrap(),
        rustix::process::Signal::KILL,
    )
    .unwrap();
    let status = wait_exit(&mut child.0);
    assert_eq!(status.code(), None, "killed by a signal");
    assert!(locked(&session), "a dead locker unlocked the session");
    wait_corner(
        &session,
        1,
        ABANDONED,
        "the abandoned-lock screen on output 1",
    );
    wait_corner(
        &session,
        2,
        ABANDONED,
        "the abandoned-lock screen on output 2",
    );
    assert!(locked(&session));
    // A fresh locker takes the abandoned lock over and can unlock it.
    let mut fresh = Reaper(locker(&session, "password:again"));
    wait_drawn(&session, 2);
    assert!(locked(&session));
    type_text(&session, "again");
    key(&session, "Return");
    assert_eq!(wait_exit(&mut fresh.0).code(), Some(0));
    assert!(!locked(&session));
}

#[test]
fn a_sigterm_leaves_the_session_locked() {
    let Some(session) = session("term", 1) else {
        return;
    };
    let child = locker(&session, "password:x");
    let pid = child.id();
    let mut child = Reaper(child);
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    type_text(&session, "half");
    rustix::process::kill_process(
        rustix::process::Pid::from_raw(pid as i32).unwrap(),
        rustix::process::Signal::TERM,
    )
    .unwrap();
    let status = wait_exit(&mut child.0);
    assert_ne!(status.code(), Some(0));
    assert!(locked(&session));
    wait_corner(&session, 1, ABANDONED, "the abandoned-lock screen");
}

#[test]
fn a_second_locker_is_refused_and_never_unlocks() {
    let Some(session) = session("second", 1) else {
        return;
    };
    let mut first = Reaper(locker(&session, "password:one"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    let mut second = Reaper(locker(&session, "password:two"));
    let status = wait_exit(&mut second.0);
    assert_eq!(status.code(), Some(3), "refused");
    assert!(locked(&session));
    assert!(first.0.try_wait().unwrap().is_none());
    // The first still owns it.
    type_text(&session, "one");
    key(&session, "Return");
    assert_eq!(wait_exit(&mut first.0).code(), Some(0));
    assert!(!locked(&session));
}

#[test]
fn backoff_ignores_enter_after_three_wrong_passwords() {
    let Some(session) = session("backoff", 1) else {
        return;
    };
    let mut child = Reaper(locker(&session, "password:right"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    for _ in 0..3 {
        type_text(&session, "wrong");
        key(&session, "Return");
        std::thread::sleep(Duration::from_millis(150));
    }
    // Inside the 2 s lockout: the right password is not checked.
    type_text(&session, "right");
    key(&session, "Return");
    std::thread::sleep(Duration::from_millis(300));
    assert!(locked(&session));
    assert!(child.0.try_wait().unwrap().is_none());
    // After it, Enter checks what is in the field (typing was kept).
    std::thread::sleep(Duration::from_millis(2000));
    key(&session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
    assert!(!locked(&session));
}

/// The directory of the PAM modules beside the libpam this test process
/// loaded (the locker links the same one).
fn pam_module_dir() -> Option<PathBuf> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    let lib = maps
        .lines()
        .filter_map(|line| line.split_whitespace().nth(5))
        .find(|path| path.contains("libpam.so"))?;
    let dir = Path::new(lib).parent()?.join("security");
    dir.join("pam_exec.so").is_file().then_some(dir)
}

fn bash() -> Option<PathBuf> {
    ["/bin/bash", "/usr/bin/bash"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .or_else(|| {
            std::env::split_paths(&std::env::var_os("PATH")?)
                .map(|d| d.join("bash"))
                .find(|p| p.is_file())
        })
}

/// The whole real path: keys → the field → the worker → a real PAM
/// transaction whose `pam_exec expose_authtok` module asks for the
/// password through scootlock's conversation and checks it in a script.
#[test]
fn a_real_pam_transaction_unlocks_on_the_right_password_only() {
    let (Some(modules), Some(bash)) = (pam_module_dir(), bash()) else {
        assert!(
            std::env::var_os("SCOOTLOCK_REQUIRE_PAM").is_none(),
            "SCOOTLOCK_REQUIRE_PAM is set but there are no PAM modules or no bash"
        );
        eprintln!("skipped -- no PAM modules beside libpam, or no bash");
        return;
    };
    let Some(session) = session("pam", 1) else {
        return;
    };
    let dir = session.scratch.0.join("pam.d");
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("check.sh");
    scoot_rt::test_support::write_executable(
        &script,
        format!(
            "#!{}\nIFS= read -r -d '' pw\n[ \"$pw\" = 'correct horse' ]\n",
            bash.display()
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("test"),
        format!(
            "auth required {m}/pam_exec.so expose_authtok quiet {s}\n\
             account required {m}/pam_permit.so\n",
            m = modules.display(),
            s = script.display()
        ),
    )
    .unwrap();
    let mut child = Reaper(locker(&session, &format!("pam:{}", dir.display())));
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    type_text(&session, "correct hors");
    key(&session, "Return");
    std::thread::sleep(Duration::from_millis(500));
    assert!(locked(&session));
    assert!(child.0.try_wait().unwrap().is_none());
    type_text(&session, "correct horse");
    key(&session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
    assert!(!locked(&session));
}

#[test]
fn a_locked_idle_locker_does_not_wake() {
    let Some(session) = session("idle", 2) else {
        return;
    };
    let child = locker(&session, "password:x");
    let pid = child.id();
    let _child = Reaper(child);
    wait("locked", || locked(&session));
    wait_drawn(&session, 2);
    // The clock wakes the locker at every minute boundary: the timer,
    // then each output's buffer release and frame callback, in as many
    // wakeups as the compositor's replies are spread over. Its timer also
    // wakes it when the wall clock is set. Nothing else may. A window
    // that either falls in proves nothing, so it is measured again; both
    // are watched from before the settle, so one that lands while
    // settling is retried too. Three tries, because a set and the next
    // boundary can be seconds apart and spoil one each.
    for _ in 0..3 {
        let minute = wall_minute();
        let clock = ClockWatch::start();
        settle_wakeups(pid);
        let before = scootui::test_support::wakeups(pid);
        std::thread::sleep(Duration::from_secs(3));
        let after = scootui::test_support::wakeups(pid);
        if !clock.was_set() && wall_minute() == minute {
            assert_eq!(after, before, "{} wakeups in 3 s idle", after - before);
            return;
        }
    }
    panic!("three idle windows in a row crossed a minute boundary or a clock set");
}

/// How long the wakeup count must stand still to call a locker idle.
const QUIET: Duration = Duration::from_secs(1);

/// Wait until `pid`'s wakeup count has not moved for [`QUIET`]: the
/// startup frames' callbacks and releases (the card is drawn again once
/// `locked` and the keyboard focus arrive, after the first frame the
/// screenshot sees) land late on a loaded machine. A locker that never
/// goes quiet fails here.
fn settle_wakeups(pid: u32) {
    let deadline = Instant::now() + PATIENCE;
    let mut last = scootui::test_support::wakeups(pid);
    let mut quiet_since = Instant::now();
    while quiet_since.elapsed() < QUIET {
        assert!(
            Instant::now() < deadline,
            "the locker never went {QUIET:?} without waking"
        );
        std::thread::sleep(Duration::from_millis(50));
        let now = scootui::test_support::wakeups(pid);
        if now != last {
            last = now;
            quiet_since = Instant::now();
        }
    }
}

/// The wall clock's minute (the locker's clock timer is `CLOCK_REALTIME`).
fn wall_minute() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 60
}

/// The shipped binary authenticates through PAM only: `main` calls
/// `scootlock::run`, never `run_with` (the tests' entry). CI greps the
/// same; this keeps it true locally too.
#[test]
fn the_binary_calls_the_pam_entry_only() {
    let main =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs")).unwrap();
    assert!(!main.contains("run_with"), "main.rs must not call run_with");
    assert!(
        main.contains("scootlock::run("),
        "main.rs must call scootlock::run"
    );
    assert!(
        main.contains("idle_clear: None"),
        "main.rs must leave the idle wipe as it is"
    );
}

/// A password typed and walked away from is wiped 10 s after the last
/// key, not before and not much after: Enter then checks nothing, and the
/// session stays locked.
///
/// Both bounds are read so that a busy machine cannot fail a locker that
/// wipes on time. Before: the compositor's own record of commits, which
/// screenshot latency does not blur. After: Enter, as the user would press
/// it, a little earlier than a late wipe could land.
#[test]
fn a_half_typed_password_is_wiped_after_ten_idle_seconds() {
    let Some(session) = session("idleclear", 1) else {
        return;
    };
    let mut command = locker_command(&session, "password:right");
    command.env_remove(common::KEEP_TYPED);
    let mut child = Reaper(command.spawn().unwrap());
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    let empty = field_pixels(&session);
    // The clock redraws on the minute, and a commit in the window below
    // would read as an early wipe: start well clear of a boundary.
    clear_of_a_minute_boundary(Duration::from_secs(25));
    quiet_for(&session, Duration::from_millis(300));
    // Before the first key: the locker cannot take one earlier, so its
    // wipe is due no sooner than 10 s from here.
    let typing = Instant::now();
    type_text(&session, "right");
    // After the last key went out.
    let typed = Instant::now();
    quiet_for(&session, Duration::from_millis(300));
    assert!(field_pixels(&session) != empty, "the typed password shown");
    // Not early: nothing commits from here until 9.6 s after the first key.
    // A wipe is a commit (the field is drawn empty), and a commit inside
    // the window delays its answer by however far into the window it
    // landed. `LATE_ANSWER` is the compositor's slack in answering.
    const LATE_ANSWER: Duration = Duration::from_millis(500);
    let window = (typing + Duration::from_millis(9_600)).saturating_duration_since(Instant::now());
    let waited = quiet_for(&session, window);
    assert!(
        waited < window + LATE_ANSWER,
        "the screen changed within 9.6 s of the first key: a {window:?} quiet window took {waited:?}"
    );
    // Not late: Enter 10.5 s after the last key finds the field wiped. A
    // wipe 0.8 s late would still hold the password, and Enter would
    // unlock with it.
    std::thread::sleep(
        (typed + Duration::from_millis(10_500)).saturating_duration_since(Instant::now()),
    );
    key(&session, "Return");
    std::thread::sleep(Duration::from_millis(400));
    assert!(locked(&session), "a wiped field unlocked");
    assert!(
        field_pixels(&session) == empty,
        "the wiped field drawn empty"
    );
    assert!(child.0.try_wait().unwrap().is_none());
    type_text(&session, "right");
    key(&session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
}

/// Waits until the compositor has seen no commit for `quiet` since this
/// call: how long that took, by the compositor's own clock.
fn quiet_for(session: &Session, quiet: Duration) -> Duration {
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"wait_idle","quiet_ms":{},"timeout_ms":{}}}"#,
        quiet.as_millis(),
        (quiet + PATIENCE).as_millis()
    ));
    assert_eq!(reply["type"], "idle", "{reply}");
    Duration::from_millis(reply["waited_ms"].as_u64().unwrap())
}

/// Returns once the next minute boundary is at least `room` away,
/// waiting past the one ahead (and a second for its redraw) if it is
/// nearer.
fn clear_of_a_minute_boundary(room: Duration) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let into = Duration::from_millis((now.as_millis() % 60_000) as u64);
    let left = Duration::from_secs(60) - into;
    if left < room {
        std::thread::sleep(left + Duration::from_secs(1));
    }
}

/// The calling user's login: whose picture the locker reads.
fn login() -> Vec<u8> {
    scootlock::sys::passwd::lookup(rustix::process::getuid().as_raw())
        .unwrap()
        .login
        .into_bytes()
}

/// A `side` x `side` PNG of one color.
fn solid_png(side: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, side, side);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&rgb.repeat((side * side) as usize))
        .unwrap();
    writer.finish().unwrap();
    out
}

/// Lock with `icons` as the picture directory, wait for the card, read
/// the pixel at `probe` on output 1, then unlock.
fn avatar_pixel(session: &Session, icons: &Path, probe: (u32, u32)) -> [u8; 3] {
    let mut command = locker_command(session, "password:hunter2");
    command.env("SCOOTLOCK_CHILD_ICONS", icons);
    let mut child = Reaper(command.spawn().unwrap());
    wait("locked", || locked(session));
    wait_drawn(session, 1);
    // The card arrives with the keyboard's focus: wait for its ring.
    let (x, y) = ring_probe();
    type_text(session, "x");
    wait("the card", || {
        session.scoot_screenshot(1).at(x, y) == ACCENT
    });
    let pixel = session.scoot_screenshot(1).at(probe.0, probe.1);
    key(session, "Escape");
    type_text(session, "hunter2");
    key(session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
    pixel
}

#[test]
fn the_avatar_shows_the_users_picture_and_a_bad_one_never_stops_the_lock() {
    let Some(session) = session("avatar", 1) else {
        return;
    };
    let card = scootlock::layout::layout(1600, 1000, 1, scootlock::layout::Side::Left, true)
        .card
        .unwrap();
    let centre = (
        card.avatar.x + card.avatar.w / 2,
        card.avatar.y + card.avatar.h / 2,
    );
    let icons = session.scratch.0.join("icons");
    std::fs::create_dir_all(&icons).unwrap();
    let file = icons.join(std::ffi::OsStr::from_bytes(&login()));
    // A picture: the avatar shows it.
    std::fs::write(&file, solid_png(48, [0, 0, 255])).unwrap();
    assert_eq!(avatar_pixel(&session, &icons, centre), [0, 0, 255]);
    // A corrupt one: the lock still happens, and the tile shows.
    std::fs::write(&file, b"\x89PNG\r\n\x1a\nnot really").unwrap();
    let tile = avatar_pixel(&session, &icons, (centre.0, card.avatar.y + 4));
    assert_ne!(tile, [0, 0, 255]);
    assert_ne!(tile, LOCK_BG, "an avatar was drawn");
}

#[test]
fn the_looks_text_side_moves_the_card_to_that_side() {
    let Some(session) = session("side", 1) else {
        return;
    };
    // A greeter fragment as `scoot look apply` writes it for a look whose
    // subject is on the left.
    let state = session.scratch.0.join("look-state");
    std::fs::create_dir_all(state.join("look")).unwrap();
    std::fs::write(
        state.join("look").join("greet.toml"),
        "text-side = \"right\"\nmotion = \"spring\"\n",
    )
    .unwrap();
    let (right, left) = (
        ring_probe_on(scootlock::layout::Side::Right),
        ring_probe_on(scootlock::layout::Side::Left),
    );
    assert_ne!(right, left, "the probes must tell the sides apart");
    let mut command = locker_command(&session, "password:hunter2");
    command.env("SCOOT_LOOK_STATE", &state);
    let mut child = Reaper(command.spawn().unwrap());
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    type_text(&session, "x");
    wait("the field's ring on the right", || {
        session.scoot_screenshot(1).at(right.0, right.1) == ACCENT
    });
    assert_ne!(
        session.scoot_screenshot(1).at(left.0, left.1),
        ACCENT,
        "a ring where the left-hand field would be"
    );
    key(&session, "Escape");
    type_text(&session, "hunter2");
    key(&session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
}

/// The field's pixels on output 1 of the harness, on the left.
fn field_pixels(session: &Session) -> Vec<[u8; 3]> {
    let field = scootlock::layout::layout(1600, 1000, 1, scootlock::layout::Side::Left, true)
        .card
        .unwrap()
        .field;
    let shot = session.scoot_screenshot(1);
    let mut pixels = Vec::with_capacity((field.w * field.h) as usize);
    for y in field.y..field.bottom() {
        for x in field.x..field.right() {
            pixels.push(shot.at(x, y));
        }
    }
    pixels
}

/// Holds a check open past the spinner's delay, then shoots the field
/// five times 110 ms apart: how many distinct pictures it showed.
fn pictures_while_checking(state: Option<&str>) -> Option<usize> {
    let session = session("spin", 1)?;
    let marker = session.scratch.0.join("checking");
    let mut command = locker_command(&session, &format!("block:{}", marker.display()));
    if let Some(fragment) = state {
        let dir = session.scratch.0.join("look-state");
        std::fs::create_dir_all(dir.join("look")).unwrap();
        std::fs::write(dir.join("look").join("greet.toml"), fragment).unwrap();
        command.env("SCOOT_LOOK_STATE", &dir);
    }
    let _child = Reaper(command.spawn().unwrap());
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    type_text(&session, "hunter2");
    key(&session, "Return");
    wait("the check to start", || marker.is_file());
    std::thread::sleep(Duration::from_millis(500));
    let mut seen: Vec<Vec<[u8; 3]>> = Vec::new();
    for _ in 0..5 {
        let pixels = field_pixels(&session);
        if !seen.contains(&pixels) {
            seen.push(pixels);
        }
        std::thread::sleep(Duration::from_millis(110));
    }
    Some(seen.len())
}

#[test]
fn a_long_check_turns_the_spinner_on_screen() {
    let Some(pictures) = pictures_while_checking(None) else {
        return;
    };
    assert!(pictures >= 2, "the field never moved: {pictures} picture");
}

#[test]
fn a_look_without_motion_holds_the_field_still_while_checking() {
    let Some(pictures) = pictures_while_checking(Some("motion = \"none\"\n")) else {
        return;
    };
    assert_eq!(pictures, 1, "the field moved under reduced motion");
}

/// The pointer's x on output `id` of the harness's 1600 px wide outputs,
/// laid left to right: scoot gives the lock surface under the pointer the
/// keyboard when the lock goes up.
fn x_on_output(id: u32) -> u32 {
    (id - 1) * 1600 + 800
}

/// Wait until the field's ring is on output `on` and on no other of the
/// first `outputs`.
fn wait_field_only_on(session: &Session, on: u64, outputs: u64, what: &str) {
    wait_field_only_on_among(session, on, &(1..=outputs).collect::<Vec<_>>(), what);
}

/// [`wait_field_only_on`] over the outputs `ids` only (scoot refuses a
/// screenshot of a powered-off output).
fn wait_field_only_on_among(session: &Session, on: u64, ids: &[u64], what: &str) {
    let (x, y) = ring_probe();
    wait(what, || {
        ids.iter()
            .all(|&id| (session.scoot_screenshot(id).at(x, y) == ACCENT) == (id == on))
    });
}

/// Switch output `id`'s panel off or on, as an idle daemon does.
fn power(session: &Session, id: u64, on: bool) {
    ipc_ok(
        session,
        &format!(r#"{{"type":"output_power","output":{id},"powered":{on}}}"#),
    );
}

/// A locker for `--output NAME` (`None`: no `--output`).
fn locker_on(session: &Session, output: Option<&str>) -> Reaper {
    let mut command = locker_command(session, "password:hunter2");
    if let Some(output) = output {
        command.env("SCOOTLOCK_CHILD_OUTPUT", output);
    }
    Reaper(command.spawn().unwrap())
}

/// Clear the field, type the right password and expect the unlock.
fn unlock(session: &Session, child: &mut Reaper) {
    key(session, "Escape");
    type_text(session, "hunter2");
    key(session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
    assert!(!locked(session));
}

#[test]
fn the_named_output_holds_the_field_wherever_the_keyboard_is() {
    let Some(session) = session("named", 3) else {
        return;
    };
    // The keyboard goes to output 2's lock surface (the pointer is there);
    // the field goes to output 3, as named.
    ipc_ok(
        &session,
        &format!(
            r#"{{"type":"pointer_move","x":{},"y":500}}"#,
            x_on_output(2)
        ),
    );
    let mut child = locker_on(&session, Some("headless-3"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 3);
    // Typing on output 2's keyboard fills the field on output 3.
    type_text(&session, "x");
    wait_field_only_on(&session, 3, 3, "the field on output 3 only");
    unlock(&session, &mut child);
}

#[test]
fn an_output_name_that_matches_nothing_puts_the_field_on_the_keyboards_output() {
    let Some(session) = session("output", 2) else {
        return;
    };
    ipc_ok(
        &session,
        &format!(
            r#"{{"type":"pointer_move","x":{},"y":500}}"#,
            x_on_output(2)
        ),
    );
    // `--output NAME` for an output that is not there: the lock still
    // happens and the field is on the keyboard's output.
    let mut child = locker_on(&session, Some("no-such-output"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 2);
    type_text(&session, "x");
    wait_field_only_on(&session, 2, 2, "the field on the keyboard's output");
    unlock(&session, &mut child);
}

#[test]
fn without_a_name_the_field_follows_the_keyboard() {
    let Some(session) = session("nameless", 2) else {
        return;
    };
    ipc_ok(
        &session,
        &format!(
            r#"{{"type":"pointer_move","x":{},"y":500}}"#,
            x_on_output(2)
        ),
    );
    let mut child = locker_on(&session, None);
    wait("locked", || locked(&session));
    wait_drawn(&session, 2);
    type_text(&session, "x");
    wait_field_only_on(&session, 2, 2, "the field on the keyboard's output");
    unlock(&session, &mut child);
}

#[test]
fn a_named_output_that_is_off_puts_the_field_on_a_lit_one_until_it_comes_on() {
    let Some(session) = session("named-dark", 3) else {
        return;
    };
    // The pointer on output 2, and output 2's panel off before the lock:
    // naming it must not put the field where no one can see it.
    ipc_ok(
        &session,
        &format!(
            r#"{{"type":"pointer_move","x":{},"y":500}}"#,
            x_on_output(2)
        ),
    );
    power(&session, 2, false);
    let mut child = locker_on(&session, Some("headless-2"));
    wait("locked", || locked(&session));
    // The lit outputs show the lock screen (scoot refuses a screenshot of
    // the dark one) before a key goes in.
    for id in [1, 3] {
        wait_corner(&session, id, LOCK_BG, "the lock screen on a lit output");
    }
    type_text(&session, "x");
    wait_field_only_on_among(&session, 1, &[1, 3], "the field on the first lit output");
    // Output 2 comes back on: the field returns to it, still holding what
    // was typed (the ring shows only while the field has text).
    type_text(&session, "y");
    power(&session, 2, true);
    wait_field_only_on(&session, 2, 3, "the field back on the named output");
    unlock(&session, &mut child);
}

#[test]
fn powering_the_named_output_off_while_locked_moves_the_field_and_back() {
    let Some(session) = session("named-off", 3) else {
        return;
    };
    ipc_ok(
        &session,
        &format!(
            r#"{{"type":"pointer_move","x":{},"y":500}}"#,
            x_on_output(2)
        ),
    );
    let mut child = locker_on(&session, Some("headless-3"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 3);
    type_text(&session, "x");
    wait_field_only_on(&session, 3, 3, "the field on the named output");
    // Its panel goes off: the field comes to the keyboard's lit output 2.
    // (Each wait follows a fresh key, so the 10 s idle wipe cannot race a
    // slow machine.)
    power(&session, 3, false);
    type_text(&session, "y");
    wait_field_only_on_among(&session, 2, &[1, 2], "the field on the keyboard's output");
    // And back on: the field returns to output 3, still holding what was
    // typed (the ring shows only while the field has text).
    type_text(&session, "z");
    power(&session, 3, true);
    wait_field_only_on(&session, 3, 3, "the field back on the named output");
    assert!(locked(&session));
    unlock(&session, &mut child);
}

/// A FIFO the compositor reads as its test hotplug control (scoot's
/// `SCOOT_TEST_HOTPLUG`, debug builds): `+` plugs an output in, `-` takes
/// the newest away. Removed on drop.
struct Hotplug(PathBuf);

impl Hotplug {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "scootlock-hotplug-{}-{tag}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        rustix::fs::mknodat(
            rustix::fs::CWD,
            &path,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::from_raw_mode(0o600),
            0,
        )
        .unwrap();
        Self(path)
    }

    /// The session this control drives, or `None` to skip as [`session`].
    fn session(&self, tag: &str, outputs: u32) -> Option<Session> {
        Session::scoot_requiring_with_env(
            Path::new(env!("CARGO_BIN_EXE_scootlock")),
            tag,
            outputs,
            "",
            &[("SCOOT_TEST_HOTPLUG", self.0.to_str().unwrap())],
            REQUIRE,
        )
    }

    /// Send `bytes`, then wait until the compositor has `outputs` outputs.
    fn send(&self, session: &Session, bytes: &[u8], outputs: usize) {
        use std::io::Write;
        // The compositor holds the FIFO open for reading, so this never
        // blocks.
        std::fs::OpenOptions::new()
            .write(true)
            .open(&self.0)
            .unwrap()
            .write_all(bytes)
            .unwrap();
        wait("the outputs to change", || {
            session.scoot_ipc(r#"{"type":"outputs"}"#)["outputs"]
                .as_array()
                .is_some_and(|list| list.len() == outputs)
        });
    }
}

impl Drop for Hotplug {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn an_output_plugged_in_while_locked_gets_the_lock_screen() {
    let hotplug = Hotplug::new("plug");
    let Some(session) = hotplug.session("plug", 1) else {
        return;
    };
    let mut child = Reaper(locker(&session, "password:hunter2"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 1);
    hotplug.send(&session, b"+", 2);
    // The new output shows scootlock's own lock screen, not the
    // compositor's blank, and the session never unlocked on the way.
    wait_corner(&session, 2, LOCK_BG, "the lock screen on the new output");
    assert!(locked(&session));
    assert!(child.0.try_wait().unwrap().is_none(), "the locker exited");
    type_text(&session, "hunter2");
    key(&session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
    assert!(!locked(&session));
}

#[test]
fn unplugging_the_output_with_the_field_moves_it_and_the_lock_holds() {
    let hotplug = Hotplug::new("unplug");
    let Some(session) = hotplug.session("unplug", 2) else {
        return;
    };
    // The pointer on output 2 (right of output 1's 1600 px) when the lock
    // surfaces map: scoot gives that output's surface the keyboard, and
    // scootlock the field.
    ipc_ok(&session, r#"{"type":"pointer_move","x":2400,"y":500}"#);
    let mut child = Reaper(locker(&session, "password:hunter2"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 2);
    let (x, y) = ring_probe();
    type_text(&session, "x");
    wait("the field on output 2", || {
        session.scoot_screenshot(2).at(x, y) == ACCENT
    });
    // Output 2 goes: the field, with what was typed, comes to output 1.
    hotplug.send(&session, b"-", 1);
    wait("the field on output 1", || {
        session.scoot_screenshot(1).at(x, y) == ACCENT
    });
    assert!(locked(&session));
    assert!(child.0.try_wait().unwrap().is_none(), "the locker exited");
    // Plugged back in (a new output id): covered again.
    hotplug.send(&session, b"+", 2);
    wait_corner(
        &session,
        3,
        LOCK_BG,
        "the lock screen on the replugged output",
    );
    key(&session, "Escape");
    type_text(&session, "hunter2");
    key(&session, "Return");
    assert_eq!(wait_exit(&mut child.0).code(), Some(0));
    assert!(!locked(&session));
}

#[test]
fn unplugging_the_named_output_moves_the_field_to_the_keyboards_output() {
    let hotplug = Hotplug::new("unplug-named");
    let Some(session) = hotplug.session("unplug-named", 3) else {
        return;
    };
    ipc_ok(
        &session,
        &format!(
            r#"{{"type":"pointer_move","x":{},"y":500}}"#,
            x_on_output(2)
        ),
    );
    let mut child = locker_on(&session, Some("headless-3"));
    wait("locked", || locked(&session));
    wait_drawn(&session, 3);
    type_text(&session, "x");
    wait_field_only_on(&session, 3, 3, "the field on the named output");
    // The named output (the newest) goes: the field comes to the
    // keyboard's output 2, not the first output. Another key keeps the
    // half-typed password from its 10 s idle wipe on a slow machine.
    hotplug.send(&session, b"-", 2);
    type_text(&session, "y");
    wait_field_only_on(&session, 2, 2, "the field on the keyboard's output");
    assert!(locked(&session));
    assert!(child.0.try_wait().unwrap().is_none(), "the locker exited");
    unlock(&session, &mut child);
}
