//! `scoot look`: list, inspect and atomically swap looks.
//!
//! A subcommand of the existing CLI, not a new user-facing binary: `scoot`
//! is already the client on every platform. Every command takes `--json`
//! (machine-readable on stdout, notes on stderr); exit codes follow
//! `scoot msg` (0 applied, 1 the run failed, 2 the invocation was wrong).
//!
//! Offline commands (`list`, `show`, `validate`, `build`, `current`) work
//! with no Nix, no home-manager and no compositor running. `apply` with
//! nothing running records the choice and moves the link, and the next
//! session starts on it; with apps running it drives each app's
//! control-socket reload, scoped to the look, and rolls back on refusal.
//!
//! A crash between the repoint and the reloads leaves the apps on the old
//! look with the link on the new one (the design's section 4.5 order: the
//! apps read the link, so it moves before they reload). Re-running
//! `apply`, or any app's next reload, heals it: each scoped reload reads
//! the link fresh.

pub mod apply;
pub mod auto;
pub mod bounded;
pub mod build_dir;
pub mod cycle;
pub mod foot;
pub mod install;
pub mod leaves;
pub mod new;
pub mod notify;
pub mod pick;
pub mod preview;
pub mod reload;
pub mod sync;
pub mod target_add;
pub mod targets;
pub mod terminals;
pub mod toolkit;
pub mod watch;
pub mod wiring;

use std::path::{Path, PathBuf};
use std::time::Duration;

use scoot_look::Origin;

use crate::cli::Error;
use crate::output;

use leaves::CliLeaves;

use apply::{
    ApplyOptions, BuildTarget, apply_with, build_to_out, resolve_state_dir, validate_dir,
    validate_entry,
};
use reload::{CompositorReload, IpcCompositor, bar_targets};
use scoot_look::catalog::{Catalog, discover, origin_name};
use scoot_look::state::Record;
use toolkit::{CliDconf, Dconf, toolkit_on};

/// One `scoot look` invocation: the command, the state/socket selection,
/// and whether the reply renders as JSON.
#[derive(Debug, PartialEq)]
pub struct Look {
    pub command: Command,
    pub state: Option<PathBuf>,
    pub socket: Option<PathBuf>,
    pub json: bool,
}

/// The `scoot look` commands.
#[derive(Debug, PartialEq)]
pub enum Command {
    /// The catalog, in search order, with shadowed names marked.
    /// `names` prints one name per line, for scripting.
    List { names: bool },
    /// The active look, the link, and the shadowed keys.
    Current,
    /// One look's tokens and contrast.
    Show { name: String },
    /// Validate a directory or a catalog name without touching anything.
    Validate {
        target: String,
        origin: Origin,
        trust: bool,
    },
    /// Render a directory or a catalog name into `--out` without applying.
    Build {
        target: String,
        out: PathBuf,
        origin: Origin,
        trust: bool,
    },
    /// Render, record, repoint, reload in order, roll back on refusal.
    Apply {
        name: Option<String>,
        no_toolkit: bool,
        trust: bool,
        no_helix: bool,
        no_btop: bool,
        no_leaves: bool,
        from_compositor: bool,
        for_secs: Option<u64>,
        keep: bool,
        only_if_generation: Option<u64>,
        /// `--wallpaper LOOK|own`: wear that look's wallpaper (`own`: the
        /// look's own); absent keeps what the recorded look wears.
        wallpaper: Option<String>,
    },
    /// The next, previous or a random catalog look, in search order.
    Cycle { step: CycleStep },
    /// Choose a look in scootlaunch's picker (fuzzel's dmenu without
    /// scootlaunch) and apply it. A cancel applies nothing.
    Pick,
    /// The detached `--for` reverter (hidden: spawned by `apply --for`,
    /// never typed). Sleeps out the delay, then reverts only while the
    /// generation still matches.
    PreviewRevert { from: u64, after: u64 },
    /// The home-manager rule: follow the declared default, keep a live
    /// choice, remove the layer for null.
    Sync { no_toolkit: bool },
    /// Show or persist the toolkit writes (`on` or `off`).
    Toolkit { action: Option<bool> },
    /// A source look under `user-looks/`: extending a catalog base, or
    /// generated from an image.
    New { name: String, source: NewSource },
    /// Validate and apply a source directory on every save, until
    /// interrupted.
    Watch {
        dir: PathBuf,
        no_toolkit: bool,
        origin: Origin,
    },
    /// Show or capture a look's preview image.
    Preview {
        target: Option<String>,
        capture: bool,
        out: Option<PathBuf>,
        width: u32,
        height: u32,
        timeout_secs: u64,
        origin: Origin,
    },
    /// Install someone else's look from a directory, a tarball or an
    /// `https://`/`ssh://` git URL into `installed-looks/`, behind the
    /// trust boundary. `path` is the raw word: whether it is a URL or a
    /// path is decided by its text alone (`install::git::classify`).
    Install { path: PathBuf, trust: bool },
    /// Add a pack of look targets (templates someone else wrote) to the
    /// user's own `look-targets/`, reviewed first and gated on `--trust`.
    TargetAdd { path: PathBuf, trust: bool },
    /// Export a source look as a tarball (plain ustar `.tar`).
    Export { name: String, out: Option<PathBuf> },
    /// Save the user's own appearance and color values as a source look
    /// in `user-looks/`.
    Save { name: String },
    /// The one-time non-Nix setup the active look still needs: each
    /// wiring step checked against the live files, with the exact
    /// missing command or line. Read-only.
    Wiring,
    /// Opt-in light/dark switching by a systemd user timer: install, remove
    /// or show it. `Fire` is the hidden verb the timer's service runs.
    Auto { action: auto::Action },
}

/// Where `new` starts a look from.
#[derive(Debug, Clone, PartialEq)]
pub enum NewSource {
    /// `--from BASE`: a child of a catalog look.
    Base(String),
    /// `--from-image PATH [--dark|--light]`: a whole look generated from
    /// the image, which becomes its wallpaper.
    Image {
        path: PathBuf,
        polarity: Option<scoot_look::schema::Polarity>,
        /// What the generated look extends.
        base: ImageBase,
    },
}

/// What a look generated from an image extends.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageBase {
    /// No flag: the shipped look for the image's polarity
    /// ([`scoot_look::from_image::default_base`]), or a complete look when
    /// the catalog does not hold it.
    Default,
    /// `--base LOOK`: extend this source look, overriding only the colors
    /// the image decides.
    Named(String),
    /// `--no-base`: a complete look with scoot's default structure.
    None,
}

/// Which catalog step a `Cycle` command takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CycleStep {
    Next,
    Prev,
    Random,
}

/// Every look command, for the JSON document and `did you mean` guesses.
/// `_preview-revert` stays out: it is spawned, never typed.
pub const COMMANDS: &[&str] = &[
    "list", "current", "show", "validate", "build", "apply", "next", "prev", "random", "pick",
    "sync", "toolkit", "new", "watch", "preview", "install", "target", "export", "save", "wiring",
    "auto",
];

/// The usage line, shared by `scoot look --help` and the top-level help.
pub const LOOK_USAGE: &str = "\
    look list [--names] [--json]
    look current [--json]
    look show NAME [--json]
    look validate DIR|NAME [--origin shipped|declared|user|installed] [--trust] [--json]
    look build DIR|NAME --out DIR [--origin shipped|declared|user|installed] [--trust] [--json]
    look apply [NAME] [--wallpaper LOOK|own] [--for SECONDS] [--keep] [--no-toolkit] [--trust] [--no-helix] [--no-btop] [--no-leaves] [--from-compositor] [--only-if-generation N] [--json]
    look next|prev|random [--json]
    look pick [--json]
    look sync [--no-toolkit] [--json]
    look toolkit [on|off] [--json]
    look new NAME (--from BASE | --from-image PATH [--dark | --light] [--base LOOK | --no-base]) [--json]
    look watch DIR [--no-toolkit] [--origin shipped|declared|user|installed] [--json]
    look preview [NAME] [--capture] [--out FILE] [--width N] [--height N] [--timeout SECS] [--origin shipped|declared|user|installed] [--json]
    look install PATH|GIT-URL [--trust] [--json]
    look target add PATH [--trust] [--json]
    look export NAME [--out FILE] [--json]
    look save NAME [--json]
    look wiring [--json]
    look auto [--light NAME --dark NAME (--schedule HH:MM/HH:MM | --sun --latitude N --longitude E | --follow-portal) | --off] [--json]

    --state DIR takes the look state (default: $SCOOT_LOOK_STATE, then
    $XDG_STATE_HOME/scoot, then ~/.local/state/scoot); --socket PATH takes
    the compositor socket (default: $SCOOT_SOCKET, then
    $XDG_RUNTIME_DIR/scoot.sock); shipped looks come from $SCOOT_LOOKS_DIR,
    then share/scoot/looks beside the binary, then /usr/local and /usr";

/// Parses the arguments after `look`.
pub fn parse_look<I: IntoIterator<Item = String>>(args: I) -> Result<Look, Error> {
    let mut verb: Option<String> = None;
    let mut state = None;
    let mut socket = None;
    let mut json = false;
    let mut positionals: Vec<String> = Vec::new();
    // Global flags ride before the verb or after it (`--json` anywhere;
    // `--state`/`--socket` with `=` or a following word). Anything else
    // past the verb is the subcommand's own (`--no-toolkit`, `--origin`,
    // `--out`), parsed by it, never here.
    let mut words = args.into_iter().peekable();
    while let Some(word) = words.next() {
        if word == "--json" {
            json = true;
            continue;
        }
        if let Some(dir) = word.strip_prefix("--state=") {
            // Empty counts as unset, like the environment rule.
            state = (!dir.is_empty()).then(|| PathBuf::from(dir));
            continue;
        }
        if let Some(path) = word.strip_prefix("--socket=") {
            // Empty counts as unset, like the environment rule.
            socket = (!path.is_empty()).then(|| PathBuf::from(path));
            continue;
        }
        if word == "--state" {
            match words.next() {
                Some(dir) => state = Some(PathBuf::from(dir)),
                None => return Err(Error::Missing("a path after --state")),
            }
            continue;
        }
        if word == "--socket" {
            match words.next() {
                Some(path) => socket = Some(PathBuf::from(path)),
                None => return Err(Error::Missing("a path after --socket")),
            }
            continue;
        }
        if verb.is_none() {
            verb = Some(word);
        } else {
            positionals.push(word);
        }
    }
    let verb = verb.ok_or(Error::Missing("a look command"))?;
    let command = match verb.as_str() {
        "list" => parse_list(&positionals)?,
        "current" => {
            refuse_trailing(&positionals)?;
            Command::Current
        }
        "show" => match positionals.as_slice() {
            [name] => {
                refuse_flag_shaped(name)?;
                check_name(name)?;
                Command::Show { name: name.clone() }
            }
            [] => return Err(Error::Missing("a look name")),
            [_, extra, ..] => {
                return Err(hinted(
                    "flag",
                    extra.clone(),
                    &["--json", "--state", "--socket"],
                    "scoot look show --help",
                ));
            }
        },
        "validate" => {
            let (target, origin, trust) = target_and_origin(&positionals)?;
            Command::Validate {
                target,
                origin,
                trust,
            }
        }
        "build" => {
            let (target, origin, out, trust) = build_args(&positionals)?;
            Command::Build {
                target,
                out,
                origin,
                trust,
            }
        }
        "apply" => parse_apply(&positionals)?,
        "next" => {
            refuse_trailing(&positionals)?;
            Command::Cycle {
                step: CycleStep::Next,
            }
        }
        "prev" => {
            refuse_trailing(&positionals)?;
            Command::Cycle {
                step: CycleStep::Prev,
            }
        }
        "random" => {
            refuse_trailing(&positionals)?;
            Command::Cycle {
                step: CycleStep::Random,
            }
        }
        "_preview-revert" => parse_preview_revert(&positionals)?,
        "pick" => {
            refuse_trailing(&positionals)?;
            Command::Pick
        }
        "new" => parse_new(&positionals)?,
        "watch" => parse_watch(&positionals)?,
        "preview" => parse_preview(&positionals)?,
        "install" => parse_install(&positionals)?,
        "target" => parse_target(&positionals)?,
        "export" => parse_export(&positionals)?,
        "save" => parse_save(&positionals)?,
        "wiring" => {
            refuse_trailing(&positionals)?;
            Command::Wiring
        }
        "auto" => Command::Auto {
            action: auto::parse(&positionals, false)?,
        },
        "_auto-fire" => Command::Auto {
            action: auto::parse(&positionals, true)?,
        },
        "toolkit" => {
            let action = match positionals.as_slice() {
                [] => None,
                [only] if only == "on" => Some(true),
                [only] if only == "off" => Some(false),
                [only] => {
                    return Err(Error::Invalid {
                        what: "toolkit action",
                        value: only.clone(),
                    });
                }
                _ => return Err(Error::Unknown(positionals[1].clone())),
            };
            Command::Toolkit { action }
        }
        "sync" => {
            let mut no_toolkit = false;
            for word in positionals {
                if word == "--no-toolkit" {
                    no_toolkit = true;
                } else {
                    return Err(Error::Unknown(word));
                }
            }
            Command::Sync { no_toolkit }
        }
        other => {
            return Err(hinted(
                "look command",
                other.to_owned(),
                &[
                    "list", "current", "show", "validate", "build", "apply", "next", "prev",
                    "random", "pick", "sync", "toolkit", "new", "watch", "preview", "install",
                    "target", "export", "save", "wiring", "auto",
                ],
                "scoot look --help",
            ));
        }
    };
    Ok(Look {
        command,
        state,
        socket,
        json,
    })
}

/// The full help text for `scoot look --help`.
pub fn usage() -> String {
    format!(
        "\
scoot look -- list, inspect and atomically swap looks

USAGE:
{LOOK_USAGE}

COMMANDS:
    list        the catalog in search order (user, installed, home-manager,
                system, shipped), with shadowed names marked. --names
                prints one name per line, for scripting
    current     the active look, the link, and every shadowed key
    show        one look's tokens, wallpaper, fonts and contrast
    validate    resolve and check a look without touching anything (a
                directory or a catalog name: paths need a slash, `./name`
                for the working directory; --origin sets the origin a
                directory validates as; --trust keeps an installed look's
                apps/ leaves)
    build       render a look into --out without applying it (same target
                and flags as validate; --out is required)
    apply       render, validate, record, repoint, then reload each app's
                look layer in order (the compositor, then every bar),
                signal the third-party daemons (mako, fcitx5, the OSD and
                night-light units, best-effort) and the terminal leaves
                (SIGUSR1 to your own hx, SIGUSR2 to your own btop,
                best-effort; starship follows on the next prompt),
                rolling back on a refusal. NAME is required, except for
                bare `apply --keep`, which keeps the previewed look.
                --wallpaper LOOK wears that catalog look's wallpaper
                instead of NAME's own (`own` goes back to its own): the
                lender's picture and transition position, with NAME's own
                transition, duration, feather and glow; the choice is
                recorded with NAME, so applying NAME again keeps it and any
                other look starts on its own
                --no-toolkit skips the toolkit step (dconf keys and
                toolkit files, including the color-scheme write) for this
                apply (the first apply with no record adopts each key
                whatever it holds); --trust keeps an installed look's
                Helix, btop, starship and Neovim leaves (printing them first)
                instead of dropping them; --no-helix and --no-btop skip
                that app's signal for this apply (the leaf still renders);
                --no-leaves skips the daemons' reloads (mako, scootnotify,
                fcitx5, the OSD and night-light units) and the look
                targets' reload commands, as a live preview does (the
                files still render);
                --from-compositor marks the choice as compositor-driven
                (internal: the compositor's own IPC child passes it;
                `current` shows it); --for SECONDS previews the look and
                reverts after the delay (a detached child, so closing the
                terminal never strands it; SECONDS is 1 or more); --keep
                with a name applies for good and cancels any pending
                preview, bare cancels a pending preview and stays on the
                current look (refuses when none is pending);
                --only-if-generation
                N applies only while the recorded generation still equals
                N (internal: the compositor's timed-preview revert passes
                the generation its preview wrote, so the revert stands
                down instead of undoing a newer choice)
    next        the next catalog look after the active one, wrapping
    prev        the previous catalog look before the active one, wrapping
    random      a random catalog look other than the active one
    pick        choose a look and its wallpaper in scootlaunch's look
                picker (live preview, Enter keeps, Esc restores), or,
                without scootlaunch on PATH, through
                fuzzel's dmenu: needs a live Wayland display (a stale
                display with no socket refuses like none at all); a cancel
                applies nothing
    sync        the home-manager rule: start on the declared default with
                no state, switch when it changed, fall back when the live
                choice left the catalog, else keep the live choice and
                re-resolve it; a null default removes the layer; opted-out
                theme targets (`look-nix-targets` beside the default)
                render without their pieces
    toolkit     show whether the toolkit step is on, or persist
                `toolkit on|off` in look.json
    new         start a user-authored look under `user-looks/`: extending a
                catalog base (`--from`, shipped, declared or user, never
                installed), or generated from an image (`--from-image`:
                palette, terminal colors and wallpaper from the picture,
                every contrast pair held to the shipped bars; polarity
                from the image unless --dark or --light; the look extends
                afterglow (dark) or linen (light) and overrides only its
                colors; --base LOOK names another base, --no-base makes
                a complete look)
    watch       validate and apply a source directory on every save,
                debounced, rendering into one reused cache slot; an invalid
                save is refused loudly and the last good look stays; runs
                until interrupted. --no-toolkit skips the toolkit step per
                save; --origin sets the origin the directory validates as
    preview     show a look's preview image, or `--capture` it from a
                private headless session (the active look when unnamed;
                Linux only: the headless session is the compositor).
                --out FILE moves the PNG (default: beside the look's
                look.toml); --width/--height size the output (default
                1600x1000); --timeout SECS bounds the wait (default 60);
                --origin sets the origin a directory validates as
    install     install someone else's look from a directory, a tarball or
                an https:// or ssh:// git URL (the repository root is the
                look; read without a checkout) into `installed-looks/`:
                regular files only, only the file
                kinds a look uses, `license` required, never under another
                look's name; `apps/` leaves drop unless `--trust` (which
                prints them first); a URL wallpaper is fetched, verified
                and cached now, so a later swap makes no network request
    target add  add a pack of look targets (a target directory, or a
                directory of them) to your `look-targets/`: prints each
                target's output, its reload command and its whole template,
                and adds nothing without `--trust`; a pack is never part
                of a look, and installed looks still cannot carry targets
    export      write a source look as a tarball (plain ustar `.tar`,
                `--out FILE`, else `<name>.tar` here) for handing over;
                installs back unchanged
    save        snapshot your own appearance and color values (the
                compositor's `[appearance]` and `[wallpaper]`, the bar's
                `[colors]`) as a source look in `user-looks/`, extending
                the recorded live look (apply one first)
    auto        opt-in light/dark switching by a systemd user unit (never a
                daemon). `auto --light A --dark B --schedule 07:00/19:00`
                installs a timer that applies A from 07:00 and B from 19:00
                (the system's local time zone; a boundary missed while the
                machine was off runs at the next start). `auto --light A
                --dark B --sun --latitude 51.5074 --longitude -0.1278`
                applies A while the Sun is up there and B after it sets
                (sunrise and sunset computed from the place, in decimal
                degrees, north and east positive; no network, no time zone
                to give; a polar day or night keeps the side it has). A
                daily and login-time timer arms a one-shot timer for the
                next sunrise or sunset, kept in $XDG_RUNTIME_DIR. `auto
                --light A --dark B --follow-portal` installs a path unit on the dconf
                database instead: when the desktop's light/dark setting
                (`color-scheme`) disagrees with the active look's polarity,
                it applies A (light) or B (dark); A must be a light look
                and B a dark one. Either form applies what is due now;
                naming a look that does not exist refuses at once. One
                trigger at a time: setting up one removes the others. Bare
                `auto` shows what is installed; `auto --off` disables the
                trigger and removes the unit files it wrote
                (`scoot-look-auto.service` and `.timer` or `.path` in
                ~/.config/systemd/user), leaving any file it did not write.
                Needs a systemd user manager (and `dconf` for
                --follow-portal)
    wiring      check the one-time non-Nix setup the active look still
                needs (foot include, mako include, wob command, fcitx5
                theme link, Helix/btop/starship/nvim pointers, launcher flags,
                lock merger): each step reported wired, missing (with the
                exact fix), manual (the command to run) or absent (the
                look carries no leaf for it). Read-only; needs an applied
                look first

There are no per-command help pages: `scoot look apply --help` refuses
(NAME-shaped words starting with `-` never name a look). This page
lists every command and flag.

The catalog is the union of the source directories, in fixed order:
your own looks, installed looks, home-manager looks, system looks,
then the shipped ones (see the --state/--socket/SCOOT_LOOKS_DIR lines
above for where each half comes from). A name that exists twice
resolves to the earliest; `list` marks the later one shadowed. An
empty catalog is never an error in itself: `list` prints `no looks
found`, and every other command names the fix (set SCOOT_LOOKS_DIR
to a looks/ directory, or `scoot look install` a handed-over
tarball).

A look is presentation only (colors, fonts, opacity, shape, cursor, the
wallpaper): a swap never applies pending edits to your own files, and a
refusal keeps the running look. On a home-manager machine the catalog is
`~/.local/share/scoot/looks` (sources) and
`~/.local/share/scoot/rendered` (renders), the declared default is
`~/.config/scoot/look-default`, and each activation runs `scoot look
sync` after the links and dconf land.

EXIT CODES:
    0  success: the reply is on stdout (help counts)
    1  the run failed: an unknown look, a refused value, a refused reload
    2  usage error: an unknown command, flag or value (the error names it)
"
    )
}

fn refuse_trailing(positionals: &[String]) -> Result<(), Error> {
    if let Some(extra) = positionals.first() {
        return Err(hinted(
            "flag",
            extra.clone(),
            &["--json", "--state", "--socket"],
            "scoot look --help",
        ));
    }
    Ok(())
}

/// A word shaped like a flag (`--help`, `--bogus`) where a look name, a
/// directory or a path belongs. There are no per-command help pages, so
/// `scoot look show --help` must not look up a look literally named
/// `--help` (exit 1, confusing): it refuses as a usage error (exit 2)
/// pointing at the one help page. A real path starting with `-` still
/// spells with `./` in front.
fn refuse_flag_shaped(word: &str) -> Result<(), Error> {
    if word.starts_with('-') {
        return Err(Error::Unknown(word.to_owned()));
    }
    Ok(())
}

/// What an empty catalog means and how to fill it. Every command that
/// needs a catalog appends this instead of stopping at "the catalog is
/// empty", so a fresh binary install answers with the fix, not a shrug.
pub(crate) fn empty_catalog_hint() -> &'static str {
    "the catalog is empty (no user, installed, declared or shipped looks found: \
     set SCOOT_LOOKS_DIR to a looks/ directory, or `scoot look install` a handed-over tarball)"
}

/// Identical notes printed twice carry no information (three font
/// families each reporting the same missing `fc-match`, for example), so
/// human-mode listings and JSON documents print each distinct note once,
/// in first-seen order.
pub(crate) fn dedup_notes(notes: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    notes
        .into_iter()
        .filter(|note| seen.insert(note.clone()))
        .collect()
}

/// A directory-or-name target that is not a directory: say whether it is
/// missing or the wrong kind. Bare names are catalog looks (only a slash
/// forces a path, `./name` for the working directory), and absolute
/// paths never get a `./` suggestion.
pub(crate) fn not_a_dir(target: &str, verb: &str) -> String {
    let path = PathBuf::from(target);
    if !path.exists() {
        if target.starts_with('/') {
            return format!(
                "`{target}` does not exist: {verb} takes a directory or a catalog name"
            );
        }
        return format!(
            "`{target}` does not exist: {verb} takes a directory or a catalog name (`./{target}` for a directory in the working directory)"
        );
    }
    format!("`{target}` is not a directory: {verb} takes a directory or a catalog name")
}

/// `list`'s own flags: bare, or `--names` for one name per line.
fn parse_list(positionals: &[String]) -> Result<Command, Error> {
    match positionals {
        [] => Ok(Command::List { names: false }),
        [only] if only == "--names" => Ok(Command::List { names: true }),
        [extra, ..] => Err(hinted(
            "flag",
            extra.clone(),
            &["--names", "--json", "--state", "--socket"],
            "scoot look --help",
        )),
    }
}

fn check_name(name: &str) -> Result<(), Error> {
    if scoot_look::grammar::is_name(name) {
        Ok(())
    } else {
        Err(Error::Invalid {
            what: "look name",
            value: name.to_owned(),
        })
    }
}

fn target_and_origin(positionals: &[String]) -> Result<(String, Origin, bool), Error> {
    let mut target: Option<String> = None;
    let mut origin = Origin::User;
    let mut trust = false;
    let mut words = positionals.iter().peekable();
    while let Some(word) = words.next() {
        if word == "--origin" {
            let value = words.next().ok_or(Error::Missing(
                "shipped|declared|user|installed after --origin",
            ))?;
            origin = match value.as_str() {
                "shipped" => Origin::Shipped,
                "declared" => Origin::Declared,
                "user" => Origin::User,
                "installed" => Origin::Installed,
                _ => {
                    return Err(Error::Invalid {
                        what: "--origin",
                        value: value.clone(),
                    });
                }
            };
        } else if word == "--trust" {
            trust = true;
        } else if target.is_none() {
            refuse_flag_shaped(word)?;
            target = Some(word.clone());
        } else {
            return Err(hinted(
                "flag",
                word.clone(),
                &["--origin", "--trust", "--json", "--state", "--socket"],
                "scoot look --help",
            ));
        }
    }
    let target = target.ok_or(Error::Missing("a directory or a look name"))?;
    // A slashless target that is not a valid name can never validate (a
    // directory by that name fails the name-matches-directory check), so
    // it refuses at parse (exit 2), like `show` and `apply` do. A target
    // with a slash, `.` or `..` is directory-shaped and defers to the run.
    if !target.contains('/') && target != "." && target != ".." {
        check_name(&target)?;
    }
    Ok((target, origin, trust))
}

fn build_args(positionals: &[String]) -> Result<(String, Origin, PathBuf, bool), Error> {
    let mut target: Option<String> = None;
    let mut origin = Origin::User;
    let mut trust = false;
    let mut out: Option<PathBuf> = None;
    let mut words = positionals.iter().peekable();
    while let Some(word) = words.next() {
        if word == "--origin" {
            let value = words.next().ok_or(Error::Missing(
                "shipped|declared|user|installed after --origin",
            ))?;
            origin = match value.as_str() {
                "shipped" => Origin::Shipped,
                "declared" => Origin::Declared,
                "user" => Origin::User,
                "installed" => Origin::Installed,
                _ => {
                    return Err(Error::Invalid {
                        what: "--origin",
                        value: value.clone(),
                    });
                }
            };
        } else if word == "--out" {
            let value = words
                .next()
                .ok_or(Error::Missing("a directory after --out"))?;
            if out.is_some() {
                return Err(Error::Unknown(word.clone()));
            }
            out = Some(PathBuf::from(value));
        } else if let Some(value) = word.strip_prefix("--out=") {
            if value.is_empty() {
                return Err(Error::Missing("a directory after --out"));
            }
            if out.is_some() {
                return Err(Error::Unknown(word.clone()));
            }
            out = Some(PathBuf::from(value));
        } else if word == "--trust" {
            trust = true;
        } else if target.is_none() {
            refuse_flag_shaped(word)?;
            target = Some(word.clone());
        } else {
            return Err(hinted(
                "flag",
                word.clone(),
                &[
                    "--out", "--origin", "--trust", "--json", "--state", "--socket",
                ],
                "scoot look build --help",
            ));
        }
    }
    let target = target.ok_or(Error::Missing("a directory or a look name"))?;
    let out = out.ok_or(Error::Missing("a directory after --out"))?;
    // Slashless non-names refuse at parse, as in `validate`.
    if !target.contains('/') && target != "." && target != ".." {
        check_name(&target)?;
    }
    Ok((target, origin, out, trust))
}

fn parse_apply(positionals: &[String]) -> Result<Command, Error> {
    let mut name: Option<String> = None;
    let mut no_toolkit = false;
    let mut trust = false;
    let mut no_helix = false;
    let mut no_btop = false;
    let mut no_leaves = false;
    let mut from_compositor = false;
    let mut for_secs: Option<u64> = None;
    let mut keep = false;
    let mut only_if_generation: Option<u64> = None;
    let mut wallpaper: Option<String> = None;
    let mut words = positionals.iter().peekable();
    while let Some(word) = words.next() {
        if word == "--wallpaper" || word.starts_with("--wallpaper=") {
            let value = match word.strip_prefix("--wallpaper=") {
                Some(value) => value.to_owned(),
                None => words
                    .next()
                    .ok_or(Error::Missing("a look name or `own` after --wallpaper"))?
                    .clone(),
            };
            if value.is_empty() {
                return Err(Error::Missing("a look name or `own` after --wallpaper"));
            }
            if value != "own" {
                check_name(&value)?;
            }
            wallpaper = Some(value);
        } else if word == "--no-toolkit" {
            no_toolkit = true;
        } else if word == "--trust" {
            trust = true;
        } else if word == "--no-helix" {
            no_helix = true;
        } else if word == "--no-btop" {
            no_btop = true;
        } else if word == "--no-leaves" {
            no_leaves = true;
        } else if word == "--from-compositor" {
            from_compositor = true;
        } else if word == "--keep" {
            keep = true;
        } else if word == "--only-if-generation" {
            let value = words
                .next()
                .ok_or(Error::Missing("a generation after --only-if-generation"))?;
            only_if_generation = Some(value.parse::<u64>().map_err(|_| Error::Invalid {
                what: "--only-if-generation",
                value: value.clone(),
            })?);
        } else if let Some(value) = word.strip_prefix("--only-if-generation=") {
            if value.is_empty() {
                return Err(Error::Missing("a generation after --only-if-generation"));
            }
            only_if_generation = Some(value.parse::<u64>().map_err(|_| Error::Invalid {
                what: "--only-if-generation",
                value: value.to_owned(),
            })?);
        } else if word == "--for" {
            let value = words.next().ok_or(Error::Missing("seconds after --for"))?;
            for_secs = Some(parse_seconds(value)?);
        } else if let Some(value) = word.strip_prefix("--for=") {
            if value.is_empty() {
                return Err(Error::Missing("seconds after --for"));
            }
            for_secs = Some(parse_seconds(value)?);
        } else if name.is_none() {
            refuse_flag_shaped(word)?;
            name = Some(word.clone());
        } else {
            return Err(Error::Unknown(word.clone()));
        }
    }
    if for_secs.is_some() && keep {
        return Err(Error::Invalid {
            what: "--for with --keep",
            value: "a preview that is kept needs no timer".to_owned(),
        });
    }
    let Some(name) = name else {
        if keep && wallpaper.is_some() {
            return Err(Error::Invalid {
                what: "--wallpaper with a bare --keep",
                value: "name the look to wear it with".to_owned(),
            });
        }
        if keep {
            return Ok(Command::Apply {
                name: None,
                no_toolkit,
                trust,
                no_helix,
                no_btop,
                no_leaves,
                from_compositor,
                for_secs: None,
                keep: true,
                only_if_generation,
                wallpaper: None,
            });
        }
        return Err(Error::Missing("a look name"));
    };
    check_name(&name)?;
    Ok(Command::Apply {
        name: Some(name),
        no_toolkit,
        trust,
        no_helix,
        no_btop,
        no_leaves,
        from_compositor,
        for_secs,
        keep,
        only_if_generation,
        wallpaper,
    })
}

/// Seconds for `apply --for`: a positive integer. Zero would revert before
/// the swap's own reloads land; the reverter sleeps this long detached, so
/// there is no upper bound worth enforcing beyond the integer itself.
fn parse_seconds(value: &str) -> Result<u64, Error> {
    match value.parse::<u64>() {
        Ok(secs) if secs >= 1 => Ok(secs),
        _ => Err(Error::Invalid {
            what: "--for (preview seconds, 1 or more)",
            value: value.to_owned(),
        }),
    }
}

/// One `--flag VALUE` or `--flag=VALUE` into `slot`, once: `Ok(false)`
/// when `word` is not `flag`.
fn flag_value(
    word: &str,
    flag: &str,
    missing: &'static str,
    slot: &mut Option<String>,
    words: &mut std::slice::Iter<'_, String>,
) -> Result<bool, Error> {
    let given = if word == flag {
        let value = words.next().ok_or(Error::Missing(missing))?;
        refuse_flag_shaped(value)?;
        value.clone()
    } else if let Some(value) = word.strip_prefix(flag).and_then(|w| w.strip_prefix('=')) {
        if value.is_empty() {
            return Err(Error::Missing(missing));
        }
        refuse_flag_shaped(value)?;
        value.to_owned()
    } else {
        return Ok(false);
    };
    if slot.is_some() {
        return Err(Error::Unknown(word.to_owned()));
    }
    *slot = Some(given);
    Ok(true)
}

/// `new NAME (--from BASE | --from-image PATH [--dark|--light])`: the name
/// is positional; the base rides `--from` and the image `--from-image`
/// (each spelled `--flag VALUE` or `--flag=VALUE`), one of the two.
/// `--dark`/`--light` force the generated look's polarity and go only
/// with `--from-image`.
fn parse_new(positionals: &[String]) -> Result<Command, Error> {
    const MISSING: &str = "a base look after --from, or an image after --from-image";
    let mut name: Option<String> = None;
    let mut base: Option<String> = None;
    let mut image: Option<String> = None;
    let mut image_base: Option<String> = None;
    let mut no_base = false;
    let mut polarity: Option<scoot_look::schema::Polarity> = None;
    let mut words = positionals.iter();
    while let Some(word) = words.next() {
        if flag_value(
            word,
            "--from",
            "a base look after --from",
            &mut base,
            &mut words,
        )? || flag_value(
            word,
            "--from-image",
            "an image after --from-image",
            &mut image,
            &mut words,
        )? || flag_value(
            word,
            "--base",
            "a base look after --base",
            &mut image_base,
            &mut words,
        )? {
            continue;
        }
        if word == "--no-base" {
            if no_base {
                return Err(Error::Unknown(word.clone()));
            }
            no_base = true;
        } else if word == "--dark" || word == "--light" {
            if polarity.is_some() {
                return Err(Error::Unknown(word.clone()));
            }
            polarity = Some(if word == "--dark" {
                scoot_look::schema::Polarity::Dark
            } else {
                scoot_look::schema::Polarity::Light
            });
        } else if name.is_none() {
            refuse_flag_shaped(word)?;
            name = Some(word.clone());
        } else {
            return Err(Error::Unknown(word.clone()));
        }
    }
    let name = name.ok_or(Error::Missing("a look name"))?;
    check_name(&name)?;
    let source = match (base, image) {
        (Some(_), Some(image)) => {
            return Err(Error::Invalid {
                what: "source (give --from or --from-image, not both)",
                value: image,
            });
        }
        (Some(base), None) => {
            if image_base.is_some() || no_base {
                return Err(Error::Invalid {
                    what: "flag (--base and --no-base go with --from-image; --from already names the base)",
                    value: if no_base { "--no-base" } else { "--base" }.to_owned(),
                });
            }
            if let Some(polarity) = polarity {
                return Err(Error::Invalid {
                    what: "flag (--dark and --light go with --from-image)",
                    value: format!("--{}", polarity.as_str()),
                });
            }
            check_name(&base)?;
            NewSource::Base(base)
        }
        (None, Some(image)) => {
            let base = match (image_base, no_base) {
                (Some(_), true) => {
                    return Err(Error::Invalid {
                        what: "flag (give --base LOOK or --no-base, not both)",
                        value: "--no-base".to_owned(),
                    });
                }
                (Some(base), false) => {
                    check_name(&base)?;
                    ImageBase::Named(base)
                }
                (None, true) => ImageBase::None,
                (None, false) => ImageBase::Default,
            };
            NewSource::Image {
                path: PathBuf::from(image),
                polarity,
                base,
            }
        }
        (None, None) => return Err(Error::Missing(MISSING)),
    };
    Ok(Command::New { name, source })
}

/// `watch DIR [--no-toolkit] [--origin ...]`: the directory is
/// positional; a slashless non-name is refused at parse (it can never be
/// a look directory), like `validate`.
fn parse_watch(positionals: &[String]) -> Result<Command, Error> {
    let mut dir: Option<PathBuf> = None;
    let mut no_toolkit = false;
    let mut origin = Origin::User;
    let mut words = positionals.iter().peekable();
    while let Some(word) = words.next() {
        if word == "--no-toolkit" {
            no_toolkit = true;
        } else if word == "--origin" {
            let value = words.next().ok_or(Error::Missing(
                "shipped|declared|user|installed after --origin",
            ))?;
            origin = parse_origin(value)?;
        } else if dir.is_none() {
            refuse_flag_shaped(word)?;
            dir = Some(PathBuf::from(word));
        } else {
            return Err(hinted(
                "flag",
                word.clone(),
                &["--no-toolkit", "--origin", "--json", "--state", "--socket"],
                "scoot look --help",
            ));
        }
    }
    let dir = dir.ok_or(Error::Missing("a look directory"))?;
    Ok(Command::Watch {
        dir,
        no_toolkit,
        origin,
    })
}

/// `preview [NAME] [--capture] [--out FILE] [--width N] [--height N]
/// [--timeout SECS] [--origin ...]`: the name is optional (the active
/// look when absent) and may be a directory like `validate`'s.
fn parse_preview(positionals: &[String]) -> Result<Command, Error> {
    let mut target: Option<String> = None;
    let mut capture = false;
    let mut out: Option<PathBuf> = None;
    let mut width: u32 = 1600;
    let mut height: u32 = 1000;
    let mut timeout_secs: u64 = 60;
    let mut origin = Origin::User;
    let mut words = positionals.iter().peekable();
    while let Some(word) = words.next() {
        if word == "--capture" {
            capture = true;
        } else if word == "--out" {
            let value = words.next().ok_or(Error::Missing("a file after --out"))?;
            if out.is_some() {
                return Err(Error::Unknown(word.clone()));
            }
            out = Some(PathBuf::from(value));
        } else if let Some(value) = word.strip_prefix("--out=") {
            if value.is_empty() {
                return Err(Error::Missing("a file after --out"));
            }
            if out.is_some() {
                return Err(Error::Unknown(word.clone()));
            }
            out = Some(PathBuf::from(value));
        } else if word == "--width" {
            let value = words.next().ok_or(Error::Missing("pixels after --width"))?;
            width = parse_pixels("--width", value)?;
        } else if let Some(value) = word.strip_prefix("--width=") {
            if value.is_empty() {
                return Err(Error::Missing("pixels after --width"));
            }
            width = parse_pixels("--width", value)?;
        } else if word == "--height" {
            let value = words
                .next()
                .ok_or(Error::Missing("pixels after --height"))?;
            height = parse_pixels("--height", value)?;
        } else if let Some(value) = word.strip_prefix("--height=") {
            if value.is_empty() {
                return Err(Error::Missing("pixels after --height"));
            }
            height = parse_pixels("--height", value)?;
        } else if word == "--timeout" {
            let value = words
                .next()
                .ok_or(Error::Missing("seconds after --timeout"))?;
            timeout_secs = parse_timeout(value)?;
        } else if let Some(value) = word.strip_prefix("--timeout=") {
            if value.is_empty() {
                return Err(Error::Missing("seconds after --timeout"));
            }
            timeout_secs = parse_timeout(value)?;
        } else if word == "--origin" {
            let value = words.next().ok_or(Error::Missing(
                "shipped|declared|user|installed after --origin",
            ))?;
            origin = parse_origin(value)?;
        } else if target.is_none() {
            refuse_flag_shaped(word)?;
            target = Some(word.clone());
        } else {
            return Err(Error::Unknown(word.clone()));
        }
    }
    if let Some(name) = &target
        && !name.contains('/')
        && name != "."
        && name != ".."
    {
        check_name(name)?;
    }
    Ok(Command::Preview {
        target,
        capture,
        out,
        width,
        height,
        timeout_secs,
        origin,
    })
}

/// `install PATH|GIT-URL [--trust]`: the word is positional (a
/// directory, a plain `.tar` tarball or a git URL); anything else is a
/// flag error.
fn parse_install(positionals: &[String]) -> Result<Command, Error> {
    let mut path: Option<PathBuf> = None;
    let mut trust = false;
    for word in positionals {
        if word == "--trust" {
            trust = true;
        } else if path.is_none() {
            refuse_flag_shaped(word)?;
            path = Some(PathBuf::from(word));
        } else {
            return Err(hinted(
                "flag",
                word.clone(),
                &["--trust", "--json", "--state", "--socket"],
                "scoot look --help",
            ));
        }
    }
    let path = path.ok_or(Error::Missing("a look directory, tarball or git URL"))?;
    Ok(Command::Install { path, trust })
}

/// `target add PATH [--trust]`: the one target verb. The path is a
/// target directory or a directory of them.
fn parse_target(positionals: &[String]) -> Result<Command, Error> {
    let mut rest = positionals.iter();
    match rest.next().map(String::as_str) {
        Some("add") => {}
        Some(other) => {
            return Err(hinted(
                "target action",
                other.to_owned(),
                &["add"],
                "scoot look --help",
            ));
        }
        None => return Err(Error::Missing("a target action (add)")),
    }
    let mut path: Option<PathBuf> = None;
    let mut trust = false;
    for word in rest {
        if word == "--trust" {
            trust = true;
        } else if path.is_none() {
            refuse_flag_shaped(word)?;
            path = Some(PathBuf::from(word));
        } else {
            return Err(hinted(
                "flag",
                word.clone(),
                &["--trust", "--json", "--state", "--socket"],
                "scoot look --help",
            ));
        }
    }
    let path = path.ok_or(Error::Missing("a target directory or pack directory"))?;
    Ok(Command::TargetAdd { path, trust })
}

/// `export NAME [--out FILE]`: the name is positional, the tarball path
/// rides `--out` (spelled `--out FILE` or `--out=FILE`), else
/// `<name>.tar` in the working directory.
fn parse_export(positionals: &[String]) -> Result<Command, Error> {
    let mut name: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut words = positionals.iter().peekable();
    while let Some(word) = words.next() {
        if word == "--out" {
            let value = words.next().ok_or(Error::Missing("a file after --out"))?;
            if out.is_some() {
                return Err(Error::Unknown(word.clone()));
            }
            out = Some(PathBuf::from(value));
        } else if let Some(value) = word.strip_prefix("--out=") {
            if value.is_empty() {
                return Err(Error::Missing("a file after --out"));
            }
            if out.is_some() {
                return Err(Error::Unknown(word.clone()));
            }
            out = Some(PathBuf::from(value));
        } else if name.is_none() {
            refuse_flag_shaped(word)?;
            name = Some(word.clone());
        } else {
            return Err(Error::Unknown(word.clone()));
        }
    }
    let name = name.ok_or(Error::Missing("a look name"))?;
    check_name(&name)?;
    Ok(Command::Export { name, out })
}

/// `save NAME`: the name is positional, nothing else.
fn parse_save(positionals: &[String]) -> Result<Command, Error> {
    match positionals {
        [name] => {
            refuse_flag_shaped(name)?;
            check_name(name)?;
            Ok(Command::Save { name: name.clone() })
        }
        [] => Err(Error::Missing("a look name")),
        [extra, ..] => Err(hinted(
            "flag",
            extra.clone(),
            &["--json", "--state", "--socket"],
            "scoot look --help",
        )),
    }
}

/// An `--origin` value, shared by `watch` and `preview`.
fn parse_origin(value: &str) -> Result<Origin, Error> {
    match value {
        "shipped" => Ok(Origin::Shipped),
        "declared" => Ok(Origin::Declared),
        "user" => Ok(Origin::User),
        "installed" => Ok(Origin::Installed),
        _ => Err(Error::Invalid {
            what: "--origin",
            value: value.to_owned(),
        }),
    }
}

/// Pixels for a preview capture: a headless output dimension.
fn parse_pixels(what: &'static str, value: &str) -> Result<u32, Error> {
    let what = match what {
        "--width" => "--width (pixels, 1-65535)",
        "--height" => "--height (pixels, 1-65535)",
        _ => what,
    };
    match value.parse::<u32>() {
        Ok(pixels) if (1..=65535).contains(&pixels) => Ok(pixels),
        _ => Err(Error::Invalid {
            what,
            value: value.to_owned(),
        }),
    }
}

/// Seconds for a preview capture: a positive integer.
fn parse_timeout(value: &str) -> Result<u64, Error> {
    match value.parse::<u64>() {
        Ok(secs) if secs >= 1 => Ok(secs),
        _ => Err(Error::Invalid {
            what: "--timeout (seconds, 1 or more)",
            value: value.to_owned(),
        }),
    }
}
/// The detached reverter's argv (hidden: spawned by `apply --for`, never
/// typed): `_preview-revert --from GENERATION --after SECONDS`.
fn parse_preview_revert(positionals: &[String]) -> Result<Command, Error> {
    let mut from: Option<u64> = None;
    let mut after: Option<u64> = None;
    let mut words = positionals.iter().peekable();
    while let Some(word) = words.next() {
        if word == "--from" {
            let value = words
                .next()
                .ok_or(Error::Missing("a generation after --from"))?;
            from = Some(value.parse::<u64>().map_err(|_| Error::Invalid {
                what: "--from",
                value: value.clone(),
            })?);
        } else if word == "--after" {
            let value = words
                .next()
                .ok_or(Error::Missing("seconds after --after"))?;
            after = Some(value.parse::<u64>().map_err(|_| Error::Invalid {
                what: "--after",
                value: value.clone(),
            })?);
        } else {
            return Err(Error::Unknown(word.clone()));
        }
    }
    match (from, after) {
        (Some(from), Some(after)) => Ok(Command::PreviewRevert { from, after }),
        _ => Err(Error::Missing(
            "a generation after --from and seconds after --after",
        )),
    }
}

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

/// Runs one `scoot look` invocation: prints the reply and returns whether
/// the run succeeded. Notes and warnings go to stderr in human mode, into
/// the document in `--json`; a failure is `Err` for exit 1.
pub fn run(look: &Look) -> Result<(), String> {
    match &look.command {
        Command::List { names } => run_list(look, *names),
        Command::Current => run_current(look),
        Command::Show { name } => run_show(look, name),
        Command::Validate {
            target,
            origin,
            trust,
        } => run_validate(look, target, *origin, *trust),
        Command::Build {
            target,
            out,
            origin,
            trust,
        } => run_build(look, target, out, *origin, *trust),
        Command::Apply {
            name,
            no_toolkit,
            trust,
            no_helix,
            no_btop,
            no_leaves,
            from_compositor,
            for_secs,
            keep,
            only_if_generation,
            wallpaper,
        } => run_apply(
            look,
            name.as_deref(),
            wallpaper.as_deref(),
            *no_toolkit,
            *trust,
            *no_helix,
            *no_btop,
            *no_leaves,
            *from_compositor,
            *for_secs,
            *keep,
            *only_if_generation,
        ),
        Command::Cycle { step } => run_cycle(look, *step),
        Command::Pick => run_pick(look),
        Command::PreviewRevert { from, after } => run_preview_revert(look, *from, *after),
        Command::Sync { no_toolkit } => run_sync(look, *no_toolkit),
        Command::Toolkit { action } => run_toolkit(look, *action),
        Command::New {
            name,
            source: NewSource::Base(base),
        } => run_new(look, name, base),
        Command::New {
            name,
            source:
                NewSource::Image {
                    path,
                    polarity,
                    base,
                },
        } => new::run_new_from_image(look, name, path, *polarity, base),
        Command::Watch {
            dir,
            no_toolkit,
            origin,
        } => run_watch(look, dir, *no_toolkit, *origin),
        Command::Preview {
            target,
            capture,
            out,
            width,
            height,
            timeout_secs,
            origin,
        } => run_preview(
            look,
            target.as_deref(),
            *capture,
            out.as_deref(),
            *width,
            *height,
            *timeout_secs,
            *origin,
        ),
        Command::Install { path, trust } => run_install(look, path, *trust),
        Command::TargetAdd { path, trust } => target_add::run(look, path, *trust),
        Command::Export { name, out } => run_export(look, name, out.as_deref()),
        Command::Save { name } => run_save(look, name),
        Command::Wiring => run_wiring(look),
        Command::Auto { action } => auto::run(look, action),
    }
}

/// `name`, or the shipped look that replaced it when `name` is a retired
/// shipped look the catalog no longer holds (said once on stderr, so a
/// `--json` document on stdout stays whole).
fn migrated<'a>(catalog: &Catalog, name: &'a str) -> &'a str {
    match catalog.migrate(name) {
        Some(new) => {
            output::warn(format_args!(
                "note: {}",
                scoot_look::retired::note(name, new)
            ));
            new
        }
        None => name,
    }
}

fn warn_all(notes: &[String]) {
    for note in dedup_notes(notes.to_vec()) {
        output::warn(format_args!("note: {note}"));
    }
}

fn run_list(look: &Look, names: bool) -> Result<(), String> {
    let catalog = discover();
    if names {
        if look.json {
            let names: Vec<&str> = catalog
                .entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect();
            output::print_line(&serde_json::to_string_pretty(&names).unwrap_or_default())
                .map_err(|error| error.to_string())?;
        } else {
            for entry in &catalog.entries {
                output::print_line(&entry.name).map_err(|error| error.to_string())?;
            }
        }
        return Ok(());
    }
    if look.json {
        let looks: Vec<serde_json::Value> = catalog
            .entries
            .iter()
            .map(|entry| {
                serde_json::json!({
                    "name": entry.name,
                    "title": entry.raw.title.clone().unwrap_or_default(),
                    "polarity": entry.raw.polarity.map(|p| p.as_str()).unwrap_or("dark"),
                    "origin": origin_name(entry.origin),
                    "source": entry.dir,
                })
            })
            .collect();
        let shadowed: Vec<serde_json::Value> = catalog
            .shadowed
            .iter()
            .map(|(name, dir)| serde_json::json!({"name": name, "source": dir}))
            .collect();
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "looks": looks,
                "shadowed": shadowed,
                "notes": catalog.notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        if catalog.entries.is_empty() {
            output::print_line("no looks found").map_err(|error| error.to_string())?;
            output::print_line(
                "set SCOOT_LOOKS_DIR to a looks/ directory, or `scoot look install` a handed-over tarball",
            )
            .map_err(|error| error.to_string())?;
        }
        for entry in &catalog.entries {
            let title = entry.raw.title.clone().unwrap_or_default();
            let polarity = entry.raw.polarity.map(|p| p.as_str()).unwrap_or("dark");
            output::print_line(&format!(
                "{}  {} ({}, {})",
                entry.name,
                title,
                origin_name(entry.origin),
                polarity
            ))
            .map_err(|error| error.to_string())?;
        }
        for (name, dir) in &catalog.shadowed {
            output::print_line(&format!(
                "{}  shadowed by an earlier catalog entry ({})",
                name,
                dir.display()
            ))
            .map_err(|error| error.to_string())?;
        }
        warn_all(&catalog.notes);
    }
    Ok(())
}

fn run_current(look: &Look) -> Result<(), String> {
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let record = match scoot_look::state::read_record(&state_dir) {
        scoot_look::state::RecordRead::Present(record) => Some(record),
        scoot_look::state::RecordRead::Missing => None,
        scoot_look::state::RecordRead::Corrupt(reason) => {
            return Err(format!("the recorded choice is corrupt: {reason}"));
        }
    };
    let link = state_dir.join(scoot_look::state::LINK_NAME);
    let link_target = std::fs::read_link(&link)
        .ok()
        .map(|target| target.display().to_string());
    let (consistent, shadowed, notes) =
        current_findings(&state_dir, record.as_ref(), link_target.as_deref());
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "active": record.as_ref().map(|record| serde_json::json!({
                    "name": record.name,
                    "rendered": record.rendered,
                    "generation": record.generation,
                    "chosen_by": record.chosen_by,
                    "toolkit": record.toolkit.unwrap_or(true),
                    "wallpaper": record.wallpaper,
                })),
                "link": link_target,
                "consistent": consistent,
                "shadowed": shadowed,
                "notes": notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        match &record {
            Some(record) => {
                output::print_line(&format!(
                    "{} (generation {})",
                    record.name, record.generation
                ))
                .map_err(|error| error.to_string())?;
                if let Some(from) = &record.wallpaper {
                    output::print_line(&format!("wallpaper: {from}'s"))
                        .map_err(|error| error.to_string())?;
                }
                output::print_line(&format!("rendered: {}", record.rendered))
                    .map_err(|error| error.to_string())?;
            }
            None => {
                output::print_line("no look applied yet").map_err(|error| error.to_string())?;
            }
        }
        if shadowed.is_empty() {
            output::print_line("shadowed keys: none").map_err(|error| error.to_string())?;
        } else {
            output::print_line(&format!("shadowed keys: {}", shadowed.join(", ")))
                .map_err(|error| error.to_string())?;
        }
        warn_all(&notes);
    }
    Ok(())
}

/// What `scoot look current` reports beside the record: whether the link
/// matches it, the shadowed keys, and the notes (a failed preview revert
/// among them).
pub(crate) fn current_findings(
    state_dir: &Path,
    record: Option<&Record>,
    link_target: Option<&str>,
) -> (bool, Vec<String>, Vec<String>) {
    let consistent = match (record, link_target) {
        (Some(record), Some(target)) => target == record.rendered,
        (None, None) => true,
        _ => false,
    };
    let mut shadowed = Vec::new();
    let mut notes = Vec::new();
    if let Some(record) = record {
        let target = PathBuf::from(&record.rendered);
        let (keys, mut file_notes) = apply::shadowed_from_files(&target);
        shadowed = keys;
        notes.append(&mut file_notes);
        if let Some(note) = cycle::revert_failure_note(state_dir, record.generation) {
            notes.push(note);
        }
        if !consistent {
            notes.push(format!(
                "the link points at {} but look.json records {}: the next apply repairs it",
                link_target.unwrap_or("(nothing)"),
                record.rendered
            ));
        }
    } else if link_target.is_some() {
        notes.push(
            "the link points somewhere with no recorded choice: the next apply repairs it"
                .to_owned(),
        );
    }
    shadowed.sort();
    shadowed.dedup();
    let notes = dedup_notes(notes);
    (consistent, shadowed, notes)
}

fn run_show(look: &Look, name: &str) -> Result<(), String> {
    let catalog = discover();
    let name = migrated(&catalog, name);
    let entry = catalog
        .find(name)
        .ok_or_else(|| unknown_look_here(name, &catalog))?;
    let merged = scoot_look::resolve(&catalog.sources(), name)
        .map_err(|error| format!("cannot resolve `{name}`: {error}"))?;
    let report = scoot_look::check_contrast(&merged, entry.origin);
    let contrast: Vec<serde_json::Value> = report
        .pairs
        .iter()
        .map(|pair| {
            serde_json::json!({
                "name": pair.name,
                "ratio": pair.ratio,
                "threshold": pair.threshold,
                "refuses": pair.refuses,
                "fix": pair.fix,
            })
        })
        .collect();
    let warnings: Vec<String> = report
        .warnings()
        .iter()
        .map(|warning| {
            format!(
                "{} is {} (needs {}){}",
                warning.name,
                scoot_look::format_ratio(warning.ratio),
                warning.threshold,
                warning.hint()
            )
        })
        .collect();
    let refusals: Vec<String> = report
        .refusals()
        .iter()
        .map(|refusal| {
            format!(
                "{} is {} (needs {}){}",
                refusal.name,
                scoot_look::format_ratio(refusal.ratio),
                refusal.threshold,
                refusal.hint()
            )
        })
        .collect();
    if look.json {
        let palette = &merged.palette;
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "name": merged.name,
                "title": merged.title,
                "description": merged.description,
                "polarity": merged.polarity.as_str(),
                "origin": origin_name(entry.origin),
                "source": entry.dir,
                "license": merged.license,
                "credits": merged.credits,
                "palette": {
                    "background": palette.background, "foreground": palette.foreground,
                    "dim": palette.dim, "accent": palette.accent, "urgent": palette.urgent,
                    "surface": palette.surface, "hover": palette.hover, "focus": palette.focus,
                    "border": palette.border, "accent-fg": palette.accent_fg,
                    "selection": palette.selection, "selection-text": palette.selection_text,
                    "match": palette.r#match,
                },
                "terminal": merged.terminal,
                "fonts": {
                    "ui": merged.fonts.ui, "sans": merged.fonts.sans, "mono": merged.fonts.mono,
                    "size": merged.fonts.size, "popup-size": merged.fonts.popup_size,
                    "app-size": merged.fonts.app_size, "terminal-size": merged.fonts.terminal_size,
                },
                "opacity": {"bar": merged.opacity.bar, "popups": merged.opacity.popups, "terminal": merged.opacity.terminal},
                "shape": {"radius": merged.shape.radius, "ring-width": merged.shape.ring_width, "ring-inactive-width": merged.shape.ring_inactive_width},
                "effects": {"shadow": merged.effects.shadow, "fill": merged.effects.fill, "motion": merged.effects.motion, "motion-duration-ms": merged.effects.motion_duration_ms, "motion-bounce": merged.effects.motion_bounce, "backdrop": merged.effects.backdrop, "backdrop-tint": merged.effects.backdrop_tint, "backdrop-blur": merged.effects.backdrop_blur},
                "cursor": {"theme": merged.cursor.theme, "size": merged.cursor.size, "accent": merged.cursor.accent},
                "wallpaper": merged.wallpaper.as_ref().map(|wallpaper| serde_json::json!({
                    "image": wallpaper.image, "color": wallpaper.color,
                    "mode": wallpaper.mode.map(|mode| mode.as_str()),
                    "fill": wallpaper.fill, "transition": wallpaper.transition.map(|transition| transition.as_str()),
                    "duration-ms": wallpaper.duration_ms, "position": wallpaper.position,
                    "feather": wallpaper.feather, "glow": wallpaper.glow,
                    "aspects": wallpaper.aspects,
                    "variant": wallpaper.variant.as_ref().map(|variants| variants
                        .iter()
                        .map(|(name, variant)| (name.clone(), serde_json::json!({
                            "image": variant.image,
                            "time": variant.time.map(|time| time.as_str()),
                            "scheme": variant.scheme.map(|scheme| scheme.as_str()),
                        })))
                        .collect::<serde_json::Map<_, _>>()),
                })),
                "icons": merged.icons_theme,
                "night": merged.night_temperature,
                "extends": entry.raw.extends,
                "contrast": contrast,
                "warnings": warnings,
                "refusals": refusals,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        let print = |line: &str| output::print_line(line).map_err(|error| error.to_string());
        print(&format!("{} — {}", merged.name, merged.title))?;
        if !merged.description.is_empty() {
            print(&merged.description)?;
        }
        print(&format!(
            "polarity {}, origin {}, source {}",
            merged.polarity.as_str(),
            origin_name(entry.origin),
            entry.dir.display()
        ))?;
        let palette = &merged.palette;
        print(&format!(
            "palette: background {} foreground {} dim {} accent {} urgent {}",
            palette.background, palette.foreground, palette.dim, palette.accent, palette.urgent
        ))?;
        print(&format!(
            "         surface {} hover {} focus {} border {} accent-fg {}",
            palette.surface, palette.hover, palette.focus, palette.border, palette.accent_fg
        ))?;
        print(&format!(
            "         selection {} selection-text {} match {}",
            palette.selection, palette.selection_text, palette.r#match
        ))?;
        print(&format!(
            "fonts: {} / {} / {} ({}pt, popup {}pt, app {}pt, terminal {}pt)",
            merged.fonts.ui,
            merged.fonts.sans,
            merged.fonts.mono,
            merged.fonts.size,
            merged.fonts.popup_size,
            merged.fonts.app_size,
            merged.fonts.terminal_size
        ))?;
        print(&format!(
            "shape: radius {} ring {} inactive {}; opacity: bar {} popups {} terminal {}",
            merged.shape.radius,
            merged.shape.ring_width,
            merged.shape.ring_inactive_width,
            merged.opacity.bar,
            merged.opacity.popups,
            merged.opacity.terminal
        ))?;
        if merged.effects.shadow.is_some() || merged.effects.fill.is_some() {
            print(&format!(
                "effects: shadow {} fill {}",
                merged.effects.shadow.as_deref().unwrap_or("-"),
                merged.effects.fill.as_deref().unwrap_or("-")
            ))?;
        }
        if merged.effects.motion.is_some()
            || merged.effects.motion_duration_ms.is_some()
            || merged.effects.motion_bounce.is_some()
        {
            print(&format!(
                "motion: {} {} ms bounce {}",
                merged.effects.motion.as_deref().unwrap_or("-"),
                merged
                    .effects
                    .motion_duration_ms
                    .map_or_else(|| "-".to_string(), |ms| ms.to_string()),
                merged
                    .effects
                    .motion_bounce
                    .map_or_else(|| "-".to_string(), |bounce| format!("{bounce}"))
            ))?;
        }
        if merged.effects.backdrop.is_some()
            || merged.effects.backdrop_tint.is_some()
            || merged.effects.backdrop_blur.is_some()
        {
            print(&format!(
                "backdrop: {} tint {} blur {}",
                merged.effects.backdrop.as_deref().unwrap_or("-"),
                merged
                    .effects
                    .backdrop_tint
                    .map_or_else(|| "-".to_string(), |tint| format!("{tint}")),
                merged
                    .effects
                    .backdrop_blur
                    .map_or_else(|| "-".to_string(), |blur| blur.to_string())
            ))?;
        }
        print(&format!(
            "cursor: {} {} accent {}; icons {}; night {:?}",
            merged.cursor.theme,
            merged.cursor.size,
            merged.cursor.accent,
            merged.icons_theme,
            merged.night_temperature
        ))?;
        match &merged.wallpaper {
            Some(wallpaper) => print(&format!(
                "wallpaper: {}",
                wallpaper
                    .image
                    .as_deref()
                    .or(wallpaper.color.as_deref())
                    .unwrap_or("(none)")
            ))?,
            None => print("wallpaper: none")?,
        }
        for warning in &warnings {
            print(&format!("contrast warning: {warning}"))?;
        }
        for refusal in &refusals {
            print(&format!("contrast refusal: {refusal}"))?;
        }
        warn_all(&catalog.notes);
    }
    Ok(())
}

fn unknown_look_here(name: &str, catalog: &Catalog) -> String {
    let mut names: Vec<&str> = catalog
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    names.sort();
    if names.is_empty() {
        return format!("unknown look `{name}`: {}", empty_catalog_hint());
    }
    format!("unknown look `{name}` (available: {})", names.join(", "))
}

fn run_validate(look: &Look, target: &str, origin: Origin, trust: bool) -> Result<(), String> {
    let catalog = discover();
    let checks = apply::ProdChecks::new();
    // A bare name is always a catalog look; a path needs a slash (use
    // `./name` for a directory in the cwd), so a cwd directory named like
    // a look never shadows the catalog.
    let is_path = target.contains('/') || target == "." || target == "..";
    let path = PathBuf::from(target);
    let validation = if is_path {
        if path.is_dir() {
            validate_dir(&path, origin, &catalog, &checks, trust, None)?
        } else {
            return Err(not_a_dir(target, "validate"));
        }
    } else {
        let target = migrated(&catalog, target);
        let mut validation = validate_entry(&catalog, target, &checks, trust, None)?;
        if origin != Origin::User {
            validation.notes.push(
                "`--origin` ignored for catalog names: the origin comes from the directory"
                    .to_owned(),
            );
        }
        validation
    };
    let valid = validation.errors.is_empty();
    let notes = dedup_notes(validation.notes.clone());
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "target": target,
                "valid": valid,
                "errors": validation.errors,
                "warnings": validation.warnings,
                "notes": notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        if valid {
            output::print_line(&format!("valid: {target}")).map_err(|error| error.to_string())?;
        } else {
            for error in &validation.errors {
                output::warn(format_args!("error: {error}"));
            }
        }
        for warning in &validation.warnings {
            output::print_line(&format!("warning: {target}: {warning}"))
                .map_err(|error| error.to_string())?;
        }
        warn_all(&validation.notes);
    }
    if valid {
        Ok(())
    } else {
        Err(format!("invalid: {target}"))
    }
}

fn run_build(
    look: &Look,
    target: &str,
    out: &Path,
    origin: Origin,
    trust: bool,
) -> Result<(), String> {
    let catalog = discover();
    let checks = apply::ProdChecks::new();
    // Bare names are catalog looks; paths need a slash (`./name` for cwd).
    let is_path = target.contains('/') || target == "." || target == "..";
    let path = PathBuf::from(target);
    let build_target = if is_path {
        if path.is_dir() {
            BuildTarget::Dir { path, origin }
        } else {
            return Err(not_a_dir(target, "build"));
        }
    } else {
        if origin != Origin::User {
            output::warn(format_args!(
                "note: `--origin` ignored for catalog names: the origin comes from the directory"
            ));
        }
        BuildTarget::Name(migrated(&catalog, target).to_owned())
    };
    let report = build_to_out(&build_target, out, &catalog, &checks, trust, None)?;
    let notes = dedup_notes(report.notes.clone());
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "source": target,
                "name": report.name,
                "out": report.out,
                "warnings": report.warnings,
                "notes": notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        output::print_line(&format!("built {target} -> {}", report.out))
            .map_err(|error| error.to_string())?;
        for warning in &report.warnings {
            output::print_line(&format!("warning: {warning}"))
                .map_err(|error| error.to_string())?;
        }
        warn_all(&report.notes);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_apply(
    look: &Look,
    name: Option<&str>,
    wallpaper: Option<&str>,
    no_toolkit: bool,
    trust: bool,
    no_helix: bool,
    no_btop: bool,
    no_leaves: bool,
    from_compositor: bool,
    for_secs: Option<u64>,
    keep: bool,
    only_if_generation: Option<u64>,
) -> Result<(), String> {
    let Some(name) = name else {
        return run_keep(look);
    };
    // Word the `--keep` note honestly: peek at the preview file before
    // the swap moves the generation out from under it.
    let had_preview = resolve_state_dir(look.state.as_deref())
        .map(|dir| matches!(cycle::read_preview(&dir), cycle::PreviewRead::Present(_)))
        .unwrap_or(false);
    let options = ApplyOptions {
        lock_wait: apply::LOCK_WAIT,
        no_toolkit,
        trust,
        no_helix,
        no_btop,
        no_leaves,
        from_compositor,
        preview: for_secs.is_some(),
        only_if_generation,
        wallpaper: match wallpaper {
            None => apply::WallpaperChoice::Keep,
            Some("own") => apply::WallpaperChoice::Own,
            Some(from) => apply::WallpaperChoice::Look(from.to_owned()),
        },
        nix_claims: sync::read_nix_claims(),
        stylix_targets: sync::read_stylix_targets(),
    };
    let armed = apply_and_print(look, name, &options, for_secs)?;
    if keep && had_preview {
        output::warn(format_args!(
            "note: kept {name}: the pending preview is cancelled"
        ));
    }
    if let (Some(preview), Some(secs)) = (armed, for_secs) {
        arm_preview_timer(look, preview.from_generation, secs)?;
    }
    Ok(())
}

/// Runs one cycling step: resolves the neighbors in catalog order and
/// applies the first that swaps, skipping past looks that refuse (a
/// missing font, a refused fragment) so one bad look never wedges `next`
/// or `prev`. The targets are picked before the swap takes its lock, so
/// two quick presses can land on the same look. A degraded swap (a font
/// fell back, looks skipped) posts one desktop notification for the
/// keyboard path; a clean swap stays silent; a total failure notifies
/// too. Notifications never fail the swap.
fn run_cycle(look: &Look, step: CycleStep) -> Result<(), String> {
    let catalog = discover();
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let current = match scoot_look::state::read_record(&state_dir) {
        scoot_look::state::RecordRead::Present(record) => Some(record.name),
        scoot_look::state::RecordRead::Missing => None,
        scoot_look::state::RecordRead::Corrupt(reason) => {
            return Err(format!("the recorded choice is corrupt: {reason}"));
        }
    };
    let candidates: Vec<String> = match step {
        CycleStep::Next => {
            cycle::ordered_candidates(&catalog, current.as_deref(), cycle::Step::Next)
        }
        CycleStep::Prev => {
            cycle::ordered_candidates(&catalog, current.as_deref(), cycle::Step::Prev)
        }
        CycleStep::Random => cycle::random_target(&catalog, current.as_deref())
            .into_iter()
            .collect(),
    };
    if candidates.is_empty() {
        return Err(empty_catalog_hint().to_owned());
    }
    let options = ApplyOptions {
        lock_wait: apply::LOCK_WAIT,
        no_toolkit: false,
        trust: false,
        no_helix: false,
        no_btop: false,
        no_leaves: false,
        from_compositor: false,
        preview: false,
        only_if_generation: None,
        wallpaper: Default::default(),
        nix_claims: sync::read_nix_claims(),
        stylix_targets: sync::read_stylix_targets(),
    };
    let cache = apply::render_cache_dir()?;
    let mut compositor = default_compositor(look);
    let (bars, bar_notes) = bar_targets();
    let bar_refs: Vec<&dyn reload::BarReload> = bars
        .iter()
        .map(|bar| bar as &dyn reload::BarReload)
        .collect();
    let checks = apply::ProdChecks::new();
    let dconf = CliDconf::new();
    let leaves = CliLeaves::new();
    let mut skipped: Vec<String> = Vec::new();
    for target in &candidates {
        match apply::apply_with(
            target,
            &options,
            &catalog,
            &cache,
            &state_dir,
            None,
            compositor.as_mut(),
            &bar_refs,
            &checks,
            &dconf,
            &leaves,
        ) {
            Ok(report) => {
                let mut all_skipped = skipped.clone();
                all_skipped.extend(report.skipped.iter().cloned());
                print_cycle_report(look, &report, &all_skipped, &bar_notes)?;
                if !all_skipped.is_empty()
                    || report
                        .notes
                        .iter()
                        .any(|note| note.contains("fallback") || note.contains("instead"))
                {
                    let body = notify::degraded_body(&all_skipped, &report.notes);
                    notify::notify(&format!("look: applied {}", report.name), &body);
                }
                return Ok(());
            }
            Err(failure) => {
                if cycle::is_lock_contention(&failure.message) {
                    return Err(failure.to_string());
                }
                skipped.push(format!("{target} ({failure})"));
            }
        }
    }
    let body = if skipped.len() == 1 {
        skipped
            .first()
            .cloned()
            .unwrap_or_else(|| "no look applied".to_owned())
    } else {
        format!("no look applied: {}", skipped.join("; "))
    };
    notify::notify("look: no look applied", &truncate(&body, 400));
    Err(format!("no look applied: {}", skipped.join("; ")))
}

/// Truncates `text` to at most `max` bytes, cut at a character boundary
/// (never inside a multibyte one), with an ellipsis.
pub(crate) fn truncate(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = text[..end].to_owned();
    out.push('…');
    out
}

/// Prints one cycled swap: the report on stdout, skips and notes on stderr
/// in human mode, the document in `--json`.
fn print_cycle_report(
    look: &Look,
    report: &apply::ApplyReport,
    skipped: &[String],
    extra: &[String],
) -> Result<(), String> {
    let mut all_notes = extra.to_vec();
    all_notes.extend(report.notes.iter().cloned());
    let mut all_skipped = skipped.to_vec();
    all_skipped.extend(report.skipped.iter().cloned());
    let all_notes = dedup_notes(all_notes);
    let all_skipped = dedup_notes(all_skipped);
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "applied": report.name,
                "rendered": report.rendered,
                "generation": report.generation,
                "reloaded": report.reloaded,
                "skipped": all_skipped,
                "shadowed": report.shadowed,
                "invalid": report.invalid,
                "notes": all_notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        output::print_line(&format!("applied: {}", report.name))
            .map_err(|error| error.to_string())?;
        if !report.reloaded.is_empty() {
            output::print_line(&format!("reloaded: {}", report.reloaded.join(", ")))
                .map_err(|error| error.to_string())?;
        }
        if report.shadowed.is_empty() {
            output::print_line("shadowed keys: none").map_err(|error| error.to_string())?;
        } else {
            output::print_line(&format!("shadowed keys: {}", report.shadowed.join(", ")))
                .map_err(|error| error.to_string())?;
        }
        if !report.invalid.is_empty() {
            output::print_line(&format!("invalid user keys: {}", report.invalid.join(", ")))
                .map_err(|error| error.to_string())?;
        }
        for skip in &all_skipped {
            output::warn(format_args!("skipped: {skip}"));
        }
        for note in &all_notes {
            output::warn(format_args!("note: {note}"));
        }
    }
    Ok(())
}

/// Picks a look through fuzzel's dmenu and applies it: the keyboard
/// picker until scootlaunch lands. A cancel applies nothing and succeeds,
/// printing nothing (a JSON `{"applied": null, "cancelled": true}` under
/// `--json`); an empty catalog, no Wayland display, a stale one with no
/// live socket, a missing or broken fuzzel, and the apply's own refusal
/// all fail loudly.
fn run_pick(look: &Look) -> Result<(), String> {
    // scootlaunch's look picker first: it previews live and applies the
    // choice itself (it runs `scoot look apply`). Fuzzel is the fallback
    // where scootlaunch is not installed.
    if let Some(launcher) = pick::find_on_path(pick::SCOOTLAUNCH) {
        return run_pick_scootlaunch(look, &launcher);
    }
    // Fuzzel is Wayland-only: without a live display it cannot choose, and
    // its empty failure looks exactly like a cancel — refuse loudly instead
    // of exiting success having applied nothing. The probe dials the socket
    // fuzzel would: a stale WAYLAND_DISPLAY (an ssh session, a restarted
    // compositor) refuses like an unset one, so the only empty-output exit
    // left is a real Esc.
    let live = pick::wayland_socket().is_some_and(|path| pick::socket_live(&path));
    if !live {
        return Err(
            "needs a live Wayland display for fuzzel to choose a look (run inside the session; `scoot look list` shows the names)".to_owned(),
        );
    }
    let catalog = discover();
    if catalog.entries.is_empty() {
        return Err(empty_catalog_hint().to_owned());
    }
    let names: Vec<String> = catalog
        .entries
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    let Some(choice) = pick::menu_choice(&names)? else {
        if look.json {
            output::print_line(
                &serde_json::to_string_pretty(&serde_json::json!({
                    "applied": serde_json::Value::Null,
                    "cancelled": true,
                }))
                .unwrap_or_default(),
            )
            .map_err(|error| error.to_string())?;
        }
        return Ok(());
    };
    let options = ApplyOptions {
        lock_wait: apply::LOCK_WAIT,
        no_toolkit: false,
        trust: false,
        no_helix: false,
        no_btop: false,
        no_leaves: false,
        from_compositor: false,
        preview: false,
        only_if_generation: None,
        wallpaper: Default::default(),
        nix_claims: sync::read_nix_claims(),
        stylix_targets: sync::read_stylix_targets(),
    };
    apply_and_print(look, &choice, &options, None).map(|_| ())
}

/// `look pick` through `scootlaunch --looks`: waits for the picker and
/// relays its outcome (its one JSON line: the kept look and wallpaper, or
/// a cancel). The state dir and socket this command was given reach the
/// picker's own `scoot look apply` runs through the environment.
fn run_pick_scootlaunch(look: &Look, launcher: &std::path::Path) -> Result<(), String> {
    let mut command = std::process::Command::new(launcher);
    command.arg("--looks");
    if let Some(state) = &look.state {
        command.env("SCOOT_LOOK_STATE", state);
    }
    if let Some(socket) = &look.socket {
        command.env("SCOOT_SOCKET", socket);
    }
    let output = command
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|error| format!("cannot run {}: {error}", launcher.display()))?;
    let outcome = pick::picker_outcome(&output.stdout);
    match (output.status.code(), &outcome) {
        (Some(0), Some(pick::Outcome::Kept { .. } | pick::Outcome::Toggled))
        | (Some(1), Some(pick::Outcome::Cancelled)) => {}
        (Some(code), _) => {
            return Err(format!(
                "the look picker ({}) failed (exit {code})",
                launcher.display()
            ));
        }
        (None, _) => {
            return Err(format!(
                "the look picker ({}) was killed by a signal",
                launcher.display()
            ));
        }
    }
    let reply = match outcome {
        Some(pick::Outcome::Kept {
            look: name,
            wallpaper,
        }) => {
            if !look.json {
                output::print_line(&format!("applied: {name}"))
                    .map_err(|error| error.to_string())?;
                if let Some(from) = &wallpaper {
                    output::print_line(&format!("wallpaper: {from}'s"))
                        .map_err(|error| error.to_string())?;
                }
                return Ok(());
            }
            serde_json::json!({ "applied": name, "wallpaper": wallpaper })
        }
        Some(pick::Outcome::Toggled) => {
            if !look.json {
                return Ok(());
            }
            serde_json::json!({ "applied": serde_json::Value::Null, "toggled": true })
        }
        _ => {
            if !look.json {
                return Ok(());
            }
            serde_json::json!({ "applied": serde_json::Value::Null, "cancelled": true })
        }
    };
    output::print_line(&serde_json::to_string_pretty(&reply).unwrap_or_default())
        .map_err(|error| error.to_string())
}

/// Keeps a timed preview: forgets the pending revert, staying on the
/// current look.
fn run_keep(look: &Look) -> Result<(), String> {
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    match cycle::keep_preview(&state_dir, apply::LOCK_WAIT) {
        Ok(name) => {
            if look.json {
                output::print_line(
                    &serde_json::to_string_pretty(&serde_json::json!({"kept": name}))
                        .unwrap_or_default(),
                )
                .map_err(|error| error.to_string())?;
            } else {
                output::print_line(&format!("kept: {name}")).map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        Err(message) => Err(message),
    }
}

/// The detached reverter (hidden `_preview-revert`): sleeps out the delay,
/// then reverts only while the generation still matches. Never holds a
/// lock across the sleep: the previewing apply released its own long ago.
/// A swap running when the delay ends waits the reverter out (bounded
/// retries, guards re-checked each round), never drops the revert.
fn run_preview_revert(look: &Look, from: u64, after: u64) -> Result<(), String> {
    if after > 0 {
        std::thread::sleep(std::time::Duration::from_secs(after));
    }
    let catalog = discover();
    // Its stdio is null: a failure before the revert even starts reaches
    // the user only as a notification.
    let unreported = |message: String| {
        notify::notify("look: the preview did not revert", &truncate(&message, 400));
        message
    };
    let cache = apply::render_cache_dir().map_err(unreported)?;
    let state_dir = resolve_state_dir(look.state.as_deref()).map_err(unreported)?;
    let mut compositor: Box<dyn CompositorReload> = match &look.socket {
        Some(path) => Box::new(IpcCompositor::explicit(path.clone())),
        None => Box::new(IpcCompositor::default_socket()),
    };
    let (bars, _) = bar_targets();
    let bar_refs: Vec<&dyn reload::BarReload> = bars
        .iter()
        .map(|bar| bar as &dyn reload::BarReload)
        .collect();
    let checks = apply::ProdChecks::new();
    let dconf = CliDconf::new();
    let leaves = CliLeaves::new();
    // Its stdio is null: a failure reaches the user only through the
    // report `revert_or_report` leaves (`current`, a notification).
    match cycle::revert_or_report(
        from,
        &catalog,
        &cache,
        &state_dir,
        None,
        compositor.as_mut(),
        &bar_refs,
        &checks,
        &dconf,
        &leaves,
        apply::LOCK_WAIT,
        cycle::REVERT_RETRIES,
        cycle::REVERT_RETRY_DELAY,
        &notify::notify,
    ) {
        Ok(cycle::RevertOutcome::Reverted { name }) => {
            let line = match &name {
                Some(name) => format!("reverted to {name}"),
                None => "reverted: no look active".to_owned(),
            };
            if look.json {
                output::print_line(
                    &serde_json::to_string_pretty(&serde_json::json!({
                        "reverted_to": name,
                        "from_generation": from,
                    }))
                    .unwrap_or_default(),
                )
                .map_err(|error| error.to_string())?;
            } else {
                output::print_line(&line).map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        Ok(cycle::RevertOutcome::Superseded) | Ok(cycle::RevertOutcome::NothingPending) => {
            if look.json {
                output::print_line(
                    &serde_json::to_string_pretty(&serde_json::json!({
                        "reverted_to": serde_json::Value::Null,
                        "from_generation": from,
                        "superseded": true,
                    }))
                    .unwrap_or_default(),
                )
                .map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        Err(message) => Err(message),
    }
}

/// Spawns the detached reverter after a `--for` apply armed its preview.
/// The child outlives this CLI (its own session, stdio to null). The
/// generation comes from the completed swap itself, not a re-read, so a
/// concurrent newer apply between the swap and the spawn cannot retarget
/// the timer: the reverter simply finds its generation moved and stands
/// down. When the spawn itself fails the preview would stick past its
/// delay, so the file is forgotten loudly and the look stays applied,
/// plainly said.
fn arm_preview_timer(look: &Look, from_generation: u64, secs: u64) -> Result<(), String> {
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let state_dir = apply::absolutize(&state_dir).map_err(|error| error.to_string())?;
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let (_, args) = cycle::reverter_argv(
        &exe,
        &state_dir,
        look.socket.as_deref(),
        from_generation,
        secs,
    );
    match cycle::spawn_reverter(&exe, &args) {
        Ok(()) => {
            output::warn(format_args!(
                "note: preview: reverts in {secs}s (`scoot look apply --keep` keeps it)"
            ));
            Ok(())
        }
        Err(error) => {
            cycle::forget_preview(&state_dir, from_generation, apply::LOCK_WAIT);
            Err(format!(
                "applied, but {error}: the preview timer never started, so the look stays until changed"
            ))
        }
    }
}

fn apply_and_print(
    look: &Look,
    name: &str,
    options: &ApplyOptions,
    for_secs: Option<u64>,
) -> Result<Option<cycle::Preview>, String> {
    let catalog = discover();
    let cache = apply::render_cache_dir()?;
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let mut compositor = default_compositor(look);
    let (bars, notes) = bar_targets();
    let bar_refs: Vec<&dyn reload::BarReload> = bars
        .iter()
        .map(|bar| bar as &dyn reload::BarReload)
        .collect();
    let checks = apply::ProdChecks::new();
    let dconf = CliDconf::new();
    let leaves = CliLeaves::new();
    match apply_with(
        name,
        options,
        &catalog,
        &cache,
        &state_dir,
        None,
        compositor.as_mut(),
        &bar_refs,
        &checks,
        &dconf,
        &leaves,
    ) {
        Ok(report) => {
            let mut all_notes = notes;
            all_notes.extend(report.notes.iter().cloned());
            let all_notes = dedup_notes(all_notes);
            let preview_json = report.preview.as_ref().map(|preview| {
                serde_json::json!({
                    "revert_to": preview.revert_to,
                    "revert_wallpaper": preview.revert_wallpaper,
                    "from_generation": preview.from_generation,
                })
            });
            if look.json {
                output::print_line(
                    &serde_json::to_string_pretty(&serde_json::json!({
                        "applied": report.name,
                        "wallpaper": report.wallpaper,
                        "rendered": report.rendered,
                        "generation": report.generation,
                        "reloaded": report.reloaded,
                        "skipped": report.skipped,
                        "shadowed": report.shadowed,
                        "invalid": report.invalid,
                        "preview": preview_json,
                        "notes": all_notes,
                    }))
                    .unwrap_or_default(),
                )
                .map_err(|error| error.to_string())?;
            } else {
                output::print_line(&format!("applied: {}", report.name))
                    .map_err(|error| error.to_string())?;
                if let Some(from) = &report.wallpaper {
                    output::print_line(&format!("wallpaper: {from}'s"))
                        .map_err(|error| error.to_string())?;
                }
                if let (Some(preview), Some(secs)) = (&report.preview, for_secs) {
                    let back = preview.revert_to.as_deref().unwrap_or("(no look)");
                    output::print_line(&format!(
                        "preview: reverts to {back} in {secs}s (`scoot look apply --keep` keeps it)"
                    ))
                    .map_err(|error| error.to_string())?;
                }
                if !report.reloaded.is_empty() {
                    output::print_line(&format!("reloaded: {}", report.reloaded.join(", ")))
                        .map_err(|error| error.to_string())?;
                }
                if report.shadowed.is_empty() {
                    output::print_line("shadowed keys: none").map_err(|error| error.to_string())?;
                } else {
                    output::print_line(&format!("shadowed keys: {}", report.shadowed.join(", ")))
                        .map_err(|error| error.to_string())?;
                }
                if !report.invalid.is_empty() {
                    output::print_line(&format!(
                        "invalid user keys: {}",
                        report.invalid.join(", ")
                    ))
                    .map_err(|error| error.to_string())?;
                }
                // Skips and notes go to stderr in human mode: stdout stays
                // the reply.
                for skipped in &report.skipped {
                    output::warn(format_args!("skipped: {skipped}"));
                }
                for note in &all_notes {
                    output::warn(format_args!("note: {note}"));
                }
            }
            if is_degraded(&report.skipped, &all_notes) {
                let body = notify::degraded_body(&report.skipped, &all_notes);
                notify::notify(&format!("look: applied {}", report.name), &body);
            }
            Ok(report.preview.clone())
        }
        Err(failure) => {
            // `--json` still prints a document on stdout (like `validate`
            // does): the failure shape is `{"target", "applied": false,
            // "error", "rolled_back_to", "rollback_errors"}. The text error
            // still goes to stderr and exits 1.
            if look.json {
                output::print_line(
                    &serde_json::to_string_pretty(&serde_json::json!({
                        "target": name,
                        "applied": false,
                        "error": failure.message,
                        "rolled_back_to": failure.rolled_back_to,
                        "rollback_errors": failure.rollback_errors,
                    }))
                    .unwrap_or_default(),
                )
                .map_err(|error| error.to_string())?;
            }
            notify::notify(
                &format!("look: {name} failed"),
                &truncate(&failure.message, 400),
            );
            Err(failure.to_string())
        }
    }
}

/// A degraded swap worth surfacing in the UI: a font fell back or a look
/// was skipped. Ordinary notes (a backend unchecked, an app not running)
/// stay terminal-only so clean swaps stay silent.
fn is_degraded(skipped: &[String], notes: &[String]) -> bool {
    skipped.iter().any(|skip| skip.contains('('))
        || notes.iter().any(|note| {
            note.contains("is not installed")
                || note.contains("fallback")
                || note.contains("instead")
        })
}

fn run_sync(look: &Look, no_toolkit: bool) -> Result<(), String> {
    // A present but unreadable declared default refuses loudly: sync's
    // whole job is that file. A missing one is unmanaged, never an
    // error: the live choice is left alone.
    let (declared, nix_claims) = match sync::read_declared() {
        Ok(None) => (None, Vec::new()),
        Ok(Some(declared)) => (Some(declared.default), declared.claims),
        Err(error) => return Err(error),
    };
    // The opted-out theme targets beside it (best-effort, like the
    // claims): whatever sync points at renders without them.
    let target_skips = sync::read_nix_targets();
    // The Stylix-owned apps beside it (best-effort, like the claims):
    // the reply names those instead of pretending the look reached
    // them.
    let stylix_targets = sync::read_stylix_targets();
    let catalog = discover();
    let cache = apply::render_cache_dir()?;
    let roots = sync::rendered_roots();
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let options = sync::SyncOptions {
        lock_wait: apply::LOCK_WAIT,
        no_toolkit,
    };
    let mut compositor = default_compositor(look);
    let (bars, notes) = bar_targets();
    let bar_refs: Vec<&dyn reload::BarReload> = bars
        .iter()
        .map(|bar| bar as &dyn reload::BarReload)
        .collect();
    let checks = apply::ProdChecks::new();
    let dconf = CliDconf::new();
    let leaves = CliLeaves::new();
    let live = apply::live_render_targets();
    let target = declared
        .clone()
        .flatten()
        .unwrap_or_else(|| "(no declared default)".to_owned());
    match sync::sync_with(
        declared,
        nix_claims,
        target_skips,
        stylix_targets,
        &options,
        &catalog,
        &cache,
        &roots,
        &state_dir,
        None,
        compositor.as_mut(),
        &bar_refs,
        &checks,
        &dconf,
        &leaves,
        &live,
    ) {
        Ok(report) => print_swap_report(look, &target, &report, &notes),
        Err(failure) => print_swap_failure(look, &target, &failure),
    }
}

/// The compositor peer for one invocation: an explicit `--socket`, else
/// the default socket.
fn default_compositor(look: &Look) -> Box<dyn CompositorReload> {
    match &look.socket {
        Some(path) => Box::new(IpcCompositor::explicit(path.clone())),
        None => Box::new(IpcCompositor::default_socket()),
    }
}

/// Prints one swap reply (`apply` or `sync`): the report on stdout, skips
/// and notes on stderr in human mode, the document in `--json`.
fn print_swap_report(
    look: &Look,
    target: &str,
    report: &apply::ApplyReport,
    extra: &[String],
) -> Result<(), String> {
    let mut all_notes = extra.to_vec();
    all_notes.extend(report.notes.iter().cloned());
    let all_notes = dedup_notes(all_notes);
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "target": target,
                "applied": report.name,
                "removed": report.removed,
                "rendered": report.rendered,
                "generation": report.generation,
                "reloaded": report.reloaded,
                "skipped": report.skipped,
                "shadowed": report.shadowed,
                "invalid": report.invalid,
                "notes": all_notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else if report.removed {
        output::print_line(&format!("removed: {}", report.name))
            .map_err(|error| error.to_string())?;
        for skipped in &report.skipped {
            output::warn(format_args!("skipped: {skipped}"));
        }
        for note in &all_notes {
            output::warn(format_args!("note: {note}"));
        }
    } else {
        output::print_line(&format!("applied: {}", report.name))
            .map_err(|error| error.to_string())?;
        if !report.reloaded.is_empty() {
            output::print_line(&format!("reloaded: {}", report.reloaded.join(", ")))
                .map_err(|error| error.to_string())?;
        }
        if report.shadowed.is_empty() {
            output::print_line("shadowed keys: none").map_err(|error| error.to_string())?;
        } else {
            output::print_line(&format!("shadowed keys: {}", report.shadowed.join(", ")))
                .map_err(|error| error.to_string())?;
        }
        if !report.invalid.is_empty() {
            output::print_line(&format!("invalid user keys: {}", report.invalid.join(", ")))
                .map_err(|error| error.to_string())?;
        }
        // Skips and notes go to stderr in human mode: stdout stays
        // the reply.
        for skipped in &report.skipped {
            output::warn(format_args!("skipped: {skipped}"));
        }
        for note in &all_notes {
            output::warn(format_args!("note: {note}"));
        }
    }
    Ok(())
}

/// Prints one swap refusal: `--json` still prints a document on stdout
/// (the failure shape is `{"target", "applied": false, "error",
/// "rolled_back_to", "rollback_errors"}`), the text error still goes to
/// stderr and exits 1.
fn print_swap_failure(
    look: &Look,
    target: &str,
    failure: &apply::ApplyFailure,
) -> Result<(), String> {
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "target": target,
                "applied": false,
                "error": failure.message,
                "rolled_back_to": failure.rolled_back_to,
                "rollback_errors": failure.rollback_errors,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    }
    Err(failure.to_string())
}

/// `toolkit off`: stop owning `color-scheme`. Restores the live value
/// from before the tool's first write (see [`toolkit_off`]). Either way
/// the record clears, so after `off` then `on` the next apply adopts
/// fresh instead of reporting "set outside `scoot look`" over a stale
/// write.
fn run_toolkit_off(state_dir: &Path, record: &mut Record, dconf: &dyn Dconf) {
    for note in toolkit::toolkit_off_with_claims(state_dir, record, dconf, &sync::read_nix_claims())
    {
        output::warn(format_args!("note: {note}"));
    }
}

fn run_toolkit(look: &Look, action: Option<bool>) -> Result<(), String> {
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    // A mutation holds the lock across its read and its write: a
    // concurrent apply between the two would otherwise be overwritten
    // with a stale record (a generation rewind plus a lost
    // `color-scheme` ownership). A status read takes no lock.
    use scoot_look::state::acquire_lock;
    let _lock = match action {
        Some(_) => Some(
            acquire_lock(&state_dir, apply::LOCK_WAIT)
                .map_err(|error| format!("cannot lock the state dir: {error}"))?,
        ),
        None => None,
    };
    let mut record = match scoot_look::state::read_record(&state_dir) {
        scoot_look::state::RecordRead::Present(record) => record,
        scoot_look::state::RecordRead::Missing => {
            return Err("no look applied yet: toolkit state lives in look.json (`apply --no-toolkit` skips the first write)".to_owned());
        }
        scoot_look::state::RecordRead::Corrupt(reason) => {
            return Err(format!("the recorded choice is corrupt: {reason}"));
        }
    };
    if let Some(on) = action {
        record.toolkit = Some(on);
        // Turning off stops owning the key: restore the live value from
        // before the tool's first write, but only when the tool wrote
        // what is still live. Anything else (never wrote, someone else
        // changed it, unreadable, a private state) leaves the key alone.
        // Either way the record clears, so a later `on` adopts fresh
        // instead of crying "set outside" over a stale write.
        if !on {
            let dconf = CliDconf::new();
            run_toolkit_off(&state_dir, &mut record, &dconf);
        }
        scoot_look::state::write_record(&state_dir, &record)
            .map_err(|error| format!("cannot record the toolkit state: {error}"))?;
    }
    let on = toolkit_on(&record);
    let keys = record.dconf_wrote.clone();
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "toolkit": on,
                "color_scheme": keys.get("color-scheme"),
                "keys": keys,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        output::print_line(if on {
            "toolkit writes: on"
        } else {
            "toolkit writes: off"
        })
        .map_err(|error| error.to_string())?;
        if keys.is_empty() {
            output::print_line("no toolkit keys written yet").map_err(|error| error.to_string())?;
        } else {
            for (key, value) in &keys {
                output::print_line(&format!("last {key} written: {value}"))
                    .map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(())
}

/// Starts a user-authored look: writes `user-looks/NAME/look.toml` with
/// `extends = "BASE"`, then validates it against the catalog (the base
/// must resolve). The directory is the deliverable: validation notes ride
/// along, but only a hard refusal fails the run.
fn run_new(look: &Look, name: &str, base: &str) -> Result<(), String> {
    let catalog = discover();
    let base = migrated(&catalog, base);
    let dir = new::create_new(name, base, &catalog)?;
    let checks = apply::ProdChecks::new();
    let validation = apply::validate_dir(&dir, Origin::User, &catalog, &checks, false, None)?;
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "created": dir,
                "name": name,
                "extends": base,
                "valid": validation.errors.is_empty(),
                "errors": validation.errors,
                "warnings": validation.warnings,
                "notes": validation.notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        output::print_line(&format!("created: {}", dir.display()))
            .map_err(|error| error.to_string())?;
        for warning in &validation.warnings {
            output::print_line(&format!("warning: {name}: {warning}"))
                .map_err(|error| error.to_string())?;
        }
        warn_all(&validation.notes);
        if !validation.errors.is_empty() {
            for error in &validation.errors {
                output::warn(format_args!("error: {error}"));
            }
        }
        output::warn(format_args!(
            "note: edit {}, then `scoot look watch {}` to try it live",
            dir.join("look.toml").display(),
            dir.display()
        ));
    }
    if validation.errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "invalid: {name} (the directory stays: fix it and re-run)"
        ))
    }
}

/// Watches a source directory: an initial apply, then one debounced apply
/// per save, until interrupted. Each save prints its own line; an invalid
/// save is refused loudly and the last good look stays. Returns only when
/// the directory goes away or the watcher fails (interrupting the process
/// with SIGINT/SIGTERM is the normal way out: with no handler installed
/// the signal kills the process, so the shell reports it as killed by
/// signal rather than an exit status).
fn run_watch(look: &Look, dir: &Path, no_toolkit: bool, origin: Origin) -> Result<(), String> {
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let cache = apply::render_cache_dir()?;
    let catalog = discover();
    let checks = apply::ProdChecks::new();
    let dconf = CliDconf::new();
    let leaves = CliLeaves::new();
    let options = watch::WatchOptions {
        lock_wait: apply::LOCK_WAIT,
        no_toolkit,
        origin,
        nix_claims: sync::read_nix_claims(),
        stylix_targets: sync::read_stylix_targets(),
    };
    let socket = look.socket.clone();
    let make_compositor = || -> Box<dyn CompositorReload> {
        match &socket {
            Some(path) => Box::new(IpcCompositor::explicit(path.clone())),
            None => Box::new(IpcCompositor::default_socket()),
        }
    };
    let make_bars = || -> Vec<Box<dyn reload::BarReload>> {
        let (bars, _) = bar_targets();
        bars.into_iter()
            .map(|bar| Box::new(bar) as Box<dyn reload::BarReload>)
            .collect()
    };
    let json = look.json;
    let mut emit = |outcome: watch::SaveOutcome, report: &apply::ApplyReport| {
        if json {
            let doc = match &outcome {
                watch::SaveOutcome::Applied {
                    name,
                    generation,
                    reloaded,
                } => serde_json::json!({
                    "applied": name,
                    "generation": generation,
                    "rendered": report.rendered,
                    "reloaded": reloaded,
                    "skipped": report.skipped,
                    "shadowed": report.shadowed,
                    "invalid": report.invalid,
                    "notes": report.notes,
                }),
                watch::SaveOutcome::Refused { message } => serde_json::json!({
                    "applied": serde_json::Value::Null,
                    "error": message,
                }),
            };
            output::print_line(&serde_json::to_string(&doc).unwrap_or_default()).ok();
        } else {
            match &outcome {
                watch::SaveOutcome::Applied {
                    name,
                    generation,
                    reloaded,
                } => {
                    output::print_line(&format!("applied: {name} (generation {generation})")).ok();
                    if !reloaded.is_empty() {
                        output::print_line(&format!("reloaded: {}", reloaded.join(", "))).ok();
                    }
                    if !report.shadowed.is_empty() {
                        output::print_line(&format!(
                            "shadowed keys: {}",
                            report.shadowed.join(", ")
                        ))
                        .ok();
                    }
                    for skipped in &report.skipped {
                        output::warn(format_args!("skipped: {skipped}"));
                    }
                    for note in &report.notes {
                        output::warn(format_args!("note: {note}"));
                    }
                }
                watch::SaveOutcome::Refused { message } => {
                    output::warn(format_args!("refused: {message}"));
                }
            }
        }
    };
    watch::watch_loop(
        dir,
        &options,
        &catalog,
        &cache,
        &state_dir,
        None,
        &make_compositor,
        &make_bars,
        &checks,
        &dconf,
        &leaves,
        &mut emit,
    )
}

/// Shows or captures a look's preview image. Bare `preview` reports the
/// image beside the look's `look.toml`; `--capture` renders the look and
/// screenshots it in a private headless session.
#[allow(clippy::too_many_arguments)]
fn run_preview(
    look: &Look,
    target: Option<&str>,
    capture: bool,
    out: Option<&Path>,
    width: u32,
    height: u32,
    timeout_secs: u64,
    origin: Origin,
) -> Result<(), String> {
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let catalog = discover();
    let (name, dir, resolved_origin) =
        preview::resolve_preview_target(target, origin, &catalog, &state_dir)?;
    if !capture {
        let png = dir.join("preview.png");
        let exists = png.is_file();
        if look.json {
            output::print_line(
                &serde_json::to_string_pretty(&serde_json::json!({
                    "name": name,
                    "preview": png,
                    "exists": exists,
                }))
                .unwrap_or_default(),
            )
            .map_err(|error| error.to_string())?;
        } else {
            output::print_line(&format!("preview: {}", png.display()))
                .map_err(|error| error.to_string())?;
            if !exists {
                output::warn(format_args!(
                    "note: no preview yet: `scoot look preview {name} --capture` makes one"
                ));
            }
        }
        return Ok(());
    }
    let png = match out {
        Some(path) => path.to_owned(),
        None => dir.join("preview.png"),
    };
    let options = preview::CaptureOptions {
        out: None,
        width,
        height,
        timeout: Duration::from_secs(timeout_secs),
    };
    let checks = apply::ProdChecks::new();
    let report = preview::capture(
        &name,
        &dir,
        resolved_origin,
        &png,
        &options,
        &catalog,
        &checks,
    )?;
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "name": report.name,
                "preview": report.png,
                "width": report.width,
                "height": report.height,
                "bytes": report.bytes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        output::print_line(&format!(
            "preview: {} ({}x{}, {} bytes)",
            report.png.display(),
            report.width,
            report.height,
            report.bytes
        ))
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Installs someone else's look from a directory or a tarball into
/// `installed-looks/`: the trust-boundary gate, then the same validation
/// an apply runs. With `--trust` the `apps/` leaves are kept and printed
/// first; without it they are dropped and named.
fn run_install(look: &Look, path: &Path, trust: bool) -> Result<(), String> {
    let catalog = discover();
    let checks = apply::ProdChecks::new();
    let parent = install::installed_looks_dir()?;
    let fetch = install::ProdFetch;
    // A word is a git URL or a path by its text alone (see
    // `install::git::url`); a non-UTF-8 path can only be a path.
    let source = match path.to_str() {
        Some(word) => install::git::classify(word)?,
        None => install::git::Source::Path,
    };
    let report = match source {
        install::git::Source::Git(url) => {
            let git = install::git::Git::from_path()?;
            output::warn(format_args!("cloning {} (depth 1)", url.display()));
            install::git::install_git_into(
                &git,
                &url,
                &std::env::temp_dir(),
                &parent,
                &catalog,
                &checks,
                trust,
                &fetch,
            )?
        }
        install::git::Source::Path => {
            let meta = std::fs::symlink_metadata(path)
                .map_err(|error| format!("cannot stat {}: {error}", path.display()))?;
            if meta.is_dir() && !meta.is_symlink() {
                install::install_dir_into(path, &parent, &catalog, &checks, trust, &fetch)?
            } else {
                install::install_tar_into(path, &parent, &catalog, &checks, trust, &fetch)?
            }
        }
    };
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "installed": report.name,
                "dir": report.dir,
                "dropped": report.dropped,
                "kept": report.kept,
                "fetched": report.fetched,
                "notes": report.notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        for kept in &report.kept {
            output::print_line(&format!("trusted: {kept}")).map_err(|error| error.to_string())?;
        }
        output::print_line(&format!("installed: {}", report.name))
            .map_err(|error| error.to_string())?;
        if !report.dropped.is_empty() {
            output::print_line(&format!(
                "dropped without --trust: {}",
                report.dropped.join(", ")
            ))
            .map_err(|error| error.to_string())?;
        }
        if let Some(fetched) = &report.fetched {
            output::print_line(&format!("cached wallpaper: {}", fetched.display()))
                .map_err(|error| error.to_string())?;
        }
        warn_all(&report.notes);
    }
    Ok(())
}

/// Exports a source look as a tarball for handing over: `--out FILE`, else
/// `<name>.tar` in the working directory.
fn run_export(look: &Look, name: &str, out: Option<&Path>) -> Result<(), String> {
    let catalog = discover();
    let owned;
    let tarball = match out {
        Some(path) => path,
        None => {
            owned = PathBuf::from(format!("{name}.tar"));
            &owned
        }
    };
    let report = install::export_into(name, &catalog, tarball)?;
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "exported": report.name,
                "tarball": report.tarball,
                "files": report.files,
                "notes": report.notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        output::print_line(&format!("exported: {}", report.tarball.display()))
            .map_err(|error| error.to_string())?;
        warn_all(&report.notes);
    }
    Ok(())
}

/// Saves the user's own appearance and color values as a source look in
/// `user-looks/`, extending the live look when one is recorded.
fn run_save(look: &Look, name: &str) -> Result<(), String> {
    let catalog = discover();
    let checks = apply::ProdChecks::new();
    let config = install::config_home_dir()?;
    let parent = new::user_looks_dir()?;
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let report = install::save_into(name, &config, &parent, Some(&state_dir), &catalog, &checks)?;
    if look.json {
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "saved": report.name,
                "dir": report.dir,
                "extends": report.extends,
                "tokens": report.tokens,
                "notes": report.notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        output::print_line(&format!("saved: {}", report.dir.display()))
            .map_err(|error| error.to_string())?;
        if let Some(base) = &report.extends {
            output::print_line(&format!("extends: {base}")).map_err(|error| error.to_string())?;
        }
        output::warn(format_args!(
            "note: edit {}, then `scoot look watch {}` to try it live",
            report.dir.join("look.toml").display(),
            report.dir.display()
        ));
        warn_all(&report.notes);
    }
    Ok(())
}

/// Checks the one-time non-Nix setup the active look still needs. Each
/// wiring step reports `wired`, `missing` (with the exact fix), `manual`
/// (the command to run) or `absent` (the look carries no leaf for it).
/// Read-only: nothing is written, started or signaled. Exit 0 means the
/// report printed, even with missing items; exit 1 means no look is
/// applied yet or the state cannot be read.
fn run_wiring(look: &Look) -> Result<(), String> {
    use wiring::{WiringInput, check_wiring, resolve_input};
    let state_dir = resolve_state_dir(look.state.as_deref())?;
    let (record, rendered, config, data, starship) = resolve_input(&state_dir)?;
    let input = WiringInput {
        state_dir: &state_dir,
        record: &record,
        rendered: &rendered,
        config_home: config.as_deref(),
        data_home: data.as_deref(),
        starship_config: starship.as_deref(),
    };
    let items = check_wiring(&input);
    let mut notes = Vec::new();
    if toolkit::is_private_state(&state_dir) {
        notes.push(
            "private look state (headless or --private-look): paths point at the session copy, not the desktop"
                .to_owned(),
        );
    }
    if look.json {
        let items: Vec<serde_json::Value> = items
            .iter()
            .map(|item| {
                serde_json::json!({
                    "app": item.app,
                    "status": item.status.as_str(),
                    "detail": item.detail,
                })
            })
            .collect();
        output::print_line(
            &serde_json::to_string_pretty(&serde_json::json!({
                "active": {
                    "name": record.name,
                    "rendered": record.rendered,
                    "generation": record.generation,
                },
                "items": items,
                "notes": notes,
            }))
            .unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?;
    } else {
        output::print_line(&format!(
            "active look: {} (generation {})",
            record.name, record.generation
        ))
        .map_err(|error| error.to_string())?;
        for item in &items {
            output::print_line(&format!(
                "{}: {} ({})",
                item.app,
                item.status.as_str(),
                item.detail
            ))
            .map_err(|error| error.to_string())?;
        }
        warn_all(&notes);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
