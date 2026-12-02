//! The calling user's account entry through `getpwuid_r`: the login
//! name PAM checks against and the display name the screen shows.
//!
//! The user is always the real uid's (`getuid()`), never `$USER` or
//! `$LOGNAME`: an environment variable is whatever the process that
//! started scootlock said, and the password checked has to be the
//! session owner's.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int};

/// The most buffer `getpwuid_r` is given before giving up on `ERANGE`:
/// an account entry is a few hundred bytes; NSS backends ask for more
/// only for pathological entries.
const MAX_BUF: usize = 1 << 20;

const ERANGE: c_int = 34;

#[repr(C)]
struct Passwd {
    pw_name: *mut c_char,
    pw_passwd: *mut c_char,
    pw_uid: u32,
    pw_gid: u32,
    pw_gecos: *mut c_char,
    pw_dir: *mut c_char,
    pw_shell: *mut c_char,
}

unsafe extern "C" {
    fn getpwuid_r(
        uid: u32,
        pwd: *mut Passwd,
        buf: *mut c_char,
        buflen: usize,
        result: *mut *mut Passwd,
    ) -> c_int;
}

/// One account: the login name (for PAM) and the GECOS full name, if set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub login: CString,
    pub gecos: Option<String>,
}

/// The entry for `uid`, or why there is none.
pub fn lookup(uid: u32) -> Result<Account, String> {
    let mut size = 1024;
    loop {
        let mut buf = vec![0u8; size];
        let mut pwd = std::mem::MaybeUninit::<Passwd>::zeroed();
        let mut result: *mut Passwd = std::ptr::null_mut();
        // SAFETY: `pwd` and `buf` are writable for their sizes, and the
        // strings `pwd` points to afterwards live in `buf`, read below
        // before `buf` is dropped.
        let code = unsafe {
            getpwuid_r(
                uid,
                pwd.as_mut_ptr(),
                buf.as_mut_ptr().cast::<c_char>(),
                buf.len(),
                &mut result,
            )
        };
        if code == ERANGE && size < MAX_BUF {
            size *= 2;
            continue;
        }
        if code != 0 {
            return Err(format!(
                "getpwuid_r({uid}) failed: {}",
                std::io::Error::from_raw_os_error(code)
            ));
        }
        if result.is_null() {
            return Err(format!("no account for uid {uid}"));
        }
        // SAFETY: on success with a non-null result, `pwd` is initialized
        // and its strings are NUL-terminated inside `buf`.
        let pwd = unsafe { pwd.assume_init() };
        if pwd.pw_name.is_null() {
            return Err(format!("the account for uid {uid} has no name"));
        }
        // SAFETY: as above.
        let login = unsafe { CStr::from_ptr(pwd.pw_name) }.to_owned();
        let gecos = (!pwd.pw_gecos.is_null())
            // SAFETY: as above.
            .then(|| unsafe { CStr::from_ptr(pwd.pw_gecos) })
            .and_then(|gecos| full_name(gecos.to_bytes()));
        return Ok(Account { login, gecos });
    }
}

/// The full name in a GECOS field: its first comma-separated part,
/// trimmed, valid UTF-8 (lossy), control characters dropped and capped at
/// 64 characters. `None` when that leaves nothing.
pub fn full_name(gecos: &[u8]) -> Option<String> {
    let first = gecos.split(|&b| b == b',').next().unwrap_or(&[]);
    let text = String::from_utf8_lossy(first);
    let clean: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !crate::auth::note::is_format_control(*c))
        .take(64)
        .collect();
    (!clean.is_empty()).then_some(clean)
}
