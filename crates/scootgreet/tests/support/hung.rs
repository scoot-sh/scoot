//! A bus that hangs: it takes every connection and never says a word.
//! What a screen must never wait on.

use super::desk::Desk;

pub use scoot_dbus::testdaemon::hung::Hung;

/// How long a name typed right after the first frame takes to reach
/// greetd: a bus set up by blocking held it two seconds.
pub fn name_reaches_greetd(desk: &Desk) -> std::time::Duration {
    let started = std::time::Instant::now();
    desk.sign_in_as("alice");
    started.elapsed()
}

/// The longest a typed name may take to reach greetd here: a screen
/// that answers keys at once takes milliseconds, and a set-up that
/// blocks two seconds.
pub const PROMPT: std::time::Duration = std::time::Duration::from_millis(1200);
