//! `scootbar`: a status bar for Wayland.
//!
//! One binary. `scootbar daemon` connects to the compositor and gives every
//! output a bar, a `top`-layer surface along one edge that reserves its
//! space, showing modules (`modules`: the clock, workspaces and
//! window-title, so far).
//! `scootbar msg` asks the running daemon over its control socket: `query`
//! reads each module's state as JSON (the agent hook), `reload` re-reads
//! the config file, and `version` and `kill` are what they sound like. The
//! plan and the decisions behind it are in `docs/scootbar/`.
//!
//! No `unsafe` here: the two mappings it needs, the `wl_shm` buffer and a
//! font file nothing can rewrite, are `scootbg-mem`'s.

#![forbid(unsafe_code)]
// A build with no module (`--no-default-features`) keeps the module
// machinery with nothing to drive it; the default build checks it all.
#![cfg_attr(not(feature = "clock"), allow(dead_code))]

mod action;
pub use scootui::bar;
mod cli;
pub use scootui::color;
mod config;
mod control;
mod daemon;
pub use scoot_dbus as dbus;
pub use scootui::density;
pub use scootui::font;
mod help;
pub use scootui::icon;
mod layout;
mod look;
mod modules;
pub use scootui::outputs;
pub use scootui::paint;
mod pointer;
mod policy;
#[cfg(feature = "popup")]
mod popup_motion;
pub use scoot_rt::print;
#[cfg(feature = "popup")]
pub use scootui::popup;
pub use scootui::region;
mod render;
mod scoot;
#[cfg(test)]
mod snapshots;
mod spawn;
#[cfg(test)]
mod testfds;
mod thp;
#[cfg(test)]
pub use scootui::testfont;
pub use scootui::text;
pub use scootui::theme;

// Test-only: counts heap allocations (`scootbg_mem::count`) for the tests
// that pin the warm tick allocating nothing.
#[cfg(test)]
#[global_allocator]
static COUNTING_ALLOC: scootbg_mem::CountingAlloc = scootbg_mem::CountingAlloc;

use std::borrow::Cow;
use std::process::ExitCode;

/// Exit status for a usage error, as for most Unix tools.
const USAGE_ERROR: u8 = 2;

fn main() -> ExitCode {
    use print::warn;

    // A command of an `exec` module is started through this binary, which
    // arms its end with the bar's and becomes the command
    // (`modules::exec::guard`): it never reaches the CLI.
    #[cfg(feature = "exec")]
    if let Some(code) = modules::exec::guard::run(std::env::args_os().skip(1)) {
        return code;
    }
    // Before anything is allocated that matters: the settled heap is what it
    // keeps small (`thp`).
    thp::disable();
    let command = match cli::parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            warn(format_args!("scootbar: {error}"));
            return ExitCode::from(USAGE_ERROR);
        }
    };
    match command {
        cli::Command::Help(topic) => print_out(topic.text().as_ref()),
        cli::Command::Version => print_out(&format!("{}\n", cli::version_string())),
        cli::Command::Daemon(command) => run_daemon(*command),
        cli::Command::Msg(msg) => run_msg(msg),
    }
}

fn print_out(text: &str) -> ExitCode {
    use print::warn;
    match print::print(text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            warn(format_args!("scootbar: {error}"));
            ExitCode::FAILURE
        }
    }
}

/// `daemon`: the config file, then the look layer under it, then the
/// flags over both, then the bar. A bad file is exit status 1 (the flags
/// were fine); a flag the file clashes with (a module placed twice
/// between them) is a usage error. A missing or broken look layer is a
/// note, never a refusal: the bar starts without one.
fn run_daemon(command: cli::DaemonCommand) -> ExitCode {
    use print::warn;
    let state = crate::look::state_dir();
    let startup = match crate::look::load_startup(command.file.as_deref(), state.as_deref()) {
        Ok(startup) => startup,
        Err(error) => {
            warn(format_args!("scootbar: {error}"));
            return ExitCode::FAILURE;
        }
    };
    for note in &startup.notes {
        warn(format_args!("scootbar: note: {note}"));
    }
    let config = if startup.from_file {
        let mut config = startup.config;
        if let Err(error) = command.given.overlay(&mut config) {
            warn(format_args!("scootbar: {error}"));
            return ExitCode::from(USAGE_ERROR);
        }
        config
    } else {
        // No file: the flags over the defaults, with the look layer under
        // both. The whole-layout rule holds, as when the flags built the
        // config alone.
        let mut config = startup.config;
        if let Err(error) = command.given.overlay_whole(&mut config) {
            warn(format_args!("scootbar: {error}"));
            return ExitCode::from(USAGE_ERROR);
        }
        config
    };
    // `margin = "gap"`: the compositor's real gap, asked once here.
    let mut config = config;
    follow_gap(&mut config, None);
    if command.check {
        return match daemon::check(&config) {
            Ok(()) => print_out("ok\n"),
            Err(error) => {
                warn(format_args!("scootbar: {error}"));
                ExitCode::FAILURE
            }
        };
    }
    match daemon::run(config, startup.file, command.given, startup.look) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            warn(format_args!("scootbar: {error}"));
            ExitCode::FAILURE
        }
    }
}

/// Gives every margin that follows the gap (`margin = "gap"`) the
/// compositor's layout gap, asked over scoot's socket. Without an answer
/// (no scoot, a scoot predating the field, a busy one) a reload keeps
/// `last`, the gap the running bar applied, rather than snapping to the
/// constant; a start with nothing applied yet keeps the shared default
/// ([`scootui::surface::GAP`]) the margins were parsed with. Nothing is
/// asked when no margin follows the gap.
pub(crate) fn follow_gap(config: &mut config::Config, last: Option<u32>) {
    let follows = config.margin_gap || config.outputs.overrides.iter().any(|each| each.margin_gap);
    if follows && let Some(gap) = config::resolve_gap(scoot::layout_gap(), last) {
        config.follow_gap(gap);
    }
}

/// `msg`: one request to the running daemon, one reply. `query`, `layout`,
/// `version`, `reload`, `hide`, `show` and `toggle` print the reply; `kill`, `set`
/// and `invoke` print nothing on success, as scootbg's silent commands do;
/// `subscribe` prints what the daemon sends until it closes.
fn run_msg(msg: cli::Msg) -> ExitCode {
    use print::warn;
    match msg {
        cli::Msg::Set { id, value } => {
            let value: serde_json::Value = match serde_json::from_str(&value) {
                // Unreachable: `cli` refused what is not JSON already. A
                // loud error, not a panic, if it ever happens.
                Err(error) => {
                    warn(format_args!("scootbar: the value is not JSON: {error}"));
                    return ExitCode::FAILURE;
                }
                Ok(value) => value,
            };
            send(
                &control::protocol::Request::Set {
                    id: Cow::Owned(id),
                    value,
                },
                false,
            )
        }
        cli::Msg::Query { id } => send(
            &control::protocol::Request::Query {
                id: id.map(Cow::Owned),
            },
            true,
        ),
        cli::Msg::Layout => send(&control::protocol::Request::Layout, true),
        cli::Msg::Invoke {
            id,
            action,
            arg,
            output,
        } => send(
            &control::protocol::Request::Invoke {
                id: Cow::Owned(id),
                action: Cow::Owned(action),
                arg,
                output: output.map(Cow::Owned),
            },
            false,
        ),
        cli::Msg::Toast {
            source,
            value,
            max,
            muted,
        } => send(
            &control::protocol::Request::Toast {
                source: Cow::Owned(source),
                value,
                max,
                muted,
            },
            false,
        ),
        cli::Msg::Subscribe { events } => {
            subscribe(&control::protocol::Request::Subscribe { events })
        }
        cli::Msg::Reload { look: false } => {
            send(&control::protocol::Request::Reload { scope: None }, true)
        }
        // The scoped reload as its own verb: an old daemon answers the
        // unknown verb with an error, never a plain reload of the pending
        // edits (see [`control::protocol::Request::ReloadLook`]).
        cli::Msg::Reload { look: true } => {
            send(&control::protocol::Request::ReloadLook { fade: None }, true)
        }
        cli::Msg::Hide => send(&control::protocol::Request::Hide, true),
        cli::Msg::Show => send(&control::protocol::Request::Show, true),
        cli::Msg::Toggle => send(&control::protocol::Request::Toggle, true),
        cli::Msg::Version => send(&control::protocol::Request::Version, true),
        cli::Msg::Kill => send(&control::protocol::Request::Kill, false),
    }
}

/// `subscribe`: prints the daemon's lines as they come, until it closes the
/// connection between two lines (exit status 0, the same quiet-EPIPE contract
/// `scoot msg` keeps) or stdout
/// does. A `dropped` line, or a connection that ends inside a line (the
/// daemon dropped the subscriber mid-write, which discards that line), is
/// exit status 1. Status 0 is not "the daemon exited": a subscriber dropped
/// with a full socket ends the same way, so a caller resubscribes and
/// queries after any end.
fn subscribe(request: &control::protocol::Request<'_>) -> ExitCode {
    use print::warn;
    let mut stdout_closed = false;
    let result = control::client::stream(request, |line| {
        if print::print(line).is_err() {
            stdout_closed = true;
            return false;
        }
        true
    });
    match result {
        Ok(()) if stdout_closed => ExitCode::FAILURE,
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            warn(format_args!("scootbar: {error}"));
            ExitCode::FAILURE
        }
    }
}

fn send(request: &control::protocol::Request<'_>, echoes: bool) -> ExitCode {
    use print::warn;
    match control::client::send(request) {
        Ok(_) if !echoes => ExitCode::SUCCESS,
        Ok(reply) => print_out(&reply),
        Err(error) => {
            warn(format_args!("scootbar: {error}"));
            ExitCode::FAILURE
        }
    }
}
