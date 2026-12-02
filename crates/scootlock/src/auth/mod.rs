//! Checking the password, and the one value that can end the lock.
//!
//! ## The unlock invariant
//!
//! The lock ends in exactly one place, `lock::App::unlock`, and that
//! function takes an [`Authenticated`] by value. `Authenticated` has a
//! private field and a constructor visible only inside this module's
//! [`worker`], which makes one exactly when the authenticator it runs
//! returned [`Verdict::Accepted`] for the submitted secret. Everything else
//! (a refusal, a PAM error, a module asking for something the conversation
//! cannot answer, a worker that panicked or disappeared, a disconnected
//! channel) is a [`Rejection`] or a dead worker, and neither carries a
//! token, so no error path can reach the unlock call.
//!
//! The binary builds its worker over [`Pam`] and nothing else
//! (`main.rs` constructs no other [`Authenticator`], and no flag or
//! environment variable is read to pick one). The trait exists so the
//! integration tests can drive the whole client with a scripted
//! authenticator compiled into the *test* executable only (it is not in
//! this crate at all), including one that blocks forever inside the check
//! so a kill mid-authentication can be tested; see `tests/`.

pub mod note;
pub mod policy;
pub mod worker;

#[cfg(test)]
mod tests;

use std::ffi::{CStr, CString};

pub use note::{AttemptNotes, Note, NoteKind};

use crate::sys::pam;

/// The PAM service scootlock authenticates against:
/// `/etc/pam.d/scootlock` (NixOS: `security.pam.services.scootlock = {}`).
pub const PAM_SERVICE: &CStr = c"scootlock";

/// Proof that the submitted password was accepted. The only value
/// `lock::App::unlock` takes. Not `Clone`, not `Copy`, not constructible
/// outside [`worker`].
#[derive(Debug)]
pub struct Authenticated {
    _proof: (),
}

impl Authenticated {
    /// Made by the worker on [`Verdict::Accepted`], and nowhere else.
    fn new() -> Self {
        Self { _proof: () }
    }
}

/// Why a check did not accept: shown on the status line, never the secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    /// Whether this counts as a wrong password (against the backoff),
    /// rather than a system failure (PAM missing its service file, the
    /// account expired) which the UI says as such.
    pub wrong_password: bool,
    /// One line for the status (sanitized and bounded by the
    /// authenticator; [`note::sanitize`] for PAM's text). Empty: the
    /// screen's own line for a wrong password.
    pub message: String,
}

/// What an [`Authenticator`] decided about one secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Accepted,
    Rejected(Rejection),
}

/// Something that checks a secret. Runs on the worker thread: may block
/// for as long as it needs. `note` carries messages for the screen
/// (PAM's `PAM_ERROR_MSG`/`PAM_TEXT_INFO`) while the check runs.
pub trait Authenticator: Send + 'static {
    fn check(&mut self, secret: &[u8], note: &mut dyn FnMut(Note)) -> Verdict;
}

/// The real check: one PAM transaction per attempt against
/// [`PAM_SERVICE`], as the account behind `getuid()`.
#[derive(Debug)]
pub struct Pam {
    service: CString,
    user: CString,
    confdir: Option<CString>,
}

impl Pam {
    /// Checks against [`PAM_SERVICE`] in the system's PAM configuration.
    pub fn new(user: CString) -> Self {
        Self {
            service: PAM_SERVICE.to_owned(),
            user,
            confdir: None,
        }
    }

    /// Checks against `service` read from `confdir` instead of
    /// `/etc/pam.d` (`pam_start_confdir`): the tests' way to run the real
    /// PAM transaction and conversation against `pam_exec`/`pam_permit`
    /// service files of their own. Not reachable from the binary: `main`
    /// builds [`Pam::new`] only, and no flag or variable selects this.
    #[doc(hidden)]
    pub fn with_confdir(user: CString, service: CString, confdir: CString) -> Self {
        Self {
            service,
            user,
            confdir: Some(confdir),
        }
    }
}

impl Authenticator for Pam {
    fn check(&mut self, secret: &[u8], note: &mut dyn FnMut(Note)) -> Verdict {
        let mut sink = |kind: pam::NoteKind, bytes: &[u8]| {
            note(Note::from_pam(kind, bytes));
        };
        match pam::check(
            &self.service,
            &self.user,
            self.confdir.as_deref(),
            secret,
            &mut sink,
        ) {
            pam::Verdict::Accepted { setcred } => {
                if let Err(reason) = setcred {
                    scoot_rt::print::warn(format_args!(
                        "scootlock: refreshing credentials failed ({}); unlocking anyway, \
                         the password was accepted",
                        note::sanitize(reason.as_bytes())
                    ));
                }
                Verdict::Accepted
            }
            pam::Verdict::Refused { step, code, reason } => {
                Verdict::Rejected(rejection_for(step, code, &reason))
            }
        }
    }
}

/// The status line for a PAM refusal. A plain authentication failure
/// is a wrong password; everything else says what went wrong instead, so
/// a broken PAM setup does not read as a typo.
pub fn rejection_for(step: pam::Step, code: i32, reason: &str) -> Rejection {
    let reason = note::sanitize(reason.as_bytes());
    match (step, code) {
        // A plain wrong password carries no message: the screen says its
        // own line for it.
        (pam::Step::Authenticate, pam::PAM_AUTH_ERR) => Rejection {
            wrong_password: true,
            message: String::new(),
        },
        (pam::Step::Account, pam::PAM_NEW_AUTHTOK_REQD) => Rejection {
            wrong_password: false,
            message: String::from("Password expired: change it from another session"),
        },
        (pam::Step::Start, _) => Rejection {
            wrong_password: false,
            message: format!("PAM cannot start: {reason}"),
        },
        (pam::Step::Account, _) => Rejection {
            wrong_password: false,
            message: format!("Account refused: {reason}"),
        },
        (pam::Step::Authenticate, _) => Rejection {
            // Anything a module says no with counts against the backoff:
            // a module that returns, say, PAM_MAXTRIES or PAM_USER_UNKNOWN
            // for a guess must not be a way around the delay.
            wrong_password: true,
            message: reason,
        },
    }
}
