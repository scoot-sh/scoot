//! The real login screen on a headless scoot, against the fake greetd: typed
//! at through scoot's own input injection, looked at through its
//! screenshots.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use scootui::test_support::{PATIENCE, Session};
use serde_json::Value;

use super::fake_greetd::{FakeGreetd, Pam};

const BIN: &str = env!("CARGO_BIN_EXE_scootgreet");

/// How long [`Desk::quiet`] gives a call made late by mistake to show up
/// before a check that it was never made. These checks used to follow a
/// screenshot of the settled screen, taken only to wait, and its
/// whole-output encode (about 1.1 s in the debug compositor) plus a 300 ms
/// sleep gave a late call about 1.4 s. They no longer pay for a picture
/// nobody looks at, so the window is spelled out here instead, and kept at
/// least that long.
pub const NEGATIVE_WINDOW: Duration = Duration::from_millis(1500);

pub struct Options<'a> {
    /// `greet.toml`.
    pub config: &'a str,
    /// The installed look's fragment.
    pub look: Option<&'a str>,
    pub outputs: u32,
    pub size: (u32, u32),
    /// The compositor's settings.
    pub scoot: &'a str,
    pub env: &'a [(&'a str, &'a str)],
    /// The machine's `/etc/passwd`, under the test's root.
    pub passwd: &'a str,
    /// What the screen remembers from before, if anything.
    pub state: Option<&'a str>,
    /// AccountsService pictures: each login's file.
    pub pictures: &'a [(&'a str, &'a [u8])],
    /// More sessions installed beside `scoot`: each id and its `Exec`.
    pub sessions: &'a [(&'a str, &'a str)],
    /// More still, each with a `Name` of its own: id, name and `Exec`.
    pub named_sessions: &'a [(&'a str, &'a str, &'a str)],
}

impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            config: "",
            look: None,
            outputs: 1,
            size: (1280, 800),
            scoot: "",
            env: &[],
            passwd: "",
            state: None,
            pictures: &[],
            sessions: &[],
            named_sessions: &[],
        }
    }
}

pub struct Desk {
    // Before the session: the screen goes first.
    pub greeter: Greeter,
    pub session: Session,
    pub greetd: FakeGreetd,
}

pub struct Greeter {
    child: Child,
    log: PathBuf,
    /// What it has written for the supervisor.
    signs: Arc<Mutex<Vec<u8>>>,
}

impl Drop for Greeter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Greeter {
    /// Starts `scootgreet greet` with `envs` and nothing else it could take
    /// from the machine.
    pub fn start(dir: &Path, envs: &[(&str, &std::ffi::OsStr)]) -> Self {
        Self::start_under(dir, &[], envs)
    }

    /// As [`Self::start`], run by `compositor` (a command that takes one).
    pub fn start_under(dir: &Path, compositor: &[&str], envs: &[(&str, &std::ffi::OsStr)]) -> Self {
        let log = dir.join("greeter.log");
        // The pipe as descriptor 3, the way the supervisor hands it on.
        let mut child = Command::new("/bin/sh")
            .args(["-c", "exec \"$@\" 3>&1 1>/dev/null", "sh"])
            .args(compositor)
            .args([BIN, "greet"])
            .arg("--config")
            .arg(dir.join("etc/greet.toml"))
            .env("XDG_RUNTIME_DIR", dir)
            .env("XDG_DATA_DIRS", dir.join("share"))
            .env("SCOOTGREET_ALIVE_FD", "3")
            // No user of the machine's own, and the state in the test's
            // directory; a test that wants people writes them there.
            .env("SCOOTGREET_TEST_ROOT", dir.join("root"))
            .env_remove("XKB_DEFAULT_OPTIONS")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("WAYLAND_DEBUG")
            .env_remove("GREETD_SOCK")
            // No test reaches the machine's own logind: a bus that is not
            // there, unless the test brings its stand-in.
            .env("DBUS_SYSTEM_BUS_ADDRESS", no_system_bus(dir))
            // Nor the machine's own screen reader: a session bus that is
            // not there either, unless the test brings one.
            .env("DBUS_SESSION_BUS_ADDRESS", no_session_bus(dir))
            .envs(envs.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap();
        let signs = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&signs);
        let mut pipe = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            let mut byte = [0];
            while matches!(pipe.read(&mut byte), Ok(1)) {
                heard.lock().unwrap().push(byte[0]);
            }
        });
        Self { child, log, signs }
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Kills it and waits for it to be gone.
    pub fn end(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// What it wrote on stderr, less the line that says the test's system
    /// bus is not there (`no_system_bus`): that is the harness's doing.
    pub fn log(&self) -> String {
        let log = std::fs::read_to_string(&self.log).unwrap_or_default();
        log.lines()
            .filter(|line| !line.starts_with("scootgreet: power: no system bus"))
            .filter(|line| !line.starts_with("scootgreet: screen reader: no session bus"))
            .map(|line| format!("{line}\n"))
            .collect()
    }

    pub fn signs(&self) -> Vec<u8> {
        self.signs.lock().unwrap().clone()
    }

    /// Waits for it to end by itself.
    pub fn status(&mut self) -> Option<i32> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.code();
            }
            assert!(
                Instant::now() < deadline,
                "the login screen never ended; it said: {}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Its last word was that greetd has the session. The exit may be seen
    /// before the thread that reads the pipe has got that far.
    pub fn assert_accepted(&self) {
        let until = Instant::now() + PATIENCE;
        while self.signs().last() != Some(&b'S') {
            assert!(Instant::now() < until, "never accepted: {:?}", self.signs());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn wait(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !done(self) {
            if let Some(status) = self.child.try_wait().unwrap() {
                panic!("{what}: the login screen ended ({status}): {}", self.log());
            }
            assert!(
                Instant::now() < deadline,
                "never {what}; the login screen said: {}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Writes `greet.toml`, the look beside it and one session into `dir`. With
/// no look given, one that names the test font, so that no test depends on
/// the fonts of the machine.
pub fn settings(dir: &Path, config: &str, look: Option<&str>) {
    std::fs::create_dir_all(dir.join("etc/look")).unwrap();
    std::fs::write(dir.join("etc/greet.toml"), config).unwrap();
    let font = dir.join("seven.ttf");
    std::fs::write(&font, scootui::testfont::build()).unwrap();
    let look = look.map_or_else(
        || format!("font-file = \"{}\"\n", font.display()),
        str::to_owned,
    );
    std::fs::write(dir.join("etc/look/greet.toml"), look).unwrap();
    std::fs::create_dir_all(dir.join("root/var/lib/scootgreet")).unwrap();
    std::fs::create_dir_all(dir.join("root/etc")).unwrap();
    let sessions = dir.join("share/wayland-sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(
        sessions.join("scoot.desktop"),
        "[Desktop Entry]\nExec=scoot-session\nDesktopNames=scoot\n",
    )
    .unwrap();
}

impl Desk {
    /// The login screen, up; `None` (said on stderr) without a scoot binary.
    pub fn start(tag: &str, scripts: &[(&str, Vec<Pam>)], options: &Options<'_>) -> Option<Self> {
        let session = Session::scoot_sized(
            Path::new(BIN),
            tag,
            options.outputs,
            options.size,
            options.scoot,
            options.env,
            "SCOOTGREET_REQUIRE_SCOOT",
        )?;
        let dir = session.runtime_dir().to_owned();
        settings(&dir, options.config, options.look);
        std::fs::write(dir.join("root/etc/passwd"), options.passwd).unwrap();
        let icons = dir.join("root/var/lib/AccountsService/icons");
        std::fs::create_dir_all(&icons).unwrap();
        for (login, picture) in options.pictures {
            std::fs::write(icons.join(login), picture).unwrap();
        }
        for (id, exec) in options.sessions {
            std::fs::write(
                dir.join("share/wayland-sessions")
                    .join(format!("{id}.desktop")),
                format!("[Desktop Entry]\nName={id}\nExec={exec}\n"),
            )
            .unwrap();
        }
        for (id, name, exec) in options.named_sessions {
            std::fs::write(
                dir.join("share/wayland-sessions")
                    .join(format!("{id}.desktop")),
                format!("[Desktop Entry]\nName={name}\nExec={exec}\n"),
            )
            .unwrap();
        }
        if let Some(state) = options.state {
            std::fs::write(dir.join("root/var/lib/scootgreet/state"), state).unwrap();
        }
        let greetd = FakeGreetd::start(scripts);
        let mut envs: Vec<(&str, &std::ffi::OsStr)> = vec![
            ("WAYLAND_DISPLAY", session.wayland_display.as_ref()),
            ("GREETD_SOCK", greetd.path().as_os_str()),
        ];
        envs.extend(options.env.iter().map(|(k, v)| (*k, (*v).as_ref())));
        let mut greeter = Greeter::start(&dir, &envs);
        greeter.wait("up", |greeter| !greeter.signs().is_empty());
        Some(Self {
            greeter,
            session,
            greetd,
        })
    }

    pub fn type_text(&self, text: &str) {
        let text = serde_json::to_string(text).unwrap();
        self.ok(&format!(r#"{{"type":"type","text":{text}}}"#));
    }

    pub fn key(&self, keys: &str) {
        self.ok(&format!(r#"{{"type":"key","keys":"{keys}"}}"#));
    }

    /// A left click at `(x, y)` on the first output, in logical pixels.
    pub fn click(&self, x: u32, y: u32) {
        self.ok(&format!(
            r#"{{"type":"click","x":{x},"y":{y},"button":"left"}}"#
        ));
    }

    fn ok(&self, request: &str) {
        let reply: Value = self.session.scoot_ipc(request);
        assert_ne!(reply["type"], "error", "{request}: {reply}");
    }

    /// Types `name` and waits until greetd has asked its first question.
    pub fn sign_in_as(&self, name: &str) {
        let before = self.greetd.creates();
        self.type_text(name);
        self.key("Return");
        self.greetd.wait_for("a login", |greetd| {
            greetd.creates() > before && greetd.responses().len() == greetd.requests().len()
        });
        // The answer is on its way; what is typed now is kept for it.
    }

    /// Waits until the screen has stopped drawing.
    pub fn idle(&self) {
        const QUIET: &str = r#"{"type":"wait_idle","quiet_ms":250,"timeout_ms":10000}"#;
        let deadline = Instant::now() + 3 * PATIENCE;
        while self.session.scoot_ipc(QUIET)["type"] != "idle" {
            assert!(Instant::now() < deadline, "the screen never settles");
        }
    }

    /// The screen's pixels once it has stopped drawing. A test that only
    /// waits calls [`Self::idle`]: a screenshot costs the compositor a
    /// whole-output encode.
    pub fn settled(&self, output: u64) -> Vec<u8> {
        self.idle();
        self.png(output)
    }

    /// Waits until the screen has stopped drawing, then [`NEGATIVE_WINDOW`]
    /// more: what a check that something did *not* happen (logind never
    /// called, greetd never sent anything) waits first while the screen
    /// goes on, so a call made late by mistake still lands before the check
    /// reads. Once the screen has ended, or at the end of a test, a logind
    /// check waits on the bus instead (`power::end_and_hear_all`,
    /// `FakeLogind::heard_all`).
    pub fn quiet(&self) {
        self.idle();
        std::thread::sleep(NEGATIVE_WINDOW);
    }

    /// The screen's pixels once they are no longer `before`. Quiet is not
    /// enough after a key: on a busy machine the screen may not have got to
    /// it yet. The clock does not count: a minute can turn at any time.
    pub fn changed(&self, output: u64, before: &[u8]) -> Vec<u8> {
        let deadline = Instant::now() + 3 * PATIENCE;
        let before_card = card(before);
        loop {
            let now = self.settled(output);
            if card(&now) != before_card {
                return now;
            }
            assert!(Instant::now() < deadline, "the screen never changes");
        }
    }

    pub fn png(&self, output: u64) -> Vec<u8> {
        use base64::Engine as _;
        let reply = self.session.scoot_ipc(&format!(
            r#"{{"type":"screenshot","output":{output},"cursor":false}}"#
        ));
        base64::engine::general_purpose::STANDARD
            .decode(reply["png"].as_str().expect("a screenshot"))
            .unwrap()
    }

    /// greetd has the session and the screen has ended as it should.
    pub fn assert_logged_in(&mut self, user: &str) {
        self.greetd
            .wait_for("the session", |greetd| greetd.scheduled().is_some());
        let scheduled = self.greetd.scheduled().unwrap();
        assert_eq!(scheduled.user, user);
        assert_eq!(scheduled.cmd, ["scoot-session"]);
        assert_eq!(self.greeter.status(), Some(0), "{}", self.greeter.log());
        self.greeter.assert_accepted();
    }
}

/// The pixels of a screenshot below the date and the clock: the name, the
/// field and the messages.
pub fn card(png: &[u8]) -> Vec<u8> {
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info().expect("a screenshot");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    // The clock ends at 62 % of the height.
    pixels.split_off(info.height as usize * 13 / 20 * info.line_size)
}

/// The smallest box, (left, top, right, bottom) exclusive, holding every
/// pixel where two screenshots differ; `None` when they are alike. A
/// failure that names it says what changed: the clock's digits, or more.
pub fn where_they_differ(a: &[u8], b: &[u8]) -> Option<(u32, u32, u32, u32)> {
    let pixels = |png: &[u8]| {
        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let mut reader = decoder.read_info().expect("a screenshot");
        let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
        let info = reader.next_frame(&mut pixels).expect("its pixels");
        (info.width, info.height, info.line_size, pixels)
    };
    let (width, height, line, a) = pixels(a);
    let (other_width, other_height, _, b) = pixels(b);
    if (width, height) != (other_width, other_height) {
        return Some((0, 0, width.max(other_width), height.max(other_height)));
    }
    let bpp = line / width.max(1) as usize;
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in 0..height {
        let row = y as usize * line;
        for x in 0..width {
            let at = row + x as usize * bpp;
            if a[at..at + bpp] != b[at..at + bpp] {
                found = Some(found.map_or((x, y, x + 1, y + 1), |(l, t, r, bottom)| {
                    (l.min(x), t.min(y), r.max(x + 1), bottom.max(y + 1))
                }));
            }
        }
    }
    found
}

/// The login screen as it ships, alone under a headless cage; `None` (said
/// on stderr) without cage, unless `SCOOTGREET_REQUIRE_CAGE` is set.
pub struct Caged {
    pub greeter: Greeter,
    pub greetd: FakeGreetd,
    pub socket: PathBuf,
    _dir: tempfile::TempDir,
}

impl Caged {
    pub fn start(scripts: &[(&str, Vec<Pam>)], envs: &[(&str, &str)]) -> Option<Self> {
        let found =
            std::env::split_paths(&std::env::var_os("PATH")?).any(|dir| dir.join("cage").is_file());
        if !found {
            assert!(
                std::env::var_os("SCOOTGREET_REQUIRE_CAGE").is_none(),
                "SCOOTGREET_REQUIRE_CAGE is set but cage is not on PATH"
            );
            eprintln!("skipped -- no cage on PATH");
            return None;
        }
        let dir = tempfile::tempdir().unwrap();
        settings(dir.path(), "", None);
        let greetd = FakeGreetd::start(scripts);
        let mut all: Vec<(&str, &std::ffi::OsStr)> = vec![
            ("WLR_BACKENDS", "headless".as_ref()),
            ("WLR_RENDERER", "pixman".as_ref()),
            ("WLR_LIBINPUT_NO_DEVICES", "1".as_ref()),
            // For `wait_for_focus`.
            ("WAYLAND_DEBUG", "1".as_ref()),
            ("GREETD_SOCK", greetd.path().as_os_str()),
        ];
        all.extend(envs.iter().map(|(k, v)| (*k, (*v).as_ref())));
        let mut greeter =
            Greeter::start_under(dir.path(), &["cage", "-s", "-d", "-m", "last", "--"], &all);
        greeter.wait("up", |greeter| !greeter.signs().is_empty());
        let socket = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                name.starts_with("wayland-") && !name.ends_with(".lock")
            })
            .expect("cage's socket");
        Some(Self {
            greeter,
            greetd,
            socket,
            _dir: dir,
        })
    }

    /// Waits until the login screen has the keyboard just plugged in: a key
    /// pressed before that goes to nobody.
    pub fn wait_for_focus(&mut self) {
        self.greeter.wait("the keyboard", |greeter| {
            greeter
                .log()
                .lines()
                .any(|line| line.contains("wl_keyboard") && line.contains("enter("))
        });
    }
}

/// A session bus address with nothing at it, in `dir`: no screen reader
/// reads the screen.
pub fn no_session_bus(dir: &Path) -> String {
    format!("unix:path={}", dir.join("no-session-bus").display())
}

/// A system bus address with nothing at it, in `dir`: the power buttons
/// find no logind there and offer nothing.
pub fn no_system_bus(dir: &Path) -> String {
    format!("unix:path={}", dir.join("no-system-bus").display())
}
