//! The re-executed locker both test binaries share: a `child` test runs
//! `scootlock::run_with` with an authenticator defined here, in the test
//! executable only (see `lock.rs`'s module docs).

#![allow(dead_code)]

use std::ffi::CString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use scootlock::auth::{Authenticator, Note, NoteKind, Pam, Rejection, Verdict};

/// How long [`wait`] waits: only a hang takes this long. One look at the
/// screen (a debug scoot's screenshot) costs over a second on an idle
/// machine and about three on a busy one, so this is many looks.
pub const HANG: Duration = Duration::from_secs(45);

/// Polls `check` until it holds, failing with `what` after [`HANG`].
pub fn wait(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + HANG;
    while !check() {
        assert!(Instant::now() < deadline, "never {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Set (to anything) for a locker whose typed field is looked at: the field
/// is not wiped while the test looks, however long its screenshots take.
/// Left unset, the locker wipes as the shipped one does.
pub const KEEP_TYPED: &str = "SCOOTLOCK_CHILD_KEEP_TYPED";

/// A session bus address with nothing at it, in `dir`: no locker a test
/// starts reaches the machine's own session bus and screen reader,
/// unless the test brings a bus of its own.
pub fn no_session_bus(dir: &std::path::Path) -> String {
    format!("unix:path={}", dir.join("no-session-bus").display())
}

/// What the `noted:` mode's check tells the screen first, as a PAM
/// module's info line would.
pub const NOTE: &str = "Touch your security key";

/// The child's mode, from `SCOOTLOCK_CHILD`.
enum Mode {
    /// Accepts exactly this password.
    Password(String),
    /// As `Password`, saying [`NOTE`] first.
    Noted(String),
    /// Writes the marker file when a check starts, then never returns.
    Block(PathBuf),
    /// Panics inside the check: the auth thread dies.
    Panic,
}

struct Scripted(Mode);

impl Authenticator for Scripted {
    fn check(&mut self, secret: &[u8], note: &mut dyn FnMut(Note)) -> Verdict {
        if let Mode::Noted(password) = &self.0 {
            note(Note {
                kind: NoteKind::Info,
                text: NOTE.to_owned(),
            });
            return if secret == password.as_bytes() {
                Verdict::Accepted
            } else {
                Verdict::Rejected(Rejection {
                    wrong_password: true,
                    message: String::new(),
                })
            };
        }
        match &self.0 {
            Mode::Password(password) if secret == password.as_bytes() => Verdict::Accepted,
            Mode::Password(_) => Verdict::Rejected(Rejection {
                wrong_password: true,
                message: String::new(),
            }),
            Mode::Panic => panic!("the scripted auth thread dies"),
            Mode::Noted(_) => unreachable!("answered above"),
            Mode::Block(marker) => {
                let _ = std::fs::write(marker, b"checking");
                loop {
                    std::thread::park();
                }
            }
        }
    }
}

/// The re-executed locker. A no-op in a normal run.
pub fn child() {
    let Some(mode) = std::env::var_os("SCOOTLOCK_CHILD") else {
        return;
    };
    let mode = mode.to_string_lossy().into_owned();
    let font = std::env::var_os("SCOOTLOCK_CHILD_FONT").map(PathBuf::from);
    // The ready descriptor the parent left open across exec.
    let ready_fd = std::env::var("SCOOTLOCK_CHILD_READY_FD")
        .ok()
        .map(|fd| fd.parse().unwrap());
    // Where the child reads the user's picture: a fixture directory, never
    // the machine's AccountsService icons (the default when unset).
    let icons = std::env::var_os("SCOOTLOCK_CHILD_ICONS").map(PathBuf::from);
    // `--output NAME`, as the shipped binary takes it.
    let output = std::env::var("SCOOTLOCK_CHILD_OUTPUT").ok();
    let idle_clear = std::env::var_os(KEEP_TYPED).map(|_| Duration::from_secs(3600));
    // The screen reader's stage: the built scootlock, since this child is
    // the test binary and `/proc/self/exe` would be that.
    let reader_exe = Some(PathBuf::from(env!("CARGO_BIN_EXE_scootlock")));
    let options = scootlock::Options {
        font,
        ready_fd,
        output,
        icons,
        idle_clear,
        reader_exe,
    };
    if let Some(dir) = std::env::var_os("SCOOTLOCK_CHILD_SMAPS") {
        smaps_on_request(PathBuf::from(dir));
    }
    let code = if let Some(dir) = mode.strip_prefix("pam:") {
        let dir = CString::new(dir).unwrap();
        scootlock::run_with(&options, |user| {
            Pam::with_confdir(user, CString::new("test").unwrap(), dir)
        })
    } else {
        let mode = if let Some(password) = mode.strip_prefix("password:") {
            Mode::Password(password.to_owned())
        } else if let Some(password) = mode.strip_prefix("noted:") {
            Mode::Noted(password.to_owned())
        } else if let Some(marker) = mode.strip_prefix("block:") {
            Mode::Block(PathBuf::from(marker))
        } else if mode == "panic" {
            Mode::Panic
        } else {
            panic!("unknown child mode {mode}");
        };
        scootlock::run_with(&options, |_| Scripted(mode))
    };
    std::process::exit(code);
}

/// The locker's own `/proc/self/smaps`, on request: whenever `request`
/// appears in `dir`, a copy lands in `dir/smaps` (written whole, then
/// renamed) and the request goes. The locker makes itself undumpable, so
/// only the process itself can read its smaps (another, even of the same
/// uid, needs ptrace access); this thread reads them from inside. Test
/// binary only, behind `SCOOTLOCK_CHILD_SMAPS`, read here and nowhere in
/// the crate.
fn smaps_on_request(dir: PathBuf) {
    std::thread::spawn(move || {
        let request = dir.join("request");
        loop {
            if request.exists() {
                let smaps = std::fs::read("/proc/self/smaps").unwrap();
                let partial = dir.join("smaps.partial");
                std::fs::write(&partial, smaps).unwrap();
                std::fs::rename(&partial, dir.join("smaps")).unwrap();
                std::fs::remove_file(&request).unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    });
}
