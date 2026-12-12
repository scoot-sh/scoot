//! Native screenshots of the lock screen, for review beside the lab's:
//! every field state in afterglow and linen at 1920x1080, over scootbg's
//! real blurred wallpaper, plus the zero-config screen and the looks whose
//! text takes the right (frostline, sumi) at rest, and the add-on looks
//! (every look in `addons/looks/`) at rest. Runs only when
//! `SCOOTLOCK_SHOTS=DIR` names where to write them (and skips without the
//! `scoot` and `scootbg` binaries beside the locker). With
//! `SCOOTLOCK_SHOTS_PICTURE=FILE` also, each look is shot once more with
//! that file as the user's AccountsService picture.
//!
//! The look is the real render: `scoot look build NAME` over the repo's
//! `looks/`, its `greet.toml` placed where `scoot look apply` puts it.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::Value;

/// The re-executed locker (`common::child`). A no-op in a normal run.
#[test]
fn child() {
    common::child();
}

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Desk {
    dir: PathBuf,
    display: String,
    _scoot: Kill,
}

fn bin(name: &str) -> PathBuf {
    Path::new(env!("CARGO_BIN_EXE_scootlock")).with_file_name(name)
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn wait(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !check() {
        assert!(Instant::now() < deadline, "never {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

impl Desk {
    fn env(&self, command: &mut Command) {
        command
            .env("XDG_RUNTIME_DIR", &self.dir)
            .env("WAYLAND_DISPLAY", &self.display)
            .env("XDG_STATE_HOME", self.dir.join("state"))
            .env("XDG_CONFIG_HOME", self.dir.join("config"))
            .env("XDG_CACHE_HOME", self.dir.join("cache"))
            .env_remove("SCOOT_LOOK_STATE")
            .stdin(Stdio::null());
    }

    fn start(tag: &str) -> Desk {
        let dir = std::env::temp_dir().join(format!("sls-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["state", "config", "cache"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        std::fs::write(dir.join("config.toml"), "").unwrap();
        let log = std::fs::File::create(dir.join("scoot.log")).unwrap();
        let scoot = Command::new(bin("scoot"))
            .args([
                "--headless",
                "--outputs",
                "2",
                "--width",
                "1920",
                "--height",
                "1080",
            ])
            .arg("--socket")
            .arg(dir.join("scoot.sock"))
            .arg("--config")
            .arg(dir.join("config.toml"))
            .env("XDG_RUNTIME_DIR", &dir)
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("XDG_CACHE_HOME", dir.join("cache"))
            .env("XKB_DEFAULT_LAYOUT", "us,de")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap();
        let scoot = Kill(scoot);
        wait("scoot up", || dir.join("scoot.sock").exists());
        let display = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .find(|n| n.starts_with("wayland-") && !n.ends_with(".lock"))
            .unwrap();
        Desk {
            dir,
            display,
            _scoot: scoot,
        }
    }

    fn ipc(&self, request: &str) -> Value {
        let stream = UnixStream::connect(self.dir.join("scoot.sock")).unwrap();
        (&stream).write_all(request.as_bytes()).unwrap();
        (&stream).write_all(b"\n").unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn shot(&self, output: u32, path: &Path) {
        let reply = self.ipc(&format!(
            r#"{{"type":"screenshot","output":{output},"cursor":false}}"#
        ));
        let png = base64::engine::general_purpose::STANDARD
            .decode(reply["png"].as_str().unwrap())
            .unwrap();
        std::fs::write(path, png).unwrap();
    }

    fn type_text(&self, text: &str) {
        self.ipc(&format!(
            r#"{{"type":"type","text":{}}}"#,
            serde_json::to_string(text).unwrap()
        ));
    }

    fn key(&self, keys: &str) {
        self.ipc(&format!(r#"{{"type":"key","keys":"{keys}"}}"#));
    }

    fn locked(&self) -> bool {
        self.ipc(r#"{"type":"locked"}"#)["locked"] == true
    }

    /// The look's rendered fragment, where `scoot look apply` puts it.
    fn look(&self, name: &str) {
        self.look_in(&repo().join("looks"), name);
    }

    /// [`Desk::look`] over another looks directory (the add-ons).
    fn look_in(&self, looks: &Path, name: &str) {
        let out = self.dir.join("build");
        let status = Command::new(bin("scoot"))
            .args(["look", "build", name, "--out"])
            .arg(&out)
            .env("SCOOT_LOOKS_DIR", looks)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "scoot look build {name}");
        let look = self.dir.join("state/scoot/look");
        std::fs::create_dir_all(&look).unwrap();
        std::fs::copy(out.join("greet.toml"), look.join("greet.toml")).unwrap();
    }

    /// scootbg showing `wallpaper`, with both lock pictures written.
    fn wallpaper(&self, wallpaper: &Path) -> Kill {
        let mut daemon = Command::new(bin("scootbg"));
        daemon.arg("daemon");
        self.env(&mut daemon);
        let daemon = Kill(
            daemon
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let socket = self.dir.join(format!("scootbg-{}.sock", self.display));
        wait("scootbg up", || socket.exists());
        let mut set = Command::new(bin("scootbg"));
        set.arg("set").arg(wallpaper);
        self.env(&mut set);
        assert!(set.stdout(Stdio::null()).status().unwrap().success());
        let index = self
            .dir
            .join(format!("scootbg-{}.lockscreen/index", self.display));
        wait("both lock pictures", || {
            std::fs::read_to_string(&index).is_ok_and(|t| t.lines().count() >= 2)
        });
        daemon
    }

    fn locker(&self, mode: &str) -> Kill {
        self.locker_with(mode, None)
    }

    /// A locker reading the user's picture from `icons`, when given.
    fn locker_with(&self, mode: &str, icons: Option<&Path>) -> Kill {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["child", "--exact", "--nocapture", "--test-threads=1"]);
        self.env(&mut command);
        // Never the machine's own pictures: an empty directory by default.
        let empty = self.dir.join("no-icons");
        std::fs::create_dir_all(&empty).unwrap();
        command.env("SCOOTLOCK_CHILD_ICONS", icons.unwrap_or(&empty));
        let child = command
            .env("SCOOTLOCK_CHILD", mode)
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(self.dir.join(format!("{}.log", mode.len()))).unwrap())
            .spawn()
            .unwrap();
        wait("locked", || self.locked());
        std::thread::sleep(Duration::from_millis(800));
        Kill(child)
    }
}

fn settle() {
    std::thread::sleep(Duration::from_millis(400));
}

#[test]
fn native_shots() {
    let Some(out) = std::env::var_os("SCOOTLOCK_SHOTS").map(PathBuf::from) else {
        return;
    };
    if !bin("scoot").is_file() || !bin("scootbg").is_file() {
        eprintln!("skipped -- build scoot and scootbg beside scootlock");
        return;
    }
    std::fs::create_dir_all(&out).unwrap();

    // Zero config: no look state, no wallpaper daemon.
    {
        let desk = Desk::start("zero");
        let _lock = desk.locker("password:right");
        desk.shot(1, &out.join("zero-config-idle.png"));
        desk.shot(2, &out.join("zero-config-other-output.png"));
    }

    // The looks whose scene puts the subject on the left: the text on the
    // right, on both outputs.
    for look in ["frostline", "sumi"] {
        let desk = Desk::start(look);
        desk.look(look);
        let _bg = desk.wallpaper(&repo().join("looks").join(look).join("wallpaper.webp"));
        let _lock = desk.locker("password:right");
        desk.shot(1, &out.join(format!("state-idle-{look}.png")));
        desk.shot(2, &out.join(format!("other-output-{look}.png")));
    }

    // Every add-on look, over its own photo, at rest on both outputs.
    let addons = repo().join("addons/looks");
    let mut names: Vec<String> = std::fs::read_dir(&addons)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().join("look.toml").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no add-on looks in {}", addons.display());
    for look in &names {
        let desk = Desk::start(look);
        desk.look_in(&addons, look);
        let _bg = desk.wallpaper(&addons.join(look).join("wallpaper.webp"));
        let _lock = desk.locker("password:right");
        desk.shot(1, &out.join(format!("state-idle-{look}.png")));
        desk.shot(2, &out.join(format!("other-output-{look}.png")));
    }

    for look in ["afterglow", "linen"] {
        let desk = Desk::start(look);
        desk.look(look);
        let _bg = desk.wallpaper(&repo().join("looks").join(look).join("wallpaper.webp"));
        let shot = |name: &str| desk.shot(1, &out.join(format!("state-{name}-{look}.png")));
        if let Some(picture) = std::env::var_os("SCOOTLOCK_SHOTS_PICTURE") {
            use std::os::unix::ffi::OsStrExt;
            let icons = desk.dir.join("icons");
            std::fs::create_dir_all(&icons).unwrap();
            let login = scootlock::sys::passwd::lookup(rustix::process::getuid().as_raw())
                .unwrap()
                .login;
            std::fs::copy(
                picture,
                icons.join(std::ffi::OsStr::from_bytes(login.as_bytes())),
            )
            .unwrap();
            // Killed after its shot: the session stays locked, and the
            // next locker takes the lock over.
            let pictured = desk.locker_with("password:right", Some(&icons));
            shot("idle-picture");
            drop(pictured);
        }
        let mut lock = desk.locker("password:right");
        shot("idle");
        desk.shot(2, &out.join(format!("other-output-{look}.png")));
        desk.type_text("hunter2x");
        desk.key("Caps_Lock");
        settle();
        shot("typing-caps-layout");
        desk.key("Caps_Lock");
        desk.key("Escape");
        desk.type_text("wrong");
        desk.key("Return");
        settle();
        shot("failed");
        for _ in 0..2 {
            desk.type_text("wrong");
            desk.key("Return");
            settle();
        }
        shot("lockout");
        std::thread::sleep(Duration::from_millis(2200));
        shot("lockout-over");
        desk.type_text("right");
        desk.key("Return");
        let deadline = Instant::now() + Duration::from_secs(10);
        while lock.0.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline, "never unlocked");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!desk.locked());

        let marker = desk.dir.join("checking");
        let _block = desk.locker(&format!("block:{}", marker.display()));
        desk.type_text("hunter2");
        desk.key("Return");
        wait("the check to start", || marker.is_file());
        std::thread::sleep(Duration::from_millis(500));
        shot("checking");
        let _ = &mut lock;
    }
}
