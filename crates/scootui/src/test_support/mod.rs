//! A headless compositor for a shell app to run against, one per test:
//! moved from scootbar's `tests/common`, which trimmed scootbg's harness
//! (`crates/scootbg/tests/common`) to what a bar with no control socket
//! needs. What the app did is read from the compositor: scoot's `outputs`
//! (the usable area its zone leaves), sway's workspaces, and screenshots
//! of both. The app binary is a parameter ([`Session::app`]): each test
//! binary passes its own, so this never names one itself. The `scootbar`
//! method names, the `sbart-` scratch prefix and the `SCOOTBAR_*`
//! environment variables stay as they were; a consumer renames them when
//! it adopts this.
//!
//! Each [`Session`] gets its own scratch directory as `XDG_RUNTIME_DIR`, so
//! no two tests' sockets meet (nextest runs each test in its own process;
//! `cargo test` runs them side by side).
//!
//! The scratch also carries the session's `XDG_CONFIG_HOME`,
//! `XDG_STATE_HOME` and `XDG_CACHE_HOME`: every child a test starts (the
//! compositor, the bar, `msg`) gets them, so no file outside the test's
//! control can change a result. Without this the daemon reads the real
//! `~/.config/scoot/bar.toml`, whose layout merges with the flags' and
//! fails the test (seen live: `clock is placed twice` where a flag meets
//! the file's section, and `volume: no sound server at ...` from the
//! file's volume module with nothing behind it). `tests/hermetic.rs` pins
//! it with a conflicting file where the default lookup would find it.
//!
//! The compositor binary is `$SCOOTBAR_TEST_SCOOT` if set, else the `scoot`
//! beside the app binary the test passed in (see [`Session::app`]; a
//! workspace build puts it there); sway is `$SCOOTBAR_TEST_SWAY`, else
//! `sway` on `PATH`. Without one the test prints why and passes as
//! skipped, unless `SCOOTBAR_REQUIRE_SCOOT` (or `SCOOTBAR_REQUIRE_SWAY`)
//! is set, which turns the skip into a failure so CI cannot go green by
//! skipping.

#![allow(dead_code)] // Each test binary uses a different subset.

mod clock_watch;
mod shots;

/// The seven-segment test font, built in code: the bar draws with it here,
/// and the tests read the time back off screenshots.
pub use crate::testfont;

pub use clock_watch::ClockWatch;
#[allow(unused_imports)] // Only the binaries that check pixels use it.
pub use shots::{Shot, rgb};

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use scoot_rt::test_support::socket_path;
use serde_json::Value;

/// How long anything here waits: a debug `scoot` starts in well under a
/// second, so this only bounds a wedge.
pub const PATIENCE: Duration = Duration::from_secs(20);

/// A layout and a text to type on it, every character of which it has a key
/// for.
pub struct TypedLayout {
    pub layout: &'static str,
    pub variant: &'static str,
    pub text: &'static str,
}

/// The layouts everything that takes typing is tested with.
pub const TYPED_LAYOUTS: &[TypedLayout] = &[
    TypedLayout {
        layout: "us",
        variant: "",
        text: "AbC xyz 123!?",
    },
    TypedLayout {
        layout: "us",
        variant: "intl",
        text: "café",
    },
    TypedLayout {
        layout: "de",
        variant: "",
        text: "yYzZß?",
    },
    TypedLayout {
        layout: "fr",
        variant: "",
        text: "aqz&1",
    },
    TypedLayout {
        layout: "us",
        variant: "dvorak",
        text: "oea.",
    },
];

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn on_path(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

fn scoot_bin(app: &Path) -> Option<PathBuf> {
    env_path("SCOOTBAR_TEST_SCOOT").or_else(|| {
        let sibling = app.with_file_name("scoot");
        sibling.is_file().then_some(sibling)
    })
}

fn sway_bin() -> Option<PathBuf> {
    env_path("SCOOTBAR_TEST_SWAY").or_else(|| on_path("sway"))
}

/// Says why a test is skipped, or panics when `require` is set (so CI,
/// which sets it, fails instead of passing without running anything).
fn skip(require: &str, why: &str) {
    if std::env::var_os(require).is_some() {
        panic!("{require} is set but {why}");
    }
    eprintln!("skipped -- {why} (set {require}=1 to make this a failure, not a skip)");
}

/// A scratch directory, removed on drop.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        // Short: the Unix socket paths inside must fit 107 bytes.
        let dir =
            std::env::temp_dir().join(format!("sbart-{}-{nanos:08x}-{tag}", std::process::id()));
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .unwrap();
        Self(dir)
    }

    /// `name` in this directory, for a socket the harness binds, connects
    /// to or has a child create. Panics, naming the fix, if the path is
    /// past the Unix limit (see [`socket_path`]).
    #[track_caller]
    pub fn socket(&self, name: &str) -> PathBuf {
        socket_path(&self.0, name)
    }

    /// The test font, written into this directory on first use: what any
    /// `scootbar daemon` a test starts is pointed at with `--font`, so no
    /// test depends on the fonts the machine has installed (the daemon
    /// loads its font before it connects to anything, and refuses to start
    /// without one).
    pub fn font(&self) -> PathBuf {
        let path = self.0.join("seven.ttf");
        if !path.is_file() {
            fs::write(&path, testfont::build()).unwrap();
        }
        path
    }

    /// The scratch's own `XDG_CONFIG_HOME`: empty, so the daemon reads the
    /// defaults (plus the flags) rather than the machine's `bar.toml`.
    /// Created eagerly: the daemon must see a usable directory.
    pub fn config_home(&self) -> PathBuf {
        self.0.join("xdg-config")
    }

    /// The scratch's own `XDG_STATE_HOME` and `XDG_CACHE_HOME`: nothing
    /// reads them today, but every child gets them anyway, so a future
    /// read cannot reach the real home either.
    pub fn state_home(&self) -> PathBuf {
        self.0.join("xdg-state")
    }

    pub fn cache_home(&self) -> PathBuf {
        self.0.join("xdg-cache")
    }

    /// Points `command`'s XDG base directories at this scratch (creating
    /// them), so the child reads no file outside the test's control.
    /// Applied after any test-given environment, so the harness always wins.
    pub fn sandbox(&self, command: &mut Command) {
        for dir in [self.config_home(), self.state_home(), self.cache_home()] {
            fs::create_dir_all(&dir).unwrap();
        }
        command
            .env("XDG_CONFIG_HOME", self.config_home())
            .env("XDG_STATE_HOME", self.state_home())
            .env("XDG_CACHE_HOME", self.cache_home());
    }

    /// `scootbar` with this scratch as its runtime and XDG home
    /// directories, and none of the Wayland variables of the one the tests
    /// run in. For `daemon` runs a test starts directly (no [`Session`]);
    /// [`Session::scootbar`] is the same plus the session's display.
    /// `app` is the app binary under test (each test binary passes its
    /// own `CARGO_BIN_EXE_<app>`): the harness never names one itself.
    pub fn command(&self, app: &Path) -> Command {
        let mut command = Command::new(app);
        command
            .env("XDG_RUNTIME_DIR", &self.0)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("WAYLAND_DEBUG")
            .stdin(Stdio::null());
        self.sandbox(&mut command);
        command
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct Session {
    pub scratch: Scratch,
    /// The app binary under test: every bar the session starts is this.
    /// Each test binary passes its own `CARGO_BIN_EXE_<app>` when it
    /// builds the session, so the harness never names one itself.
    pub app: PathBuf,
    compositor: Option<Child>,
    pub wayland_display: String,
    /// For a sway session: `swaymsg`'s expected path and sway's IPC socket.
    sway_ipc: Option<(PathBuf, PathBuf)>,
}

impl Session {
    /// Starts `scoot --headless --outputs N` with `config` as its config
    /// file, or returns `None` (after saying why) when there is no `scoot`
    /// binary and it is not required. `app` is the app binary under test
    /// (see [`Session::app`]).
    pub fn scoot(app: &Path, tag: &str, outputs: u32, config: &str) -> Option<Self> {
        Self::scoot_with_env(app, tag, outputs, config, &[])
    }

    /// [`Session::scoot`] with the skip's require variable named by the
    /// caller (`SCOOTLAUNCH_REQUIRE_SCOOT` for the launcher's tests):
    /// the shared harness's default names the bar's (`scoot.rs` predates
    /// the other apps; renaming it would touch every bar test).
    pub fn scoot_requiring(
        app: &Path,
        tag: &str,
        outputs: u32,
        config: &str,
        require: &str,
    ) -> Option<Self> {
        Self::scoot_inner(app, tag, outputs, config, &[], require)
    }

    /// [`Session::scoot_requiring`] with extra environment for the
    /// compositor ([`Session::scoot_with_env`]'s), for an app whose skip
    /// names its own require variable.
    pub fn scoot_requiring_with_env(
        app: &Path,
        tag: &str,
        outputs: u32,
        config: &str,
        env: &[(&str, &str)],
        require: &str,
    ) -> Option<Self> {
        Self::scoot_inner(app, tag, outputs, config, env, require)
    }

    /// [`Session::scoot`] with extra environment for the compositor: a
    /// keyboard test sets `XKB_DEFAULT_LAYOUT` (and friends) per session,
    /// a greeter test its session variables. Applied after the sandbox,
    /// so the caller wins over nothing the harness sets (the sandbox
    /// only pins the XDG base directories).
    pub fn scoot_with_env(
        app: &Path,
        tag: &str,
        outputs: u32,
        config: &str,
        env: &[(&str, &str)],
    ) -> Option<Self> {
        Self::scoot_inner(app, tag, outputs, config, env, "SCOOTBAR_REQUIRE_SCOOT")
    }

    fn scoot_inner(
        app: &Path,
        tag: &str,
        outputs: u32,
        config: &str,
        env: &[(&str, &str)],
        require: &str,
    ) -> Option<Self> {
        Self::scoot_sized(app, tag, outputs, (1600, 1000), config, env, require)
    }

    /// [`Session::scoot_requiring_with_env`] with outputs of `size` pixels.
    pub fn scoot_sized(
        app: &Path,
        tag: &str,
        outputs: u32,
        size: (u32, u32),
        config: &str,
        env: &[(&str, &str)],
        require: &str,
    ) -> Option<Self> {
        let Some(scoot) = scoot_bin(app) else {
            skip(
                require,
                &format!(
                    "there is no scoot binary beside {} (build `-p scoot`, or set \
                     SCOOTBAR_TEST_SCOOT)",
                    app.display()
                ),
            );
            return None;
        };
        let scratch = Scratch::new(tag);
        let config_path = scratch.0.join("config.toml");
        fs::write(&config_path, config).unwrap();
        let log = fs::File::create(scratch.0.join("compositor.log")).unwrap();
        let mut compositor = Command::new(&scoot);
        compositor
            .args(["--headless", "--outputs", &outputs.to_string()])
            .args(["--width", &size.0.to_string()])
            .args(["--height", &size.1.to_string()])
            .arg("--socket")
            .arg(scratch.socket("scoot.sock"))
            .arg("--config")
            .arg(&config_path)
            .env("XDG_RUNTIME_DIR", &scratch.0)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log);
        // Its config is explicit, but sandbox it anyway: nothing the
        // compositor or a client it spawns reads may come from the real home.
        scratch.sandbox(&mut compositor);
        for (key, value) in env {
            compositor.env(key, value);
        }
        let compositor = compositor
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", scoot.display()));
        let mut session = Self {
            scratch,
            app: app.into(),
            compositor: Some(compositor),
            wayland_display: String::new(),
            sway_ipc: None,
        };
        session.wayland_display = session.wait_for_wayland(|dir| {
            let ipc = socket_path(dir, "scoot.sock");
            is_socket(&ipc).then_some(ipc)
        });
        Some(session)
    }

    /// Starts a headless sway (pixman, no GPU, no input devices) with
    /// `outputs` outputs (0 is allowed: outputs come later), or `None` as
    /// for [`Session::scoot`]. `app` is the app binary under test (see
    /// [`Session::app`]).
    pub fn sway(app: &Path, tag: &str, outputs: u32) -> Option<Self> {
        Self::sway_requiring(app, tag, outputs, "SCOOTBAR_REQUIRE_SWAY")
    }

    /// [`Session::sway`] with the skip's require variable named by the
    /// caller (`SCOOTLAUNCH_REQUIRE_SWAY` for the launcher's tests), as
    /// [`Session::scoot_requiring`] does for scoot.
    pub fn sway_requiring(app: &Path, tag: &str, outputs: u32, require: &str) -> Option<Self> {
        let Some(sway) = sway_bin() else {
            skip(
                require,
                "there is no sway on PATH (or set SCOOTBAR_TEST_SWAY)",
            );
            return None;
        };
        let scratch = Scratch::new(tag);
        let config = scratch.0.join("sway.conf");
        // No swaybg, no Xwayland, no gaps or borders to reason about.
        fs::write(&config, "swaybg_command -\nxwayland disable\n").unwrap();
        let log = fs::File::create(scratch.0.join("compositor.log")).unwrap();
        let mut command = Command::new(&sway);
        command
            .arg("-c")
            .arg(&config)
            .env("XDG_RUNTIME_DIR", &scratch.0)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_RENDERER", "pixman")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env("WLR_HEADLESS_OUTPUTS", outputs.to_string())
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("SWAYSOCK")
            .env_remove("DISPLAY")
            // A bus address, even one nothing listens on: nixpkgs' wrapper
            // otherwise starts sway under `dbus-run-session`.
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", scratch.0.join("no-bus").display()),
            )
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log);
        // Its config is explicit, but sandbox it anyway: nothing the
        // compositor reads may come from the real home.
        scratch.sandbox(&mut command);
        // Its own process group, so killing the group reaches sway under a
        // wrapper too.
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let compositor = command
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", sway.display()));
        let mut session = Self {
            scratch,
            app: app.into(),
            compositor: Some(compositor),
            wayland_display: String::new(),
            sway_ipc: None,
        };
        let mut ipc = None;
        session.wayland_display = session.wait_for_wayland(|dir| {
            let found = fs::read_dir(dir)
                .ok()?
                .filter_map(Result::ok)
                .find_map(|entry| {
                    let name = entry.file_name().into_string().ok()?;
                    (name.starts_with("sway-ipc.") && is_socket(&entry.path()))
                        .then(|| entry.path())
                });
            ipc.clone_from(&found);
            found
        });
        session.sway_ipc = ipc.map(|socket| (sway.with_file_name("swaymsg"), socket));
        session.wait_for_sway_ipc();
        Some(session)
    }

    /// `swaymsg ARGS` against this session's sway; panics unless it
    /// succeeds.
    pub fn swaymsg(&self, args: &[&str]) -> String {
        let (swaymsg, socket) = self.sway_ipc.as_ref().expect("not a sway session");
        let program = if swaymsg.is_file() {
            swaymsg.clone()
        } else {
            PathBuf::from("swaymsg")
        };
        let output = Command::new(program)
            .arg("-s")
            .arg(socket)
            .args(args)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(
            output.status.success(),
            "swaymsg {args:?}: {stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        stdout
    }

    /// Waits until sway answers on its IPC socket.
    ///
    /// The socket exists before sway serves it: sway binds it during
    /// start-up and only reads it once its event loop runs, so a client
    /// that connects in between waits. `swaymsg` gives up after 3 s, and a
    /// sway on a CPU-starved CI runner can need longer than that to get
    /// there, which made the first `swaymsg` of a test fail with "Unable to
    /// receive IPC response". Each try here is that same 3 s; trying again
    /// until [`PATIENCE`] makes a slow start-up slow instead of fatal. Only
    /// this read-only query is retried: a command that timed out may still
    /// run, so repeating it would not be the same as running it once.
    fn wait_for_sway_ipc(&mut self) {
        let Some((swaymsg, socket)) = self.sway_ipc.clone() else {
            return;
        };
        let program = if swaymsg.is_file() {
            swaymsg
        } else {
            PathBuf::from("swaymsg")
        };
        let deadline = Instant::now() + PATIENCE;
        loop {
            let answered = Command::new(&program)
                .arg("-s")
                .arg(&socket)
                .args(["-t", "get_version", "-r"])
                .output()
                .unwrap()
                .status
                .success();
            if answered {
                return;
            }
            if let Some(status) = self.compositor.as_mut().and_then(|c| c.try_wait().unwrap()) {
                panic!(
                    "sway exited before it answered IPC ({status}):\n{}",
                    self.log()
                );
            }
            assert!(
                Instant::now() < deadline,
                "sway did not answer on its IPC socket within {PATIENCE:?}:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Sway's outputs: `(name, usable rect)` of each, the rect being its
    /// active workspace's, which sway arranges windows within (the output
    /// less every exclusive zone on it).
    pub fn sway_usable(&self) -> Vec<(String, Value)> {
        let workspaces: Value =
            serde_json::from_str(&self.swaymsg(&["-t", "get_workspaces", "-r"])).unwrap();
        let outputs: Value =
            serde_json::from_str(&self.swaymsg(&["-t", "get_outputs", "-r"])).unwrap();
        let mut list = Vec::new();
        for output in outputs.as_array().unwrap() {
            let name = output["name"].as_str().unwrap().to_owned();
            let current = output["current_workspace"].as_str();
            let rect = workspaces
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["name"].as_str() == current)
                .map(|w| w["rect"].clone())
                .unwrap_or(Value::Null);
            list.push((name, rect));
        }
        list
    }

    /// Waits until the compositor's Wayland socket and its IPC socket
    /// (found by `ipc`) are both up.
    fn wait_for_wayland(&mut self, mut ipc: impl FnMut(&Path) -> Option<PathBuf>) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let ipc_up = ipc(&self.scratch.0).is_some();
            let wayland = fs::read_dir(&self.scratch.0).ok().and_then(|entries| {
                entries.filter_map(Result::ok).find_map(|entry| {
                    let name = entry.file_name().into_string().ok()?;
                    (name.starts_with("wayland-") && is_socket(&entry.path())).then_some(name)
                })
            });
            if let (true, Some(name)) = (ipc_up, wayland) {
                return name;
            }
            if let Some(status) = self.compositor.as_mut().and_then(|c| c.try_wait().unwrap()) {
                panic!(
                    "the compositor exited during start-up ({status}):\n{}",
                    self.log()
                );
            }
            assert!(
                Instant::now() < deadline,
                "the compositor did not come up within {PATIENCE:?}:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn log(&self) -> String {
        fs::read_to_string(self.scratch.0.join("compositor.log")).unwrap_or_default()
    }

    pub fn runtime_dir(&self) -> &Path {
        &self.scratch.0
    }

    /// The compositor's Wayland socket path, for clients a test starts
    /// itself (a window to switch workspaces with).
    pub fn wayland_socket(&self) -> PathBuf {
        self.scratch.socket(&self.wayland_display)
    }

    /// `scootbar` with this session's environment (the scratch's runtime
    /// and XDG home directories, the session's display), and none of the
    /// Wayland variables of the one the tests run in.
    pub fn scootbar(&self) -> Command {
        let mut command = self.scratch.command(&self.app);
        command.env("WAYLAND_DISPLAY", &self.wayland_display);
        command
    }

    /// Starts `scootbar daemon ARGS`, its stderr in [`Session::bar_log`].
    /// It has no socket to answer on: tests wait for what it did to show
    /// in the compositor.
    ///
    /// Always with `--font` the test font (so no test depends on the
    /// machine's fonts), and, unless `args` places modules itself, with
    /// none (`--center=`): a solid bar, whose geometry the tests check
    /// pixel by pixel. The clock's tests place it.
    pub fn bar(&self, args: &[&str]) -> Child {
        self.bar_with_env(args, &[])
    }

    /// [`Session::bar`] with `env` added (`WAYLAND_DEBUG=1` for a protocol
    /// trace in [`Session::bar_log`]).
    pub fn bar_with_env(&self, args: &[&str], env: &[(&str, &str)]) -> Child {
        self.bar_impl(args, env, None)
    }

    /// [`Session::bar_with_env`] with `HOME` pointed at `home`: the XDG
    /// sandbox stays the scratch's, so a `bar.toml` under the home must be
    /// ignored. `tests/hermetic.rs` pins it with a conflicting one.
    pub fn bar_with_home(&self, args: &[&str], env: &[(&str, &str)], home: &Path) -> Child {
        self.bar_impl(args, env, Some(home))
    }

    fn bar_impl(&self, args: &[&str], env: &[(&str, &str)], home: Option<&Path>) -> Child {
        let log = fs::File::create(self.bar_log()).unwrap();
        let placed = args.iter().any(|arg| {
            ["--left", "--center", "--right"]
                .iter()
                .any(|flag| arg.starts_with(flag))
        });
        // The plain bar the tests measure, not scootbar's built-in default
        // (its `default-bar.toml`: a margin, a radius, translucency and
        // modules): a config file placing nothing, where a test gives none
        // and has not written one. A test of the built-in default removes
        // it first.
        if !args.iter().any(|arg| arg.starts_with("--config")) {
            let file = self.scratch.config_home().join("scoot").join("bar.toml");
            if !file.exists() {
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(&file, "center = []\n").unwrap();
            }
        }
        let mut command = self.scootbar();
        command.arg("daemon").arg("--font").arg(self.font());
        if !placed {
            command.arg("--center=");
        }
        command
            .args(args)
            .envs(env.iter().copied())
            .stdout(Stdio::null())
            .stderr(log);
        if let Some(home) = home {
            command.env("HOME", home);
        }
        // After the test's environment: the sandbox always wins, so a test
        // can never accidentally point the daemon at the real home.
        self.scratch.sandbox(&mut command);
        command.spawn().unwrap()
    }

    /// The test font, written into the scratch directory on first use.
    pub fn font(&self) -> PathBuf {
        self.scratch.font()
    }

    pub fn bar_log(&self) -> PathBuf {
        self.scratch.0.join("scootbar.log")
    }

    pub fn bar_stderr(&self) -> String {
        fs::read_to_string(self.bar_log()).unwrap_or_default()
    }

    /// One request to scoot's own control socket (a scoot session only),
    /// its reply parsed.
    pub fn scoot_ipc(&self, request: &str) -> Value {
        let stream = UnixStream::connect(self.scratch.socket("scoot.sock")).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        (&stream).write_all(request.as_bytes()).unwrap();
        (&stream).write_all(b"\n").unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("scoot replied {line:?}: {e}"))
    }

    /// scoot's `outputs` list.
    pub fn scoot_outputs(&self) -> Vec<Value> {
        let reply = self.scoot_ipc(r#"{"type":"outputs"}"#);
        reply["outputs"].as_array().cloned().unwrap_or_default()
    }

    /// Polls `check` until it returns `Some`, failing after [`PATIENCE`]
    /// with `what` and the bar's stderr; `bar` is checked for an early exit.
    pub fn wait_for<T>(
        &self,
        bar: &mut Child,
        what: &str,
        mut check: impl FnMut(&Self) -> Option<T>,
    ) -> T {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(found) = check(self) {
                return found;
            }
            if let Some(status) = bar.try_wait().unwrap() {
                panic!("{what}: scootbar exited ({status}): {}", self.bar_stderr());
            }
            assert!(
                Instant::now() < deadline,
                "never {what}; scootbar said: {}",
                self.bar_stderr()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Kills the compositor (SIGKILL), and for sway its whole process group.
    /// Its children go first: a client scoot spawned (`foot`, through an IPC
    /// `spawn`) is re-parented to init when scoot dies, and would otherwise
    /// outlive the test.
    pub fn kill_compositor(&mut self) {
        if let Some(mut compositor) = self.compositor.take() {
            kill_children(compositor.id());
            if self.sway_ipc.is_some() {
                let group = rustix::process::Pid::from_child(&compositor);
                let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
            }
            let _ = compositor.kill();
            let _ = compositor.wait();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.kill_compositor();
    }
}

/// SIGKILLs every process whose parent is `parent`, and waits (a bounded
/// while) until none is left.
pub fn kill_children(parent: u32) {
    let children = || -> Vec<u32> {
        let Ok(entries) = fs::read_dir("/proc") else {
            return Vec::new();
        };
        entries
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
            .filter(|&pid| {
                fs::read_to_string(format!("/proc/{pid}/stat"))
                    .ok()
                    .and_then(|stat| {
                        let after = stat.rsplit_once(')')?.1;
                        after.split_whitespace().nth(1)?.parse::<u32>().ok()
                    })
                    == Some(parent)
            })
            .collect()
    };
    let deadline = Instant::now() + PATIENCE;
    loop {
        let left = children();
        if left.is_empty() || Instant::now() >= deadline {
            return;
        }
        for pid in left {
            if let Some(pid) = rustix::process::Pid::from_raw(pid as i32) {
                let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn is_socket(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_socket())
        .unwrap_or(false)
}

/// Waits for `child` to exit, failing the test after [`PATIENCE`].
pub fn wait_exit(child: &mut Child) -> ExitStatus {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            panic!("scootbar did not exit within {PATIENCE:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Kills a bar still running at the end of a test.
pub struct Reaper(pub Child);

impl Drop for Reaper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Every `wl_shm_pool.create_buffer` in a `WAYLAND_DEBUG` trace, as
/// `(width, height)`, in order.
pub fn created_buffers(trace: &str) -> Vec<(u32, u32)> {
    trace
        .lines()
        .filter_map(|line| {
            let args = line.split(".create_buffer(").nth(1)?;
            let mut fields = args.split(", ").skip(2);
            let width = fields.next()?.parse().ok()?;
            let height = fields.next()?.parse().ok()?;
            Some((width, height))
        })
        .collect()
}

/// The voluntary context switches of every thread of `pid`: its wakeups.
pub fn wakeups(pid: u32) -> u64 {
    let mut total = 0;
    for task in fs::read_dir(format!("/proc/{pid}/task")).unwrap() {
        let status = fs::read_to_string(task.unwrap().path().join("status")).unwrap();
        total += status
            .lines()
            .find_map(|l| l.strip_prefix("voluntary_ctxt_switches:"))
            .map(|v| v.trim().parse::<u64>().unwrap())
            .unwrap();
    }
    total
}

/// The `wl_shm` buffers `pid` has mapped: `scootbg_mem`'s memfds.
/// Their fds are closed once the pool exists, so a leaked buffer shows
/// here and not in [`open_fds`].
pub fn shm_mappings(pid: u32) -> usize {
    shm_mappings_named(pid, "scootbg-wallpaper")
}

/// The `wl_shm` buffers `pid` has mapped under one memfd name: what
/// `scootbg_mem`'s `with_name` shows in `/proc/PID/maps`
/// (`/memfd:<name>`), one name per app, so a leaked buffer says whose it
/// is. The shell apps' on-demand buffers are gone with their surface, so
/// this is 0 at idle.
pub fn shm_mappings_named(pid: u32, name: &str) -> usize {
    let needle = format!("/memfd:{name}");
    fs::read_to_string(format!("/proc/{pid}/maps"))
        .unwrap()
        .lines()
        .filter(|line| line.contains(&needle))
        .count()
}

/// The number of fds `pid` holds open.
pub fn open_fds(pid: u32) -> usize {
    fs::read_dir(format!("/proc/{pid}/fd")).unwrap().count()
}

/// The descriptors `pid` (`"self"` for this process) holds without
/// close-on-exec: the ones any child it starts inherits. A test process may
/// hold some it was handed by whatever started it (a CI runner, `nohup`, a
/// shell's `exec 4<file`), so "holds none of the bar's descriptors" is
/// checked against this set, not against "nothing above stdio".
pub fn inheritable_fds(pid: impl std::fmt::Display) -> BTreeSet<i32> {
    // `O_CLOEXEC` as `fdinfo` prints it (octal).
    const O_CLOEXEC: u32 = 0o2_000_000;
    let mut set = BTreeSet::new();
    let Ok(entries) = fs::read_dir(format!("/proc/{pid}/fd")) else {
        return set;
    };
    for entry in entries.flatten() {
        let Some(fd) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<i32>().ok())
        else {
            continue;
        };
        // One that closed since the listing (the directory's own) has no
        // fdinfo and is not inherited.
        let Ok(info) = fs::read_to_string(format!("/proc/{pid}/fdinfo/{fd}")) else {
            continue;
        };
        let flags = info
            .lines()
            .find_map(|line| line.strip_prefix("flags:"))
            .and_then(|flags| u32::from_str_radix(flags.trim(), 8).ok());
        if flags.is_some_and(|flags| flags & O_CLOEXEC == 0) {
            set.insert(fd);
        }
    }
    set
}

/// What a child may hold when it was started by a process whose
/// [`inheritable_fds`] were `inherited` and listed itself with `ls`: stdio,
/// what it inherited, and the one descriptor `ls` opens to read the
/// directory, the lowest still free. A leaked descriptor cannot hide behind
/// that one: it takes the lowest free number and pushes `ls`'s to the next.
pub fn allowed_in_child(inherited: &BTreeSet<i32>) -> BTreeSet<i32> {
    let mut allowed = inherited.clone();
    allowed.extend(0..=2);
    let lowest_free = (3..).find(|fd| !allowed.contains(fd)).unwrap_or(3);
    allowed.insert(lowest_free);
    allowed
}

/// The daemon's fd count once steady: the same on four reads 100 ms apart.
pub fn settled_fds(pid: u32) -> usize {
    let deadline = Instant::now() + PATIENCE;
    let mut count = open_fds(pid);
    let mut stable = 0;
    while stable < 3 {
        std::thread::sleep(Duration::from_millis(100));
        let now = open_fds(pid);
        if now == count {
            stable += 1;
        } else {
            count = now;
            stable = 0;
        }
        assert!(Instant::now() < deadline, "the fd count never settled");
    }
    count
}

/// At most the double buffer per output is mapped, and at least one.
///
/// The lower bound is waited for (up to [`PATIENCE`]): the zone is applied
/// by the bufferless first commit, so a test that saw it may look before the
/// daemon has configured, acked and mapped its first buffer. The upper bound
/// is never waited for: more than the double buffer fails at once.
pub fn assert_buffers(pid: u32, outputs: usize) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let mapped = shm_mappings(pid);
        assert!(
            mapped <= 2 * outputs,
            "{mapped} shm buffers mapped for {outputs} outputs (at most {})",
            2 * outputs
        );
        if mapped >= outputs {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{mapped} shm buffers mapped for {outputs} outputs (at least {outputs}) after {PATIENCE:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `foot` is the one client the tests use to place a window; it is in the
/// dev shell. Without it the placement check is skipped, unless
/// `SCOOTBAR_REQUIRE_SCOOT` asks for everything.
pub fn foot_missing() -> bool {
    let found = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("foot").is_file()));
    if !found {
        assert!(
            std::env::var_os("SCOOTBAR_REQUIRE_SCOOT").is_none(),
            "SCOOTBAR_REQUIRE_SCOOT is set but there is no foot on PATH"
        );
        eprintln!("skipped the window check -- no foot on PATH");
    }
    !found
}

#[cfg(test)]
mod tests;
