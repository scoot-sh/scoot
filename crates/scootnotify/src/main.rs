//! `scootnotify`: the notification daemon.
//!
//! It owns `org.freedesktop.Notifications`, answers the four methods,
//! emits the signals, holds the live set with ids, replace, expiry, caps
//! and rate limits, draws the card stack on an on-demand overlay surface,
//! and serves `msg` on its control socket (the plan is
//! `https://linear.app/yackey-labs/document/scootnotify-design-39cab4b0ff06`).
//!
//! No `unsafe` here. Nothing here links beyond what `std` links.

#![forbid(unsafe_code)]

// Tests pinning allocations count heap allocations through this
// (scootbg_mem::count), forwarding everything else to the system
// allocator. Test-only, Linux-only like the crate it comes from: the
// shipped binary uses the one below.
#[cfg(all(test, target_os = "linux"))]
#[global_allocator]
static COUNTING_ALLOC: scootbg_mem::CountingAlloc = scootbg_mem::CountingAlloc;

// The shipped binary gives every block of 128 KiB or more its own mapping,
// returned to the kernel on free (scootbg's allocator, out of line: the
// inlined one costs this binary about 60 KB more). The card stack drops its
// fonts at idle, read whole into the heap off a writable font mount (DejaVu
// Sans and Bold: 1.4 MB). Under glibc's own allocator the first such free
// raises its mmap threshold, the next load lands in the heap, and after one
// card the daemon kept all 1.4 MB again (1,876 kB anonymous at idle, against
// 440 kB with this; dev/benchmarks/notify-ab-2026-12.md).
#[cfg(not(test))]
#[global_allocator]
static LARGE_ALLOC: scootbg_mem::CompactLargeAlloc = scootbg_mem::CompactLargeAlloc;

use std::borrow::Cow;
use std::io::Write as _;
use std::time::{Duration, Instant};

use scoot_rt::print::{print, warn};
use scootnotify::control::client;
use scootnotify::control::paths;
use scootnotify::control::protocol::{CenterOp, ClearWhat, EventKind, ReloadScope, Request};
use scootnotify::{cli, config, daemon};

fn main() {
    let code = run(&std::env::args().collect::<Vec<_>>());
    std::process::exit(code);
}

fn run(argv: &[String]) -> i32 {
    let args = match cli::parse_args(argv) {
        Ok(args) => args,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 2;
        }
    };
    if args.help {
        return match print(cli::HELP) {
            Ok(()) => 0,
            Err(_) => 1,
        };
    }
    if args.version {
        return match print(concat!("scootnotify ", env!("CARGO_PKG_VERSION"), "\n")) {
            Ok(()) => 0,
            Err(_) => 1,
        };
    }
    match args.command {
        cli::Command::Daemon => {
            if args.check {
                cmd_check(args.config.as_deref())
            } else {
                daemon::serve(args.config.as_deref(), args.font.as_deref())
            }
        }
        cli::Command::Msg(msg) => run_msg(msg),
    }
}

/// `daemon --check`: validates the config file and exits, without a bus
/// (0 valid, 1 refused). A missing file is the defaults, and valid.
fn cmd_check(config: Option<&str>) -> i32 {
    let path = config
        .map(std::path::PathBuf::from)
        .unwrap_or_else(config::default_path);
    match std::fs::read(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let _ = std::io::stdout().write_fmt(format_args!(
                "{}: no config, built-in defaults apply\n",
                path.display()
            ));
            0
        }
        Err(error) => {
            warn(format_args!(
                "scootnotify: cannot read {}: {error}",
                path.display()
            ));
            1
        }
        Ok(bytes) => match config::parse(&bytes) {
            Ok(config) => {
                // A bad `[effects]`, `[card]` or `[title]` value is a note
                // and not a refusal (the running daemon ignores it the
                // same way), so `--check` reports it and still exits 0.
                let mut notes = Vec::new();
                scootnotify::look::apply_user(
                    &mut scootnotify::look::Look::default(),
                    &config,
                    &path,
                    &mut notes,
                );
                for note in &notes {
                    warn(format_args!("scootnotify: {note}"));
                }
                let _ = std::io::stdout().write_fmt(format_args!("{}: valid\n", path.display()));
                0
            }
            Err(error) => {
                warn(format_args!("scootnotify: {error}"));
                1
            }
        },
    }
}

/// `msg`: one request to the running daemon, one reply. `list`, `reload`
/// and `version` print the reply; `dismiss` and `invoke` print nothing on
/// success, as the bar's silent commands do; `subscribe` prints what the
/// daemon sends until it closes.
fn run_msg(msg: cli::Msg) -> i32 {
    match msg {
        cli::Msg::List { json: true } => send(&Request::List, true),
        cli::Msg::List { json: false } => list_human(),
        cli::Msg::History { json: true } => send(&Request::History, true),
        cli::Msg::History { json: false } => history_human(),
        cli::Msg::Dnd { mode } => send(
            &Request::Dnd {
                mode: mode.and_then(|mode| mode.wire()),
            },
            true,
        ),
        cli::Msg::Restore { entry } => send(&Request::Restore { entry }, false),
        cli::Msg::InvokeEntry { entry, action } => send(
            &Request::InvokeEntry {
                entry,
                action: Cow::Owned(action),
            },
            false,
        ),
        cli::Msg::Clear(what) => send(
            &Request::Clear(match what {
                cli::ClearCli::Entry(key) => ClearWhat::Entry(key),
                cli::ClearCli::App(app) => ClearWhat::App(Cow::Owned(app)),
                cli::ClearCli::All => ClearWhat::All,
            }),
            false,
        ),
        cli::Msg::Center {
            op,
            edge,
            output,
            bell,
            json,
        } => center(op, edge, output, bell, json),
        cli::Msg::Stack => stack(),
        cli::Msg::Dismiss { id, all } => send(&Request::Dismiss { id, all }, false),
        cli::Msg::Go { id } => send(&Request::Go { id }, false),
        cli::Msg::Invoke { id, action } => send(
            &Request::Invoke {
                id,
                action: Cow::Owned(action),
            },
            false,
        ),
        cli::Msg::Reload { look: false } => send(&Request::Reload { scope: None }, true),
        cli::Msg::Reload { look: true } => send(
            &Request::Reload {
                scope: Some(ReloadScope::Look),
            },
            true,
        ),
        cli::Msg::Subscribe { events } => subscribe(&Request::Subscribe { events }),
        cli::Msg::Wait {
            app,
            summary,
            timeout_secs,
        } => wait(app.as_deref(), summary.as_deref(), timeout_secs),
        cli::Msg::Version => send(&Request::Version, true),
    }
}

fn send(request: &Request<'_>, echoes: bool) -> i32 {
    match client::send(request) {
        Ok(_) if !echoes => 0,
        Ok(reply) => match print(&reply) {
            Ok(()) => 0,
            Err(_) => 1,
        },
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            1
        }
    }
}

/// `center`: open, close or toggle the panel (silent on success, as
/// `dismiss` is, unless `--json`), or read it (`status`, or no op), which
/// prints the reply with output-global rectangles added under scoot.
fn center(
    op: Option<CenterOp>,
    edge: Option<scootnotify::config::Edge>,
    output: Option<String>,
    bell: Option<scootnotify::center::anchor::BellAt>,
    json: bool,
) -> i32 {
    // Where the bar's bell was clicked: `--bell`, else the variable the
    // bell sets (only an open reads it).
    let opens = matches!(op, Some(CenterOp::Open | CenterOp::Toggle));
    let bell = bell.or_else(|| {
        opens
            .then(|| {
                scootnotify::center::anchor::BellAt::from_env(
                    std::env::var_os(scootnotify::center::anchor::BELL_ENV).as_deref(),
                )
            })
            .flatten()
    });
    let request = Request::Center {
        op,
        edge,
        output: output.map(Cow::Owned),
        bell,
    };
    let reply = match client::send(&request) {
        Ok(reply) => reply,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 1;
        }
    };
    if op.is_some() && !json {
        return 0;
    }
    let mut parsed: serde_json::Value = match serde_json::from_str(&reply) {
        Ok(parsed) => parsed,
        Err(_) => {
            return match print(&reply) {
                Ok(()) => 0,
                Err(_) => 1,
            };
        }
    };
    if let Some(outputs) = scootnotify::control::global::scoot_outputs() {
        scootnotify::control::global::globalize(&mut parsed, &outputs);
    }
    let mut line = serde_json::to_string(&parsed).unwrap_or(reply);
    if !line.ends_with('\n') {
        line.push('\n');
    }
    match print(&line) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// `stack`: the card stack's placement and every card's, close box's and
/// button's rectangle, with output-global rectangles added under scoot
/// (as `msg center` adds them). Always JSON: an agent reads it.
fn stack() -> i32 {
    let reply = match client::send(&Request::Stack) {
        Ok(reply) => reply,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 1;
        }
    };
    let mut parsed: serde_json::Value = match serde_json::from_str(&reply) {
        Ok(parsed) => parsed,
        Err(_) => {
            return match print(&reply) {
                Ok(()) => 0,
                Err(_) => 1,
            };
        }
    };
    if let Some(outputs) = scootnotify::control::global::scoot_outputs() {
        scootnotify::control::global::globalize_stack(&mut parsed, &outputs);
    }
    let mut line = serde_json::to_string(&parsed).unwrap_or(reply);
    if !line.ends_with('\n') {
        line.push('\n');
    }
    match print(&line) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// `list` for a human: one line per live card. The stable view is
/// `--json`; this is ink for a terminal.
fn list_human() -> i32 {
    let reply = match client::send(&Request::List) {
        Ok(reply) => reply,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 1;
        }
    };
    let parsed: serde_json::Value = match serde_json::from_str(&reply) {
        Ok(parsed) => parsed,
        Err(error) => {
            warn(format_args!(
                "scootnotify: unreadable reply from the daemon: {error}"
            ));
            return 1;
        }
    };
    let Some(cards) = parsed
        .get("notifications")
        .and_then(|cards| cards.as_array())
    else {
        warn(format_args!(
            "scootnotify: unreadable reply from the daemon: no `notifications`"
        ));
        return 1;
    };
    let mut out = String::new();
    for card in cards {
        // `list` speaks protocol 3, where every key below is always
        // present; a missing one is a loud error, not a panic and not a
        // blank line.
        let (Some(id), Some(urgency), Some(app), Some(summary)) = (
            card.get("id").and_then(|id| id.as_u64()),
            card.get("urgency").and_then(|urgency| urgency.as_str()),
            card.get("app_name").and_then(|app| app.as_str()),
            card.get("summary").and_then(|summary| summary.as_str()),
        ) else {
            warn(format_args!(
                "scootnotify: unreadable reply from the daemon: a card is misshapen"
            ));
            return 1;
        };
        out.push_str(&format!("{id} [{urgency}] {app}: {summary}\n"));
    }
    match print(out.as_str()) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// `history` for a human: one line per ring entry, unseen first with a
/// `*` mark. The stable view is `--json`; this is ink for a terminal.
fn history_human() -> i32 {
    let reply = match client::send(&Request::History) {
        Ok(reply) => reply,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 1;
        }
    };
    let parsed: serde_json::Value = match serde_json::from_str(&reply) {
        Ok(parsed) => parsed,
        Err(error) => {
            warn(format_args!(
                "scootnotify: unreadable reply from the daemon: {error}"
            ));
            return 1;
        }
    };
    let Some(entries) = parsed.get("history").and_then(|entries| entries.as_array()) else {
        warn(format_args!(
            "scootnotify: unreadable reply from the daemon: no `history`"
        ));
        return 1;
    };
    let mut out = String::new();
    for entry in entries {
        // `history` speaks protocol 3, where every key below is always
        // present; a missing one is a loud error, not a panic and not a
        // blank line.
        let (Some(key), Some(urgency), Some(app), Some(summary), Some(seen), Some(open)) = (
            entry.get("key").and_then(|key| key.as_u64()),
            entry.get("urgency").and_then(|urgency| urgency.as_str()),
            entry.get("app_name").and_then(|app| app.as_str()),
            entry.get("summary").and_then(|summary| summary.as_str()),
            entry.get("seen").and_then(|seen| seen.as_bool()),
            entry.get("open").and_then(|open| open.as_bool()),
        ) else {
            warn(format_args!(
                "scootnotify: unreadable reply from the daemon: an entry is misshapen"
            ));
            return 1;
        };
        let mark = if seen { " " } else { "*" };
        let open = if open { " open" } else { "" };
        out.push_str(&format!(
            "{mark} {key} [{urgency}{open}] {app}: {summary}\n"
        ));
    }
    match print(out.as_str()) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// `subscribe`: prints the daemon's lines as they come, until it closes the
/// connection between two lines (exit status 0, the same quiet-EPIPE
/// contract the bar's `msg subscribe` keeps) or stdout closes first. A
/// `dropped` line, or a connection that ends inside a line (the daemon
/// dropped the subscriber mid-write, which discards that line), is exit
/// status 1. Status 0 is not "the daemon exited": a subscriber dropped
/// with a full socket ends the same way, so a caller resubscribes and
/// lists after any end.
fn subscribe(request: &Request<'_>) -> i32 {
    let mut stdout_closed = false;
    let result = client::stream(request, |line| {
        if print(line).is_err() {
            stdout_closed = true;
            return false;
        }
        true
    });
    match result {
        Ok(()) if stdout_closed => 1,
        Ok(()) => 0,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            1
        }
    }
}

/// `wait`: subscribes, reads the baseline `list`, and blocks for the
/// first notification matching every filter given. Prints its JSON and
/// exits 0; on the timeout, exits 1. Subscribing first means nothing
/// arriving between the baseline and the watch is missed.
fn wait(app: Option<&str>, summary: Option<&str>, timeout_secs: u64) -> i32 {
    let paths = match paths::from_env("scootnotify") {
        Ok(paths) => paths,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 1;
        }
    };
    let request = Request::Subscribe {
        events: vec![EventKind::Notify],
    };
    let mut subscription = match client::subscribe_to(&paths, &request) {
        Ok(subscription) => subscription,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 1;
        }
    };
    let baseline = match client::send_to(&paths, &Request::List) {
        Ok(baseline) => baseline,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 1;
        }
    };
    if let Some(found) = first_match(&baseline, app, summary) {
        return match print(found.as_str()) {
            Ok(()) => 0,
            Err(_) => 1,
        };
    }
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            warn(format_args!(
                "scootnotify: timed out after {timeout_secs}s with no matching notification"
            ));
            return 1;
        }
        match subscription.read(Some(left)) {
            Err(error) => {
                warn(format_args!("scootnotify: {error}"));
                return 1;
            }
            Ok(client::Outcome::Timeout) => {
                warn(format_args!(
                    "scootnotify: timed out after {timeout_secs}s with no matching notification"
                ));
                return 1;
            }
            // The daemon closed the subscription, and events may have
            // been missed.
            Ok(client::Outcome::Eof) => {
                warn(format_args!(
                    "scootnotify: the daemon closed the subscription before anything matched"
                ));
                return 1;
            }
            Ok(client::Outcome::Line(line)) => {
                if line.as_bytes() == scootnotify::control::protocol::DROPPED {
                    warn(format_args!(
                        "scootnotify: the daemon dropped this subscription: events may have been \
                         missed: subscribe again, then list"
                    ));
                    return 1;
                }
                if let Some(found) = first_match(&line, app, summary) {
                    return match print(found.as_str()) {
                        Ok(()) => 0,
                        Err(_) => 1,
                    };
                }
            }
        }
    }
}

/// The first notification in `text` matching every filter, as compact
/// JSON with its newline. `text` is a `list` reply (whose
/// `notifications` array is searched) or one event line (whose
/// `notification` is checked). Anything unparseable, or any other event,
/// matches nothing: a half-written line is never a match.
fn first_match(text: &str, app: Option<&str>, summary: Option<&str>) -> Option<String> {
    let parsed: serde_json::Value = serde_json::from_str(text).ok()?;
    if parsed.get("type") == Some(&serde_json::Value::from("notify")) {
        let note = parsed.get("notification")?;
        return matches(note, app, summary).then(|| {
            let mut found = serde_json::to_string(note).unwrap_or_default();
            found.push('\n');
            found
        });
    }
    let cards = parsed.get("notifications")?.as_array()?;
    for note in cards {
        if matches(note, app, summary) {
            let mut found = serde_json::to_string(note).unwrap_or_default();
            found.push('\n');
            return Some(found);
        }
    }
    None
}

/// Whether one notification object matches every filter given: `--app`
/// names its app exactly, `--summary-contains` is a substring of its
/// summary. No filters match anything.
fn matches(note: &serde_json::Value, app: Option<&str>, summary: Option<&str>) -> bool {
    if let Some(app) = app
        && note.get("app_name") != Some(&serde_json::Value::from(app))
    {
        return false;
    }
    if let Some(needle) = summary {
        let summary = note.get("summary").and_then(|summary| summary.as_str());
        if summary.is_none_or(|summary| !summary.contains(needle)) {
            return false;
        }
    }
    true
}
