//! Argument parsing for the client: one request per invocation.
//!
//! This module owns the whole client surface -- the request grammar, the
//! `Error` display strings (several are byte-pinned by tests, e.g. the
//! `OutOfRange` echo, so they must not drift), and the help text's prose
//! blocks. `scoot msg` parses through here, and renders its full help through
//! [`crate::help::usage`] -- one table, two renderings (text and JSON) --
//! rather than a second copy of the grammar.
//!
//! The help text is single-sourced by construction: [`REQUESTS_HELP`] and
//! [`ACTIONS_HELP`] are the one copy of the request/action grammar prose,
//! and the compositor binary's `scoot --help` prints those same blocks
//! (a containment test in `scoot`'s `cli` tests pins that). The tables in [`crate::help`] are the other half
//! of the source: the examples, exit codes, environment and JSON render
//! from them, and drift tests pin that every row appears in both forms.

use std::fmt;
use std::path::PathBuf;

use scoot_ipc::{Action, EventKind, Horizontal, PointerButton, Request, Vertical};

/// The request grammar both clients print in their `--help`. The single
/// owner: `scoot --help` embeds this same block rather than a second copy.
/// The `reload` line contains [`crate::help::RELOAD_DESCRIPTION`] verbatim
/// (pinned by test), so the prose and the table cannot drift.
pub const REQUESTS_HELP: &str = "\
    version | outputs | windows
    action ACTION [ARGUMENT...]
    reload [--look] [--wait-wallpaper]
        re-read the config file and re-apply it live (--look: look layer only)
        (`--look`: only the look layer, under the file's snapshot -- a swap
        applies no pending edits; `--wait-wallpaper`: park the reply until
        the wallpaper run lands, or 30 s passes)
    keyboard                        the active keyboard layout's name and
                                    index -- what a layout indicator shows
    locked                          whether the session is locked -- the
                                    side-effect-free lock probe
    lock [--wait]                   lock the session: run the [lock] command
                                    (--wait: answer once it is locked, or
                                    fail after 10 s)
    switcher                        the window switcher's state: open or
                                    not, its windows and the selection
    binds [--json]                  the live keymap: every combo, its action,
                                    where it came from, its flags, plus the
                                    config binds that were skipped (JSON
                                    with --json, for agents)
    output-power ID|all on|off        switch an output's panel off or on --
                                     what an idle daemon drives at idle and
                                     resume (`outputs` reports the state)
    output-scale ID|NAME SCALE|reset  set an output's scale live (0.5 to 4),
                                     or reset it to the config's -- runtime
                                     state: a reload or a restart restores
                                     the config's scale
    screenshot [--output ID] [--out FILE] [--no-cursor]
                                    the pointer is drawn in unless
                                    --no-cursor
    toast SOURCE [MESSAGE...] [--value N] [--max N] [--muted]
                                    a brief, history-free confirmation on a
                                    corner (the [toast] config gates it) --
                                    what a script says after copying a
                                    screenshot; no MESSAGE derives one for
                                    screenshot, clipboard, reload, look,
                                    volume, brightness and microphone
    pointer move X Y | pointer click X Y [left|right|middle|back|forward]
    pointer button left|right|middle|back|forward press|release | pointer scroll DX DY
    key COMBO                       e.g. Return, ctrl+shift+t -- name the key
                                    as it is unmodified plus the modifiers to
                                    hold (shift+1, not exclam)
    type TEXT                       types text, working out each character's
                                    own modifiers from the active layout
    wait-idle [--quiet-ms N] [--timeout-ms N]
    subscribe [EVENT...]          stream events until killed (default: output;
                                    known events: output, keyboard, workspace,
                                    lock, look, global-shortcut, columns,
                                    switcher, accessibility, toast)
    look-apply NAME                   swap the active look and wait for the
                                    swap to land (answered when the swap's
                                    child exits: `look_applied`, or `error`)
    looks                             the catalog, the active look and the
                                    session's state dir
    shortcut-register APP_ID SHORTCUT_ID [--trigger COMBO] [--description TEXT]
                                    register a portal global shortcut (the
                                    trigger is a hint only; the user binds it)
    shortcut-unregister APP_ID SHORTCUT_ID
                                    remove one global-shortcut registration
    shortcuts                         list every registered global shortcut
    shortcut-bind APP_ID SHORTCUT_ID COMBO|reset
                                    bind a registered shortcut (or reset it)
";

/// The action grammar both clients print in their `--help`. Same single-owner
/// arrangement as [`REQUESTS_HELP`]; also the grammar a config file's
/// `[binds]` values use (see [`action`]).
pub const ACTIONS_HELP: &str = "\
    focus-column|move-column|consume-or-expel   left|right
    focus-window|move-window                    up|down
    focus-workspace|move-window-to-workspace    up|down
    focus-window-id ID | focus-workspace-index N [--output ID]
    focus-recent N | switcher next|prev|cancel | switcher commit [ID]
    move-window-to-workspace-index N | focus-output ID
    move-window-to-output ID | focus-output-index N
    move-window-to-output-index N | focus-output-left | focus-output-right
    move-window-to-output-left | move-window-to-output-right
    cycle-column-width | set-column-width N | scroll-view-to-column N
    toggle-fullscreen
    set-fullscreen ID on|off | toggle-maximize | set-maximized ID on|off
    close | spawn COMMAND... | show-keymap | lock | quit
    toggle-floating | set-floating ID on|off | toggle-floating-focus
    move-floating ID X Y | resize-floating ID WIDTH HEIGHT
";

/// One parsed client invocation: the request to send, where a screenshot's
/// PNG goes (`None` means stdout), whether a `binds` reply renders as
/// JSON rather than the human table, and whether `lock --wait` waits for
/// the session to lock (see [`crate::msg::lock_and_wait`]).
#[derive(Debug, PartialEq)]
pub struct Msg {
    pub request: Request,
    pub out: Option<PathBuf>,
    pub json: bool,
    pub wait_locked: bool,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Unknown(String),
    /// An unknown word with a guess attached: what kind of word it was
    /// expected to be, the closest valid choice, and the help topic that
    /// lists them all. Used at CLI parse sites only -- shared parsers that
    /// also serve the config file (notably [`action`]) keep returning the
    /// bare [`Error::Unknown`] there is no topic for... except the action
    /// name itself, whose topic (`help actions`) is the same grammar in
    /// both places.
    Hinted {
        kind: &'static str,
        what: String,
        suggestion: String,
        topic: &'static str,
    },
    Missing(&'static str),
    Invalid {
        what: &'static str,
        value: String,
    },
    OutOfRange {
        what: &'static str,
        value: String,
        min: i32,
        max: i32,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(what) => write!(f, "unknown argument `{what}` (try --help)"),
            Self::Hinted {
                kind,
                what,
                suggestion,
                topic,
            } => write!(
                f,
                "unknown {kind} `{what}` (did you mean `{suggestion}`? see `{topic}`)"
            ),
            Self::Missing(what) => write!(f, "missing {what} (try --help)"),
            Self::Invalid { what, value } => write!(f, "invalid {what}: `{value}`"),
            Self::OutOfRange {
                what,
                value,
                min,
                max,
            } => write!(f, "invalid {what}: `{value}` (expected {min}-{max})"),
        }
    }
}

impl std::error::Error for Error {}

/// An unknown word with a guess attached: [`Error::Hinted`] naming the
/// closest candidate from `candidates`, or the bare [`Error::Unknown`] when
/// nothing is close enough to be a typo rather than a guess (so garbage
/// keeps the old shape). Topics name the `help` page that lists the
/// candidates (`help requests`, `help actions`, ...), without a binary
/// prefix: `scoot msg` is the one client, so there is only one spelling.
fn hinted(kind: &'static str, what: String, candidates: &[&str], topic: &'static str) -> Error {
    match scoot_ipc::suggest(&what, candidates.iter().copied()) {
        Some(suggestion) => Error::Hinted {
            kind,
            what,
            suggestion: suggestion.to_owned(),
            topic,
        },
        None => Error::Unknown(what),
    }
}

/// Every request verb, for `did you mean` over verbs.
fn request_verbs() -> Vec<&'static str> {
    crate::help::REQUESTS
        .iter()
        .map(|request| request.verb)
        .collect()
}

/// Every action name, for `did you mean` over actions.
fn action_names() -> Vec<&'static str> {
    crate::help::ACTIONS
        .iter()
        .map(|action| action.name)
        .collect()
}

/// The `scoot --version` line for the build named by `version`: that
/// version plus the IPC protocol number, so a client can check
/// compatibility against a remote compositor before connecting.
///
/// The `scoot` binary passes its `scoot_version::VERSION` -- the
/// repository version, labeled `+N.gSHA` off a release tag, the same string
/// its IPC `version` reply carries -- and the protocol comes from
/// [`scoot_ipc::PROTOCOL_VERSION`], never a duplicated literal, so the line
/// cannot go stale when either moves. This library has no build label of
/// its own, which is why it takes the version instead of reading one.
pub fn version_string_for(version: &str) -> String {
    format!(
        "scoot {} (ipc protocol {})",
        version,
        scoot_ipc::PROTOCOL_VERSION
    )
}

/// Parses the arguments after the request verb (`scoot msg windows ...`
/// with `msg` already stripped): the verb plus its flags into a [`Msg`].
pub fn parse_msg<I: IntoIterator<Item = String>>(args: I) -> Result<Msg, Error> {
    message(args.into_iter())
}

fn message(mut args: impl Iterator<Item = String>) -> Result<Msg, Error> {
    let verb = args.next().ok_or(Error::Missing("a request"))?;
    let mut out = None;
    let mut json = false;
    let mut wait_locked = false;
    let request = match verb.as_str() {
        "version" => Request::Version,
        "outputs" => Request::Outputs,
        "windows" => Request::Windows,
        "reload" => {
            let mut look = false;
            let mut wait_wallpaper = false;
            for flag in args.by_ref() {
                match flag.as_str() {
                    "--json" => json = true,
                    "--look" => look = true,
                    "--wait-wallpaper" => wait_wallpaper = true,
                    other => {
                        return Err(hinted(
                            "flag",
                            other.to_owned(),
                            &["--json", "--look", "--wait-wallpaper"],
                            "help reload",
                        ));
                    }
                }
            }
            match (look, wait_wallpaper) {
                (true, true) => {
                    return Err(Error::Invalid {
                        what: "flag combination",
                        value: "--look with --wait-wallpaper".to_owned(),
                    });
                }
                (true, false) => Request::ReloadLook,
                (false, true) => Request::ReloadWaitWallpaper,
                (false, false) => Request::Reload,
            }
        }
        "keyboard" => Request::Keyboard,
        "locked" => Request::Locked,
        "lock" => {
            for flag in args.by_ref() {
                match flag.as_str() {
                    "--wait" => wait_locked = true,
                    other => {
                        return Err(hinted("flag", other.to_owned(), &["--wait"], "help lock"));
                    }
                }
            }
            Request::Action(Action::Lock)
        }
        "switcher" => Request::Switcher,
        "binds" => {
            for flag in args.by_ref() {
                match flag.as_str() {
                    "--json" => json = true,
                    other => {
                        return Err(hinted("flag", other.to_owned(), &["--json"], "help binds"));
                    }
                }
            }
            Request::Binds
        }
        "output-power" => {
            let target = args.next().ok_or(Error::Missing("an output id or `all`"))?;
            let output = match target.as_str() {
                "all" => None,
                other => Some(number::<u64>("an output id", Some(other.to_owned()))?),
            };
            let state = args.next().ok_or(Error::Missing("on or off"))?;
            let powered = match state.as_str() {
                "on" => true,
                "off" => false,
                _ => {
                    return Err(Error::Invalid {
                        what: "power state",
                        value: state,
                    });
                }
            };
            if let Some(extra) = args.next() {
                return Err(Error::Unknown(extra));
            }
            Request::OutputPower { output, powered }
        }
        "output-scale" => {
            let target = args.next().ok_or(Error::Missing("an output id or name"))?;
            // Unknown ids and names are the server's to refuse.
            let output = match target.parse::<u64>() {
                Ok(id) => scoot_ipc::OutputTarget::Id(id),
                Err(_) => scoot_ipc::OutputTarget::Name(target),
            };
            let raw = args.next().ok_or(Error::Missing("a scale or reset"))?;
            let scale = if raw == "reset" {
                None
            } else {
                // Checked finite here because the wire cannot encode nan or inf, so the
                // refusal can name the value. The range (0.5 to 4) is the server's to refuse.
                match raw.parse::<f64>() {
                    Ok(scale) if scale.is_finite() => Some(scale),
                    _ => {
                        return Err(Error::Invalid {
                            what: "scale",
                            value: raw,
                        });
                    }
                }
            };
            if let Some(extra) = args.next() {
                return Err(Error::Unknown(extra));
            }
            Request::OutputScale { output, scale }
        }
        "toast" => {
            let mut source: Option<String> = None;
            let mut words: Vec<String> = Vec::new();
            let mut value = None;
            let mut max = None;
            let mut muted = false;
            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--value" => value = Some(number::<u32>("--value", args.next())?),
                    "--max" => max = Some(number::<u32>("--max", args.next())?),
                    "--muted" => muted = true,
                    other if other.starts_with("--") => {
                        return Err(hinted(
                            "flag",
                            other.to_owned(),
                            &["--value", "--max", "--muted"],
                            "help toast",
                        ));
                    }
                    other => {
                        if source.is_none() {
                            source = Some(other.to_owned());
                        } else {
                            words.push(other.to_owned());
                        }
                    }
                }
            }
            Request::Toast {
                source: source.ok_or(Error::Missing("a toast source"))?,
                message: (!words.is_empty()).then(|| words.join(" ")),
                value,
                max,
                muted,
            }
        }
        "action" => Request::Action(action(&mut args)?),
        "screenshot" => {
            let mut output = None;
            let mut cursor = None;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--output" => output = Some(number::<u64>("--output", args.next())?),
                    "--no-cursor" => cursor = Some(false),
                    "--out" => {
                        out = Some(PathBuf::from(
                            args.next().ok_or(Error::Missing("a path after --out"))?,
                        ))
                    }
                    other => {
                        return Err(hinted(
                            "flag",
                            other.to_owned(),
                            &["--output", "--out", "--no-cursor"],
                            "help screenshot",
                        ));
                    }
                }
            }
            Request::Screenshot { output, cursor }
        }
        "pointer" => pointer(&mut args)?,
        "key" => {
            let combo = args.next().ok_or(Error::Missing("a key combination"))?;
            Request::Key {
                keys: combo.parse().map_err(|_| Error::Invalid {
                    what: "key combination",
                    value: combo.clone(),
                })?,
            }
        }
        "type" => Request::Type {
            text: args.collect::<Vec<_>>().join(" "),
        },
        "wait-idle" => {
            let mut quiet_ms = 200;
            let mut timeout_ms = 5000;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--quiet-ms" => quiet_ms = number("--quiet-ms", args.next())?,
                    "--timeout-ms" => timeout_ms = number("--timeout-ms", args.next())?,
                    other => {
                        return Err(hinted(
                            "flag",
                            other.to_owned(),
                            &["--quiet-ms", "--timeout-ms"],
                            "help wait-idle",
                        ));
                    }
                }
            }
            Request::WaitIdle {
                quiet_ms,
                timeout_ms,
            }
        }
        "subscribe" => {
            let mut events = Vec::new();
            for name in args {
                match name.as_str() {
                    "output" => events.push(EventKind::Output),
                    "keyboard" => events.push(EventKind::Keyboard),
                    "workspace" => events.push(EventKind::Workspace),
                    "lock" => events.push(EventKind::Lock),
                    "look" => events.push(EventKind::Look),
                    "global-shortcut" | "global_shortcut" => events.push(EventKind::GlobalShortcut),
                    "columns" => events.push(EventKind::Columns),
                    "switcher" => events.push(EventKind::Switcher),
                    "accessibility" => events.push(EventKind::Accessibility),
                    "toast" => events.push(EventKind::Toast),
                    other => {
                        return Err(
                            match scoot_ipc::suggest(
                                other,
                                [
                                    "output",
                                    "keyboard",
                                    "workspace",
                                    "lock",
                                    "look",
                                    "global-shortcut",
                                    "columns",
                                    "switcher",
                                    "accessibility",
                                    "toast",
                                ],
                            ) {
                                Some(suggestion) => Error::Hinted {
                                    kind: "event",
                                    what: other.to_owned(),
                                    suggestion: suggestion.to_owned(),
                                    topic: "help subscribe",
                                },
                                None => Error::Unknown(format!(
                                    "event {other} (known events: output, keyboard, workspace, lock, look, global-shortcut, columns, switcher, accessibility, toast)"
                                )),
                            },
                        );
                    }
                }
            }
            if events.is_empty() {
                events.push(EventKind::Output);
            }
            Request::Subscribe { events }
        }
        "look-apply" => {
            let name = args.next().ok_or(Error::Missing("a look name"))?;
            // Refused at parse so a path never reaches the socket. The compositor
            // re-checks before spawning; it never trusts this side.
            if !scoot_look::grammar::is_name(&name) {
                return Err(Error::Invalid {
                    what: "look name",
                    value: name,
                });
            }
            for flag in args.by_ref() {
                match flag.as_str() {
                    "--json" => json = true,
                    other => {
                        return Err(hinted(
                            "flag",
                            other.to_owned(),
                            &["--json"],
                            "help look-apply",
                        ));
                    }
                }
            }
            Request::LookApply { name, for_ms: None }
        }
        "looks" => {
            for flag in args.by_ref() {
                match flag.as_str() {
                    "--json" => json = true,
                    other => {
                        return Err(hinted("flag", other.to_owned(), &["--json"], "help looks"));
                    }
                }
            }
            Request::Looks
        }
        "shortcut-register" => {
            let app_id = args.next().ok_or(Error::Missing("an app id"))?;
            let shortcut_id = args.next().ok_or(Error::Missing("a shortcut id"))?;
            let mut preferred_trigger = None;
            let mut description = None;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--trigger" => {
                        preferred_trigger = Some(
                            args.next()
                                .ok_or(Error::Missing("a combo after --trigger"))?,
                        );
                    }
                    "--description" => {
                        description = Some(
                            args.next()
                                .ok_or(Error::Missing("text after --description"))?,
                        );
                    }
                    "--json" => json = true,
                    other => {
                        return Err(hinted(
                            "flag",
                            other.to_owned(),
                            &["--trigger", "--description", "--json"],
                            "help shortcut-register",
                        ));
                    }
                }
            }
            Request::ShortcutRegister {
                app_id,
                shortcut_id,
                preferred_trigger,
                description,
            }
        }
        "shortcut-unregister" => {
            let app_id = args.next().ok_or(Error::Missing("an app id"))?;
            let shortcut_id = args.next().ok_or(Error::Missing("a shortcut id"))?;
            if let Some(extra) = args.next() {
                return Err(Error::Unknown(extra));
            }
            Request::ShortcutUnregister {
                app_id,
                shortcut_id,
            }
        }
        "shortcuts" => {
            for flag in args.by_ref() {
                match flag.as_str() {
                    "--json" => json = true,
                    other => {
                        return Err(hinted(
                            "flag",
                            other.to_owned(),
                            &["--json"],
                            "help shortcuts",
                        ));
                    }
                }
            }
            Request::Shortcuts
        }
        "shortcut-bind" => {
            let app_id = args.next().ok_or(Error::Missing("an app id"))?;
            let shortcut_id = args.next().ok_or(Error::Missing("a shortcut id"))?;
            let raw = args.next().ok_or(Error::Missing("a combo or reset"))?;
            let combo = if raw == "reset" {
                None
            } else {
                Some(raw.parse().map_err(|_| Error::Invalid {
                    what: "key combination",
                    value: raw.clone(),
                })?)
            };
            if let Some(extra) = args.next() {
                return Err(Error::Unknown(extra));
            }
            Request::ShortcutBind {
                app_id,
                shortcut_id,
                combo,
            }
        }
        other => {
            return Err(hinted(
                "request",
                other.to_owned(),
                &request_verbs(),
                "help requests",
            ));
        }
    };
    Ok(Msg {
        request,
        out,
        json,
        wait_locked,
    })
}

/// Parses one action and its arguments (`"focus-column" "left"`, ...) the
/// same way for `scoot msg action ...` and a config file's `[binds]` values
/// (see `scoot::compositor::config::parse_bind`) -- one grammar, one parser,
/// rather than a second copy for the config-file case.
pub fn action(args: &mut impl Iterator<Item = String>) -> Result<Action, Error> {
    let name = args.next().ok_or(Error::Missing("an action"))?;
    let action = match name.as_str() {
        "focus-column" => Action::FocusColumn {
            direction: horizontal(args)?,
        },
        "move-column" => Action::MoveColumn {
            direction: horizontal(args)?,
        },
        "consume-or-expel" => Action::ConsumeOrExpel {
            direction: horizontal(args)?,
        },
        "focus-window" => Action::FocusWindow {
            direction: vertical(args)?,
        },
        "move-window" => Action::MoveWindow {
            direction: vertical(args)?,
        },
        "focus-workspace" => Action::FocusWorkspace {
            direction: vertical(args)?,
        },
        "move-window-to-workspace" => Action::MoveWindowToWorkspace {
            direction: vertical(args)?,
        },
        "focus-window-id" => Action::FocusWindowId {
            id: number("a window id", args.next())?,
        },
        "focus-recent" => Action::FocusRecent {
            n: number("a history rank", args.next())?,
        },
        "switcher" => {
            let step = args
                .next()
                .ok_or(Error::Missing("next, prev, commit or cancel"))?;
            let step = match step.as_str() {
                "next" => scoot_ipc::SwitcherStep::Next,
                "prev" => scoot_ipc::SwitcherStep::Prev,
                "commit" => scoot_ipc::SwitcherStep::Commit,
                "cancel" => scoot_ipc::SwitcherStep::Cancel,
                other => {
                    return Err(Error::Invalid {
                        what: "switcher step (next, prev, commit or cancel)",
                        value: other.to_owned(),
                    });
                }
            };
            // Only `commit` takes a window, optionally. Peeked through `by_ref` so a
            // bind's trailing-text check still sees anything after a bare step.
            let window = if step == scoot_ipc::SwitcherStep::Commit {
                let mut rest = args.by_ref().peekable();
                match rest.peek() {
                    Some(_) => Some(number("a window id", rest.next())?),
                    None => None,
                }
            } else {
                None
            };
            Action::Switcher { step, window }
        }
        "focus-workspace-index" => {
            let index = number("a workspace index", args.next())?;
            // `--output` is the only flag: without it this names the focused output's
            // list. Anything else trailing is refused loudly.
            let mut output: Option<u64> = None;
            let rest: Vec<String> = args.by_ref().collect();
            let mut rest = rest.into_iter();
            while let Some(flag) = rest.next() {
                match flag.as_str() {
                    "--output" => output = Some(number("an output id", rest.next())?),
                    other => {
                        return Err(hinted(
                            "flag",
                            other.to_owned(),
                            &["--output"],
                            "help actions",
                        ));
                    }
                }
            }
            match output {
                Some(output) => Action::FocusOutputWorkspaceIndex { output, index },
                None => Action::FocusWorkspaceIndex { index },
            }
        }
        "move-window-to-workspace-index" => Action::MoveWindowToWorkspaceIndex {
            index: number("a workspace index", args.next())?,
        },
        "focus-output" => Action::FocusOutput {
            output: number("an output id", args.next())?,
        },
        "move-window-to-output" => Action::MoveFocusedWindowToOutput {
            output: number("an output id", args.next())?,
        },
        "focus-output-index" => Action::FocusOutputIndex {
            index: number("an output index", args.next())?,
        },
        "move-window-to-output-index" => Action::MoveFocusedWindowToOutputIndex {
            index: number("an output index", args.next())?,
        },
        // One verb per side so `focus-output` only ever takes an output id.
        "focus-output-left" => Action::FocusOutputDirection {
            direction: Horizontal::Left,
        },
        "focus-output-right" => Action::FocusOutputDirection {
            direction: Horizontal::Right,
        },
        "move-window-to-output-left" => Action::MoveWindowToOutputDirection {
            direction: Horizontal::Left,
        },
        "move-window-to-output-right" => Action::MoveWindowToOutputDirection {
            direction: Horizontal::Right,
        },
        "cycle-column-width" => Action::CycleColumnWidth,
        "set-column-width" => Action::SetColumnWidth {
            index: number("a column width index", args.next())?,
        },
        "scroll-view-to-column" => Action::ScrollViewToColumn {
            index: number("a column index", args.next())?,
        },
        "toggle-fullscreen" => Action::ToggleFullscreen,
        "set-fullscreen" => Action::SetFullscreen {
            id: number("a window id", args.next())?,
            fullscreen: match args.next().ok_or(Error::Missing("on or off"))?.as_str() {
                "on" => true,
                "off" => false,
                other => {
                    return Err(Error::Invalid {
                        what: "fullscreen state",
                        value: other.to_owned(),
                    });
                }
            },
        },
        "toggle-maximize" => Action::ToggleMaximize,
        "set-maximized" => Action::SetMaximized {
            id: number("a window id", args.next())?,
            maximized: match args.next().ok_or(Error::Missing("on or off"))?.as_str() {
                "on" => true,
                "off" => false,
                other => {
                    return Err(Error::Invalid {
                        what: "maximized state",
                        value: other.to_owned(),
                    });
                }
            },
        },
        "toggle-floating" => Action::ToggleFloating,
        "set-floating" => Action::SetFloating {
            id: number("a window id", args.next())?,
            floating: match args.next().ok_or(Error::Missing("on or off"))?.as_str() {
                "on" => true,
                "off" => false,
                other => {
                    return Err(Error::Invalid {
                        what: "floating state",
                        value: other.to_owned(),
                    });
                }
            },
        },
        "toggle-floating-focus" => Action::ToggleFloatingFocus,
        "move-floating" => Action::MoveFloating {
            id: number("a window id", args.next())?,
            x: number("an x coordinate", args.next())?,
            y: number("a y coordinate", args.next())?,
        },
        "resize-floating" => Action::ResizeFloating {
            id: number("a window id", args.next())?,
            width: number("a width", args.next())?,
            height: number("a height", args.next())?,
        },
        "close" => Action::CloseFocused,
        "spawn" => {
            let command: Vec<String> = args.collect();
            if command.is_empty() {
                return Err(Error::Missing("a command to spawn"));
            }
            Action::Spawn { command }
        }
        "show-keymap" => Action::ShowKeymap,
        "lock" => Action::Lock,
        "quit" => Action::Quit,
        other => {
            return Err(hinted(
                "action",
                other.to_owned(),
                &action_names(),
                "help actions",
            ));
        }
    };
    Ok(action)
}

fn pointer(args: &mut impl Iterator<Item = String>) -> Result<Request, Error> {
    let kind = args.next().ok_or(Error::Missing("a pointer request"))?;
    let request = match kind.as_str() {
        "move" => Request::PointerMove {
            x: number("x", args.next())?,
            y: number("y", args.next())?,
        },
        "click" => Request::Click {
            x: number("x", args.next())?,
            y: number("y", args.next())?,
            button: args
                .next()
                .map(|b| button(&b))
                .transpose()?
                .unwrap_or_default(),
        },
        "button" => {
            let which = args.next().ok_or(Error::Missing("a button"))?;
            let state = args.next().ok_or(Error::Missing("press or release"))?;
            Request::PointerButton {
                button: button(&which)?,
                pressed: match state.as_str() {
                    "press" => true,
                    "release" => false,
                    _ => {
                        return Err(Error::Invalid {
                            what: "button state",
                            value: state,
                        });
                    }
                },
            }
        }
        "scroll" => Request::Scroll {
            dx: number("dx", args.next())?,
            dy: number("dy", args.next())?,
        },
        other => {
            return Err(hinted(
                "pointer request",
                other.to_owned(),
                &["move", "click", "button", "scroll"],
                "help pointer",
            ));
        }
    };
    Ok(request)
}

fn button(name: &str) -> Result<PointerButton, Error> {
    match name {
        "left" => Ok(PointerButton::Left),
        "right" => Ok(PointerButton::Right),
        "middle" => Ok(PointerButton::Middle),
        "back" => Ok(PointerButton::Back),
        "forward" => Ok(PointerButton::Forward),
        other => Err(Error::Invalid {
            what: "button",
            value: other.to_owned(),
        }),
    }
}

fn horizontal(args: &mut impl Iterator<Item = String>) -> Result<Horizontal, Error> {
    match args.next().ok_or(Error::Missing("left or right"))?.as_str() {
        "left" => Ok(Horizontal::Left),
        "right" => Ok(Horizontal::Right),
        other => Err(Error::Invalid {
            what: "direction",
            value: other.to_owned(),
        }),
    }
}

fn vertical(args: &mut impl Iterator<Item = String>) -> Result<Vertical, Error> {
    match args.next().ok_or(Error::Missing("up or down"))?.as_str() {
        "up" => Ok(Vertical::Up),
        "down" => Ok(Vertical::Down),
        other => Err(Error::Invalid {
            what: "direction",
            value: other.to_owned(),
        }),
    }
}

fn number<T: std::str::FromStr>(what: &'static str, value: Option<String>) -> Result<T, Error> {
    let value = value.ok_or(Error::Missing(what))?;
    value.parse().map_err(|_| Error::Invalid {
        what,
        value: value.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_msg_args(args: &[&str]) -> Result<Msg, Error> {
        parse_msg(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn usage_errors_name_the_nearest_valid_choice() {
        assert_eq!(
            parse_msg_args(&["windwos"]),
            Err(Error::Hinted {
                kind: "request",
                what: "windwos".into(),
                suggestion: "windows".into(),
                topic: "help requests",
            })
        );
        assert_eq!(
            parse_msg_args(&["action", "togle-fullscreen"]),
            Err(Error::Hinted {
                kind: "action",
                what: "togle-fullscreen".into(),
                suggestion: "toggle-fullscreen".into(),
                topic: "help actions",
            })
        );
        assert_eq!(
            parse_msg_args(&["screenshot", "--ouput", "1"]),
            Err(Error::Hinted {
                kind: "flag",
                what: "--ouput".into(),
                suggestion: "--output".into(),
                topic: "help screenshot",
            })
        );
        let error = parse_msg_args(&["windwos"]).expect_err("a typo is refused");
        assert_eq!(
            error.to_string(),
            "unknown request `windwos` (did you mean `windows`? see `help requests`)"
        );
    }

    #[test]
    fn look_apply_refuses_a_path_at_parse() {
        for bad in [
            "../evil",
            "/abs",
            "Moonrise",
            "",
            "a-very-long-look-name-over-32-chars",
        ] {
            let error = parse_msg_args(&["look-apply", bad]).expect_err("a non-name is refused");
            assert_eq!(
                error,
                Error::Invalid {
                    what: "look name",
                    value: bad.to_owned(),
                },
                "`{bad}` refused as a look name"
            );
        }
        assert!(parse_msg_args(&["look-apply"]).is_err());
    }

    #[test]
    fn a_bare_version_word_is_the_ipc_request_and_the_flag_is_not() {
        // Bare `version` is the remote request: with no session running it fails,
        // never answering locally. `--version` is not a request, only close enough
        // to earn a hint.
        assert_eq!(
            parse_msg_args(&["version"]),
            Ok(Msg {
                request: Request::Version,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["--version"]),
            Err(Error::Hinted {
                kind: "request",
                what: "--version".into(),
                suggestion: "version".into(),
                topic: "help requests",
            })
        );
    }

    #[test]
    fn version_string_tracks_the_protocol_constant() {
        // Recomputed from PROTOCOL_VERSION so bumping the constant without the
        // string fails here.
        let line = version_string_for("0.2.0");
        assert_eq!(
            line,
            format!("scoot 0.2.0 (ipc protocol {})", scoot_ipc::PROTOCOL_VERSION)
        );
        assert!(!line.ends_with('\n'));
    }

    #[test]
    fn version_string_for_names_the_version_it_is_given() {
        let line = version_string_for("0.2.0+14.g615608c");
        assert_eq!(
            line,
            format!(
                "scoot 0.2.0+14.g615608c (ipc protocol {})",
                scoot_ipc::PROTOCOL_VERSION
            )
        );
    }

    #[test]
    fn a_bare_request_parses() {
        assert_eq!(
            parse_msg_args(&["windows"]),
            Ok(Msg {
                request: Request::Windows,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["reload"]),
            Ok(Msg {
                request: Request::Reload,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["reload", "--look"]),
            Ok(Msg {
                request: Request::ReloadLook,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["reload", "--wait-wallpaper"]),
            Ok(Msg {
                request: Request::ReloadWaitWallpaper,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["reload", "--look", "--wait-wallpaper"]).is_err());
        assert!(parse_msg_args(&["reload", "--wait-wallpaper", "--look"]).is_err());
        assert_eq!(
            parse_msg_args(&["look-apply", "moonrise"]),
            Ok(Msg {
                request: Request::LookApply {
                    name: "moonrise".into(),
                    for_ms: None,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["looks"]),
            Ok(Msg {
                request: Request::Looks,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["keyboard"]),
            Ok(Msg {
                request: Request::Keyboard,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["version"]),
            Ok(Msg {
                request: Request::Version,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["locked"]),
            Ok(Msg {
                request: Request::Locked,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    /// `lock` sends the `lock` action, the same request `action lock` and a
    /// `[binds]` value of `"lock"` name; `--wait` is client-side only.
    #[test]
    fn lock_is_the_lock_action_and_wait_stays_client_side() {
        let lock = Request::Action(Action::Lock);
        assert_eq!(
            parse_msg_args(&["lock"]),
            Ok(Msg {
                request: lock.clone(),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["lock", "--wait"]),
            Ok(Msg {
                request: lock.clone(),
                out: None,
                json: false,
                wait_locked: true,
            })
        );
        assert_eq!(
            parse_msg_args(&["action", "lock"]).map(|msg| msg.request),
            Ok(lock)
        );
        assert!(matches!(
            parse_msg_args(&["lock", "--wiat"]),
            Err(Error::Hinted { .. })
        ));
    }

    #[test]
    fn output_power_takes_an_id_or_all_and_on_or_off() {
        assert_eq!(
            parse_msg_args(&["output-power", "2", "off"]),
            Ok(Msg {
                request: Request::OutputPower {
                    output: Some(2),
                    powered: false,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["output-power", "all", "on"]),
            Ok(Msg {
                request: Request::OutputPower {
                    output: None,
                    powered: true,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["output-power", "down", "off"]).is_err());
        assert!(parse_msg_args(&["output-power", "2"]).is_err());
        assert!(parse_msg_args(&["output-power", "2", "yes"]).is_err());
        assert!(parse_msg_args(&["output-power", "all", "off", "extra"]).is_err());
        assert!(parse_msg_args(&["output-power"]).is_err());
    }

    #[test]
    fn output_scale_takes_an_id_or_a_name_and_a_finite_scale_or_reset() {
        let request = |args: &[&str]| parse_msg_args(args).map(|msg| msg.request);
        assert_eq!(
            request(&["output-scale", "2", "2"]),
            Ok(Request::OutputScale {
                output: scoot_ipc::OutputTarget::Id(2),
                scale: Some(2.0),
            })
        );
        assert_eq!(
            request(&["output-scale", "DP-1", "1.5"]),
            Ok(Request::OutputScale {
                output: scoot_ipc::OutputTarget::Name("DP-1".into()),
                scale: Some(1.5),
            })
        );
        assert_eq!(
            request(&["output-scale", "headless-2", "reset"]),
            Ok(Request::OutputScale {
                output: scoot_ipc::OutputTarget::Name("headless-2".into()),
                scale: None,
            })
        );
        assert_eq!(
            request(&["output-scale"]),
            Err(Error::Missing("an output id or name"))
        );
        assert_eq!(
            request(&["output-scale", "2"]),
            Err(Error::Missing("a scale or reset"))
        );
        for bad in ["wide", "nan", "inf", "-inf", "Reset", ""] {
            assert_eq!(
                request(&["output-scale", "2", bad]),
                Err(Error::Invalid {
                    what: "scale",
                    value: bad.into(),
                }),
                "{bad:?} must be refused as a scale"
            );
        }
        assert_eq!(
            request(&["output-scale", "2", "2.0", "extra"]),
            Err(Error::Unknown("extra".into()))
        );
        // Out of range parses: the server refuses it with the reason.
        assert!(request(&["output-scale", "2", "8.0"]).is_ok());
    }

    #[test]
    fn usage_names_output_scale_on_its_own_line() {
        let help = crate::help::usage("scoot msg", REQUESTS_HELP, ACTIONS_HELP, false);
        assert!(
            help.lines()
                .any(|line| line.trim().starts_with("output-scale ID|NAME SCALE|reset")),
            "--help hides the output-scale verb"
        );
    }

    #[test]
    fn usage_names_output_power_on_its_own_line() {
        let help = crate::help::usage("scoot msg", REQUESTS_HELP, ACTIONS_HELP, false);
        assert!(
            help.lines()
                .any(|line| line.trim().starts_with("output-power ID|all")),
            "--help hides the output-power verb"
        );
    }

    #[test]
    fn usage_names_keyboard_on_its_own_line() {
        let help = crate::help::usage("scoot msg", REQUESTS_HELP, ACTIONS_HELP, false);
        assert!(
            help.lines().any(|line| line.trim().starts_with("keyboard")),
            "--help hides the keyboard verb"
        );
    }

    #[test]
    fn usage_names_locked_on_its_own_line() {
        let help = crate::help::usage("scoot msg", REQUESTS_HELP, ACTIONS_HELP, false);
        assert!(
            help.lines().any(|line| line.trim().starts_with("locked")),
            "--help hides the locked verb"
        );
    }

    #[test]
    fn subscribe_defaults_to_output_and_names_what_it_takes() {
        assert_eq!(
            parse_msg_args(&["subscribe"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Output]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "output"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Output]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "keyboard"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Keyboard]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "output", "keyboard"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Output, EventKind::Keyboard]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "workspace"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Workspace]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "output", "workspace"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Output, EventKind::Workspace]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "lock"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Lock]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "columns"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Columns]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "accessibility"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Accessibility]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(
            matches!(
                parse_msg_args(&["subscribe", "hypothetical_future_kind"]),
                Err(Error::Unknown(_))
            ),
            "an unknown event kind is a loud refusal naming the rule, not a guess"
        );
    }

    #[test]
    fn usage_names_subscribe_on_its_own_line() {
        let help = crate::help::usage("scoot msg", REQUESTS_HELP, ACTIONS_HELP, false);
        assert!(
            help.lines()
                .any(|line| line.trim().starts_with("subscribe [EVENT...]")),
            "--help hides the subscribe verb"
        );
    }

    #[test]
    fn subscribe_takes_the_toast_kind() {
        assert_eq!(
            parse_msg_args(&["subscribe", "toast"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Toast],
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "output", "toast"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Output, EventKind::Toast],
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn subscribe_takes_the_global_shortcut_kind() {
        assert_eq!(
            parse_msg_args(&["subscribe", "global-shortcut"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::GlobalShortcut]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["subscribe", "output", "global-shortcut"]),
            Ok(Msg {
                request: Request::Subscribe {
                    events: vec![EventKind::Output, EventKind::GlobalShortcut]
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn shortcut_register_takes_ids_and_optional_trigger_and_description() {
        assert_eq!(
            parse_msg_args(&["shortcut-register", "org.example", "toggle"]),
            Ok(Msg {
                request: Request::ShortcutRegister {
                    app_id: "org.example".into(),
                    shortcut_id: "toggle".into(),
                    preferred_trigger: None,
                    description: None,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&[
                "shortcut-register",
                "org.example",
                "toggle",
                "--trigger",
                "super+ctrl+r",
                "--description",
                "toggle it",
            ]),
            Ok(Msg {
                request: Request::ShortcutRegister {
                    app_id: "org.example".into(),
                    shortcut_id: "toggle".into(),
                    preferred_trigger: Some("super+ctrl+r".into()),
                    description: Some("toggle it".into()),
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["shortcut-register", "org.example"]).is_err());
        assert!(parse_msg_args(&["shortcut-register"]).is_err());
    }

    #[test]
    fn shortcut_unregister_takes_ids_and_nothing_else() {
        assert_eq!(
            parse_msg_args(&["shortcut-unregister", "org.example", "toggle"]),
            Ok(Msg {
                request: Request::ShortcutUnregister {
                    app_id: "org.example".into(),
                    shortcut_id: "toggle".into(),
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["shortcut-unregister", "org.example"]).is_err());
        assert!(
            parse_msg_args(&["shortcut-unregister", "org.example", "toggle", "extra"]).is_err()
        );
    }

    #[test]
    fn shortcuts_lists_with_optional_json() {
        assert_eq!(
            parse_msg_args(&["shortcuts"]),
            Ok(Msg {
                request: Request::Shortcuts,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["shortcuts", "--json"]),
            Ok(Msg {
                request: Request::Shortcuts,
                out: None,
                json: true,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn shortcut_bind_takes_a_combo_or_reset() {
        assert_eq!(
            parse_msg_args(&["shortcut-bind", "org.example", "toggle", "super+ctrl+r"]),
            Ok(Msg {
                request: Request::ShortcutBind {
                    app_id: "org.example".into(),
                    shortcut_id: "toggle".into(),
                    combo: Some("super+ctrl+r".parse().unwrap()),
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["shortcut-bind", "org.example", "toggle", "reset"]),
            Ok(Msg {
                request: Request::ShortcutBind {
                    app_id: "org.example".into(),
                    shortcut_id: "toggle".into(),
                    combo: None,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["shortcut-bind", "org.example", "toggle", "hyper+r"]).is_err());
        assert!(parse_msg_args(&["shortcut-bind", "org.example"]).is_err());
    }

    #[test]
    fn actions_take_their_direction() {
        assert_eq!(
            parse_msg_args(&["action", "focus-column", "left"]),
            Ok(Msg {
                request: Request::Action(Action::FocusColumn {
                    direction: Horizontal::Left
                }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn focus_workspace_index_takes_a_number() {
        assert_eq!(
            parse_msg_args(&["action", "focus-workspace-index", "2"]),
            Ok(Msg {
                request: Request::Action(Action::FocusWorkspaceIndex { index: 2 }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        // A number, not a direction: sharing the `focus-workspace` name would
        // make `up`/`down` and `2` ambiguous.
        assert!(parse_msg_args(&["action", "focus-workspace-index", "down"]).is_err());
    }

    #[test]
    fn focus_workspace_index_names_an_output_with_the_flag() {
        assert_eq!(
            parse_msg_args(&["action", "focus-workspace-index", "2", "--output", "5"]),
            Ok(Msg {
                request: Request::Action(Action::FocusOutputWorkspaceIndex {
                    output: 5,
                    index: 2
                }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["action", "focus-workspace-index", "2", "--output"]).is_err());
        assert!(
            parse_msg_args(&["action", "focus-workspace-index", "2", "--output", "x"]).is_err()
        );
        assert!(parse_msg_args(&["action", "focus-workspace-index", "2", "5"]).is_err());
        assert!(
            parse_msg_args(&["action", "focus-workspace-index", "2", "--output", "5", "x"])
                .is_err()
        );
    }

    #[test]
    fn move_window_to_workspace_index_takes_a_number() {
        assert_eq!(
            parse_msg_args(&["action", "move-window-to-workspace-index", "3"]),
            Ok(Msg {
                request: Request::Action(Action::MoveWindowToWorkspaceIndex { index: 3 }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        // A number, not a direction: sharing the `move-window-to-workspace` name
        // would make `up`/`down` and `3` ambiguous.
        assert!(parse_msg_args(&["action", "move-window-to-workspace-index", "down"]).is_err());
        assert!(parse_msg_args(&["action", "move-window-to-workspace-index"]).is_err());
    }

    #[test]
    fn set_column_width_takes_a_number() {
        assert_eq!(
            parse_msg_args(&["action", "set-column-width", "2"]),
            Ok(Msg {
                request: Request::Action(Action::SetColumnWidth { index: 2 }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        // A number, not a direction: sharing the `cycle-column-width` name would
        // make `2` ambiguous against a bare cycle.
        assert!(parse_msg_args(&["action", "set-column-width", "down"]).is_err());
        assert!(parse_msg_args(&["action", "set-column-width"]).is_err());
    }

    #[test]
    fn scroll_view_to_column_takes_a_number() {
        assert_eq!(
            parse_msg_args(&["action", "scroll-view-to-column", "2"]),
            Ok(Msg {
                request: Request::Action(Action::ScrollViewToColumn { index: 2 }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["action", "scroll-view-to-column", "left"]).is_err());
        assert!(parse_msg_args(&["action", "scroll-view-to-column"]).is_err());
    }

    #[test]
    fn toggle_fullscreen_takes_no_argument() {
        assert_eq!(
            parse_msg_args(&["action", "toggle-fullscreen"]),
            Ok(Msg {
                request: Request::Action(Action::ToggleFullscreen),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn set_fullscreen_takes_a_window_id_and_on_or_off() {
        for (word, fullscreen) in [("on", true), ("off", false)] {
            assert_eq!(
                parse_msg_args(&["action", "set-fullscreen", "7", word]),
                Ok(Msg {
                    request: Request::Action(Action::SetFullscreen { id: 7, fullscreen }),
                    out: None,
                    json: false,
                    wait_locked: false,
                })
            );
        }
        assert!(parse_msg_args(&["action", "set-fullscreen", "7"]).is_err());
        assert!(parse_msg_args(&["action", "set-fullscreen", "7", "yes"]).is_err());
        assert!(parse_msg_args(&["action", "set-fullscreen", "on"]).is_err());
        assert!(parse_msg_args(&["action", "set-fullscreen"]).is_err());
    }

    #[test]
    fn toggle_maximize_takes_no_argument() {
        assert_eq!(
            parse_msg_args(&["action", "toggle-maximize"]),
            Ok(Msg {
                request: Request::Action(Action::ToggleMaximize),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn set_maximized_takes_a_window_id_and_on_or_off() {
        for (word, maximized) in [("on", true), ("off", false)] {
            assert_eq!(
                parse_msg_args(&["action", "set-maximized", "7", word]),
                Ok(Msg {
                    request: Request::Action(Action::SetMaximized { id: 7, maximized }),
                    out: None,
                    json: false,
                    wait_locked: false,
                })
            );
        }
        assert!(parse_msg_args(&["action", "set-maximized", "7"]).is_err());
        assert!(parse_msg_args(&["action", "set-maximized", "7", "yes"]).is_err());
        assert!(parse_msg_args(&["action", "set-maximized", "on"]).is_err());
        assert!(parse_msg_args(&["action", "set-maximized"]).is_err());
    }

    #[test]
    fn the_floating_toggles_take_no_argument() {
        for (word, action) in [
            ("toggle-floating", Action::ToggleFloating),
            ("toggle-floating-focus", Action::ToggleFloatingFocus),
        ] {
            assert_eq!(
                parse_msg_args(&["action", word]),
                Ok(Msg {
                    request: Request::Action(action),
                    out: None,
                    json: false,
                    wait_locked: false,
                })
            );
        }
    }

    #[test]
    fn the_floating_geometry_actions_take_an_id_and_two_numbers() {
        assert_eq!(
            parse_msg_args(&["action", "move-floating", "7", "-30", "40"]),
            Ok(Msg {
                request: Request::Action(Action::MoveFloating {
                    id: 7,
                    x: -30,
                    y: 40
                }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["action", "resize-floating", "7", "640", "480"]),
            Ok(Msg {
                request: Request::Action(Action::ResizeFloating {
                    id: 7,
                    width: 640,
                    height: 480
                }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        for bad in [
            &["action", "move-floating", "7", "10"][..],
            &["action", "move-floating", "7", "x", "10"],
            &["action", "resize-floating", "7", "-1", "10"],
            &["action", "resize-floating", "7", "640"],
            &["action", "resize-floating"],
        ] {
            assert!(parse_msg_args(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn set_floating_takes_a_window_id_and_on_or_off() {
        for (word, floating) in [("on", true), ("off", false)] {
            assert_eq!(
                parse_msg_args(&["action", "set-floating", "7", word]),
                Ok(Msg {
                    request: Request::Action(Action::SetFloating { id: 7, floating }),
                    out: None,
                    json: false,
                    wait_locked: false,
                })
            );
        }
        assert!(parse_msg_args(&["action", "set-floating", "7"]).is_err());
        assert!(parse_msg_args(&["action", "set-floating", "7", "yes"]).is_err());
        assert!(parse_msg_args(&["action", "set-floating", "on"]).is_err());
        assert!(parse_msg_args(&["action", "set-floating"]).is_err());
    }

    #[test]
    fn the_output_actions_take_an_output_id() {
        // Output ids, not workspace positions: ids are stable for the
        // session (`scoot msg outputs` reports them), while a workspace index
        // only means anything within one output's list.
        assert_eq!(
            parse_msg_args(&["action", "focus-output", "2"]),
            Ok(Msg {
                request: Request::Action(Action::FocusOutput { output: 2 }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["action", "move-window-to-output", "2"]),
            Ok(Msg {
                request: Request::Action(Action::MoveFocusedWindowToOutput { output: 2 }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["action", "focus-output", "down"]).is_err());
        assert!(parse_msg_args(&["action", "move-window-to-output"]).is_err());
    }

    #[test]
    fn the_positional_output_actions_take_an_output_index() {
        // Positions, not ids: 0-based into the output list in creation
        // order, so the second screen is 1 whatever id it carries.
        assert_eq!(
            parse_msg_args(&["action", "focus-output-index", "1"]),
            Ok(Msg {
                request: Request::Action(Action::FocusOutputIndex { index: 1 }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["action", "move-window-to-output-index", "1"]),
            Ok(Msg {
                request: Request::Action(Action::MoveFocusedWindowToOutputIndex { index: 1 }),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["action", "focus-output-index", "down"]).is_err());
        assert!(parse_msg_args(&["action", "move-window-to-output-index"]).is_err());
    }

    #[test]
    fn the_relative_output_actions_take_no_argument() {
        for (verb, action) in [
            (
                "focus-output-left",
                Action::FocusOutputDirection {
                    direction: Horizontal::Left,
                },
            ),
            (
                "focus-output-right",
                Action::FocusOutputDirection {
                    direction: Horizontal::Right,
                },
            ),
            (
                "move-window-to-output-left",
                Action::MoveWindowToOutputDirection {
                    direction: Horizontal::Left,
                },
            ),
            (
                "move-window-to-output-right",
                Action::MoveWindowToOutputDirection {
                    direction: Horizontal::Right,
                },
            ),
        ] {
            assert_eq!(
                parse_msg_args(&["action", verb]),
                Ok(Msg {
                    request: Request::Action(action),
                    out: None,
                    json: false,
                    wait_locked: false,
                }),
                "{verb}"
            );
        }
        assert!(parse_msg_args(&["action", "focus-output", "left"]).is_err());
        assert!(parse_msg_args(&["action", "move-window-to-output", "right"]).is_err());
    }

    #[test]
    fn toast_takes_a_source_a_message_and_a_value() {
        assert_eq!(
            parse_msg_args(&["toast", "clipboard", "Screenshot", "copied"]),
            Ok(Msg {
                request: Request::Toast {
                    source: "clipboard".into(),
                    message: Some("Screenshot copied".into()),
                    value: None,
                    max: None,
                    muted: false,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&[
                "toast", "volume", "--value", "49", "--max", "100", "--muted"
            ]),
            Ok(Msg {
                request: Request::Toast {
                    source: "volume".into(),
                    message: None,
                    value: Some(49),
                    max: Some(100),
                    muted: true,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        // Flags may follow the message too.
        assert_eq!(
            parse_msg_args(&["toast", "agent", "Task", "done", "--value", "1"]),
            Ok(Msg {
                request: Request::Toast {
                    source: "agent".into(),
                    message: Some("Task done".into()),
                    value: Some(1),
                    max: None,
                    muted: false,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert!(parse_msg_args(&["toast"]).is_err());
        assert!(parse_msg_args(&["toast", "agent", "--bogus"]).is_err());
    }

    #[test]
    fn spawn_takes_the_rest_of_the_line() {
        let Ok(Msg { request, .. }) = parse_msg_args(&["action", "spawn", "foot", "-e", "htop"])
        else {
            panic!("expected a message");
        };
        assert_eq!(
            request,
            Request::Action(Action::Spawn {
                command: vec!["foot".into(), "-e".into(), "htop".into()]
            })
        );
    }

    #[test]
    fn typing_keeps_the_words_together() {
        let Ok(Msg { request, .. }) = parse_msg_args(&["type", "hello", "there"]) else {
            panic!("expected a message");
        };
        assert_eq!(
            request,
            Request::Type {
                text: "hello there".into()
            }
        );
    }

    #[test]
    fn screenshot_flags_split_between_request_and_output_file() {
        assert_eq!(
            parse_msg_args(&["screenshot", "--output", "2", "--out", "/tmp/shot.png"]),
            Ok(Msg {
                request: Request::Screenshot {
                    output: Some(2),
                    cursor: None,
                },
                out: Some(PathBuf::from("/tmp/shot.png")),
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn screenshot_no_cursor_asks_for_the_pointer_left_out() {
        // Without the flag no field is sent, and the server's default draws the
        // cursor in.
        assert_eq!(
            parse_msg_args(&["screenshot", "--no-cursor", "--out", "/tmp/shot.png"]),
            Ok(Msg {
                request: Request::Screenshot {
                    output: None,
                    cursor: Some(false),
                },
                out: Some(PathBuf::from("/tmp/shot.png")),
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["screenshot"]),
            Ok(Msg {
                request: Request::Screenshot {
                    output: None,
                    cursor: None,
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn pointer_requests_parse() {
        assert_eq!(
            parse_msg_args(&["pointer", "click", "10", "20"]),
            Ok(Msg {
                request: Request::Click {
                    x: 10.0,
                    y: 20.0,
                    button: PointerButton::Left
                },
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn binds_parses_bare_and_as_json() {
        assert_eq!(
            parse_msg_args(&["binds"]),
            Ok(Msg {
                request: Request::Binds,
                out: None,
                json: false,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["binds", "--json"]),
            Ok(Msg {
                request: Request::Binds,
                out: None,
                json: true,
                wait_locked: false,
            })
        );
        assert_eq!(
            parse_msg_args(&["binds", "--jsn"]),
            Err(Error::Hinted {
                kind: "flag",
                what: "--jsn".into(),
                suggestion: "--json".into(),
                topic: "help binds",
            })
        );
    }

    #[test]
    fn show_keymap_parses_as_an_action() {
        assert_eq!(
            parse_msg_args(&["action", "show-keymap"]),
            Ok(Msg {
                request: Request::Action(Action::ShowKeymap),
                out: None,
                json: false,
                wait_locked: false,
            })
        );
    }

    #[test]
    fn bad_input_explains_itself() {
        assert_eq!(parse_msg_args(&["fly"]), Err(Error::Unknown("fly".into())));
        assert_eq!(parse_msg_args(&[]), Err(Error::Missing("a request")));
        assert_eq!(
            parse_msg_args(&["action", "focus-column", "sideways"]),
            Err(Error::Invalid {
                what: "direction",
                value: "sideways".into()
            })
        );
        assert_eq!(
            parse_msg_args(&["pointer", "move", "x", "1"]),
            Err(Error::Invalid {
                what: "x",
                value: "x".into()
            })
        );
    }
}
