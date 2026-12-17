//! A stop by signal the caller's poll loop can act on: SIGTERM, SIGINT and
//! SIGHUP record when the first came and wake the loop, which then winds up
//! in its own time instead of dying where it stands.
//!
//! **The handler does four things**, each async-signal-safe: it reads the
//! clock, stores that in an atomic if it is the first, then calls `alarm(2)`,
//! and makes one `write` (a raw system call) to a descriptor the loop already
//! polls. No allocation, no lock, no logging.
//!
//! **A stop stays bounded whatever the loop is doing.** A caught signal
//! only asks, and a loop stuck in a system call (a dead network mount)
//! would never hear it. So the first signal also arms `alarm`: SIGALRM is
//! left at its default action, which ends the process. Later signals do
//! not arm it again, so repeating one cannot put the end off.
//!
//! **A signal ignored at start stays ignored** (`nohup`'s SIGHUP): the
//! caller's parent asked for that.
//!
//! `signal` rather than `sigaction`: its one argument is a number, with no
//! C struct to lay out by hand here (there is no `libc` crate). The C
//! library std already links gives it BSD semantics: the handler stays
//! installed, and interrupted reads and writes restart.

use std::ffi::{c_int, c_uint};
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rustix::time::{ClockId, clock_gettime};

const SIGHUP: c_int = 1;
const SIGINT: c_int = 2;
const SIGALRM: c_int = 14;
const SIGTERM: c_int = 15;

/// `SIG_DFL` and `SIG_IGN`, as `signal` takes and returns them.
const DEFAULT: usize = 0;
const IGNORE: usize = 1;

// SAFETY: the C library's own declarations: `void (*)(int)` is passed and
// returned as an address, the same size on every Linux target.
unsafe extern "C" {
    fn signal(number: c_int, handler: usize) -> usize;
    safe fn alarm(seconds: c_uint) -> c_uint;
}

/// When the first signal came, by [`now`]; 0 until then.
static ASKED_AT: AtomicU64 = AtomicU64::new(0);
static LIMIT_SECS: AtomicU32 = AtomicU32::new(0);
/// Never dropped, so the handler can never write to a closed descriptor,
/// or to another file that took its number.
static WAKE: OnceLock<Arc<OwnedFd>> = OnceLock::new();

/// From now on SIGTERM, SIGINT and SIGHUP make [`requested`] true and
/// write 8 bytes (an `eventfd` increment of 1) to `wake`, which should be
/// non-blocking. A process still running `limit_secs` after the first one
/// is ended by SIGALRM.
///
/// Once per process: a later call changes nothing.
pub fn install(wake: Arc<OwnedFd>, limit_secs: u32) {
    if WAKE.set(wake).is_err() {
        return;
    }
    LIMIT_SECS.store(limit_secs, Ordering::SeqCst);
    // rustix looks the clock's function up on first use, which allocates:
    // here, so never in the handler.
    now();
    // Else a SIGALRM ignored by the parent would leave a stop unbounded.
    // SAFETY: a valid signal number and `SIG_DFL`.
    unsafe { signal(SIGALRM, DEFAULT) };
    let handler = on_signal as extern "C" fn(c_int) as usize;
    for number in [SIGTERM, SIGINT, SIGHUP] {
        // SAFETY: a valid signal number and the address of a handler of the
        // right type that only does what is async-signal-safe (above).
        let before = unsafe { signal(number, handler) };
        if before == IGNORE {
            // SAFETY: a valid signal number and `SIG_IGN`.
            unsafe { signal(number, IGNORE) };
        }
    }
}

/// Whether a signal has asked for a stop.
pub fn requested() -> bool {
    ASKED_AT.load(Ordering::SeqCst) != 0
}

/// How much of the limit has gone: the time since the first signal, or
/// zero if none has come.
pub fn elapsed() -> Duration {
    match ASKED_AT.load(Ordering::SeqCst) {
        0 => Duration::ZERO,
        at => Duration::from_nanos(now().saturating_sub(at)),
    }
}

/// Nanoseconds on the clock `alarm` runs by (it stands still while the
/// machine sleeps). Never 0.
fn now() -> u64 {
    let time = clock_gettime(ClockId::Monotonic);
    let secs = u64::try_from(time.tv_sec).unwrap_or(0);
    let nanos = u64::try_from(time.tv_nsec).unwrap_or(0);
    secs.saturating_mul(1_000_000_000)
        .saturating_add(nanos)
        .max(1)
}

extern "C" fn on_signal(_number: c_int) {
    // Before `alarm`, so `elapsed` is never short of what the limit counts.
    let first = ASKED_AT.compare_exchange(0, now(), Ordering::SeqCst, Ordering::SeqCst);
    if first.is_ok() {
        alarm(LIMIT_SECS.load(Ordering::SeqCst));
    }
    // `get` is one atomic load. rustix's `write` is the bare system call:
    // it leaves the interrupted code's `errno` alone. A failure means the
    // counter is full, so the loop is already due to wake.
    if let Some(wake) = WAKE.get() {
        let _ = rustix::io::write(wake, &1_u64.to_ne_bytes());
    }
}
