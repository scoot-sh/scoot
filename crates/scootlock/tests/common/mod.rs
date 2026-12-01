//! The re-executed locker both test binaries share: a `child` test runs
//! `scootlock::run_with` with an authenticator defined here, in the test
//! executable only (see `lock.rs`'s module docs).

#![allow(dead_code)]

use std::ffi::CString;
use std::path::PathBuf;

use scootlock::auth::{Authenticator, Note, Pam, Rejection, Verdict};

/// The child's mode, from `SCOOTLOCK_CHILD`.
enum Mode {
    /// Accepts exactly this password.
    Password(String),
    /// Writes the marker file when a check starts, then never returns.
    Block(PathBuf),
}

struct Scripted(Mode);

impl Authenticator for Scripted {
    fn check(&mut self, secret: &[u8], _: &mut dyn FnMut(Note)) -> Verdict {
        match &self.0 {
            Mode::Password(password) if secret == password.as_bytes() => Verdict::Accepted,
            Mode::Password(_) => Verdict::Rejected(Rejection {
                wrong_password: true,
                message: String::new(),
            }),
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
    let options = scootlock::Options { font };
    let code = if let Some(dir) = mode.strip_prefix("pam:") {
        let dir = CString::new(dir).unwrap();
        scootlock::run_with(&options, |user| {
            Pam::with_confdir(user, CString::new("test").unwrap(), dir)
        })
    } else {
        let mode = if let Some(password) = mode.strip_prefix("password:") {
            Mode::Password(password.to_owned())
        } else if let Some(marker) = mode.strip_prefix("block:") {
            Mode::Block(PathBuf::from(marker))
        } else {
            panic!("unknown child mode {mode}");
        };
        scootlock::run_with(&options, |_| Scripted(mode))
    };
    std::process::exit(code);
}
