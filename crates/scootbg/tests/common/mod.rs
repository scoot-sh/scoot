//! A headless scoot for scootbg to run against, one per test.
//!
//! Each [`Session`] gets its own scratch directory as `XDG_RUNTIME_DIR`, so
//! the compositor's Wayland socket, scoot's control socket and scootbg's
//! socket and lock never meet another test's (nextest runs each test in its
//! own process; `cargo test` runs them side by side).
//!
//! The compositor binary is `$SCOOTBG_TEST_SCOOT` if set, else the `scoot`
//! beside this test's `scootbg` in the same target directory (a workspace
//! build, `cargo nextest run --workspace` included, puts it there). When
//! neither exists the test prints why and passes as skipped, unless
//! `SCOOTBG_REQUIRE_SCOOT` is set, which turns the skip into a failure, so
//! CI's integration job cannot go green by skipping (the same arrangement
//! as `SCOOT_REQUIRE_XWAYLAND`).

#![allow(dead_code)] // Each test binary uses a different subset.

mod shots;

#[allow(unused_imports)] // Only the binaries that check pixels use it.
pub use shots::{Shot, rgb};

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};

use scoot_rt::test_support::socket_path;

/// How long anything here waits: a debug `scoot` starts in well under a
/// second, so this only bounds a wedge.
pub const PATIENCE: Duration = Duration::from_secs(20);

pub fn scootbg_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_scootbg"))
}

/// Reset SIGHUP/SIGINT/SIGQUIT to default in a spawned `scootbg` child.
///
/// `cargo test` (unlike nextest) does not sanitize signal dispositions, so a
/// detached session would otherwise leave a daemon ignoring the signal the
/// test then sends and hang `a_signal_stops_the_daemon...`: `&` with job
/// control off ignores SIGINT/SIGQUIT (the ticket's observed `SigIgn`
/// `...1006`), while `nohup`/detached also ignores SIGHUP. The test controls
/// its own premise here; the daemon leaves an ignored signal ignored, and
/// SIGPIPE stays ignored (the Rust runtime's pipe behavior) while SIGTERM is
/// untouched (never ignored detached).
fn reset_hup_int_quit(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    // SAFETY: `pre_exec` runs after fork before exec; the closure only calls
    // async-signal-safe `signal(2)` setters and returns a status, with no
    // allocation or locking. The setters below are syntactically inside this
    // `unsafe` block (through the closure), which is what makes them checked.
    unsafe {
        command.pre_exec(|| {
            unsafe extern "C" {
                fn signal(sig: std::os::raw::c_int, handler: usize) -> usize;
            }
            const SIG_DFL: usize = 0;
            const SIGHUP: std::os::raw::c_int = 1;
            const SIGINT: std::os::raw::c_int = 2;
            const SIGQUIT: std::os::raw::c_int = 3;
            // Trivial setters for valid signals; a failure (SIG_ERR) aborts
            // the spawn loudly rather than hanging the test.
            if signal(SIGHUP, SIG_DFL) == usize::MAX
                || signal(SIGINT, SIG_DFL) == usize::MAX
                || signal(SIGQUIT, SIG_DFL) == usize::MAX
            {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

fn sway_bin() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("SCOOTBG_TEST_SWAY").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(explicit));
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join("sway"))
        .find(|candidate| candidate.is_file())
}

fn scoot_bin() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("SCOOTBG_TEST_SCOOT").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(explicit));
    }
    let sibling = scootbg_bin().with_file_name("scoot");
    sibling.is_file().then_some(sibling)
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
            std::env::temp_dir().join(format!("sbgt-{}-{nanos:08x}-{tag}", std::process::id()));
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
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct Session {
    pub scratch: Scratch,
    compositor: Option<Child>,
    pub wayland_display: String,
    /// `XDG_STATE_HOME` for every `scootbg` run here: a directory in the
    /// scratch one unless a test points it elsewhere (to share state
    /// between sessions), so no test restores another's wallpaper, or the
    /// user's.
    pub state_home: PathBuf,
    /// For a sway session: `swaymsg`'s expected path and sway's IPC socket.
    sway_ipc: Option<(PathBuf, PathBuf)>,
}

impl Session {
    /// Starts `scoot --headless --outputs 2`, or returns `None` (after
    /// saying why) when there is no `scoot` binary and it is not required.
    pub fn start(tag: &str) -> Option<Self> {
        Self::start_with(tag, 2, "")
    }

    /// Starts `scoot --headless --outputs N` with `config` as its config
    /// file; `None` as for [`Session::start`].
    pub fn start_with(tag: &str, outputs: u32, config: &str) -> Option<Self> {
        Self::launch(tag, outputs, config, None)
    }

    /// One `scoot --headless` output of `width` × `height` (`--width`,
    /// `--height`) rather than scoot's default size; `None` as for
    /// [`Session::start`].
    pub fn start_sized(tag: &str, width: u32, height: u32) -> Option<Self> {
        Self::launch(tag, 1, "", Some((width, height)))
    }

    fn launch(tag: &str, outputs: u32, config: &str, size: Option<(u32, u32)>) -> Option<Self> {
        let Some(scoot) = scoot_bin() else {
            if std::env::var_os("SCOOTBG_REQUIRE_SCOOT").is_some() {
                panic!(
                    "SCOOTBG_REQUIRE_SCOOT is set but there is no scoot binary: build it \
                     (`cargo build -p scoot`) or set SCOOTBG_TEST_SCOOT"
                );
            }
            eprintln!(
                "skipped -- no scoot binary beside {} (build `-p scoot`, or set \
                 SCOOTBG_TEST_SCOOT)",
                scootbg_bin().display()
            );
            return None;
        };
        let scratch = Scratch::new(tag);
        let config_path = scratch.0.join("config.toml");
        fs::write(&config_path, config).unwrap();
        let config = config_path;
        let log = fs::File::create(scratch.0.join("compositor.log")).unwrap();
        let mut compositor = Command::new(&scoot);
        compositor.args(["--headless", "--outputs", &outputs.to_string()]);
        if let Some((width, height)) = size {
            compositor.args([
                "--width",
                &width.to_string(),
                "--height",
                &height.to_string(),
            ]);
        }
        let compositor = compositor
            .arg("--socket")
            .arg(scratch.socket("scoot.sock"))
            .arg("--config")
            .arg(&config)
            .env("XDG_RUNTIME_DIR", &scratch.0)
            // What a `[wallpaper]` section's `scootbg apply-config` inherits
            // (tests/scoot_config.rs): the session's own state directory,
            // never the user's.
            .env("XDG_STATE_HOME", scratch.0.join("state"))
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", scoot.display()));
        let state_home = scratch.0.join("state");
        let mut session = Self {
            scratch,
            compositor: Some(compositor),
            wayland_display: String::new(),
            state_home,
            sway_ipc: None,
        };
        session.wayland_display = session.wait_for_wayland(|dir| {
            let ipc = socket_path(dir, "scoot.sock");
            is_socket(&ipc).then_some(ipc)
        });
        Some(session)
    }

    /// Starts a headless sway (pixman, no GPU, no input devices, one
    /// output), or returns `None` (after saying why) when there is no sway
    /// and it is not required.
    ///
    /// The binary is `$SCOOTBG_TEST_SWAY` if set, else `sway` on `PATH`; a
    /// headless instance in a scratch `XDG_RUNTIME_DIR` never touches a
    /// running session. `SCOOTBG_REQUIRE_SWAY` turns the skip into a
    /// failure, as `SCOOTBG_REQUIRE_SCOOT` does for scoot.
    pub fn sway(tag: &str) -> Option<Self> {
        let Some(sway) = sway_bin() else {
            if std::env::var_os("SCOOTBG_REQUIRE_SWAY").is_some() {
                panic!(
                    "SCOOTBG_REQUIRE_SWAY is set but there is no sway: put it on PATH or \
                     set SCOOTBG_TEST_SWAY"
                );
            }
            eprintln!("skipped -- no sway on PATH (or set SCOOTBG_TEST_SWAY)");
            return None;
        };
        let scratch = Scratch::new(tag);
        let config = scratch.0.join("sway.conf");
        // No swaybg (it would be a second background client), no Xwayland.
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
            .env("WLR_HEADLESS_OUTPUTS", "1")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("SWAYSOCK")
            .env_remove("DISPLAY")
            // A bus address, even one nothing listens on: nixpkgs' wrapper
            // otherwise starts sway under `dbus-run-session`, which needs a
            // system dbus config. A headless test sway needs no bus.
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", scratch.0.join("no-bus").display()),
            )
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log);
        // Its own process group: a packaged sway may run under a wrapper
        // (nixpkgs' starts it through `dbus-run-session`), and killing the
        // group reaches sway itself.
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let compositor = command
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", sway.display()));
        let state_home = scratch.0.join("state");
        let mut session = Self {
            scratch,
            compositor: Some(compositor),
            wayland_display: String::new(),
            state_home,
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

    /// `scoot msg ARGS` against this session's scoot (a scoot session
    /// only); panics unless it succeeds. Needs the `scoot` binary beside
    /// `scootbg`, as the sessions themselves do. The socket is the
    /// session's own (`scoot.sock` in its runtime directory).
    pub fn scoot_msg(&self, args: &[&str]) -> String {
        let scoot = scootbg_bin().with_file_name("scoot");
        let output = Command::new(&scoot)
            .arg("msg")
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.scratch.0)
            .env_remove("SCOOT_SOCKET")
            .output()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", scoot.display()));
        assert!(
            output.status.success(),
            "scoot msg {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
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
    /// sway on a CPU-starved CI runner can need longer than that, which
    /// would fail the first `swaymsg` of a test with "Unable to receive IPC
    /// response". Each try here is that same 3 s; trying again until
    /// [`PATIENCE`] makes a slow start-up slow instead of fatal. Only this
    /// read-only query is retried: a command that timed out may still run,
    /// so repeating it would not be the same as running it once. (The same
    /// wait as `scootui`'s test support, copied because scootbg does not
    /// depend on it.)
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

    /// Waits until the compositor's Wayland socket and its IPC socket
    /// (found by `ipc`) are both up.
    fn wait_for_wayland(&mut self, mut ipc: impl FnMut(&Path) -> Option<PathBuf>) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            // Both sockets: the Wayland one comes first and the IPC socket
            // once the compositor is fully up.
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

    pub fn socket(&self) -> PathBuf {
        self.scratch
            .socket(&format!("scootbg-{}.sock", self.wayland_display))
    }

    /// `scootbg` with this session's environment, and none of the
    /// variables that change what the daemon does inherited from the one
    /// the tests run in: a test that wants them sets them itself.
    pub fn scootbg(&self) -> Command {
        let mut command = Command::new(scootbg_bin());
        reset_hup_int_quit(&mut command);
        command
            .env("XDG_RUNTIME_DIR", &self.scratch.0)
            .env("WAYLAND_DISPLAY", &self.wayland_display)
            .env("XDG_STATE_HOME", &self.state_home)
            .env_remove("WAYLAND_SOCKET")
            .env_remove("WAYLAND_DEBUG")
            .env_remove("SCOOTBG_DEBUG_PATH")
            .env_remove("SCOOTBG_DEBUG_NO_FRACTIONAL_SCALE")
            .env_remove("SCOOTBG_DEBUG_HOLD_SAVES")
            .stdin(Stdio::null());
        command
    }

    /// `scootbg ARGS`, run to completion.
    pub fn run(&self, args: &[&str]) -> Output {
        self.scootbg().args(args).output().unwrap()
    }

    /// Starts `scootbg daemon` and waits until it answers a request, which
    /// means its poll loop is running (the socket file alone appears before
    /// the Wayland handshake, and a stale one is there before the daemon).
    pub fn daemon(&self) -> Child {
        self.daemon_with(&[])
    }

    /// [`Session::daemon`] with `args` after `daemon`.
    pub fn daemon_with(&self, args: &[&str]) -> Child {
        let mut command = self.scootbg();
        command.arg("daemon").args(args);
        self.start_daemon(command)
    }

    /// Starts `scootbg daemon` with `env` added and its stderr written to
    /// [`Session::daemon_log`] rather than a pipe, which a protocol trace
    /// (`WAYLAND_DEBUG`) could fill, and waits until it answers.
    pub fn daemon_logged(&self, env: &[(&str, &str)]) -> Child {
        let log = fs::File::create(self.daemon_log()).unwrap();
        let mut command = self.scootbg();
        command.arg("daemon").envs(env.iter().copied());
        let mut child = command.stdout(Stdio::null()).stderr(log).spawn().unwrap();
        let deadline = Instant::now() + PATIENCE;
        while !answers(&self.socket()) {
            if let Some(status) = child.try_wait().unwrap() {
                panic!(
                    "scootbg daemon exited during start-up ({status}): {}",
                    fs::read_to_string(self.daemon_log()).unwrap_or_default()
                );
            }
            assert!(Instant::now() < deadline, "the daemon never answered");
            std::thread::sleep(Duration::from_millis(10));
        }
        child
    }

    /// Where [`Session::daemon_logged`] writes the daemon's stderr.
    pub fn daemon_log(&self) -> PathBuf {
        self.scratch.0.join("scootbg.log")
    }

    /// `scootbg query`'s reply, parsed.
    pub fn query(&self) -> serde_json::Value {
        let output = self.run(&["query"]);
        assert!(
            output.status.success(),
            "query: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// Queries until `done` holds for the output list, failing after
    /// [`PATIENCE`] with the last reply. Returns the list.
    pub fn query_until(
        &self,
        what: &str,
        mut done: impl FnMut(&[serde_json::Value]) -> bool,
    ) -> Vec<serde_json::Value> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let reply = self.query();
            let outputs = reply["outputs"].as_array().cloned().unwrap_or_default();
            if done(&outputs) {
                return outputs;
            }
            assert!(
                Instant::now() < deadline,
                "never {what}; last reply: {reply}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// One request to scoot's own control socket (a scoot session only),
    /// its reply parsed.
    pub fn scoot_ipc(&self, request: &str) -> serde_json::Value {
        let stream = UnixStream::connect(self.scoot_socket()).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        (&stream).write_all(request.as_bytes()).unwrap();
        (&stream).write_all(b"\n").unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("scoot replied {line:?}: {e}"))
    }

    fn start_daemon(&self, mut command: Command) -> Child {
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + PATIENCE;
        while !answers(&self.socket()) {
            if let Some(status) = child.try_wait().unwrap() {
                panic!(
                    "scootbg daemon exited during start-up ({status}): {}",
                    stderr_of(&mut child)
                );
            }
            assert!(Instant::now() < deadline, "the daemon never answered");
            std::thread::sleep(Duration::from_millis(10));
        }
        child
    }

    /// Kills the compositor (SIGKILL: it gets no chance to say goodbye),
    /// and for sway its whole process group (see [`Session::sway`]).
    pub fn kill_compositor(&mut self) {
        if let Some(mut compositor) = self.compositor.take() {
            if self.sway_ipc.is_some() {
                let group = rustix::process::Pid::from_child(&compositor);
                let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
            }
            let _ = compositor.kill();
            let _ = compositor.wait();
        }
    }

    /// Sends `number` to the compositor: SIGSTOP leaves every client
    /// waiting for it until SIGCONT (or the session's end, which SIGKILLs
    /// it).
    pub fn signal_compositor(&self, number: rustix::process::Signal) {
        signal(self.compositor.as_ref().unwrap(), number);
    }

    /// The `scoot` control socket (a scoot session only).
    pub fn scoot_socket(&self) -> PathBuf {
        self.scratch.socket("scoot.sock")
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.kill_compositor();
    }
}

/// Whether a daemon answers a `version` request on `socket`.
pub fn answers(socket: &Path) -> bool {
    let Ok(stream) = UnixStream::connect(socket) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(PATIENCE));
    let mut line = String::new();
    (&stream)
        .write_all(b"{\"protocol\":1,\"type\":\"version\"}\n")
        .is_ok()
        && BufReader::new(&stream).read_line(&mut line).is_ok()
        && line.contains("\"version\"")
}

pub fn is_socket(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_socket())
        .unwrap_or(false)
}

/// A test that cannot run on this machine: says why and returns, so the
/// caller passes as skipped. Under `SCOOTBG_REQUIRE_SCOOT` (CI's
/// integration job) it fails instead: CI's runners have every facility
/// these skips wait for (no address-space limit, `/proc/PID/smaps_rollup`),
/// so a skip there means something broke. Call it after stopping the
/// daemon, so a failure leaves no process behind.
pub fn skip_unless_required(why: &str) {
    assert!(
        std::env::var_os("SCOOTBG_REQUIRE_SCOOT").is_none(),
        "SCOOTBG_REQUIRE_SCOOT is set, so this test must run, but it cannot: {why}"
    );
    eprintln!("skipped -- {why}");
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
            panic!("the daemon did not exit within {PATIENCE:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Waits until the daemon is down to its one thread, failing the test after
/// [`PATIENCE`]. A `set` replies before the thread that saves its state has
/// even started, and when it does it maps its stack and a 64 MiB malloc
/// arena: a test that reads the daemon's `VmSize` first and lowers
/// `RLIMIT_AS` to just above it then leaves that thread (or the decoding
/// thread, whichever the scheduler runs first) without room, and the daemon
/// aborts. Once the thread has ended its arena is free for the next thread to
/// reuse, so the size read afterwards is the one a draw starts from.
pub fn wait_for_saver_idle(pid: u32) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let busy = fs::read_dir(format!("/proc/{pid}/task")).is_ok_and(|tasks| tasks.count() > 1);
        if !busy {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the saver thread did not end within {PATIENCE:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `profile`'s state file.
pub fn state_file(session: &Session, profile: &str) -> PathBuf {
    session.state_home.join("scootbg").join(profile)
}

/// What `profile`'s state file holds (nothing, if there is none yet).
pub fn read_state(session: &Session, profile: &str) -> String {
    std::fs::read_to_string(state_file(session, profile)).unwrap_or_default()
}

/// Waits until the state file holds `line`. A `set` is answered before its
/// save is on disk, and the daemon waits only a bounded while for that save
/// on its way out: a test that stops a daemon and expects the next one to
/// restore waits for the save itself, so a disk slower than that wait
/// cannot lose the wallpaper it looks for.
pub fn saved(session: &Session, profile: &str, line: &str) {
    let deadline = Instant::now() + PATIENCE;
    while !read_state(session, profile).lines().any(|l| l == line) {
        assert!(
            Instant::now() < deadline,
            "never saved {line:?}: {:?}",
            read_state(session, profile)
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whatever the child wrote to stderr (it must have been piped and have
/// exited).
pub fn stderr_of(child: &mut Child) -> String {
    let mut text = String::new();
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut text);
    }
    text
}

/// Sends `signal` to `child`.
pub fn signal(child: &Child, signal: rustix::process::Signal) {
    let pid = rustix::process::Pid::from_child(child);
    rustix::process::kill_process(pid, signal).unwrap();
}
