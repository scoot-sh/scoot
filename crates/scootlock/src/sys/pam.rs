//! Hand-written Linux-PAM bindings: one function, [`check`], that runs a
//! whole transaction (`pam_start` → `pam_authenticate` → `pam_acct_mgmt`
//! → `pam_setcred(PAM_REFRESH_CRED)` → `pam_end`) and answers the
//! conversation from a caller-held secret slice.
//!
//! ## Why no PAM crate
//!
//! The crates on crates.io (`pam`, `pam-client`, `nonstick`, `pam-sys`)
//! all hand the password to the conversation as a Rust `String` or
//! `CString` built per prompt, which is a heap copy of the secret that is
//! freed without being zeroed, and some keep the password in the
//! authenticator struct for its whole life. The surface scootlock needs is
//! five functions, one callback and three structs, so a scoped module
//! here costs less than reviewing (and then working around) a crate, and
//! keeps the only copies of the password in locked `SecretBuf` pages
//! (`crate::secret`) and in the `malloc`ed reply PAM itself owns and
//! frees.
//!
//! ## The conversation
//!
//! - `PAM_PROMPT_ECHO_OFF` is answered with the secret (every such
//!   prompt in the transaction, as swaylock does, so a stack of modules
//!   each asking for the password works).
//! - `PAM_PROMPT_ECHO_ON` fails the conversation (`PAM_CONV_ERR`). The
//!   user is already set from `getuid()`, so a visible prompt is asking for
//!   something else (a one-time code, a username to switch to), and
//!   answering it with the password would both be wrong and show it to a
//!   module that asked for something visible. The UI says a module asked
//!   for something scootlock cannot answer.
//! - `PAM_ERROR_MSG` and `PAM_TEXT_INFO` go to the caller's `note` sink as
//!   raw bytes, read up to [`MAX_NOTE_BYTES`] (the sink sanitizes them);
//!   their reply is empty.
//! - `num_msg` outside `1..=PAM_MAX_NUM_MSG`, a null pointer anywhere, or
//!   an unknown style is `PAM_CONV_ERR`; an allocation failure is
//!   `PAM_BUF_ERR`, with every reply already allocated wiped and freed.
//! - Replies are `calloc`ed and each answer `malloc`ed, as PAM requires
//!   (it frees them with `free`).
//!
//! Linux-PAM passes `msg` as an array of pointers (`msg[i]->msg_style`),
//! not Solaris's pointer to an array; this module is Linux-only.
//!
//! ## Credentials
//!
//! `pam_setcred(PAM_REFRESH_CRED)` runs after a successful authenticate
//! plus account check, and its failure is reported but does not refuse
//! the unlock (swaylock does the same). The user has proved who they are;
//! refreshing a Kerberos ticket or an AFS token is not authentication, and
//! refusing to unlock because a ticket server is unreachable would lock
//! the right user out of their own session.

#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

use scootbg_mem::wipe;

/// The longest PAM message text read into a note (the sink caps again).
pub const MAX_NOTE_BYTES: usize = 512;

/// Linux-PAM's `PAM_MAX_NUM_MSG`: more messages in one call is refused.
pub const PAM_MAX_NUM_MSG: c_int = 32;

pub const PAM_SUCCESS: c_int = 0;
pub const PAM_SYSTEM_ERR: c_int = 4;
pub const PAM_BUF_ERR: c_int = 5;
pub const PAM_AUTH_ERR: c_int = 7;
pub const PAM_NEW_AUTHTOK_REQD: c_int = 12;
pub const PAM_CONV_ERR: c_int = 19;

pub const PAM_PROMPT_ECHO_OFF: c_int = 1;
pub const PAM_PROMPT_ECHO_ON: c_int = 2;
pub const PAM_ERROR_MSG: c_int = 3;
pub const PAM_TEXT_INFO: c_int = 4;

const PAM_DISALLOW_NULL_AUTHTOK: c_int = 0x0001;
const PAM_REFRESH_CRED: c_int = 0x0010;

#[repr(C)]
pub struct PamMessage {
    pub msg_style: c_int,
    pub msg: *const c_char,
}

#[repr(C)]
pub struct PamResponse {
    pub resp: *mut c_char,
    pub resp_retcode: c_int,
}

type ConvFn = unsafe extern "C" fn(
    num_msg: c_int,
    msg: *mut *const PamMessage,
    resp: *mut *mut PamResponse,
    appdata: *mut c_void,
) -> c_int;

#[repr(C)]
struct PamConv {
    conv: Option<ConvFn>,
    appdata_ptr: *mut c_void,
}

#[repr(C)]
struct PamHandle {
    _private: [u8; 0],
}

#[link(name = "pam")]
unsafe extern "C" {
    fn pam_start(
        service: *const c_char,
        user: *const c_char,
        conv: *const PamConv,
        pamh: *mut *mut PamHandle,
    ) -> c_int;
    fn pam_authenticate(pamh: *mut PamHandle, flags: c_int) -> c_int;
    fn pam_acct_mgmt(pamh: *mut PamHandle, flags: c_int) -> c_int;
    fn pam_setcred(pamh: *mut PamHandle, flags: c_int) -> c_int;
    fn pam_end(pamh: *mut PamHandle, status: c_int) -> c_int;
    fn pam_strerror(pamh: *mut PamHandle, errnum: c_int) -> *const c_char;
}

type StartConfdirFn = unsafe extern "C" fn(
    service: *const c_char,
    user: *const c_char,
    conv: *const PamConv,
    confdir: *const c_char,
    pamh: *mut *mut PamHandle,
) -> c_int;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// `pam_start_confdir` (Linux-PAM 1.4 and later), looked up at run time
/// so the binary still loads against an older libpam: only the tests use
/// it, and the shipped path calls `pam_start`.
fn start_confdir() -> Option<StartConfdirFn> {
    // RTLD_DEFAULT is the null handle on glibc and musl.
    // SAFETY: a lookup of a NUL-terminated name in the loaded objects.
    let symbol = unsafe { dlsym(ptr::null_mut(), c"pam_start_confdir".as_ptr()) };
    if symbol.is_null() {
        return None;
    }
    // SAFETY: the symbol is libpam's `pam_start_confdir`, whose C
    // signature is exactly `StartConfdirFn`.
    Some(unsafe { std::mem::transmute::<*mut c_void, StartConfdirFn>(symbol) })
}

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/// What a PAM message said, for the caller's sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// `PAM_ERROR_MSG`.
    Error,
    /// `PAM_TEXT_INFO`.
    Info,
    /// A `PAM_PROMPT_ECHO_ON` this conversation refused to answer.
    Unanswerable,
}

/// How a transaction ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// `pam_authenticate` and `pam_acct_mgmt` both returned `PAM_SUCCESS`.
    /// `setcred` is the refresh's own result (reported, never a refusal).
    Accepted { setcred: Result<(), String> },
    /// Anything else: which step said no, its code and `pam_strerror`.
    Refused {
        step: Step,
        code: c_int,
        reason: String,
    },
}

/// The PAM call that refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Start,
    Authenticate,
    Account,
}

/// The conversation's state, behind `appdata_ptr`.
struct Conv<'a> {
    /// The secret, until the account check is done: a conversation after
    /// that (a `setcred` or `pam_end` module) gets no password.
    secret: Option<&'a [u8]>,
    note: &'a mut dyn FnMut(NoteKind, &[u8]),
}

/// Run one transaction for `user` against `service`, answering password
/// prompts with `secret`. `confdir` (tests only) reads the service file
/// from that directory instead of `/etc/pam.d` (`pam_start_confdir`,
/// Linux-PAM 1.4 and later). Blocks for as long as PAM does (a
/// `pam_faildelay`, a network check): run it off the UI thread.
pub fn check(
    service: &CStr,
    user: &CStr,
    confdir: Option<&CStr>,
    secret: &[u8],
    note: &mut dyn FnMut(NoteKind, &[u8]),
) -> Verdict {
    let mut conv_state = Conv {
        secret: Some(secret),
        note,
    };
    let conv = PamConv {
        conv: Some(converse),
        appdata_ptr: (&raw mut conv_state).cast::<c_void>(),
    };
    let mut pamh: *mut PamHandle = ptr::null_mut();
    // SAFETY: every pointer is valid for the call: the C strings borrow
    // the caller's, `conv` lives on this frame until after `pam_end`, and
    // `conv_state` (behind `appdata_ptr`) outlives every PAM call below.
    let started = unsafe {
        match confdir {
            Some(dir) => match start_confdir() {
                Some(start) => start(
                    service.as_ptr(),
                    user.as_ptr(),
                    &conv,
                    dir.as_ptr(),
                    &mut pamh,
                ),
                // An older libpam: no such call, so no such check.
                None => PAM_SYSTEM_ERR,
            },
            None => pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut pamh),
        }
    };
    if started != PAM_SUCCESS || pamh.is_null() {
        let reason = strerror(pamh, started);
        if !pamh.is_null() {
            // SAFETY: a handle `pam_start` returned, ended once.
            unsafe { pam_end(pamh, started) };
        }
        return Verdict::Refused {
            step: Step::Start,
            code: started,
            reason,
        };
    }
    // SAFETY: `pamh` is the live handle from `pam_start`; the
    // conversation's state is still on this frame.
    let auth = unsafe { pam_authenticate(pamh, PAM_DISALLOW_NULL_AUTHTOK) };
    let verdict = if auth != PAM_SUCCESS {
        Verdict::Refused {
            step: Step::Authenticate,
            code: auth,
            reason: strerror(pamh, auth),
        }
    } else {
        // SAFETY: as above.
        let account = unsafe { pam_acct_mgmt(pamh, PAM_DISALLOW_NULL_AUTHTOK) };
        if account != PAM_SUCCESS {
            Verdict::Refused {
                step: Step::Account,
                code: account,
                reason: strerror(pamh, account),
            }
        } else {
            // The password is spent: nothing after this may be answered
            // with it.
            conv_state_spent(&conv);
            // SAFETY: as above.
            let refreshed = unsafe { pam_setcred(pamh, PAM_REFRESH_CRED) };
            Verdict::Accepted {
                setcred: if refreshed == PAM_SUCCESS {
                    Ok(())
                } else {
                    Err(strerror(pamh, refreshed))
                },
            }
        }
    };
    let last = match &verdict {
        Verdict::Accepted { .. } => PAM_SUCCESS,
        Verdict::Refused { code, .. } => *code,
    };
    // SAFETY: the live handle, ended exactly once; PAM wipes and frees its
    // own items (the `PAM_AUTHTOK` copy included) here.
    unsafe { pam_end(pamh, last) };
    verdict
}

/// Drop the secret from the conversation behind `conv`.
fn conv_state_spent(conv: &PamConv) {
    // SAFETY: `appdata_ptr` is the `Conv` on `check`'s frame, alive for
    // the whole transaction; no PAM call is running (this thread is the
    // only one that calls into this handle), so no other borrow exists.
    let state = unsafe { &mut *conv.appdata_ptr.cast::<Conv<'_>>() };
    state.secret = None;
}

/// `pam_strerror`'s text for `code`, copied (bounded). `pamh` may be null.
fn strerror(pamh: *mut PamHandle, code: c_int) -> String {
    // SAFETY: Linux-PAM's `pam_strerror` ignores the handle and returns a
    // static string (or a translated one) for any code; never null in
    // practice, checked anyway.
    let text = unsafe { pam_strerror(pamh, code) };
    if text.is_null() {
        return format!("PAM error {code}");
    }
    // SAFETY: a NUL-terminated string from libpam.
    let bytes = unsafe { bounded_c_bytes(text, MAX_NOTE_BYTES) };
    String::from_utf8_lossy(bytes).into_owned()
}

/// The bytes of the C string at `text`, stopping at its NUL or at `cap`.
///
/// # Safety
///
/// `text` points to a NUL-terminated string: every byte up to its NUL
/// is readable (so stopping at the first NUL or at `cap`, whichever comes
/// first, reads only those).
unsafe fn bounded_c_bytes<'a>(text: *const c_char, cap: usize) -> &'a [u8] {
    let start = text.cast::<u8>();
    let mut len = 0;
    // SAFETY: per the contract, each byte read is at or before the NUL.
    while len < cap && unsafe { *start.add(len) } != 0 {
        len += 1;
    }
    // SAFETY: `len` bytes from `start` were just read.
    unsafe { std::slice::from_raw_parts(start, len) }
}

/// The conversation function PAM calls. Never panics (an unwind across
/// `extern "C"` aborts), never reads past a NUL, and leaves `*resp` null
/// on every failure.
///
/// # Safety
///
/// Called by libpam with its documented contract: `msg` an array of
/// `num_msg` message pointers, `resp` a place for the reply array, and
/// `appdata` the `appdata_ptr` of the `pam_conv` the transaction started
/// with (a live [`Conv`]). Each pointer is checked for null anyway.
pub(crate) unsafe extern "C" fn converse(
    num_msg: c_int,
    msg: *mut *const PamMessage,
    resp: *mut *mut PamResponse,
    appdata: *mut c_void,
) -> c_int {
    if resp.is_null() || msg.is_null() || appdata.is_null() {
        return PAM_CONV_ERR;
    }
    // SAFETY: `resp` is non-null and writable per PAM's contract.
    unsafe { *resp = ptr::null_mut() };
    if !(1..=PAM_MAX_NUM_MSG).contains(&num_msg) {
        return PAM_CONV_ERR;
    }
    let count = num_msg as usize;
    // SAFETY: `appdata` is the live `Conv` (see the function's contract).
    let state = unsafe { &mut *appdata.cast::<Conv<'_>>() };
    // SAFETY: plain allocation; checked for null below.
    let replies =
        unsafe { calloc(count, std::mem::size_of::<PamResponse>()) }.cast::<PamResponse>();
    if replies.is_null() {
        return PAM_BUF_ERR;
    }
    for i in 0..count {
        // SAFETY: `msg` holds `count` pointers (PAM's contract).
        let message = unsafe { *msg.add(i) };
        if message.is_null() {
            // SAFETY: `replies` holds `count` entries, zeroed or filled.
            unsafe { discard(replies, count) };
            return PAM_CONV_ERR;
        }
        // SAFETY: a non-null message from PAM.
        let (style, text) = unsafe { ((*message).msg_style, (*message).msg) };
        let answer: Result<*mut c_char, c_int> = match style {
            PAM_PROMPT_ECHO_OFF => match state.secret {
                Some(secret) => copy_secret(secret),
                None => Err(PAM_CONV_ERR),
            },
            PAM_PROMPT_ECHO_ON => {
                (state.note)(NoteKind::Unanswerable, b"");
                Err(PAM_CONV_ERR)
            }
            PAM_ERROR_MSG | PAM_TEXT_INFO => {
                let bytes = if text.is_null() {
                    &[][..]
                } else {
                    // SAFETY: PAM's message text is NUL-terminated.
                    unsafe { bounded_c_bytes(text, MAX_NOTE_BYTES) }
                };
                let kind = if style == PAM_ERROR_MSG {
                    NoteKind::Error
                } else {
                    NoteKind::Info
                };
                (state.note)(kind, bytes);
                Ok(ptr::null_mut())
            }
            _ => Err(PAM_CONV_ERR),
        };
        match answer {
            // SAFETY: entry `i` of the `count`-entry array.
            Ok(reply) => unsafe { (*replies.add(i)).resp = reply },
            Err(code) => {
                // SAFETY: as above.
                unsafe { discard(replies, count) };
                return code;
            }
        }
    }
    // SAFETY: `resp` is writable; PAM now owns `replies` and frees it.
    unsafe { *resp = replies };
    PAM_SUCCESS
}

/// The secret as a fresh `malloc`ed NUL-terminated string PAM will own.
/// A secret holding a NUL byte cannot be passed whole as a C string and is
/// refused rather than truncated.
fn copy_secret(secret: &[u8]) -> Result<*mut c_char, c_int> {
    if secret.contains(&0) {
        return Err(PAM_CONV_ERR);
    }
    let len = secret.len();
    // SAFETY: plain allocation of `len + 1` bytes (cannot overflow: the
    // secret is a bounded slice); checked for null.
    let copy = unsafe { malloc(len + 1) }.cast::<u8>();
    if copy.is_null() {
        return Err(PAM_BUF_ERR);
    }
    // SAFETY: `copy` holds `len + 1` bytes, disjoint from `secret`.
    unsafe {
        ptr::copy_nonoverlapping(secret.as_ptr(), copy, len);
        *copy.add(len) = 0;
    }
    Ok(copy.cast::<c_char>())
}

/// Wipe and free every reply string in `replies`, then the array.
///
/// # Safety
///
/// `replies` is a `calloc`ed array of `count` entries whose `resp` is
/// null or a NUL-terminated `malloc`ed string from [`copy_secret`].
unsafe fn discard(replies: *mut PamResponse, count: usize) {
    for i in 0..count {
        // SAFETY: entry `i` of the array (the contract).
        let reply = unsafe { (*replies.add(i)).resp };
        if !reply.is_null() {
            // SAFETY: a NUL-terminated string we allocated; the bytes up
            // to its NUL are ours to wipe before freeing.
            unsafe {
                let len = bounded_c_bytes(reply, usize::MAX).len();
                wipe(std::slice::from_raw_parts_mut(reply.cast::<u8>(), len));
                free(reply.cast::<c_void>());
            }
        }
    }
    // SAFETY: the `calloc`ed array itself.
    unsafe { free(replies.cast::<c_void>()) };
}

/// Test seam: [`copy_secret`]'s copy of `secret` as PAM receives it --
/// its bytes up to the NUL, and how many bytes the allocator says the block
/// holds (`malloc_usable_size`) -- then freed. `None` where `copy_secret`
/// refuses.
#[cfg(test)]
pub(crate) fn copy_secret_for_test(secret: &[u8]) -> Option<(Vec<u8>, usize)> {
    unsafe extern "C" {
        fn malloc_usable_size(ptr: *mut c_void) -> usize;
    }
    let copy = copy_secret(secret).ok()?;
    // SAFETY: `copy` is a live block from `malloc` (glibc and musl both
    // have `malloc_usable_size`), NUL-terminated by `copy_secret`, and
    // freed once, here.
    unsafe {
        let usable = malloc_usable_size(copy.cast::<c_void>());
        let bytes = bounded_c_bytes(copy, usize::MAX).to_vec();
        free(copy.cast::<c_void>());
        Some((bytes, usable))
    }
}

/// Test seam: run the conversation function over `messages` with a
/// conversation holding `secret` (or none), the way PAM would call it,
/// and return its code plus each reply (copied, then wiped and freed as
/// PAM would). `num_msg` overrides the count passed (to test the bounds).
#[cfg(test)]
pub(crate) fn converse_for_test(
    messages: &[(c_int, Option<&CStr>)],
    num_msg: c_int,
    secret: Option<&[u8]>,
    note: &mut dyn FnMut(NoteKind, &[u8]),
) -> (c_int, Option<Vec<Option<Vec<u8>>>>) {
    let raw: Vec<PamMessage> = messages
        .iter()
        .map(|(style, text)| PamMessage {
            msg_style: *style,
            msg: text.map_or(ptr::null(), |t| t.as_ptr()),
        })
        .collect();
    let mut pointers: Vec<*const PamMessage> = raw.iter().map(|m| m as *const _).collect();
    let mut state = Conv { secret, note };
    let mut resp: *mut PamResponse = ptr::null_mut();
    // SAFETY: the arrays above outlive the call; `num_msg` larger than
    // `messages.len()` is only passed with values the function refuses
    // before reading (the bounds tests).
    let code = unsafe {
        converse(
            num_msg,
            pointers.as_mut_ptr(),
            &mut resp,
            (&raw mut state).cast::<c_void>(),
        )
    };
    if resp.is_null() {
        return (code, None);
    }
    let mut out = Vec::new();
    for i in 0..messages.len() {
        // SAFETY: PAM's side of the contract: `resp` holds one entry per
        // message.
        let reply = unsafe { (*resp.add(i)).resp };
        out.push((!reply.is_null()).then(|| {
            // SAFETY: a NUL-terminated string `copy_secret` made.
            unsafe { bounded_c_bytes(reply, usize::MAX) }.to_vec()
        }));
    }
    // SAFETY: what PAM does with the replies: wipe, free each, free all.
    unsafe { discard(resp, messages.len()) };
    (code, Some(out))
}
