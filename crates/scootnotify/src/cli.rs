//! `scootnotify daemon [--check]` and `scootnotify msg …`: the command line.
//!
//! Two subcommands: `daemon` owns `org.freedesktop.Notifications` until
//! killed, and `msg` asks the running daemon over its control socket
//! (`list`, `dismiss`, `go`, `invoke`, `reload`, `subscribe`, `wait`,
//! `center`, `stack`, `version`). Exit statuses: 0 done, 1 failed, 2 misused, 3 the name is
//! owned (the unit's `RestartPreventExitStatus=3` turns that into a
//! stopped unit, never a restart loop).

use crate::config::Edge;
use crate::control::protocol::{CenterOp, DndMode, EventKind};

/// What `daemon` and `msg` run with: everything the usage below promises.
#[derive(Debug, PartialEq, Eq)]
pub struct Args {
    /// Which subcommand: `daemon` serves, `msg` asks.
    pub command: Command,
    /// `--check`: validate the config and exit, without a bus.
    pub check: bool,
    /// `--config PATH`: read this file instead of the default.
    pub config: Option<String>,
    /// `--font PATH`: draw with this font file instead of the first
    /// well-known one (the look's `font` key names the family; this
    /// names the file, as the panel's does).
    pub font: Option<String>,
    /// `--help` / `--version`: handled before anything else.
    pub help: bool,
    pub version: bool,
}

/// The subcommand.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Daemon,
    Msg(Msg),
}

/// One `msg` command.
#[derive(Debug, PartialEq, Eq)]
pub enum Msg {
    /// The live notifications: human lines, or the raw JSON with `--json`.
    List { json: bool },
    /// The history ring: human lines, or the raw JSON with `--json`.
    History { json: bool },
    /// Read the DND mode (`status`, or no argument), or steer it.
    Dnd { mode: Option<DndModeCli> },
    /// Re-show a history entry (the newest without one) as a card.
    Restore { entry: Option<u64> },
    /// Run an open history entry's action (`default` when absent).
    InvokeEntry { entry: u64, action: String },
    /// Clear one history entry, one app's, or all of them.
    Clear(ClearCli),
    /// Open, close, toggle or read the notification center.
    Center {
        op: Option<CenterOp>,
        edge: Option<Edge>,
        output: Option<String>,
        /// Where the bar's bell is (`--bell CENTER,WIDTH`): the bar's
        /// click passes it, so the panel opens under the bell clicked.
        bell: Option<crate::center::anchor::BellAt>,
        json: bool,
    },
    /// The card stack: the surface's placement and every card's
    /// rectangles, as JSON (`--json` is accepted and changes nothing).
    Stack,
    /// Close one card, or every live card with `--all`, as a click would.
    Dismiss { id: Option<u32>, all: bool },
    /// "Go" to a card (the newest without an id) as a click on its body
    /// does: focus its window, then run `default` or dismiss.
    Go { id: Option<u32> },
    /// Run a card's action as a click would (`default` when absent).
    Invoke { id: u32, action: String },
    /// Re-read the config file and the look layer (`--look`: only the
    /// look layer, never touching the user file).
    Reload { look: bool },
    /// Stay connected and print events of these kinds (all of them when
    /// none are named).
    Subscribe { events: Vec<EventKind> },
    /// Block until a notification matches, or the timeout lapses.
    Wait {
        app: Option<String>,
        summary: Option<String>,
        timeout_secs: u64,
    },
    /// The daemon's version and protocol.
    Version,
}

/// What one `msg clear` removes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClearCli {
    Entry(u64),
    App(String),
    All,
}

/// `msg wait`'s timeout when `--timeout` is absent: long enough for a
/// download to finish, short enough that a forgotten wait does not linger.
pub const DEFAULT_WAIT_TIMEOUT_SECS: u64 = 30;

/// The longest `msg wait --timeout`, one year of seconds. A fixed limit,
/// so the accepted range does not depend on the platform's clock; the
/// full `u64` cannot be added to `Instant::now()`.
pub const MAX_WAIT_TIMEOUT_SECS: u64 = 365 * 24 * 60 * 60;

/// How one `msg dnd` steers the mode: `status` (and no argument) reads
/// it, the rest set or flip it. The protocol's absent-`mode` reads too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndModeCli {
    On,
    Off,
    Toggle,
    Status,
}

impl DndModeCli {
    /// Parses the word after `msg dnd`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "on" => Some(Self::On),
            "off" => Some(Self::Off),
            "toggle" => Some(Self::Toggle),
            "status" => Some(Self::Status),
            _ => None,
        }
    }

    /// The protocol's steering for this word (`None` reads).
    pub fn wire(self) -> Option<DndMode> {
        match self {
            Self::On => Some(DndMode::On),
            Self::Off => Some(DndMode::Off),
            Self::Toggle => Some(DndMode::Toggle),
            Self::Status => None,
        }
    }
}

/// The usage both `--help` and the misuse refusal print.
pub const HELP: &str = "scootnotify: the notification daemon\n\
    \n\
    Usage:\n\
    \tscootnotify daemon [--check] [--config PATH] [--font PATH]\n\
    \tscootnotify msg list [--json]\n\
    \tscootnotify msg history [--json]\n\
    \tscootnotify msg dnd [on|off|toggle|status]\n\
    \tscootnotify msg restore [ENTRY]\n\
    \tscootnotify msg clear (ENTRY | --app APP | --all)\n\
    \tscootnotify msg center [open|close|toggle|status] [--edge top|bottom] [--output NAME] [--bell CENTER,WIDTH] [--json]\n\
    \tscootnotify msg stack [--json]\n\
    \tscootnotify msg dismiss [ID | --all]\n\
    \tscootnotify msg go [ID]\n\
    \tscootnotify msg invoke ID [ACTION]\n\
    \tscootnotify msg invoke --entry ENTRY [ACTION]\n\
    \tscootnotify msg reload [--look]\n\
    \tscootnotify msg subscribe [notify] [close] [invoke] [dnd] [center]\n\
    \tscootnotify msg wait [--app APP] [--summary-contains TEXT] [--timeout SECS]\n\
    \tscootnotify msg version\n\
    \tscootnotify --help\n\
    \tscootnotify --version\n\
    \n\
    Commands:\n\
    \tdaemon\t\town org.freedesktop.Notifications and serve it\n\
    \tmsg\t\task the running daemon: list, history, dnd, restore, clear,\n\
    \t\t\tcenter, stack, dismiss, go, invoke, reload, subscribe, wait, version\n\
    \n\
    Flags:\n\
    \t--check\t\tvalidate the config file and exit (0 valid, 1 refused)\n\
    \t--config PATH\tread this config file instead of the default\n\
    \t--font PATH\tdraw with this font file instead of the first well-known one\n\
    \t--help\t\tprint this help and exit\n\
    \t--version\tprint the version and exit\n\
    \n\
    `msg wait` blocks until a live or arriving notification matches every\n\
    filter given (`--app` names its app exactly, `--summary-contains` a\n\
    substring of its summary), prints its JSON, and exits 0; on `--timeout`\n\
    (30 s when absent, at most 31536000) it exits 1. `msg subscribe` prints the `subscribed`\n\
    reply and then one JSON event per line until the daemon closes the\n\
    connection. `msg dnd` with no argument reads the mode; `msg history`\n\
    lists the ring with each entry's key, unseen entries marked with a `*`\n\
    and still-open ones (held, their actions invokable) with `open`.\n\
    `msg center` with no argument (or `status`) prints the panel's state and\n\
    the rectangle of every row and button as JSON, output-global under scoot.\n\
    `msg center open` and `toggle` open under the bell at `--bell CENTER,WIDTH`\n\
    (logical pixels: the bell's center from the output's left, the output's\n\
    width), else at $SCOOTNOTIFY_BELL (the same, set by the bar's bell), else\n\
    where the bar says its bell is.\n\
    `msg stack` prints the card stack's placement and the rectangle of every\n\
    card, its close box and its buttons as JSON, output-global under scoot.\n\
    \n\
    Exit statuses: 0 done, 1 failed, 2 misused, 3 the name is already owned.\n\
    The full reference is in the scootnotify section of the docs site.\n";

/// Parses `argv` (with `argv[0]` the binary name). `--help` and
/// `--version` win wherever they stand, as for the other shell apps; a
/// `TEXT`-shaped flag value is taken literally (whatever follows
/// `--config` is the path).
pub fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        command: Command::Daemon,
        check: false,
        config: None,
        font: None,
        help: false,
        version: false,
    };
    // `--help`/`--version` anywhere win over every usage error, as for
    // the other shell apps: a user asking for help gets help.
    for arg in &argv[1..] {
        if arg == "--help" || arg == "-h" {
            args.help = true;
        } else if arg == "--version" || arg == "-V" {
            args.version = true;
        }
    }
    if args.help || args.version {
        return Ok(args);
    }
    let mut at = 1;
    if argv.get(at).is_some_and(|word| word == "daemon") {
        at += 1;
    } else if argv.get(at).is_some_and(|word| word == "msg") {
        args.command = Command::Msg(parse_msg(&argv[at + 1..])?);
        return Ok(args);
    } else if argv.get(at).is_some() {
        return Err(format!(
            "unknown command '{}' (they are: daemon, msg)",
            argv[at]
        ));
    } else {
        return Err(String::from(
            "a command is required (they are: daemon, msg)",
        ));
    }
    while let Some(word) = argv.get(at) {
        if word == "--check" {
            args.check = true;
            at += 1;
        } else if word == "--config" {
            let path = argv
                .get(at + 1)
                .ok_or_else(|| String::from("--config needs a value (the config file to read)"))?;
            args.config = Some(path.clone());
            at += 2;
        } else if word == "--font" {
            let path = argv
                .get(at + 1)
                .ok_or_else(|| String::from("--font needs a value (the font file to draw with)"))?;
            args.font = Some(path.clone());
            at += 2;
        } else {
            return Err(format!("unknown flag '{word}' (see --help)"));
        }
    }
    Ok(args)
}

/// Every `msg` command, as the errors that list them do.
const MSG_COMMANDS: &str = "list, history, dnd, restore, clear, center, stack, dismiss, go, invoke, reload, subscribe, wait, version";

/// Parses the words after `msg`.
fn parse_msg(words: &[String]) -> Result<Msg, String> {
    let command = words
        .first()
        .map(String::as_str)
        .ok_or_else(|| format!("a msg command is required (they are: {MSG_COMMANDS})"))?;
    let rest = &words[1..];
    match command {
        "list" => {
            let mut json = false;
            for word in rest {
                if word == "--json" {
                    json = true;
                } else {
                    return Err(format!(
                        "unknown flag '{word}' for `msg list` (it takes: --json)"
                    ));
                }
            }
            Ok(Msg::List { json })
        }
        "history" => {
            let mut json = false;
            for word in rest {
                if word == "--json" {
                    json = true;
                } else {
                    return Err(format!(
                        "unknown flag '{word}' for `msg history` (it takes: --json)"
                    ));
                }
            }
            Ok(Msg::History { json })
        }
        "dnd" => match rest {
            [] => Ok(Msg::Dnd { mode: None }),
            [word] => match DndModeCli::parse(word) {
                Some(DndModeCli::Status) => Ok(Msg::Dnd { mode: None }),
                Some(mode) => Ok(Msg::Dnd { mode: Some(mode) }),
                None => Err(format!(
                    "`msg dnd` takes on, off, toggle or status (or nothing to read), not '{word}'"
                )),
            },
            _ => Err(String::from(
                "`msg dnd` takes at most one of on, off, toggle or status",
            )),
        },
        "restore" => match rest {
            [] => Ok(Msg::Restore { entry: None }),
            [word] => Ok(Msg::Restore {
                entry: Some(parse_entry(word, "msg restore")?),
            }),
            _ => Err(String::from(
                "`msg restore` takes at most one history entry key",
            )),
        },
        "clear" => match rest {
            [flag] if flag == "--all" => Ok(Msg::Clear(ClearCli::All)),
            [flag, app] if flag == "--app" => {
                if app.is_empty() || app.len() > 256 {
                    return Err(String::from("`--app` takes an app name of 1 to 256 bytes"));
                }
                Ok(Msg::Clear(ClearCli::App(app.clone())))
            }
            [flag] if flag == "--app" => Err(String::from(
                "`--app` needs a value (the app whose entries to clear)",
            )),
            [word] => Ok(Msg::Clear(ClearCli::Entry(parse_entry(word, "msg clear")?))),
            _ => Err(String::from(
                "`msg clear` takes a history entry key, `--app APP` or `--all`",
            )),
        },
        "center" => parse_center(rest),
        "stack" => match rest {
            [] => Ok(Msg::Stack),
            [flag] if flag == "--json" => Ok(Msg::Stack),
            _ => Err(String::from("`msg stack` takes no arguments (or --json)")),
        },
        "go" => match rest {
            [] => Ok(Msg::Go { id: None }),
            [word] => word
                .parse()
                .map(|id| Msg::Go { id: Some(id) })
                .map_err(|_| format!("`msg go` takes a notification id, not '{word}'")),
            _ => Err(String::from("`msg go` takes at most one notification id")),
        },
        "dismiss" => {
            let mut id = None;
            let mut all = false;
            for word in rest {
                if word == "--all" {
                    all = true;
                } else if id.is_none() {
                    match word.parse::<u32>().ok().filter(|id| *id != 0) {
                        Some(parsed) => id = Some(parsed),
                        None => {
                            return Err(format!(
                                "`msg dismiss` takes a notification id or `--all`, not '{word}'"
                            ));
                        }
                    }
                } else {
                    return Err(format!(
                        "`msg dismiss` takes a notification id or `--all`, not '{word}'"
                    ));
                }
            }
            match (id, all) {
                (Some(_), true) => Err(String::from(
                    "`msg dismiss` takes an id or `--all`, not both",
                )),
                (None, false) => Err(String::from(
                    "`msg dismiss` needs a notification id or `--all`",
                )),
                (id, all) => Ok(Msg::Dismiss { id, all }),
            }
        }
        "invoke" if rest.first().is_some_and(|word| word == "--entry") => {
            let entry = rest.get(1).ok_or_else(|| {
                String::from("`--entry` needs a history entry key (and an action, which defaults to `default`)")
            })?;
            let entry = parse_entry(entry, "msg invoke --entry")?;
            let action = rest
                .get(2)
                .cloned()
                .unwrap_or_else(|| String::from("default"));
            if rest.len() > 3 {
                return Err(format!(
                    "unknown argument '{}' for `msg invoke --entry` (it takes: ENTRY [ACTION])",
                    rest[3]
                ));
            }
            Ok(Msg::InvokeEntry { entry, action })
        }
        "invoke" => {
            let id = rest.first().ok_or_else(|| {
                String::from("`msg invoke` needs a notification id (and an action, which defaults to `default`)")
            })?;
            let id = id
                .parse::<u32>()
                .ok()
                .filter(|id| *id != 0)
                .ok_or_else(|| {
                    format!("`msg invoke` needs a notification id from 1 to 4294967295, not '{id}'")
                })?;
            let action = rest
                .get(1)
                .cloned()
                .unwrap_or_else(|| String::from("default"));
            if rest.len() > 2 {
                return Err(format!(
                    "unknown argument '{}' for `msg invoke` (it takes: ID [ACTION])",
                    rest[2]
                ));
            }
            Ok(Msg::Invoke { id, action })
        }
        "reload" => {
            let mut look = false;
            for word in rest {
                if word == "--look" {
                    look = true;
                } else {
                    return Err(format!(
                        "unknown flag '{word}' for `msg reload` (it takes: --look)"
                    ));
                }
            }
            Ok(Msg::Reload { look })
        }
        "subscribe" => {
            let mut events = Vec::new();
            for word in rest {
                let kind = EventKind::parse(word).ok_or_else(|| {
                    format!(
                        "unknown event kind `{word}` (they are: notify, close, invoke, dnd, center)"
                    )
                })?;
                if !events.contains(&kind) {
                    events.push(kind);
                }
            }
            if events.is_empty() {
                events.extend(EventKind::ALL);
            }
            Ok(Msg::Subscribe { events })
        }
        "wait" => parse_wait(rest),
        "version" => {
            if let Some(word) = rest.first() {
                return Err(format!(
                    "unknown argument '{word}' for `msg version` (it takes none)"
                ));
            }
            Ok(Msg::Version)
        }
        _ => Err(format!(
            "unknown msg command '{command}' (they are: {MSG_COMMANDS})"
        )),
    }
}

/// A history entry key: a whole number from 1.
fn parse_entry(word: &str, command: &str) -> Result<u64, String> {
    word.parse::<u64>()
        .ok()
        .filter(|key| *key != 0)
        .ok_or_else(|| {
            format!("`{command}` takes a history entry key (a whole number from 1), not '{word}'")
        })
}

/// Parses the words after `msg center`.
fn parse_center(words: &[String]) -> Result<Msg, String> {
    let mut op = None;
    let mut seen_op = false;
    let mut edge = None;
    let mut output = None;
    let mut bell = None;
    let mut json = false;
    let mut at = 0;
    while let Some(word) = words.get(at) {
        match word.as_str() {
            "--json" => {
                json = true;
                at += 1;
            }
            "--bell" => {
                let value = words.get(at + 1).ok_or_else(|| {
                    String::from("`--bell` needs a value (CENTER,WIDTH in logical pixels)")
                })?;
                bell = Some(crate::center::anchor::BellAt::parse(value).ok_or_else(|| {
                    format!(
                        "`--bell` takes CENTER,WIDTH: whole numbers, the center no further than a width that is not 0, not '{value}'"
                    )
                })?);
                at += 2;
            }
            "--edge" => {
                let value = words
                    .get(at + 1)
                    .ok_or_else(|| String::from("`--edge` needs a value (top or bottom)"))?;
                edge = Some(
                    Edge::parse(value)
                        .ok_or_else(|| format!("`--edge` takes top or bottom, not '{value}'"))?,
                );
                at += 2;
            }
            "--output" => {
                let value = words
                    .get(at + 1)
                    .ok_or_else(|| String::from("`--output` needs a value (an output name)"))?;
                if value.is_empty() || value.len() > 256 {
                    return Err(String::from(
                        "`--output` takes an output name of 1 to 256 bytes",
                    ));
                }
                output = Some(value.clone());
                at += 2;
            }
            word if !seen_op && !word.starts_with("--") => {
                op = match word {
                    "status" => None,
                    other => Some(CenterOp::parse(other).ok_or_else(|| {
                        format!("`msg center` takes open, close, toggle or status, not '{other}'")
                    })?),
                };
                seen_op = true;
                at += 1;
            }
            other => {
                return Err(format!(
                    "unknown argument '{other}' for `msg center` (it takes: [open|close|toggle|status] [--edge top|bottom] [--output NAME] [--bell CENTER,WIDTH] [--json])"
                ));
            }
        }
    }
    Ok(Msg::Center {
        op,
        edge,
        output,
        bell,
        json,
    })
}

/// Parses the words after `msg wait`.
fn parse_wait(words: &[String]) -> Result<Msg, String> {
    let mut app = None;
    let mut summary = None;
    let mut timeout_secs = DEFAULT_WAIT_TIMEOUT_SECS;
    let mut at = 0;
    while let Some(word) = words.get(at) {
        if word == "--app" {
            let value = words
                .get(at + 1)
                .ok_or_else(|| String::from("`--app` needs a value (the app name to wait for)"))?;
            app = Some(value.clone());
            at += 2;
        } else if word == "--summary-contains" {
            let value = words.get(at + 1).ok_or_else(|| {
                String::from("`--summary-contains` needs a value (the summary text to wait for)")
            })?;
            summary = Some(value.clone());
            at += 2;
        } else if word == "--timeout" {
            let value = words
                .get(at + 1)
                .ok_or_else(|| String::from("`--timeout` needs a value (seconds to wait)"))?;
            let too_long = || {
                format!(
                    "`--timeout` is at most {MAX_WAIT_TIMEOUT_SECS} seconds (one year), not {value}"
                )
            };
            timeout_secs = match value.parse::<u64>() {
                Ok(secs) if secs > MAX_WAIT_TIMEOUT_SECS => return Err(too_long()),
                Ok(secs) => secs,
                // Digits that overflow a u64 are a number too long, not a typo.
                Err(_) if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                    return Err(too_long());
                }
                Err(_) => {
                    return Err(format!(
                        "`--timeout` needs a whole number of seconds, not '{value}'"
                    ));
                }
            };
            at += 2;
        } else {
            return Err(format!(
                "unknown flag '{word}' for `msg wait` (it takes: --app, --summary-contains, --timeout)"
            ));
        }
    }
    Ok(Msg::Wait {
        app,
        summary,
        timeout_secs,
    })
}

#[cfg(test)]
mod site_copy_tests;
#[cfg(test)]
mod tests;
