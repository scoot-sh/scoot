//! Single-sourced client help: one table per surface, text and JSON rendered
//! from it.
//!
//! [`REQUESTS`] and [`ACTIONS`] are the one copy of the request/action
//! reference: the prose blocks in [`crate::cli`] (`REQUESTS_HELP`,
//! `ACTIONS_HELP`), the `EXAMPLES` / `EXIT CODES` / `ENVIRONMENT` sections of
//! [`usage`], and the [`json`] document are all rendered or checked against
//! these tables, so neither form can drift from the other. The tests below
//! pin both directions: every row's syntax appears in the prose, and every
//! row's name appears in the JSON.
//!
//! A cold path (one process per `--help`): the small allocations in `usage`
//! and `json` cost nothing at runtime. The typo guesser behind the parsers'
//! "did you mean" errors is not here but in [`scoot_ipc::suggest`], the one
//! copy the client, the bar and the wallpaper daemon share; likewise
//! [`DOCS_URL`] is that crate's, so the docs domain moves in one edit.

use serde_json::{Map, Value};

use scoot_ipc::DOCS_URL;

/// Version of the `--help --json` document below. Bumped whenever a field is
/// added, renamed or removed, so a script can refuse what it does not know
/// rather than misread it.
pub const SCHEMA_VERSION: u32 = 1;

/// What `reload` does, in one phrase. The single owner: the `reload` row in
/// [`REQUESTS`] uses this directly, and the prose blocks in [`crate::cli`]
/// (`REQUESTS_HELP`) and the compositor's `scoot help config` must contain
/// this same text (pinned by test), so the three cannot drift.
pub const RELOAD_DESCRIPTION: &str =
    "re-read the config file and re-apply it live (--look: look layer only)";

/// One request verb: what it takes, what it does, one real invocation, and
/// the shape of its reply.
pub struct RequestDoc {
    pub verb: &'static str,
    pub syntax: &'static str,
    pub description: &'static str,
    pub example: &'static str,
    pub reply: &'static str,
}

/// Every request verb both clients take, in the order the prose lists them.
pub const REQUESTS: &[RequestDoc] = &[
    RequestDoc {
        verb: "version",
        syntax: "version",
        description: "the running compositor's version and IPC protocol",
        example: "scoot msg version",
        reply: "`{\"type\":\"version\",...}`",
    },
    RequestDoc {
        verb: "outputs",
        syntax: "outputs",
        description: "every output's name, rectangle, scale and power state",
        example: "scoot msg outputs",
        reply: "`{\"type\":\"outputs\",\"outputs\":[...]}`",
    },
    RequestDoc {
        verb: "windows",
        syntax: "windows",
        description: "every window: id, app id, title, output, workspace, focus",
        example: "scoot msg windows",
        reply: "`{\"type\":\"windows\",\"windows\":[{\"id\":7,...}]}`",
    },
    RequestDoc {
        verb: "reload",
        syntax: "reload [--look] [--wait-wallpaper]",
        description: RELOAD_DESCRIPTION,
        example: "scoot msg reload --wait-wallpaper",
        reply: "`{\"type\":\"reloaded\",...}`",
    },
    RequestDoc {
        verb: "keyboard",
        syntax: "keyboard",
        description: "the active keyboard layout's name and index",
        example: "scoot msg keyboard",
        reply: "`{\"type\":\"keyboard\",\"index\":0,\"name\":\"English (US)\"}`",
    },
    RequestDoc {
        verb: "locked",
        syntax: "locked",
        description: "whether the session is locked (answered locked or not)",
        example: "scoot msg locked",
        reply: "`{\"type\":\"locked\",\"locked\":false}`",
    },
    RequestDoc {
        verb: "lock",
        syntax: "lock [--wait]",
        description: "lock the session: run the [lock] command (--wait: answer once it is locked, up to 10 s)",
        example: "scoot msg lock --wait",
        reply: "`{\"type\":\"ok\",...}` (with --wait, `{\"type\":\"locked\",\"locked\":true}`)",
    },
    RequestDoc {
        verb: "switcher",
        syntax: "switcher",
        description: "the window switcher's state: open or not, its windows and the selection",
        example: "scoot msg switcher",
        reply: "`{\"type\":\"switcher\",\"cycle\":0,\"open\":false,...}`",
    },
    RequestDoc {
        verb: "binds",
        syntax: "binds [--json]",
        description: "the live keymap: every combo, its action, source and flags, plus skipped config binds",
        example: "scoot msg binds",
        reply: "an aligned table grouped by intent (or `{\"type\":\"binds\",...}` with --json)",
    },
    RequestDoc {
        verb: "output-power",
        syntax: "output-power ID|all on|off",
        description: "switch an output's panel off or on",
        example: "scoot msg output-power all off",
        reply: "`{\"type\":\"ok\",...}`",
    },
    RequestDoc {
        verb: "output-scale",
        syntax: "output-scale ID|NAME SCALE|reset",
        description: "set an output's scale live (0.5 to 4), or reset it; a reload restores the config's",
        example: "scoot msg output-scale DP-1 1.5",
        reply: "`{\"type\":\"ok\",...}`",
    },
    RequestDoc {
        verb: "action",
        syntax: "action ACTION [ARGUMENT...]",
        description: "run a layout action (see `help actions`)",
        example: "scoot msg action focus-column left",
        reply: "`{\"type\":\"ok\",...}`",
    },
    RequestDoc {
        verb: "screenshot",
        syntax: "screenshot [--output ID] [--out FILE] [--no-cursor]",
        description: "capture the screen as PNG (stdout, or FILE with --out)",
        example: "scoot msg screenshot --out /tmp/shot.png",
        reply: "prints `800x600, 12345 bytes -> /tmp/shot.png`; without `--out`, raw PNG on stdout",
    },
    RequestDoc {
        verb: "toast",
        syntax: "toast SOURCE [MESSAGE...] [--value N] [--max N] [--muted]",
        description: "a brief, history-free confirmation on a corner (the [toast] config gates it)",
        example: "scoot msg toast clipboard \"Screenshot copied\"",
        reply: "`{\"type\":\"toast\",\"source\":\"clipboard\",...}` (or `{\"type\":\"ok\"}` when the config turns it off)",
    },
    RequestDoc {
        verb: "pointer",
        syntax: "pointer move X Y | pointer click X Y [left|right|middle|back|forward]",
        description: "move, click, press/release, or scroll (also: pointer button, pointer scroll)",
        example: "scoot msg pointer click 800 500",
        reply: "`{\"type\":\"ok\",...}`",
    },
    RequestDoc {
        verb: "key",
        syntax: "key COMBO",
        description: "press one key combination (e.g. Return, ctrl+shift+t)",
        example: "scoot msg key super+Return",
        reply: "`{\"type\":\"ok\",...}`",
    },
    RequestDoc {
        verb: "type",
        syntax: "type TEXT",
        description: "type text on the active keyboard layout",
        example: "scoot msg type \"hello\"",
        reply: "`{\"type\":\"ok\",...}`",
    },
    RequestDoc {
        verb: "wait-idle",
        syntax: "wait-idle [--quiet-ms N] [--timeout-ms N]",
        description: "block until nothing has redrawn for --quiet-ms (default 200)",
        example: "scoot msg wait-idle --quiet-ms 200",
        reply: "`{\"type\":\"idle\",\"waited_ms\":213}`",
    },
    RequestDoc {
        verb: "subscribe",
        syntax: "subscribe [EVENT...]",
        description: "stream events of the named kinds (listed in `scoot msg --help`)",
        example: "scoot msg subscribe workspace",
        reply: "`{\"type\":\"subscribed\",...}`, then one event per line, e.g. `{\"type\":\"output_added\",...}`",
    },
    RequestDoc {
        verb: "look-apply",
        syntax: "look-apply NAME",
        description: "swap the active look and wait for the swap to land (answered when the swap's child exits)",
        example: "scoot msg look-apply hearth",
        reply: "`{\"type\":\"look_applied\",...}`",
    },
    RequestDoc {
        verb: "looks",
        syntax: "looks",
        description: "the catalog, the active look and the session's state directory",
        example: "scoot msg looks",
        reply: "`{\"type\":\"looks\",...}`",
    },
    RequestDoc {
        verb: "shortcut-register",
        syntax: "shortcut-register APP_ID SHORTCUT_ID [--trigger COMBO] [--description TEXT]",
        description: "register a portal global shortcut (the trigger is a hint only; the user binds the chord)",
        example: "scoot msg shortcut-register org.obs-studio toggle-record --trigger super+ctrl+r",
        reply: "`{\"type\":\"shortcuts\",\"shortcuts\":[...]}`",
    },
    RequestDoc {
        verb: "shortcut-unregister",
        syntax: "shortcut-unregister APP_ID SHORTCUT_ID",
        description: "remove one global-shortcut registration",
        example: "scoot msg shortcut-unregister org.obs-studio toggle-record",
        reply: "`{\"type\":\"shortcuts\",\"shortcuts\":[...]}`",
    },
    RequestDoc {
        verb: "shortcuts",
        syntax: "shortcuts",
        description: "list every registered global shortcut with its user binding and conflict state",
        example: "scoot msg shortcuts",
        reply: "`{\"type\":\"shortcuts\",\"shortcuts\":[...]}`",
    },
    RequestDoc {
        verb: "shortcut-bind",
        syntax: "shortcut-bind APP_ID SHORTCUT_ID COMBO|reset",
        description: "bind a registered shortcut to a user chord (or reset it to unbound)",
        example: "scoot msg shortcut-bind org.obs-studio toggle-record super+ctrl+r",
        reply: "`{\"type\":\"shortcuts\",\"shortcuts\":[...]}`",
    },
];

/// One layout action: its name, its argument shape, and what it does.
pub struct ActionDoc {
    pub name: &'static str,
    pub args: &'static str,
    pub description: &'static str,
}

/// Every action verb, in the order the prose lists them.
pub const ACTIONS: &[ActionDoc] = &[
    ActionDoc {
        name: "focus-column",
        args: "left|right",
        description: "focus the neighbouring column",
    },
    ActionDoc {
        name: "move-column",
        args: "left|right",
        description: "move the focused column sideways",
    },
    ActionDoc {
        name: "consume-or-expel",
        args: "left|right",
        description: "consume into or expel from the neighbouring column",
    },
    ActionDoc {
        name: "focus-window",
        args: "up|down",
        description: "focus the window above or below",
    },
    ActionDoc {
        name: "move-window",
        args: "up|down",
        description: "move the focused window up or down",
    },
    ActionDoc {
        name: "focus-workspace",
        args: "up|down",
        description: "switch to the workspace above or below",
    },
    ActionDoc {
        name: "move-window-to-workspace",
        args: "up|down",
        description: "send the focused window to the workspace above or below",
    },
    ActionDoc {
        name: "focus-window-id",
        args: "ID",
        description: "focus a window by id (see `windows`)",
    },
    ActionDoc {
        name: "focus-recent",
        args: "N",
        description: "focus the window at rank N of the focus history (1 is the previous window)",
    },
    ActionDoc {
        name: "switcher",
        args: "next|prev|cancel | commit [ID]",
        description: "drive the window switcher (Alt+Tab): open or step, focus the selection, or close",
    },
    ActionDoc {
        name: "focus-workspace-index",
        args: "N [--output ID]",
        description: "switch to workspace N (0-based) on the focused or named output",
    },
    ActionDoc {
        name: "move-window-to-workspace-index",
        args: "N",
        description: "send the focused window to workspace N (0-based)",
    },
    ActionDoc {
        name: "focus-output",
        args: "ID",
        description: "focus an output by id (see `outputs`)",
    },
    ActionDoc {
        name: "move-window-to-output",
        args: "ID",
        description: "send the focused window to an output by id",
    },
    ActionDoc {
        name: "focus-output-index",
        args: "N",
        description: "focus the Nth output (0-based, creation order)",
    },
    ActionDoc {
        name: "move-window-to-output-index",
        args: "N",
        description: "send the focused window to the Nth output",
    },
    ActionDoc {
        name: "focus-output-left",
        args: "(none)",
        description: "focus the output to the left",
    },
    ActionDoc {
        name: "focus-output-right",
        args: "(none)",
        description: "focus the output to the right",
    },
    ActionDoc {
        name: "move-window-to-output-left",
        args: "(none)",
        description: "send the focused window to the output on the left",
    },
    ActionDoc {
        name: "move-window-to-output-right",
        args: "(none)",
        description: "send the focused window to the output on the right",
    },
    ActionDoc {
        name: "cycle-column-width",
        args: "(none)",
        description: "step the focused column through its widths",
    },
    ActionDoc {
        name: "set-column-width",
        args: "N",
        description: "set the focused column's width preset by index",
    },
    ActionDoc {
        name: "scroll-view-to-column",
        args: "N",
        description: "focus column N (0-based, strip order) and scroll it to the usable edge",
    },
    ActionDoc {
        name: "toggle-fullscreen",
        args: "(none)",
        description: "toggle fullscreen on the focused window",
    },
    ActionDoc {
        name: "set-fullscreen",
        args: "ID on|off",
        description: "set fullscreen on a window by id",
    },
    ActionDoc {
        name: "toggle-maximize",
        args: "(none)",
        description: "toggle maximize on the focused window",
    },
    ActionDoc {
        name: "set-maximized",
        args: "ID on|off",
        description: "set maximize on a window by id",
    },
    ActionDoc {
        name: "toggle-floating",
        args: "(none)",
        description: "toggle floating on the focused window",
    },
    ActionDoc {
        name: "set-floating",
        args: "ID on|off",
        description: "set floating on a window by id",
    },
    ActionDoc {
        name: "toggle-floating-focus",
        args: "(none)",
        description: "toggle focus between floating and tiled windows",
    },
    ActionDoc {
        name: "move-floating",
        args: "ID X Y",
        description: "move a floating window to logical coordinates",
    },
    ActionDoc {
        name: "resize-floating",
        args: "ID WIDTH HEIGHT",
        description: "resize a floating window",
    },
    ActionDoc {
        name: "close",
        args: "(none)",
        description: "close the focused window",
    },
    ActionDoc {
        name: "spawn",
        args: "COMMAND...",
        description: "run a program (the rest of the line is the command)",
    },
    ActionDoc {
        name: "show-keymap",
        args: "(none)",
        description: "open the live keymap in a terminal (a pager; follows Super+Return)",
    },
    ActionDoc {
        name: "lock",
        args: "(none)",
        description: "lock the session (the [lock] command); a no-op while locked",
    },
    ActionDoc {
        name: "quit",
        args: "(none)",
        description: "quit the compositor",
    },
];

/// Exit codes both clients use: 0 for success (help included), 1 when the
/// request ran and failed, 2 when the invocation itself was wrong.
pub const EXIT_CODES: &[(i32, &str)] = &[
    (
        0,
        "success: the reply is on stdout (help and --version count)",
    ),
    (
        1,
        "the request failed: no daemon, a refused request, a failed write",
    ),
    (
        2,
        "usage error: an unknown verb, flag or value (the error names it)",
    ),
];

/// Environment both clients read.
pub const ENVIRONMENT: &[(&str, &str)] = &[
    (
        "SCOOT_SOCKET",
        "the IPC socket's path; the default is $XDG_RUNTIME_DIR/scoot.sock",
    ),
    (
        "XDG_RUNTIME_DIR",
        "where the default socket lives; missing is a one-line startup error",
    ),
];

/// The topics `help [TOPIC]` takes, with what each prints.
pub const TOPICS: &[(&str, &str)] = &[
    (
        "requests",
        "every request verb with its syntax and one example",
    ),
    ("actions", "every layout action with its argument shape"),
    ("exit-codes", "what each exit code means"),
    ("environment", "the environment variables the client reads"),
];

/// A `help [TOPIC]` page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Requests,
    Actions,
    ExitCodes,
    Environment,
}

impl Topic {
    /// Parses a topic name; `None` is "no such topic".
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "requests" => Some(Self::Requests),
            "actions" => Some(Self::Actions),
            "exit-codes" => Some(Self::ExitCodes),
            "environment" => Some(Self::Environment),
            _ => None,
        }
    }

    /// Every topic name, for `did you mean` and the JSON.
    pub fn names() -> impl Iterator<Item = &'static str> {
        TOPICS.iter().map(|(name, _)| *name)
    }
}

/// The full `--help` text: the prose grammar blocks plus the sections
/// rendered from the tables below. `binary` names the client (`scoot msg`,
/// the one client); `version` says whether that front-end answers
/// `--version` (`scoot msg` does not -- there it would be a request verb,
/// and is refused as one).
pub fn usage(binary: &str, requests_help: &str, actions_help: &str, version: bool) -> String {
    let mut text = String::new();
    text.push_str(&format!(
        "{binary} -- remote-control client for the scoot Wayland compositor\n\
         \n\
         USAGE:\n\
         \x20   {binary} REQUEST\n"
    ));
    if version {
        text.push_str(&format!("\x20   {binary} --version\n"));
    }
    text.push_str(&format!(
        "\x20   {binary} --help [--json]\n\
         \x20   {binary} help [TOPIC|VERB|--json]\n\
         \n\
         REQUESTS:\n\
         \x20   {requests_help}\n\
         ACTIONS:\n\
         \x20   {actions_help}\n"
    ));
    text.push_str("EXAMPLES:\n");
    for request in REQUESTS.iter().take(6) {
        let example = request.example.replace("scoot msg", binary);
        text.push_str(&format!(
            "    {example}\n        {reply}\n",
            reply = request.reply
        ));
    }
    text.push_str("    -- and `help <verb>` (e.g. `help screenshot`) prints one verb's row\n");
    text.push_str("\nEXIT CODES:\n");
    for (code, meaning) in EXIT_CODES {
        text.push_str(&format!("    {code}  {meaning}\n"));
    }
    text.push_str("\nENVIRONMENT:\n");
    for (name, description) in ENVIRONMENT {
        text.push_str(&format!("    {name}  {description}\n"));
    }
    text.push_str(
        "\nSEE ALSO:\n\
         \x20   `help requests`, `help actions`, `help exit-codes`, `help environment`\n",
    );
    text.push_str(&scoot_ipc::docs_tail("msg/"));
    text
}

/// One topic's page: the rows it names, rendered plain. `binary` names the
/// client, so the examples read `scoot msg ...`.
pub fn topic_text(topic: Topic, binary: &str) -> String {
    let mut text = String::new();
    match topic {
        Topic::Requests => {
            text.push_str("REQUESTS:\n");
            for request in REQUESTS {
                text.push_str(&format!(
                    "    {}\n        {}\n        e.g. `{}`\n",
                    request.syntax,
                    request.description,
                    request.example.replace("scoot msg", binary)
                ));
            }
        }
        Topic::Actions => {
            text.push_str("ACTIONS:\n");
            for action in ACTIONS {
                text.push_str(&format!(
                    "    {} {}\n        {}\n",
                    action.name, action.args, action.description
                ));
            }
        }
        Topic::ExitCodes => {
            text.push_str("EXIT CODES:\n");
            for (code, meaning) in EXIT_CODES {
                text.push_str(&format!("    {code}  {meaning}\n"));
            }
        }
        Topic::Environment => {
            text.push_str("ENVIRONMENT:\n");
            for (name, description) in ENVIRONMENT {
                text.push_str(&format!("    {name}  {description}\n"));
            }
        }
    }
    text
}

/// One verb's row, for `help <verb>`: its syntax, description, example and
/// reply shape. `None` when no verb is named that.
/// One verb's row, for `help <verb>`: its syntax, description, one example
/// and its reply shape. `binary` names the client, so the example reads
/// `scoot msg ...`. `None` when no verb is named that.
pub fn verb_text(verb: &str, binary: &str) -> Option<String> {
    REQUESTS
        .iter()
        .find(|request| request.verb == verb)
        .map(|request| {
            format!(
                "{}:\n    {}\n    {} -- e.g. `{}`\n    Reply: {}\n",
                request.verb,
                request.syntax,
                request.description,
                request.example.replace("scoot msg", binary),
                request.reply
            )
        })
}

/// The `--help --json` document as a value, so other binaries (notably
/// `scoot msg`) can embed the client surface in their own document.
/// `binary` names the front-end being described.
pub fn json_value(binary: &str, version: bool) -> Value {
    let mut root = Map::new();
    root.insert("schema_version".into(), Value::from(SCHEMA_VERSION));
    root.insert("binary".into(), Value::from(binary));
    root.insert(
        "about".into(),
        Value::from("remote-control client for the scoot Wayland compositor"),
    );
    root.insert(
        "usage".into(),
        Value::from({
            let mut lines = vec![Value::from(format!("{binary} REQUEST"))];
            if version {
                lines.push(Value::from(format!("{binary} --version")));
            }
            lines.push(Value::from(format!("{binary} --help [--json]")));
            lines.push(Value::from(format!("{binary} help [TOPIC|VERB|--json]")));
            lines
        }),
    );
    root.insert(
        "requests".into(),
        Value::from(
            REQUESTS
                .iter()
                .map(|request| {
                    let mut entry = Map::new();
                    entry.insert("name".into(), Value::from(request.verb));
                    entry.insert("syntax".into(), Value::from(request.syntax));
                    entry.insert("description".into(), Value::from(request.description));
                    entry.insert("example".into(), Value::from(request.example));
                    entry.insert("reply".into(), Value::from(request.reply));
                    Value::Object(entry)
                })
                .collect::<Vec<_>>(),
        ),
    );
    root.insert(
        "actions".into(),
        Value::from(
            ACTIONS
                .iter()
                .map(|action| {
                    let mut entry = Map::new();
                    entry.insert("name".into(), Value::from(action.name));
                    entry.insert("args".into(), Value::from(action.args));
                    entry.insert("description".into(), Value::from(action.description));
                    Value::Object(entry)
                })
                .collect::<Vec<_>>(),
        ),
    );
    root.insert(
        "exit_codes".into(),
        Value::from(
            EXIT_CODES
                .iter()
                .map(|(code, meaning)| {
                    let mut entry = Map::new();
                    entry.insert("code".into(), Value::from(*code));
                    entry.insert("meaning".into(), Value::from(*meaning));
                    Value::Object(entry)
                })
                .collect::<Vec<_>>(),
        ),
    );
    root.insert(
        "environment".into(),
        Value::from(
            ENVIRONMENT
                .iter()
                .map(|(name, description)| {
                    let mut entry = Map::new();
                    entry.insert("name".into(), Value::from(*name));
                    entry.insert("description".into(), Value::from(*description));
                    Value::Object(entry)
                })
                .collect::<Vec<_>>(),
        ),
    );
    root.insert(
        "topics".into(),
        Value::from(
            TOPICS
                .iter()
                .map(|(name, _)| Value::from(*name))
                .collect::<Vec<_>>(),
        ),
    );
    root.insert("docs".into(), Value::from(format!("{DOCS_URL}/msg/")));
    Value::Object(root)
}

/// The `--help --json` document, pretty-printed.
pub fn json(binary: &str, version: bool) -> String {
    serde_json::to_string_pretty(&json_value(binary, version)).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reload_prose_and_the_reload_row_share_one_string() {
        let reload = REQUESTS
            .iter()
            .find(|request| request.verb == "reload")
            .expect("a reload row");
        assert_eq!(reload.description, RELOAD_DESCRIPTION);
        assert!(
            crate::cli::REQUESTS_HELP.contains(RELOAD_DESCRIPTION),
            "REQUESTS_HELP drifted from RELOAD_DESCRIPTION"
        );
    }

    #[test]
    fn every_request_verb_is_in_the_prose_and_in_the_json() {
        let prose = format!("{}{}", crate::cli::REQUESTS_HELP, crate::cli::ACTIONS_HELP);
        let document = json_value("scoot msg", false);
        let names: Vec<&str> = document["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["name"].as_str().unwrap())
            .collect();
        for request in REQUESTS {
            assert!(
                prose.contains(request.syntax),
                "`{}` is in the table but not the prose",
                request.verb
            );
            assert!(
                names.contains(&request.verb),
                "`{}` is in the table but not the JSON",
                request.verb
            );
        }
        let actions: Vec<&str> = document["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["name"].as_str().unwrap())
            .collect();
        for action in ACTIONS {
            assert!(
                prose.contains(action.name),
                "`{}` is in the table but not the prose",
                action.name
            );
            assert!(
                actions.contains(&action.name),
                "`{}` is in the table but not the JSON",
                action.name
            );
        }
    }

    #[test]
    fn the_full_text_covers_every_row_and_section_in_order() {
        let text = usage(
            "scoot msg",
            crate::cli::REQUESTS_HELP,
            crate::cli::ACTIONS_HELP,
            true,
        );
        for request in REQUESTS {
            assert!(text.contains(request.syntax), "`{}` missing", request.verb);
        }
        for action in ACTIONS {
            assert!(text.contains(action.name), "`{}` missing", action.name);
        }
        let sections = [
            "USAGE:",
            "REQUESTS:",
            "ACTIONS:",
            "EXAMPLES:",
            "EXIT CODES:",
        ];
        let mut cursor = 0;
        for section in sections {
            let found = text[cursor..].find(section).unwrap_or_else(|| {
                panic!("`{section}` missing or out of order");
            });
            cursor += found + section.len();
        }
        for tail in ["ENVIRONMENT:", "SEE ALSO:"] {
            assert!(
                text[cursor..].contains(tail),
                "`{tail}` missing or out of order"
            );
        }
    }

    #[test]
    fn help_text_stays_plain_short_and_machine_shaped() {
        let text = usage(
            "scoot msg",
            crate::cli::REQUESTS_HELP,
            crate::cli::ACTIONS_HELP,
            true,
        );
        assert!(!text.contains('\x1b'), "help must not carry color escapes");
        for line in text.lines() {
            assert!(line.chars().count() < 100, "line over 99 columns: `{line}`");
        }
        let document: Value = serde_json::from_str(&json("scoot msg", false)).unwrap();
        assert_eq!(document["schema_version"], Value::from(SCHEMA_VERSION));
        assert_eq!(
            document["requests"].as_array().unwrap().len(),
            REQUESTS.len()
        );
        assert_eq!(document["actions"].as_array().unwrap().len(), ACTIONS.len());
    }

    #[test]
    fn every_topic_parses_and_has_a_page() {
        for (name, _) in TOPICS {
            let topic = Topic::parse(name).unwrap_or_else(|| panic!("`{name}` does not parse"));
            assert!(
                !topic_text(topic, "scoot msg").is_empty(),
                "`{name}` has no page"
            );
        }
        assert_eq!(Topic::parse("frobnicate"), None);
    }

    #[test]
    fn every_verb_has_its_own_row() {
        for request in REQUESTS {
            let row = verb_text(request.verb, "scoot msg")
                .unwrap_or_else(|| panic!("`{}` has no row", request.verb));
            assert!(row.contains(request.syntax));
            assert!(row.contains(request.example));
        }
        assert_eq!(verb_text("frobnicate", "scoot msg"), None);
    }

    #[test]
    fn the_see_also_names_the_live_agent_index() {
        let text = usage(
            "scoot msg",
            crate::cli::REQUESTS_HELP,
            crate::cli::ACTIONS_HELP,
            true,
        );
        assert!(
            text.contains(&format!("{}/llms.txt", scoot_ipc::DOCS_URL)),
            "SEE ALSO lost the live agent index"
        );
    }
}
