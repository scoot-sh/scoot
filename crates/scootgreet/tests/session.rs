//! The login screen's whole chain, as greetd starts it: the shipped
//! `scripts/scootgreet-greeter` and `scripts/scootgreet-fallback` around
//! the real `scootgreet session`, against the fake greetd. cage, the
//! greeter and agreety are stand-in scripts.
//! `scripts/scootgreet-greetd-test` runs the same chain on a real greetd
//! with the real agreety and cage.

#[expect(dead_code, reason = "the login tests use the rest")]
mod support;

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use scoot_rt::test_support::write_executable;
use scootui::test_support::Reaper;
use support::fake_greetd::{FakeGreetd, Pam};

const BIN: &str = env!("CARGO_BIN_EXE_scootgreet");
const SCRIPTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/scootgreet");
const SESSION: &str = "/run/it's a \"session\" --flag=$HOME";

/// What cage 0.3.1 does with its status: the greeter's, or 128 + N.
const CAGE: &str = "while [ \"$1\" != -- ]; do shift; done; shift; \"$@\"";
/// Says it is alive, logs in through greetd, says so.
const LOGS_IN: &str = "printf . >&$SCOOTGREET_ALIVE_FD
echo hunter2 | @bin@ login --user alice --session test || exit 1
printf S >&$SCOOTGREET_ALIVE_FD";

fn quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// One way to break a [`Rig`].
type Break = Box<dyn Fn(&Rig)>;

fn breaks(how: impl Fn(&Rig) + 'static) -> Break {
    Box::new(how)
}

fn remove(name: &'static str) -> Break {
    breaks(move |rig| std::fs::remove_file(rig.path(name)).expect("removed"))
}

fn disable(name: &'static str) -> Break {
    breaks(move |rig| {
        let mode = std::fs::Permissions::from_mode(0o644);
        std::fs::set_permissions(rig.path(name), mode).expect("chmod");
    })
}

fn replace(name: &'static str, body: &'static str) -> Break {
    breaks(move |rig| rig.script(name, body))
}

/// A directory with every part of the chain in it, each of which a test may
/// then break.
struct Rig {
    dir: tempfile::TempDir,
    greetd: FakeGreetd,
}

/// Set, to the rig's directory, for everything a rig starts.
const MARK: &str = "SCOOTGREET_TEST_RIG";

/// Also when an assertion fails: a chain runs in process groups of its own,
/// which no test runner stops, and a log writer waits at a FIFO for ever.
impl Drop for Rig {
    fn drop(&mut self) {
        let mark = format!("{MARK}={}", self.dir.path().display());
        // What is killed may just have started another.
        for _ in 0..100 {
            let left = marked(&mark);
            if left.is_empty() {
                return;
            }
            let _ = Command::new("kill")
                .arg("-KILL")
                .args(&left)
                .stderr(Stdio::null())
                .status();
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// The live processes with `mark` in their environment.
fn marked(mark: &str) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let pid = entry.file_name().to_string_lossy().into_owned();
        let environ = std::fs::read(entry.path().join("environ")).unwrap_or_default();
        if environ.split(|&b| b == 0).any(|var| var == mark.as_bytes()) && !gone(&pid) {
            found.push(pid);
        }
    }
    found
}

impl Rig {
    fn new() -> Self {
        let rig = Self {
            dir: tempfile::tempdir().expect("tempdir"),
            greetd: FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "hunter2")])]),
        };
        std::fs::create_dir_all(rig.path("share/wayland-sessions")).expect("mkdir");
        std::fs::create_dir(rig.path("state")).expect("mkdir");
        std::fs::write(
            rig.path("share/wayland-sessions/test.desktop"),
            "[Desktop Entry]\nName=test\nExec=/run/test-session\n",
        )
        .expect("write");
        // The wrapper runs `scootgreet session --cage … --log …`; the rest of
        // what a test needs is added here.
        // A journal socket in the rig, never the machine's: a test that
        // wants one listens there.
        let journal = scoot_rt::test_support::socket_path(rig.dir.path(), "journal");
        rig.script(
            "scootgreet",
            &format!(
                "exec {BIN} \"$@\" --greeter {} --config {} --journal {}",
                rig.word("greeter"),
                rig.word("greet.toml"),
                quote(journal.to_str().expect("UTF-8")),
            ),
        );
        rig.script("cage", CAGE);
        rig.script("greeter", &LOGS_IN.replace("@bin@", BIN));
        rig.agreety(&[0]);
        rig.install(SESSION, &rig.path("state/fallback.log"));
        rig
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn word(&self, name: &str) -> String {
        quote(self.path(name).to_str().expect("UTF-8"))
    }

    fn script(&self, name: &str, body: &str) {
        write_executable(self.path(name), format!("#!/bin/sh\n{body}\n")).expect("script");
    }

    /// An agreety that notes its arguments and exits with each of
    /// `statuses` in turn.
    fn agreety(&self, statuses: &[u8]) {
        let calls = self.word("calls");
        let mut body = format!("echo \"$#\" \"$@\" >>{calls}\ncase $(wc -l <{calls}) in\n");
        for (index, status) in statuses.iter().enumerate() {
            body.push_str(&format!("{}) exit {status} ;;\n", index + 1));
        }
        body.push_str("esac\nexit 99");
        self.script("agreety", &body);
    }

    /// Installs both shipped scripts, as a package would.
    fn install(&self, session: &str, log: &Path) {
        for name in ["scootgreet-greeter", "scootgreet-fallback"] {
            let mut text =
                std::fs::read_to_string(Path::new(SCRIPTS).join(name)).expect("shipped script");
            for (key, value) in [
                ("@scootgreet@", self.word("scootgreet")),
                ("@cage@", self.word("cage")),
                ("@fallback@", self.word("scootgreet-fallback")),
                ("@log@", quote(log.to_str().expect("UTF-8"))),
                ("@agreety@", self.word("agreety")),
                ("@session@", quote(session)),
            ] {
                text = text.replace(&format!("={key}\n"), &format!("={value}\n"));
            }
            write_executable(self.path(name), text).expect("script");
        }
    }

    /// greetd's own way of starting its greeter.
    fn start(&self) -> Child {
        Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("exec {}", self.word("scootgreet-greeter")))
            .env(MARK, self.dir.path())
            // A stale one, as greetd's own environment may carry: the chain
            // must not pass it on to a login screen whose stderr is not it.
            .env("JOURNAL_STREAM", "0:0")
            .env("DBUS_SYSTEM_BUS_ADDRESS", no_bus(self.dir.path()))
            .env("GREETD_SOCK", self.greetd.path())
            .env("XDG_DATA_DIRS", self.path("share"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawns")
    }

    fn run(&self) -> Output {
        self.start().wait_with_output().expect("exits")
    }

    /// agreety's arguments, one line per run: the count, then each.
    fn calls(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.path("calls")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.path("state/fallback.log")).unwrap_or_default()
    }

    /// The wrapper writes its line in the background.
    fn wait_for_log(&self, text: &str) {
        wait_for(&format!("{text:?} in the log"), || {
            self.log().contains(text)
        });
    }

    fn pid(&self, name: &str) -> String {
        let read = || std::fs::read_to_string(self.path(name)).unwrap_or_default();
        wait_for(name, || read().ends_with('\n'));
        read().trim().to_owned()
    }
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < until, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Dead, or a zombie nobody has reaped yet.
fn gone(pid: &str) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    matches!(
        stat.rsplit(") ")
            .next()
            .and_then(|rest| rest.chars().next()),
        None | Some('Z' | 'X')
    )
}

fn parent(pid: &str) -> String {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).expect("it runs");
    stat.rsplit(") ")
        .next()
        .and_then(|rest| rest.split(' ').nth(1))
        .expect("a parent pid")
        .to_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// One text login, with the session command exactly as installed.
fn one_text_login() -> Vec<String> {
    vec![format!("2 --cmd {SESSION}")]
}

#[test]
fn a_graphical_login_starts_no_text_login() {
    let rig = Rig::new();
    let output = rig.run();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(rig.greetd.scheduled().expect("scheduled").user, "alice");
    assert!(rig.calls().is_empty());
    assert_eq!(rig.log(), "");
}

/// Every part of the chain, broken each way it can break: always a text
/// login that starts the session, and a log that says what happened.
#[test]
fn whatever_breaks_a_text_login_follows() {
    let cases = [
        // The supervisor itself.
        ("supervisor missing", remove("scootgreet"), 127, ""),
        ("supervisor not executable", disable("scootgreet"), 126, ""),
        (
            "supervisor exits at once",
            replace("scootgreet", "exit 3"),
            3,
            "",
        ),
        (
            "supervisor aborts",
            replace("scootgreet", "kill -ABRT $$"),
            134,
            "",
        ),
        (
            "supervisor given a bad flag",
            replace(
                "scootgreet",
                concat!("exec ", env!("CARGO_BIN_EXE_scootgreet"), " session --no"),
            ),
            2,
            "",
        ),
        // cage.
        ("cage missing", remove("cage"), 1, "cannot run "),
        ("cage not executable", disable("cage"), 1, "cannot run "),
        (
            "cage is not a program",
            breaks(|rig| {
                write_executable(rig.path("cage"), "\u{7f}ELF nonsense").expect("write");
            }),
            1,
            // `execvp` hands it to the shell, which cannot run it either.
            "exited with status 12",
        ),
        (
            "cage fails",
            replace("cage", "exit 1"),
            1,
            "the login screen exited with status 1",
        ),
        (
            "cage killed",
            replace("cage", "kill -KILL $$"),
            1,
            "cage was killed by signal 9",
        ),
        (
            "cage exits 0 with nobody logged in",
            replace("cage", "exit 0"),
            1,
            "closed without a login",
        ),
        // The greeter.
        ("greeter missing", remove("greeter"), 1, "cannot run "),
        (
            "greeter never draws",
            breaks(|rig| {
                rig.script("greeter", "exec sleep 60");
                std::fs::write(rig.path("greet.toml"), "startup-timeout = 1").expect("write");
            }),
            1,
            "no first frame within 1 s",
        ),
        (
            "greeter crashes after drawing",
            replace("greeter", "printf . >&$SCOOTGREET_ALIVE_FD; kill -SEGV $$"),
            1,
            "signal 11",
        ),
    ];
    for (what, break_it, status, reason) in cases {
        let rig = Rig::new();
        break_it(&rig);
        let output = rig.run();
        let err = stderr(&output);
        assert_eq!(output.status.code(), Some(0), "{what}: {err}");
        assert_eq!(rig.calls(), one_text_login(), "{what}: {err}");
        assert!(rig.greetd.scheduled().is_none(), "{what}");
        rig.wait_for_log(&format!(
            "scootgreet-greeter: scootgreet session exited with status {status}\n"
        ));
        assert!(rig.log().contains(reason), "{what}: {}", rig.log());
        assert!(err.contains(reason), "{what}: on the console too: {err}");
    }
}

#[test]
fn a_greeter_killed_at_a_prompt_leaves_greetd_ready_for_the_text_login() {
    let rig = Rig::new();
    // Holds the prompt open: its answers never come.
    rig.script(
        "greeter",
        &format!(
            "printf . >&$SCOOTGREET_ALIVE_FD
echo $$ >{}
sleep 60 | exec {BIN} login --user alice --session test",
            rig.word("pid")
        ),
    );
    let chain = rig.start();
    rig.greetd
        .wait_for("a login at its prompt", FakeGreetd::configuring);
    let killed = Command::new("kill")
        .args(["-KILL", &rig.pid("pid")])
        .status();
    assert!(killed.expect("kill runs").success());
    let output = chain.wait_with_output().expect("exits");
    assert_eq!(rig.calls(), one_text_login(), "{}", stderr(&output));
    assert!(
        !rig.greetd.configuring(),
        "the half-done login is cancelled"
    );
    assert_eq!(
        rig.greetd.request_types().last().map(String::as_str),
        Some("cancel_session")
    );
    rig.wait_for_log("status 137 (signal 9)");
}

#[test]
fn a_login_a_dead_greeter_left_is_cancelled_before_the_screen_starts() {
    use std::io::Write as _;
    let rig = Rig::new();
    let mut stream = std::os::unix::net::UnixStream::connect(rig.greetd.path()).expect("connects");
    let body = br#"{"type":"create_session","username":"alice"}"#;
    let length = u32::try_from(body.len()).expect("short").to_ne_bytes();
    stream
        .write_all(&[&length[..], body].concat())
        .expect("sent");
    rig.greetd
        .wait_for("a half-done login", FakeGreetd::configuring);
    drop(stream);
    let output = rig.run();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        rig.greetd.request_types()[..3],
        ["create_session", "cancel_session", "cancel_session"]
    );
    assert!(rig.greetd.scheduled().is_some());
}

#[test]
fn a_greetd_that_does_not_answer_delays_the_login_but_does_not_stop_it() {
    let rig = Rig::new();
    rig.script("greeter", "exit 1");
    let sock = scoot_rt::test_support::socket_path(rig.dir.path(), "mute");
    // Accepts (the backlog does) and never answers.
    let _mute = std::os::unix::net::UnixListener::bind(&sock).expect("bind");
    let output = Command::new(rig.path("scootgreet-greeter"))
        .env("GREETD_SOCK", &sock)
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(rig.calls(), one_text_login(), "{}", stderr(&output));
    assert!(stderr(&output).contains("cancelling a stale login"));
}

/// A config that cannot be used neither stops the login screen nor goes
/// unmentioned.
#[test]
fn a_bad_config_still_gets_the_login_screen() {
    for text in ["startup-timeout = ", "startup-timeout = \"soon\""] {
        let rig = Rig::new();
        std::fs::write(rig.path("greet.toml"), text).expect("write");
        let output = rig.run();
        let err = stderr(&output);
        assert!(rig.greetd.scheduled().is_some(), "{text}: {err}");
        assert!(rig.calls().is_empty(), "{text}");
        assert!(err.contains("using 15 s for startup-timeout"), "{err}");
    }
}

#[test]
fn a_log_that_cannot_be_written_does_not_stop_the_text_login() {
    let rig = Rig::new();
    let fifo = rig.path("fifo");
    let made = Command::new("mkfifo").arg(&fifo).status();
    assert!(made.expect("mkfifo runs").success());
    let closed = rig.path("closed");
    std::fs::create_dir(&closed).expect("mkdir");
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o555)).expect("chmod");
    for (log, supervisor) in [
        (rig.path("no/such/dir/fallback.log"), "exit 1"),
        (closed.join("fallback.log"), "exit 1"),
        (PathBuf::from("/dev/full"), "exit 1"),
        (fifo.clone(), "exit 1"),
        // And with the supervisor there to try it as well.
        (fifo, ""),
    ] {
        let _ = std::fs::remove_file(rig.path("calls"));
        rig.script("greeter", "exit 1");
        let run = format!("exec {BIN} \"$@\" --greeter {}", rig.word("greeter"));
        rig.script(
            "scootgreet",
            if supervisor.is_empty() {
                &run
            } else {
                supervisor
            },
        );
        rig.install(SESSION, &log);
        let started = Instant::now();
        let mut chain = Command::new(rig.path("scootgreet-greeter"))
            .env(MARK, rig.dir.path())
            .env("DBUS_SYSTEM_BUS_ADDRESS", no_bus(rig.dir.path()))
            .env("GREETD_SOCK", rig.greetd.path())
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawns");
        // Not `wait_with_output`: a log writer stuck on the FIFO holds no
        // end of the pipe, but may outlive the chain.
        assert!(chain.wait().expect("exits").success());
        assert_eq!(rig.calls(), one_text_login(), "{}", log.display());
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{}",
            log.display()
        );
        if !supervisor.is_empty() {
            let mut err = String::new();
            use std::io::Read as _;
            chain
                .stderr
                .take()
                .expect("stderr")
                .read_to_string(&mut err)
                .expect("reads");
            assert_eq!(err, "", "no shell noise over the login prompt");
        }
    }
    // Lets the log writers still waiting for a reader of the FIFO go.
    let reader = std::fs::File::options()
        .read(true)
        .write(true)
        .open(rig.path("fifo"));
    std::thread::sleep(Duration::from_millis(200));
    drop(reader);
}

/// A greeter that says it is alive, notes its pid and stays.
fn stays(rig: &Rig) {
    rig.script(
        "greeter",
        &format!(
            "printf . >&$SCOOTGREET_ALIVE_FD; echo $$ >{}; exec sleep 60",
            rig.word("greeter.pid")
        ),
    );
    rig.script(
        "cage",
        &format!("echo $$ >{}\n{CAGE}", rig.word("cage.pid")),
    );
}

#[test]
fn a_dead_supervisor_takes_cage_with_it() {
    for signal in ["-KILL", "-ABRT", "-TERM"] {
        let rig = Rig::new();
        stays(&rig);
        let chain = rig.start();
        let cage = rig.pid("cage.pid");
        rig.pid("greeter.pid");
        let supervisor = parent(&cage);
        let killed = Command::new("kill").args([signal, &supervisor]).status();
        assert!(killed.expect("kill runs").success());
        wait_for("cage to go", || gone(&cage));
        // The stand-in greeter does not notice its display is gone, so its
        // end of stderr stays open: wait for the text login instead.
        wait_for("the text login", || rig.calls() == one_text_login());
        let _ = Command::new("kill").arg(rig.pid("greeter.pid")).status();
        chain.wait_with_output().expect("exits");
    }
}

/// It would otherwise run on beside the text login for ever: hung, it does
/// not see that its display is gone either.
#[test]
fn a_hung_login_screen_goes_with_a_dead_supervisor() {
    for signal in ["-KILL", "-TERM"] {
        let rig = Rig::new();
        stays(&rig);
        rig.script(
            "greeter",
            &format!(
                "echo $$ >{}; SCOOTGREET_TEST_HANG=1 exec {BIN} \"$@\"",
                rig.word("greeter.pid")
            ),
        );
        let chain = rig.start();
        let greeter = rig.pid("greeter.pid");
        wait_for("the login screen itself", || {
            std::fs::read(format!("/proc/{greeter}/cmdline"))
                .is_ok_and(|line| line.starts_with(BIN.as_bytes()))
        });
        // It asks to go with cage before it hangs.
        std::thread::sleep(Duration::from_millis(200));
        let supervisor = parent(&rig.pid("cage.pid"));
        let killed = Command::new("kill").args([signal, &supervisor]).status();
        assert!(killed.expect("kill runs").success());
        wait_for("the login screen to go", || gone(&greeter));
        chain.wait_with_output().expect("exits");
        assert_eq!(rig.calls(), one_text_login());
    }
}

#[test]
fn greetd_stopping_the_wrapper_stops_the_supervisor_and_cage() {
    let rig = Rig::new();
    stays(&rig);
    let mut chain = rig.start();
    let cage = rig.pid("cage.pid");
    let greeter = rig.pid("greeter.pid");
    // What greetd sends, to the only pid it knows.
    let pid = chain.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .expect("kill runs")
            .success()
    );
    chain.wait().expect("exits");
    wait_for("cage to go", || gone(&cage));
    assert!(rig.calls().is_empty(), "greetd is stopping: no text login");
    let _ = Command::new("kill").arg(&greeter).status();
}

/// A script that died before its children asked to die with it: no login
/// screen starts that nothing would stop.
#[test]
fn nothing_starts_for_a_parent_that_is_gone() {
    let rig = Rig::new();
    rig.script("cage", &format!("echo started >{}", rig.word("started")));
    // Alive, and not the parent of what is started here.
    let other = Command::new("sleep").arg("60").spawn().expect("sleeps");
    let other = Reaper(other);
    let stranger = other.0.id().to_string();
    let (cage, greeter) = (rig.path("cage"), rig.path("greeter"));
    let (cage, greeter) = (
        cage.to_str().expect("UTF-8"),
        greeter.to_str().expect("UTF-8"),
    );
    let own = std::process::id().to_string();
    let log = rig.path("state/fallback.log");
    for (args, status, started) in [
        (
            vec![
                "session",
                "--cage",
                cage,
                "--greeter",
                greeter,
                "--log",
                log.to_str().expect("UTF-8"),
                "--parent",
                &stranger,
            ],
            1,
            false,
        ),
        (
            vec!["run-cage", &stranger, cage, greeter, "/greet.toml"],
            127,
            false,
        ),
        // And with the right one it does start.
        (
            vec!["run-cage", &own, cage, greeter, "/greet.toml"],
            0,
            true,
        ),
    ] {
        let output = Command::new(BIN)
            .args(&args)
            .env(MARK, rig.dir.path())
            .env("DBUS_SYSTEM_BUS_ADDRESS", no_bus(rig.dir.path()))
            .env("GREETD_SOCK", rig.greetd.path())
            .stdin(Stdio::null())
            .output()
            .expect("runs");
        assert_eq!(output.status.code(), Some(status), "{args:?}");
        assert_eq!(rig.path("started").exists(), started, "{args:?}");
        assert_eq!(stderr(&output).contains("gone"), !started, "{args:?}");
    }
    assert!(
        rig.greetd.request_types().is_empty(),
        "greetd is left alone"
    );
    let noted = rig.log();
    assert!(
        noted.contains(&format!("process {stranger}, named by --parent")),
        "the log says why: {noted}"
    );
}

#[test]
fn the_wrapper_tells_the_supervisor_its_own_pid() {
    let rig = Rig::new();
    rig.script("scootgreet", &format!("echo \"$*\" >{}", rig.word("args")));
    let mut chain = rig.start();
    let pid = chain.id();
    chain.wait().expect("exits");
    let args = std::fs::read_to_string(rig.path("args")).expect("args");
    assert!(
        args.trim_end().ends_with(&format!(" --parent {pid}")),
        "{args}"
    );
}

#[test]
fn the_text_login_cannot_dump_core() {
    let rig = Rig::new();
    rig.script(
        "agreety",
        &format!("{{ ulimit -Sc; ulimit -Hc; }} >{}", rig.word("core")),
    );
    // From a limit that is not 0 already, as far as this machine lets one.
    let run = format!(
        "ulimit -Sc \"$(ulimit -Hc)\"; ulimit -Sc; exec {}",
        rig.word("scootgreet-fallback")
    );
    let output = Command::new("/bin/sh").args(["-c", &run]).output();
    let before = String::from_utf8(output.expect("runs").stdout).expect("UTF-8");
    assert_ne!(before.trim(), "0", "this machine's own hard limit is 0");
    let seen = std::fs::read_to_string(rig.path("core")).expect("agreety ran");
    assert_eq!(seen, "0\n0\n");
}

/// Keys typed at the login screen pass through cage and the greeter.
#[test]
fn cage_and_the_greeter_cannot_dump_core_or_see_a_stray_descriptor() {
    let rig = Rig::new();
    rig.script(
        "greeter",
        &format!(
            "{{ ulimit -c; ulimit -Hc; readlink /proc/self/fd/0; }} >{}; exit 1",
            rig.word("seen")
        ),
    );
    rig.run();
    let seen = std::fs::read_to_string(rig.path("seen")).expect("the greeter ran");
    assert_eq!(seen, "0\n0\n/dev/null\n");
}

#[test]
fn the_text_login_asks_for_a_command_when_none_is_installed() {
    let rig = Rig::new();
    rig.install("", &rig.path("state/fallback.log"));
    rig.script("cage", "exit 1");
    let output = rig.run();
    assert_eq!(rig.calls(), ["0"], "{}", stderr(&output));
}

/// agreety's exits: 1 when it met a half-done login (it cancels it first),
/// 0 for a login or when its attempts are used up.
#[test]
fn the_text_login_runs_again_only_after_an_error() {
    for (statuses, runs) in [(&[0][..], 1), (&[1, 0], 2)] {
        let rig = Rig::new();
        rig.agreety(statuses);
        let output = Command::new(rig.path("scootgreet-fallback")).output();
        assert!(output.expect("runs").status.success());
        assert_eq!(rig.calls().len(), runs, "{statuses:?}");
    }
}

/// Five starts in 30 s, with greetd's own unit, and systemd leaves greetd
/// stopped: a text login that cannot run (agreety `missing`, or failing)
/// waits before it fails. One test per case, so their waits overlap.
fn a_text_login_that_cannot_run_waits_before_it_fails(missing: bool) {
    let rig = Rig::new();
    rig.agreety(&[1, 1]);
    if missing {
        std::fs::remove_file(rig.path("agreety")).expect("removed");
    }
    let started = Instant::now();
    let output = Command::new(rig.path("scootgreet-fallback"))
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(if missing { 127 } else { 1 }));
    assert!(started.elapsed() >= Duration::from_secs(10));
    assert!(stderr(&output).contains("Ctrl+Alt+F2"));
}

#[test]
fn a_missing_text_login_waits_before_it_fails() {
    a_text_login_that_cannot_run_waits_before_it_fails(true);
}

#[test]
fn a_failing_text_login_waits_before_it_fails() {
    a_text_login_that_cannot_run_waits_before_it_fails(false);
}

/// greetd runs the wrapper itself: without the mode it exits 126 on every
/// start, and the console ends up dead.
#[test]
fn the_shipped_scripts_are_executable_and_fully_filled_in() {
    let rig = Rig::new();
    for name in ["scootgreet-greeter", "scootgreet-fallback"] {
        let shipped = Path::new(SCRIPTS).join(name);
        let mode = std::fs::metadata(&shipped)
            .expect("shipped")
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "{name} is {mode:o}");
        let installed = std::fs::read_to_string(rig.path(name)).expect("installed");
        for line in installed.lines().filter(|line| !line.starts_with('#')) {
            assert!(!line.contains("=@"), "{name}: {line}");
        }
    }
}

/// A system bus address with nothing at it: no test reaches the machine's
/// own logind.
fn no_bus(dir: &std::path::Path) -> String {
    format!("unix:path={}", dir.join("no-system-bus").display())
}

/// journald's stream socket in a rig: every connection's text, in the
/// order each closed.
struct Journal(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

impl Journal {
    fn listen(rig: &Rig) -> Self {
        use std::io::Read as _;
        let path = scoot_rt::test_support::socket_path(rig.dir.path(), "journal");
        let listener = std::os::unix::net::UnixListener::bind(path).expect("bind");
        let got = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = std::sync::Arc::clone(&got);
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let Ok(mut conn) = conn else { return };
                let sink = std::sync::Arc::clone(&sink);
                std::thread::spawn(move || {
                    let mut text = String::new();
                    let _ = conn.read_to_string(&mut text);
                    sink.lock().expect("lock").push(text);
                });
            }
        });
        Self(got)
    }

    fn entries(&self) -> Vec<String> {
        self.0.lock().expect("lock").clone()
    }

    /// Waits for a closed connection that holds `text`, and returns it.
    fn wait_for(&self, text: &str) -> String {
        wait_for(&format!("{text:?} in the journal"), || {
            self.entries().iter().any(|entry| entry.contains(text))
        });
        self.entries()
            .into_iter()
            .find(|entry| entry.contains(text))
            .expect("found")
    }
}

/// journald's stream header for scootgreet's lines (`supervisor::journal`).
const JOURNAL_HEADER: &str = "scootgreet\n\n4\n1\n0\n0\n0\n";

/// Says on stderr from cage and from the greeter, then fails after its
/// first frame: what a login screen with no font does, and then some.
fn says_then_fails(rig: &Rig) {
    rig.script("cage", &format!("echo 'cage: a cage line' >&2\n{CAGE}"));
    rig.script(
        "greeter",
        "printf . >&$SCOOTGREET_ALIVE_FD
echo 'scootgreet: no font; the login screen draws without text' >&2
echo \"stream ${JOURNAL_STREAM:-unset} $(stat -L -c %d:%i /proc/$$/fd/2)\" >&2
exit 3",
    );
}

/// Where the login screen's lines and the supervisor's go, by whether the
/// journal answers: with it, the screen's lines go only to the journal and
/// the failure to both; without it, everything stays on the console.
#[test]
fn the_login_screens_lines_reach_the_journal_when_it_answers() {
    let failure = "scootgreet: the login screen exited with status 3; text login follows";
    let pointed =
        format!("{failure} (the login screen's own messages: journalctl -b -t scootgreet)");
    for journal_answers in [true, false] {
        let rig = Rig::new();
        says_then_fails(&rig);
        let journal = journal_answers.then(|| Journal::listen(&rig));
        let output = rig.run();
        let err = stderr(&output);
        assert_eq!(rig.calls(), one_text_login(), "{journal_answers}: {err}");
        // The failure is on the console either way: the text login that
        // follows shows it, pointing at the journal when the screen's own
        // lines went there.
        match journal {
            Some(journal) => {
                assert!(err.contains(&format!("{pointed}\n")), "{err}");
                let screen = journal.wait_for("no font");
                let (head, stream) = screen.rsplit_once("stream ").expect("the stream line");
                assert_eq!(
                    head,
                    format!(
                        "{JOURNAL_HEADER}cage: a cage line\n\
                         scootgreet: no font; the login screen draws without text\n"
                    )
                );
                // JOURNAL_STREAM names the greeter's stderr, so it marks levels.
                let (named, actual) = stream.trim_end().split_once(' ').expect("two words");
                assert_eq!(named, actual, "{screen}");
                assert_eq!(
                    journal.wait_for("text login follows"),
                    format!("{JOURNAL_HEADER}{pointed}\n")
                );
                assert!(!err.contains("no font"), "only in the journal: {err}");
                assert!(!err.contains("a cage line"), "only in the journal: {err}");
            }
            None => {
                assert!(err.contains(&format!("{failure}\n")), "{err}");
                assert!(!err.contains("journalctl"), "no journal to point at: {err}");
                assert!(err.contains("no font"), "{err}");
                assert!(err.contains("cage: a cage line"), "{err}");
                // No stream to name, whatever this test's own environment has.
                assert!(err.contains("stream unset "), "{err}");
            }
        }
    }
}

/// A good login with the journal on: what the screen said is there, and the
/// login is not held up for it.
#[test]
fn a_graphical_login_with_the_journal_on_logs_what_the_screen_said() {
    let rig = Rig::new();
    rig.script(
        "greeter",
        &format!(
            "echo 'scootgreet: power: confirm opened' >&2\n{}",
            LOGS_IN.replace("@bin@", BIN)
        ),
    );
    let journal = Journal::listen(&rig);
    let output = rig.run();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(rig.greetd.scheduled().is_some());
    let entry = journal.wait_for("confirm opened");
    assert!(entry.starts_with(JOURNAL_HEADER), "{entry}");
    assert!(!stderr(&output).contains("confirm opened"));
}

/// The real login screen, started where it cannot go far (no greetd): its
/// lines carry their level only when `JOURNAL_STREAM` names its very
/// stderr. Both conditions, each way.
#[test]
fn the_login_screen_marks_its_lines_levels_only_on_the_stream_it_is_told_of() {
    use std::io::Read as _;
    use std::os::unix::net::UnixStream;
    for (named, matching) in [(true, true), (true, false), (false, false)] {
        let (ours, theirs) = UnixStream::pair().expect("pair");
        let stat = rustix::fs::fstat(&theirs).expect("fstat");
        let mut command = Command::new(BIN);
        command
            .args(["greet", "--config", "/nonexistent/greet.toml"])
            .env_remove("GREETD_SOCK")
            .env_remove("SCOOTGREET_ALIVE_FD")
            .env_remove("JOURNAL_STREAM")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::from(std::os::fd::OwnedFd::from(theirs)));
        if named {
            let ino = if matching {
                stat.st_ino
            } else {
                stat.st_ino + 1
            };
            command.env("JOURNAL_STREAM", format!("{}:{ino}", stat.st_dev));
        }
        let status = command.status().expect("runs");
        // The command holds a copy of the write end: no end of file before.
        drop(command);
        assert_eq!(status.code(), Some(2), "{named} {matching}");
        let mut said = String::new();
        let mut ours = ours;
        ours.read_to_string(&mut said).expect("read");
        let case = (named, matching);
        assert!(said.contains("GREETD_SOCK is not set"), "{case:?}: {said}");
        for line in said.lines() {
            assert_eq!(line.starts_with('<'), matching, "{case:?}: {said}");
        }
        if matching {
            assert!(
                said.contains("<3>scootgreet: GREETD_SOCK is not set"),
                "{said}"
            );
        }
    }
}
