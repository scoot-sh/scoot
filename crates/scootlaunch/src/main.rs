//! `scootlaunch`: a keyboard-first application launcher for Wayland.
//!
//! The desktop entry index and the headless agent interface: data
//! dirs and ids with precedence and `Hidden` masking, the format and
//! its escapes, localized keys, `OnlyShowIn`/`NotShowIn` and
//! `TryExec`, actions, the Exec quoting and field codes, and the
//! cache keyed by canonical path, inode and mtime — plus fuzzy
//! matching with frecency (`--list` and `--query`, each with
//! `[--all] [--lenient] [--json]`), the overlay exclusive-keyboard
//! panel (bare `scootlaunch`, with the entry and the virtualized list,
//! the single-instance toggle and the look layer), launching (the
//! activation token, the environment, the systemd scope, the detached
//! fallback, `DBusActivatable`), the dmenu mode (stdin lines in, the
//! pick on stdout, `--dmenu`), run mode (executables on `$PATH`,
//! `--run`) and windows mode (the open windows through
//! `wlr-foreign-toplevel-management`, the pick activated, `--windows`). The plan is `https://linear.app/yackey-labs/document/scootlaunch-design-ed43092ca274`.
//!
//! No `unsafe` here. The keyboard links libxkbcommon through `scootui`
//! (decided in `https://linear.app/yackey-labs/document/the-rest-of-the-shell-scootnotify-scootlaunch-and-scootgreet-4c6255b32aff`); nothing else here links
//! beyond what `std` links.

#![forbid(unsafe_code)]

mod agent;
mod cli;
mod config;
mod dmenu;
mod highlight;
mod icons;
mod index;
mod layout;
mod look;
mod looks;
mod motion;
mod panel;
mod rank;
mod run;
mod socket;
mod spawn;
mod stage;
mod switcher;
mod ui;
mod windows;

// Tests pinning the warm-query path count heap allocations through
// this (scootbg_mem::count), forwarding everything else to the
// system allocator. Test-only, Linux-only like the crate it comes
// from: the shipped binary uses the default.
#[cfg(all(test, target_os = "linux"))]
#[global_allocator]
static COUNTING_ALLOC: scootbg_mem::CountingAlloc = scootbg_mem::CountingAlloc;

use std::io::Write as _;
use std::path::PathBuf;

use scoot_rt::print::{print, warn};

fn main() {
    let code = run(&std::env::args().collect::<Vec<_>>());
    std::process::exit(code);
}

fn run(argv: &[String]) -> i32 {
    // The detached spawn's helper re-exec (no flag, no stdout
    // contract: stdin carries the spec, the marker names it).
    if spawn::is_detach_helper() {
        return spawn::detach_main();
    }
    let args = match cli::parse_args(argv) {
        Ok(args) => args,
        Err(error) => {
            warn(format_args!("scootlaunch: {error}"));
            return 2;
        }
    };
    if args.help {
        match print(cli::HELP) {
            Ok(()) => 0,
            Err(_) => 1,
        }
    } else if args.version {
        match print(concat!("scootlaunch ", env!("CARGO_PKG_VERSION"), "\n")) {
            Ok(()) => 0,
            Err(_) => 1,
        }
    } else if args.query.is_some() {
        cmd_query(&args)
    } else if args.list {
        cmd_list(&args)
    } else if args.run_id.is_some() {
        cmd_run_id(&args)
    } else if args.check {
        cmd_check(args.config.as_deref())
    } else if let Some(request) = &args.looks_msg {
        looks::msg(request)
    } else if args.looks {
        looks::open(looks::Options {
            font: args.font.map(PathBuf::from),
            config: args.config.map(PathBuf::from),
        })
    } else if args.dmenu {
        cmd_dmenu(&args)
    } else if args.run {
        panel::open(panel::Options {
            font: args.font.map(PathBuf::from),
            config: args.config.map(PathBuf::from),
            lenient: args.lenient,
            mode: panel::Mode::Run {
                colors: args.colors,
            },
        })
    } else if args.switcher {
        switcher::run(switcher::Options {
            font: args.font.map(PathBuf::from),
            config: args.config.map(PathBuf::from),
            lenient: args.lenient,
        })
    } else if args.windows {
        panel::open(panel::Options {
            font: args.font.map(PathBuf::from),
            config: args.config.map(PathBuf::from),
            lenient: args.lenient,
            mode: panel::Mode::Windows {
                colors: args.colors,
            },
        })
    } else {
        panel::open(panel::Options {
            font: args.font.map(PathBuf::from),
            config: args.config.map(PathBuf::from),
            lenient: args.lenient,
            mode: panel::Mode::Apps {
                colors: args.colors,
            },
        })
    }
}

/// `--dmenu [flags]`: stdin lines through the panel, the pick on
/// stdout (exit 0), Escape exits 1. A pick prints and launches
/// nothing. `--prompt-only` never reads stdin (an input field with no
/// list); `--no-run-if-empty` exits 1 without opening on empty stdin.
fn cmd_dmenu(args: &cli::Args) -> i32 {
    // Before any secret exists: no core dump, and no same-uid `ptrace` or
    // `/proc/PID/mem` read, for as long as the password is held. A release
    // build aborts on a panic without dropping (and so without wiping) the
    // entry, so this is what covers a crash. A refusal is reported, not
    // fatal: the prompt still works.
    if args.password
        && let Err(error) = dmenu::forbid_dumps()
    {
        warn(format_args!(
            "scootlaunch: cannot mark the process undumpable: {error}"
        ));
    }
    // `--prompt-only` does not read anything from stdin (fuzzel's
    // meaning): the panel opens on no lines.
    let lines = if args.prompt_only.is_some() {
        Vec::new()
    } else {
        dmenu::read_stdin()
    };
    if args.no_run_if_empty && lines.is_empty() {
        return 1;
    }
    let prompt = args
        .prompt_only
        .clone()
        .or_else(|| args.prompt.clone())
        .unwrap_or_else(|| "> ".to_string());
    let colors = cli::ColorOverrides {
        background: args.colors.background,
        text: args.colors.text,
        border: args.colors.border,
        selection: args.colors.selection,
        selection_text: args.colors.selection_text,
        r#match: args.colors.r#match,
        prompt: args.colors.prompt,
    };
    panel::open(panel::Options {
        font: args.font.clone().map(PathBuf::from),
        config: args.config.clone().map(PathBuf::from),
        lenient: args.lenient,
        mode: panel::Mode::Dmenu(panel::DmenuConfig {
            prompt,
            prompt_only: args.prompt_only.is_some(),
            password: args.password,
            only_match: args.only_match,
            index: args.index,
            placeholder: args.placeholder.clone().unwrap_or_default(),
            lines,
            colors,
        }),
    })
}

/// `--check [--config PATH]`: validates the panel's config file and
/// exits, without a compositor (0 valid, 1 refused, as the bar's and the
/// notification daemon's `--check`). A missing file is the defaults, and
/// valid.
fn cmd_check(config: Option<&str>) -> i32 {
    let path = config
        .map(PathBuf::from)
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
                "scootlaunch: cannot read {}: {error}",
                path.display()
            ));
            1
        }
        Ok(bytes) => match config::parse(&bytes) {
            Ok(config) => {
                // A bad `[effects]` value is a note and not a refusal (the
                // panel ignores it the same way), so `--check` reports it
                // and still exits 0.
                let mut notes = Vec::new();
                crate::look::apply_user(
                    &mut crate::look::Look::default(),
                    &config,
                    &path,
                    &mut notes,
                );
                for note in &notes {
                    warn(format_args!("scootlaunch: {note}"));
                }
                let _ = std::io::stdout().write_fmt(format_args!("{}: valid\n", path.display()));
                0
            }
            Err(error) => {
                warn(format_args!("scootlaunch: {error}"));
                1
            }
        },
    }
}

/// `--query TEXT`: entries ranked for TEXT the way the UI ranks
/// them — fuzzy match plus frecency — each entry once at its best
/// row's position (an action row still prints its entry). An empty
/// TEXT orders by frecency, then name. Human-readable lines by
/// default, the agent JSON schema with `--json`, in ranked order.
fn cmd_query(args: &cli::Args) -> i32 {
    let query = args.query.as_deref().unwrap_or("");
    let env = index::Env::from_env();
    let opts = index::BuildOpts {
        use_cache: true,
        lenient_exec: args.lenient,
    };
    let built = index::build(&env, &opts);
    for note in &built.notes {
        warn(format_args!("scootlaunch: {note}"));
    }
    let history = rank::frecency::load(env.xdg_state_home.as_deref());
    let rows = rank::build_rows(&built.entries);
    let mut ranker = rank::Ranker::new();
    let now = rank::frecency::now_secs();
    let order = ranker.rank(query, &rows, &history, now).to_vec();
    let ranked = rank::ranked_entries(&built.entries, &rows, &order, args.all);
    let mut out = String::new();
    if args.json {
        let entries: Vec<index::JsonEntry> = ranked
            .iter()
            .map(|entry| index::JsonEntry::from_entry(entry))
            .collect();
        match serde_json::to_string(&entries) {
            Ok(json) => {
                out.push_str(&json);
                out.push('\n');
            }
            Err(error) => {
                warn(format_args!("scootlaunch: cannot encode --json: {error}"));
                return 1;
            }
        }
    } else {
        for entry in &ranked {
            out.push_str(&entry.id);
            out.push('\t');
            out.push_str(&entry.name);
            if let Some(reason) = &entry.hidden {
                out.push_str(" [hidden: ");
                out.push_str(reason.as_str());
                out.push(']');
            }
            out.push('\n');
        }
    }
    // One write: a reader that went away (`--query x | head -c0`) is
    // a quiet success, as for any Unix tool.
    match print(&out) {
        Ok(()) => 0,
        Err(error) => {
            let _ = std::io::stderr()
                .write_fmt(format_args!("scootlaunch: cannot write output: {error}\n"));
            1
        }
    }
}

/// `--list`: every visible entry, or with `--all` the hidden ones too
/// with their reason. Human-readable lines by default, the agent JSON
/// schema with `--json` (`https://linear.app/yackey-labs/document/scootlaunch-design-ed43092ca274`, The agent
/// interface).
fn cmd_list(args: &cli::Args) -> i32 {
    let env = index::Env::from_env();
    let opts = index::BuildOpts {
        use_cache: true,
        lenient_exec: args.lenient,
    };
    let built = index::build(&env, &opts);
    for note in &built.notes {
        warn(format_args!("scootlaunch: {note}"));
    }
    let mut out = String::new();
    if args.json {
        let entries: Vec<index::JsonEntry> = built
            .entries
            .iter()
            .filter(|entry| args.all || entry.hidden.is_none())
            .map(index::JsonEntry::from_entry)
            .collect();
        match serde_json::to_string(&entries) {
            Ok(json) => {
                out.push_str(&json);
                out.push('\n');
            }
            Err(error) => {
                warn(format_args!("scootlaunch: cannot encode --json: {error}"));
                return 1;
            }
        }
    } else {
        for entry in &built.entries {
            if !args.all && entry.hidden.is_some() {
                continue;
            }
            out.push_str(&entry.id);
            out.push('\t');
            out.push_str(&entry.name);
            if let Some(reason) = &entry.hidden {
                out.push_str(" [hidden: ");
                out.push_str(reason.as_str());
                out.push(']');
            }
            out.push('\n');
        }
    }
    // One write: a reader that went away (`--list | head -c0`) is a
    // quiet success, as for any Unix tool.
    match print(&out) {
        Ok(()) => 0,
        Err(error) => {
            let _ = std::io::stderr()
                .write_fmt(format_args!("scootlaunch: cannot write output: {error}\n"));
            1
        }
    }
}

/// `--run-id ID [--action A] [--lenient]`: launch one entry headlessly,
/// through the panel's spawn path with no surface and no token.
///
/// Stdout carries exactly one JSON object: a success object on exit 0
/// (`{"ok":true,"pid":N,"scope":"…"}` for a spawn, `{"ok":true,
/// "activated":true}` for a `DBusActivatable` activation,
/// `{"ok":true,"detached":true}` for the bus-less fallback), or an
/// error object on exit 1 (`{"ok":false,"code":"…","error":"…"}` with
/// `invalid-id`, `unknown-id`, `ambiguous-id`, `invalid-action`,
/// `unknown-action` or `launch-failed`). Usage errors stay exit 2 from
/// the CLI. Notes and warnings go to stderr, never stdout.
fn cmd_run_id(args: &cli::Args) -> i32 {
    let id = args.run_id.as_deref().unwrap_or("");
    let env = index::Env::from_env();
    let opts = index::BuildOpts {
        use_cache: true,
        lenient_exec: args.lenient,
    };
    let built = index::build(&env, &opts);
    for note in &built.notes {
        warn(format_args!("scootlaunch: {note}"));
    }
    let (entry, action) = match agent::resolve(&built.entries, id, args.action.as_deref()) {
        Ok(resolved) => resolved,
        Err(error) => return emit_run_err(&agent::RunErr::resolve(&error)),
    };
    let ctx = spawn::Ctx {
        state_home: env.xdg_state_home.clone(),
        home: std::env::var_os("HOME").map(PathBuf::from),
        display_set: std::env::var_os("DISPLAY").is_some(),
        now: rank::frecency::now_secs(),
    };
    match spawn::launch_entry_report(entry, action, None, &ctx) {
        Ok(report) => {
            let ok = agent::RunOk::from_report(&report);
            match serde_json::to_string(&ok) {
                Ok(mut json) => {
                    json.push('\n');
                    match print(&json) {
                        Ok(()) => 0,
                        Err(error) => {
                            let _ = std::io::stderr().write_fmt(format_args!(
                                "scootlaunch: cannot write output: {error}\n"
                            ));
                            1
                        }
                    }
                }
                Err(error) => {
                    warn(format_args!("scootlaunch: cannot encode --run-id: {error}"));
                    1
                }
            }
        }
        Err(reason) => emit_run_err(&agent::RunErr::launch_failed(&reason)),
    }
}

/// Prints one error object on stdout (the `--run-id` contract) and
/// exits 1. A dead reader (`--run-id x | head -c0`) is a quiet exit 1,
/// as for any Unix tool.
fn emit_run_err(error: &agent::RunErr) -> i32 {
    match serde_json::to_string(error) {
        Ok(mut json) => {
            json.push('\n');
            match print(&json) {
                Ok(()) => 1,
                Err(write_error) => {
                    let _ = std::io::stderr().write_fmt(format_args!(
                        "scootlaunch: cannot write output: {write_error}\n"
                    ));
                    1
                }
            }
        }
        Err(encode_error) => {
            warn(format_args!(
                "scootlaunch: cannot encode --run-id: {encode_error}"
            ));
            1
        }
    }
}
