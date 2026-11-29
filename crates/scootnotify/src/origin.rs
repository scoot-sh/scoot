//! Which window a notification came from: the compositor-only half of a
//! body click.
//!
//! A standalone daemon knows a sender as a bus name. scootnotify runs beside
//! scoot, which knows every window's client process, so a card can lead
//! back to its window. Two signals, best first:
//!
//! 1. **Process ancestry.** At arrival, before the `Notify` reply (so the
//!    sender is still connected and still running), the daemon asks the bus
//!    for the sender's pid (`GetConnectionUnixProcessID`, once per unique
//!    name, at most 100 ms) and walks `/proc/<pid>/stat` up through its
//!    parents ([`ancestry`]). An update (`replaces_id`) from another
//!    process adds its chain in front of the first sender's. A window whose client pid
//!    (scoot's `windows` reply, `pid`) is the sender or one of its
//!    ancestors is the source, the nearest ancestor winning: `notify-send`
//!    run from a build in a terminal finds that terminal.
//! 2. **Names.** Else a window whose `app_id` matches the notification's
//!    `desktop-entry` or app name (case-insensitive, or the last
//!    dot-separated part of a reverse-DNS id: `org.gnome.Nautilus` matches
//!    `nautilus`).
//!
//! Among several matches the focused window wins, else the oldest (lowest
//! id). Limits, stated: a bus that does not answer in time leaves only the
//! names; a process
//! with several windows (a terminal server) cannot say which one ran the
//! command; an X window's pid is its own claim (`_NET_WM_PID`); a sandboxed
//! sender (Flatpak) reports the pid of its own namespace's view. No match
//! is not an error: the click dismisses, as it always did.
//!
//! The scoot requests are hand-written lines with a timeout each way, as
//! scootbar's `scoot.rs` does: a wedged scoot costs one bounded wait, on a
//! click, never on the loop's idle path.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

#[cfg(test)]
mod tests;

/// The deepest ancestry walked: the sender and seven parents.
pub const MAX_DEPTH: usize = 8;
/// The longest the click waits on scoot, each way.
pub const TIMEOUT: Duration = Duration::from_millis(250);
/// The longest `windows` reply read.
const MAX_REPLY: u64 = 4 << 20;

/// The sender's process and its parents, nearest first, at most
/// [`MAX_DEPTH`], read from `/proc` now. Stops at pid 1 (init owns no
/// window worth focusing), at a process that is gone, or at a loop.
pub fn ancestry(pid: u32) -> Vec<u32> {
    ancestry_with(pid, |pid| {
        std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .ok()
            .as_deref()
            .and_then(parent_of)
    })
}

/// [`ancestry`] over a parent lookup, for tests.
pub(crate) fn ancestry_with(pid: u32, parent: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
    let mut chain = Vec::new();
    let mut at = pid;
    while at > 1 && chain.len() < MAX_DEPTH && !chain.contains(&at) {
        chain.push(at);
        match parent(at) {
            Some(next) => at = next,
            None => break,
        }
    }
    chain
}

/// The parent pid in a `/proc/<pid>/stat` line: the fourth field, counted
/// after the command name's closing parenthesis (a name can hold spaces
/// and parentheses of its own).
pub(crate) fn parent_of(stat: &str) -> Option<u32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    let mut fields = rest.split_ascii_whitespace();
    let _state = fields.next()?;
    fields.next()?.parse().ok()
}

/// What a match needs of one window in scoot's `windows` reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub id: u64,
    pub pid: Option<u32>,
    pub app_id: String,
    pub focused: bool,
}

/// The windows in a `windows` reply; a malformed entry is skipped.
pub fn windows_of(reply: &Value) -> Vec<Window> {
    let Some(list) = reply.get("windows").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|window| {
            Some(Window {
                id: window.get("id")?.as_u64()?,
                pid: window
                    .get("pid")
                    .and_then(Value::as_u64)
                    .and_then(|pid| u32::try_from(pid).ok()),
                app_id: window.get("app_id")?.as_str()?.to_owned(),
                focused: window
                    .get("focused")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
        })
        .collect()
}

/// The source window: the nearest ancestor's window, else a name match
/// (see the module docs); the focused window among several, else the
/// lowest id. `None` when nothing matches.
pub fn pick(windows: &[Window], chain: &[u32], names: &[&str]) -> Option<u64> {
    let best = |matches: &dyn Fn(&Window) -> bool| {
        windows
            .iter()
            .filter(|window| matches(window))
            .min_by_key(|window| (!window.focused, window.id))
            .map(|window| window.id)
    };
    for pid in chain {
        if let Some(id) = best(&|window| window.pid == Some(*pid)) {
            return Some(id);
        }
    }
    for name in names
        .iter()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
    {
        if let Some(id) = best(&|window| names_match(&window.app_id, name)) {
            return Some(id);
        }
    }
    None
}

/// Whether an `app_id` and a notification's name mean the same app.
pub(crate) fn names_match(app_id: &str, name: &str) -> bool {
    let tail = |s: &str| s.rsplit('.').next().unwrap_or(s).to_owned();
    let (app_id, name) = (app_id.trim(), name.trim());
    !app_id.is_empty()
        && (app_id.eq_ignore_ascii_case(name)
            || tail(app_id).eq_ignore_ascii_case(name)
            || tail(name).eq_ignore_ascii_case(app_id))
}

/// Where scoot's socket is: `SCOOT_SOCKET`, else `scoot.sock` in
/// `XDG_RUNTIME_DIR` (as `scoot-ipc` reads them; empty is unset).
fn socket() -> Option<PathBuf> {
    let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    set("SCOOT_SOCKET")
        .map(PathBuf::from)
        .or_else(|| set("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("scoot.sock")))
}

/// One request line to scoot at `socket` and its one-line reply, or
/// `None` on any failure.
fn ask(socket: &Path, line: &[u8]) -> Option<Value> {
    let mut stream = UnixStream::connect(socket).ok()?;
    stream.set_read_timeout(Some(TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(TIMEOUT)).ok()?;
    stream.write_all(line).ok()?;
    let mut reply = String::new();
    BufReader::new((&stream).take(MAX_REPLY))
        .read_line(&mut reply)
        .ok()?;
    serde_json::from_str(&reply).ok()
}

/// The `focus-window-id` request line for `id`: what `scoot-ipc` encodes
/// `Request::Action(Action::FocusWindowId { id })` as (a test checks).
pub(crate) fn focus_line(id: u64) -> String {
    format!("{{\"type\":\"action\",\"action\":\"focus_window_id\",\"id\":{id}}}\n")
}

/// Focuses the window a notification came from, if scoot runs and one
/// matches: the window's id. Brings its column into view, as any focus
/// does.
pub fn focus_source(chain: &[u32], names: &[&str]) -> Option<u64> {
    focus_source_at(&socket()?, chain, names)
}

/// [`focus_source`] through scoot's socket at `socket`.
pub(crate) fn focus_source_at(socket: &Path, chain: &[u32], names: &[&str]) -> Option<u64> {
    let reply = ask(socket, b"{\"type\":\"windows\"}\n")?;
    if reply.get("type")? != "windows" {
        return None;
    }
    let id = pick(&windows_of(&reply), chain, names)?;
    let answer = ask(socket, focus_line(id).as_bytes())?;
    (answer.get("type")? != "error").then_some(id)
}
