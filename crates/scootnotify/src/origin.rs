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
//!    parents ([`ancestry`]). scoot is not asked then: the window is
//!    resolved when it is needed, at a click ([`focus_source`]) or a
//!    `list` ([`windows`], once per reply, and [`source_in`]), against
//!    the windows scoot has at that moment. An update (`replaces_id`) from another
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
//! scootbar's `scoot.rs` does, and the connect itself is bounded
//! ([`connect_within`]): a wedged scoot costs one bounded wait, on a
//! click, a `list`, or the minimap mark's worker (`crate::source`), never
//! on an arrival or the daemon loop's idle path.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

#[cfg(test)]
pub(crate) mod tests;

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
    /// The output and workspace it sits on, and whether it floats: what
    /// its column is counted among.
    pub output: u64,
    pub workspace: u64,
    pub floating: bool,
    /// Its left edge, in logical pixels: columns keep their order as the
    /// strip scrolls, so the rank of this among its workspace's tiled
    /// windows is its column.
    pub x: i64,
}

/// Where a notification came from: the window, and the column it sits in
/// (1-based, counted left to right among its workspace's tiled columns;
/// 0 for a floating window). Found when asked for ([`source_in`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub window: u64,
    pub column: u32,
}

/// A source's column map: the 1-based column it sits in and how many tiled
/// columns its workspace has on its output. What the card's tether draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnMap {
    pub column: u32,
    pub columns: u32,
}

/// A matched source: the window (for the bar's mark) and its column map
/// (`None` for a floating window, which sits in no column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Located {
    pub window: u64,
    pub map: Option<ColumnMap>,
}

/// The column `window` sits in among `windows` (see [`Source`]).
pub fn column_of(windows: &[Window], window: &Window) -> u32 {
    if window.floating {
        return 0;
    }
    let mut lefts: Vec<i64> = windows
        .iter()
        .filter(|w| !w.floating && w.output == window.output && w.workspace == window.workspace)
        .map(|w| w.x)
        .collect();
    lefts.sort_unstable();
    lefts.dedup();
    lefts
        .iter()
        .position(|x| *x == window.x)
        .map_or(0, |at| u32::try_from(at + 1).unwrap_or(u32::MAX))
}

/// How many tiled columns `window`'s workspace has on its output (0 for a
/// floating window, which sits in no column): the tether's map width.
pub fn columns_of(windows: &[Window], window: &Window) -> u32 {
    if window.floating {
        return 0;
    }
    let mut lefts: Vec<i64> = windows
        .iter()
        .filter(|w| !w.floating && w.output == window.output && w.workspace == window.workspace)
        .map(|w| w.x)
        .collect();
    lefts.sort_unstable();
    lefts.dedup();
    u32::try_from(lefts.len()).unwrap_or(u32::MAX)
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
                output: window.get("output").and_then(Value::as_u64).unwrap_or(0),
                workspace: window.get("workspace").and_then(Value::as_u64).unwrap_or(0),
                floating: window
                    .get("floating")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                x: window
                    .get("rect")
                    .and_then(|rect| rect.get("x"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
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
/// `None` on any failure or past `timeout` either way.
fn ask(socket: &Path, line: &[u8], timeout: Duration) -> Option<Value> {
    let mut stream = connect_within(socket, timeout)?;
    stream.write_all(line).ok()?;
    let mut reply = String::new();
    BufReader::new((&stream).take(MAX_REPLY))
        .read_line(&mut reply)
        .ok()?;
    serde_json::from_str(&reply).ok()
}

/// Connects to scoot at `socket`, giving up at `timeout`: a non-blocking
/// connect polled for writability, then a peer check, with the same
/// timeout on the reads and writes that follow. A blocking `connect` to a
/// wedged peer with a full accept backlog can wait forever; this bounds
/// every caller of [`ask`], including the minimap mark's worker.
fn connect_within(socket: &Path, timeout: Duration) -> Option<UnixStream> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use rustix::net::{
        AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, getpeername, socket_with,
    };
    let address = SocketAddrUnix::new(socket).ok()?;
    let fd = socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )
    .ok()?;
    match connect(&fd, &address) {
        Ok(()) => {}
        Err(error) if error == rustix::io::Errno::INPROGRESS => {
            let mut fds = [PollFd::new(&fd, PollFlags::OUT)];
            let spec = Timespec {
                tv_sec: timeout.as_secs().min(i64::MAX as u64) as i64,
                tv_nsec: i64::from(timeout.subsec_nanos()),
            };
            match poll(&mut fds, Some(&spec)) {
                Ok(0) | Err(_) => return None,
                Ok(_) => {
                    // Writable after a refused connect still says no peer.
                    getpeername(&fd).ok()?;
                }
            }
        }
        Err(_) => return None,
    }
    let stream = UnixStream::from(fd);
    // The fd was non-blocking for the connect; the timeout-bearing reads
    // and writes below want blocking semantics.
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    Some(stream)
}

/// The compositor's layout gap, which an unset `margin_px` follows: the
/// first output's `gap` in scoot's `outputs` reply (every output carries
/// the same one). `None` without scoot, an answer within
/// [`LOCATE_TIMEOUT`] either way, or the field (an older scoot). Asked at
/// start-up and on each reload, never per card.
pub fn layout_gap() -> Option<u32> {
    layout_gap_at(&socket()?, LOCATE_TIMEOUT)
}

/// [`layout_gap`] through scoot's socket at `socket`.
pub(crate) fn layout_gap_at(socket: &Path, timeout: Duration) -> Option<u32> {
    let reply = ask(socket, OUTPUTS_LINE, timeout)?;
    if reply.get("type")? != "outputs" {
        return None;
    }
    let gap = reply.get("outputs")?.get(0)?.get("gap")?.as_u64()?;
    Some(u32::try_from(gap).unwrap_or(u32::MAX))
}

/// The `outputs` request line: what `scoot-ipc` encodes `Request::Outputs`
/// as (a test checks).
pub(crate) const OUTPUTS_LINE: &[u8] = b"{\"type\":\"outputs\"}\n";

/// The `focus-window-id` request line for `id`: what `scoot-ipc` encodes
/// `Request::Action(Action::FocusWindowId { id })` as (a test checks).
pub(crate) fn focus_line(id: u64) -> String {
    format!("{{\"type\":\"action\",\"action\":\"focus_window_id\",\"id\":{id}}}\n")
}

/// The longest a `list` reply waits on scoot for the windows, each way.
pub const LOCATE_TIMEOUT: Duration = Duration::from_millis(100);

/// Focuses the window a notification came from, if scoot runs and one
/// matches: the window's id. Brings its column into view, as any focus
/// does. Resolved now, at the click, against the windows scoot has now.
pub fn focus_source(chain: &[u32], names: &[&str]) -> Option<u64> {
    focus_source_at(&socket()?, chain, names)
}

/// [`focus_source`] through scoot's socket at `socket`.
pub(crate) fn focus_source_at(socket: &Path, chain: &[u32], names: &[&str]) -> Option<u64> {
    let windows = windows_at(socket, TIMEOUT)?;
    let id = pick(&windows, chain, names)?;
    let answer = ask(socket, focus_line(id).as_bytes(), TIMEOUT)?;
    (answer.get("type")? != "error").then_some(id)
}

/// The source window a card points at, with its column map, without
/// focusing it: what the bar's minimap marks and the hovered card's tether
/// draws. `None` without scoot, an answer, or a match. One bounded
/// `windows` query, asked only when the source changes.
pub fn locate(chain: &[u32], names: &[&str]) -> Option<Located> {
    locate_at(&socket()?, chain, names, LOCATE_TIMEOUT)
}

/// [`locate`] through scoot's socket at `socket`.
pub(crate) fn locate_at(
    socket: &Path,
    chain: &[u32],
    names: &[&str],
    timeout: Duration,
) -> Option<Located> {
    let windows = windows_at(socket, timeout)?;
    locate_in(&windows, chain, names)
}

/// The match in `windows`, with its column map: the one `windows` query
/// serves both the bar's mark and the card's tether.
pub fn locate_in(windows: &[Window], chain: &[u32], names: &[&str]) -> Option<Located> {
    let id = pick(windows, chain, names)?;
    let window = windows.iter().find(|window| window.id == id)?;
    let map = (!window.floating).then(|| ColumnMap {
        column: column_of(windows, window),
        columns: columns_of(windows, window),
    });
    Some(Located { window: id, map })
}

/// scoot's windows, asked once (at most [`LOCATE_TIMEOUT`] each way):
/// `None` without scoot or an answer.
pub fn windows() -> Option<Vec<Window>> {
    windows_at(&socket()?, LOCATE_TIMEOUT)
}

/// [`windows`] through scoot's socket at `socket`.
pub(crate) fn windows_at(socket: &Path, timeout: Duration) -> Option<Vec<Window>> {
    let reply = ask(socket, b"{\"type\":\"windows\"}\n", timeout)?;
    if reply.get("type")? != "windows" {
        return None;
    }
    Some(windows_of(&reply))
}

/// The source window among `windows` and its column: `None` without a
/// match. No I/O.
pub fn source_in(windows: &[Window], chain: &[u32], names: &[&str]) -> Option<Source> {
    let id = pick(windows, chain, names)?;
    let window = windows.iter().find(|window| window.id == id)?;
    Some(Source {
        window: id,
        column: column_of(windows, window),
    })
}
