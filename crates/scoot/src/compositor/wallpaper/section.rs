//! Reading `[wallpaper]` out of the config file, resolving its paths, and
//! encoding it as the JSON `scootbg apply-config` takes.
//!
//! # Read leniently, so a mistake here costs only the wallpaper
//!
//! Every other table in the file is read by a derived `Deserialize` with
//! `deny_unknown_fields`, so an unknown key or a wrong type anywhere makes
//! startup discard the *whole* file (see `config.rs`'s module doc). Adding
//! `[wallpaper]` the same way would let a typo in a wallpaper path's key cost
//! a user their binds, and nothing in this section is worth that. So
//! [`WallpaperConfig`] has a hand-written `Deserialize` that records every
//! unknown key and every value of the wrong type as a problem and carries
//! on, and the caller turns any problem into [`WallpaperSetting::Invalid`]
//! (startup: an error in the log and no wallpaper run; reload: the field
//! refused by name, the rest applied).
//!
//! # Nesting: the one way it fails, deliberately
//!
//! What it skips (an unknown key's value, a value of the wrong type) is
//! drained by [`Drain`], which builds nothing and descends at most
//! [`MAX_DRAIN_DEPTH`] levels. Past that it returns a deserialize error, so
//! the whole file fails the way malformed TOML does (startup: logged, full
//! defaults; reload: an error, the running config kept). It must not
//! recurse further: `toml`'s own limits allow a tree 6,561 levels deep
//! (80-level nesting times 80-segment keys, see
//! `https://linear.app/yackey-labs/issue/YAC-575`), and
//! draining that with serde's `IgnoredAny`, as this first did, overflowed a
//! debug build's 8 MiB main thread at startup and on a reload of a running
//! session (review of PR #297, B1). Nothing a wallpaper value needs comes
//! near the bound: a legitimate section is three levels deep. A passthrough
//! `toml::Table` here would be worse still (see `config.rs`'s
//! `parse_or_defaults`).
//!
//! # What scoot checks, and what it leaves to scootbg
//!
//! scoot checks what it owns: the keys (`image`, `color`, `mode`, `fill`,
//! `filter`, `sha256`, `transition`, `duration-ms`, `easing`, `angle`,
//! `position`, `feather`, `glow`, `scheme`, `times`, `variant`, `aspects`,
//! `output`, `workspace` and `command`; each output table the first thirteen plus
//! `workspace`, each workspace table the thirteen, `times` its four times
//! of day and each `variant` table `image`, `time` and `scheme`), that
//! each value is a string (the output and workspace lists tables of
//! tables), and the paths it resolves (a variant's `image` like the top
//! level's): an `image` with a `scheme://` is a link and passes through
//! untouched. It does not check the values' meaning
//! (a color's syntax, a mode's name, a URL's scheme, a hash's shape, a
//! workspace name's length): scootbg validates the section strictly and
//! refuses it with exit status 2, which the reaper logs. One parser for
//! those rules, not two that can disagree.
//!
//! # Only the keys the user wrote
//!
//! scootbg fingerprints the section as written: an explicit default
//! (`mode = "fill"`) is a different section from none. So every key is an
//! `Option`, and the JSON carries exactly the ones present, `output`
//! included when it was written as an empty table. `command` is scoot's own
//! key (where to find the binary) and never goes into the JSON.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde::de::{
    self, Deserialize, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor,
};

/// The program run when the section names no `command`: `scootbg`, looked up
/// on `PATH`.
pub const DEFAULT_COMMAND: &str = "scootbg";

/// How many levels of arrays and tables a skipped value may nest before the
/// file is refused as a parse error (see the module doc). A legitimate
/// `[wallpaper]` is three levels deep; a value of the wrong type rarely one.
pub const MAX_DRAIN_DEPTH: usize = 16;

/// The key `toml` puts a date or time under when it hands one to
/// `deserialize_any`: a one-entry map. An implementation detail of the
/// crate, never shown to the user.
const TOML_DATETIME: &str = "$__toml_private_datetime";

/// The most JSON scootbg takes for a section (`section::MAX_SECTION` in
/// scootbg: its request-line bound less 1 KiB). scootbg checks this itself;
/// scoot checks it first so an oversized section is a message naming the
/// section rather than a refusal from the other process, and so the
/// argument can never approach the kernel's per-argument limit
/// (`MAX_ARG_STRLEN`, 128 KiB), where the spawn itself would fail.
pub const MAX_JSON: usize = 64_512;

/// The six keys a wallpaper table has, at the top level and per output.
/// Each is exactly as written (images before resolution), `None` when absent.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Table {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// How the next change through the table arrives (`none`, `fade`,
    /// `wipe`, `grow`, `bloom`, `curtain`, `dawn` or `dusk`): passed
    /// through untouched; scootbg validates it strictly and refuses the
    /// section with exit status 2 when it is not one (see that side's
    /// `section`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    /// How long the transition takes, in milliseconds as digits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<String>,
    /// How the transition moves through the time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub easing: Option<String>,
    /// A wipe's or curtain's direction in degrees as a number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<String>,
    /// Where a grow or bloom starts, as `X,Y` fractions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    /// A wipe's or grow's soft edge, in pixels as digits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feather: Option<String>,
    /// The color glowing in a soft transition front, `#rrggbb`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<String>,
}

/// One `[wallpaper.output."NAME"]` table as the file has it: the
/// wallpaper for that output, and the workspace wallpapers for that output
/// alone.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OutputConfig {
    pub table: Table,
    /// `[wallpaper.output."NAME".workspace."WS"]` tables, by workspace name.
    /// `Some` whenever `workspace` was written, empty or not.
    pub workspaces: Option<BTreeMap<String, Table>>,
}

/// `[wallpaper]` as the file has it. Never fails to deserialize: see the
/// module doc. `problems` lists what was wrong, in file order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WallpaperConfig {
    pub command: Option<String>,
    pub top: Table,
    /// `[wallpaper.output."NAME"]` tables, by name. `Some` whenever `output`
    /// was written, empty or not: an explicit empty table is part of the
    /// section as written. A `BTreeMap` so the JSON is the same bytes on
    /// every run (scootbg does not need that, it re-sorts; the reload diff
    /// and the log do).
    pub outputs: Option<BTreeMap<String, OutputConfig>>,
    /// `[wallpaper.workspace."NAME"]` tables, by workspace name, for every
    /// output. `Some` whenever `workspace` was written, empty or not.
    pub workspaces: Option<BTreeMap<String, Table>>,
    /// `scheme`: the light/dark scheme variants are chosen in (a look
    /// renders its polarity here). Passed through; scootbg validates it.
    pub scheme: Option<String>,
    /// `[wallpaper.times]`: the local clock times the times of day start
    /// at (`dawn`, `day`, `dusk`, `night`, each `HH:MM`). The user's own:
    /// a look layer never carries it (see `config.rs`'s `merge_layer`).
    pub times: Option<BTreeMap<String, String>>,
    /// `[wallpaper.variant."NAME"]` tables (`image`, `time`, `scheme`), by
    /// name: the files shown instead of the top-level image when their
    /// conditions hold (scootbg's `variant`).
    pub variants: Option<BTreeMap<String, BTreeMap<String, String>>>,
    /// `aspects`: the aspects the image (and each variant's) was made at,
    /// the image's own first (`"16:9,21:9,9:16"`); each other is a file
    /// beside it. Passed through; scootbg validates it and picks per
    /// output (`crates/scootbg/src/aspect.rs`).
    pub aspects: Option<String>,
    pub problems: Vec<String>,
    /// What was left out while a wallpaper still shows, one line each,
    /// naming its key, reported as config problems: `[wallpaper.times]`
    /// values (see [`check_times`]), and, once `merge_layer` in
    /// `config.rs` has kept a look's section over a user section with no
    /// key of its own, that user section's `problems` (a misspelled key,
    /// a value of the wrong type).
    pub dropped_times: Vec<String>,
}

/// The keys of `[wallpaper.times]`.
pub const TIME_KEYS: &[&str] = &["dawn", "day", "dusk", "night"];
/// The keys of one `[wallpaper.variant."NAME"]` table.
pub const VARIANT_KEYS: &[&str] = &["image", "time", "scheme"];
/// The times of day `[wallpaper.times]` leaves out start at, in minutes
/// past midnight, in [`TIME_KEYS`] order: scootbg's defaults.
const DEFAULT_TIMES: [u16; 4] = [6 * 60, 8 * 60, 18 * 60, 20 * 60];

/// The usable part of `[wallpaper.times]`, checked as scootbg checks it,
/// so a typo costs the time it names and not the whole wallpaper (scootbg
/// refuses a section with a bad time). A value that is not `HH:MM` is left
/// out; times out of order (dawn, day, dusk, night, with the defaults for
/// any left out) are all left out. Each is a line in `dropped`. `None`
/// when nothing is left.
pub fn check_times(
    mut times: BTreeMap<String, String>,
    dropped: &mut Vec<String>,
) -> Option<BTreeMap<String, String>> {
    times.retain(|key, text| {
        let ok = scoot_rt::tz::wall::parse_hhmm(text).is_some();
        if !ok {
            dropped.push(format!(
                "`wallpaper.times.{key}` is {text:?}, not a time from 00:00 to 23:59; \
                 {key} starts at its default"
            ));
        }
        ok
    });
    let mut minutes = DEFAULT_TIMES;
    for (slot, key) in minutes.iter_mut().zip(TIME_KEYS) {
        if let Some(minute) = times
            .get(*key)
            .and_then(|text| scoot_rt::tz::wall::parse_hhmm(text))
        {
            *slot = minute;
        }
    }
    if minutes.windows(2).any(|pair| pair[0] >= pair[1]) {
        dropped.push(
            "`wallpaper.times` are not in the order dawn, day, dusk, night (with the defaults \
             06:00, 08:00, 18:00, 20:00 for any left out); the default times apply"
                .to_owned(),
        );
        return None;
    }
    (!times.is_empty()).then_some(times)
}

/// What a config file says about the wallpaper, resolved and ready to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WallpaperSetting {
    /// No `[wallpaper]` table: scoot runs nothing at startup (and sends
    /// `{}` on a reload that removed one).
    Absent,
    /// A usable section.
    Section(Section),
    /// A section with a problem, named in the string: startup logs it and
    /// runs nothing; a reload refuses the field and keeps the running one.
    Invalid(String),
}

/// A resolved section: the program to run and the JSON to hand it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// `command`, resolved: a bare name is looked up on `PATH` by the spawn;
    /// anything with a `/` is an absolute path by now.
    pub command: OsString,
    /// The section's wallpaper values as one JSON object, images resolved
    /// to absolute paths (URLs passed through untouched), `command` left
    /// out.
    pub json: String,
    /// The longest transition any of its tables animates through
    /// ([`longest_transition`]): `apply-config`'s reply waits for the last
    /// frame, so a run may take this much longer than a plain change, and
    /// the bounds that give up on a hung run grow by it.
    pub transition: Duration,
}

/// The duration scootbg gives a transition that names none, in
/// milliseconds (its `transition::DEFAULT_DURATION_MS`).
pub const DEFAULT_TRANSITION_MS: u32 = 500;

/// The longest transition scootbg takes, in milliseconds (its
/// `transition::MAX_DURATION_MS`, and the look grammar's cap).
pub const MAX_TRANSITION_MS: u32 = scoot_look::schema::MAX_TRANSITION_MS;

/// How long one table's change animates, as scootbg will read it: nothing
/// without a `transition` or with `none`, else its `duration-ms`, or
/// [`DEFAULT_TRANSITION_MS`] without one. scoot does not validate the
/// values (scootbg does, see the module doc), so a `duration-ms` that is
/// not digits within [`MAX_TRANSITION_MS`] counts as that cap: scootbg
/// refuses such a section at once, and an over-long bound costs nothing
/// then, while a short one would give up on a healthy run.
fn transition_ms(table: &Table) -> u32 {
    match table.transition.as_deref() {
        None | Some("none") => 0,
        Some(_) => match table.duration_ms.as_deref() {
            None => DEFAULT_TRANSITION_MS,
            Some(text) => Some(text)
                .filter(|text| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|text| text.parse::<u64>().ok())
                .and_then(|ms| u32::try_from(ms).ok())
                .map_or(MAX_TRANSITION_MS, |ms| ms.min(MAX_TRANSITION_MS)),
        },
    }
}

/// The longest transition among `tables` (zero when none animates). Each
/// table stands alone in scootbg, so no table lends another its
/// `transition` or `duration-ms`.
pub fn longest_transition<'a>(tables: impl IntoIterator<Item = &'a Table>) -> Duration {
    let ms = tables.into_iter().map(transition_ms).max().unwrap_or(0);
    Duration::from_millis(u64::from(ms))
}

impl WallpaperSetting {
    /// Resolves what the file had (`None`: no table) against `config_path`,
    /// the file it came from, and `home`, the `HOME` to expand `~` with.
    pub fn resolve(
        config: Option<WallpaperConfig>,
        config_path: &Path,
        home: Option<&OsStr>,
    ) -> Self {
        let Some(config) = config else {
            return Self::Absent;
        };
        match config.into_section(config_path, home) {
            Ok(section) => Self::Section(section),
            Err(problem) => Self::Invalid(problem),
        }
    }
}

impl WallpaperConfig {
    fn into_section(self, config_path: &Path, home: Option<&OsStr>) -> Result<Section, String> {
        if !self.problems.is_empty() {
            return Err(self.problems.join("; "));
        }
        let paths = Paths::new(config_path, home);
        let command = match self.command {
            None => OsString::from(DEFAULT_COMMAND),
            Some(command) => paths.command(&command)?,
        };
        let transition = {
            let mut tables: Vec<&Table> = vec![&self.top];
            for output in self.outputs.iter().flat_map(BTreeMap::values) {
                tables.push(&output.table);
                tables.extend(output.workspaces.iter().flat_map(BTreeMap::values));
            }
            tables.extend(self.workspaces.iter().flat_map(BTreeMap::values));
            longest_transition(tables)
        };
        let top = paths.table(self.top, "wallpaper")?;
        let output = match self.outputs {
            None => None,
            Some(outputs) => {
                let mut resolved: BTreeMap<String, OutputJson> = BTreeMap::new();
                for (name, entry) in outputs {
                    let at = format!("wallpaper.output.{}", quoted(&name));
                    let table = paths.table(entry.table, &at)?;
                    let workspaces = match entry.workspaces {
                        None => None,
                        Some(tables) => {
                            let mut done = BTreeMap::new();
                            for (workspace, table) in tables {
                                let wat = format!("{}.workspace.{}", at, quoted(&workspace));
                                done.insert(workspace, paths.table(table, &wat)?);
                            }
                            Some(done)
                        }
                    };
                    resolved.insert(
                        name,
                        OutputJson {
                            base: table,
                            workspace: workspaces,
                        },
                    );
                }
                Some(resolved)
            }
        };
        let workspace = match self.workspaces {
            None => None,
            Some(tables) => {
                let mut done = BTreeMap::new();
                for (workspace, table) in tables {
                    let at = format!("wallpaper.workspace.{}", quoted(&workspace));
                    done.insert(workspace, paths.table(table, &at)?);
                }
                Some(done)
            }
        };
        let variant = match self.variants {
            None => None,
            Some(variants) => {
                let mut done = BTreeMap::new();
                for (name, mut table) in variants {
                    let at = format!("wallpaper.variant.{}", quoted(&name));
                    if let Some(image) = table.remove("image") {
                        table.insert("image".to_owned(), paths.image(&image, &at)?);
                    }
                    done.insert(name, table);
                }
                Some(done)
            }
        };
        let json = serde_json::to_string(&Json {
            image: top.image.as_deref(),
            color: top.color.as_deref(),
            mode: top.mode.as_deref(),
            fill: top.fill.as_deref(),
            filter: top.filter.as_deref(),
            sha256: top.sha256.as_deref(),
            transition: top.transition.as_deref(),
            duration_ms: top.duration_ms.as_deref(),
            easing: top.easing.as_deref(),
            angle: top.angle.as_deref(),
            position: top.position.as_deref(),
            feather: top.feather.as_deref(),
            glow: top.glow.as_deref(),
            output: output.as_ref(),
            workspace: workspace.as_ref(),
            scheme: self.scheme.as_deref(),
            times: self.times.as_ref(),
            variant: variant.as_ref(),
            aspects: self.aspects.as_deref(),
        })
        .map_err(|error| format!("the [wallpaper] section cannot be encoded as JSON: {error}"))?;
        if json.len() > MAX_JSON {
            return Err(format!(
                "the [wallpaper] section is {} bytes as JSON; scootbg takes at most {MAX_JSON}",
                json.len()
            ));
        }
        Ok(Section {
            command,
            json,
            transition,
        })
    }
}

/// One per-output table in the JSON: its keys, plus `workspace`.
#[derive(Serialize)]
struct OutputJson {
    #[serde(flatten)]
    base: Table,
    #[serde(skip_serializing_if = "Option::is_none")]
    workspace: Option<BTreeMap<String, Table>>,
}

/// The JSON object scootbg reads: the top-level table's keys beside
/// `output` and `workspace`. Borrowed, so encoding copies each string once,
/// into the JSON.
#[derive(Serialize)]
struct Json<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fill: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sha256: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    transition: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "duration-ms")]
    duration_ms: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    easing: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    angle: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    position: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    feather: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    glow: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<&'a BTreeMap<String, OutputJson>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    workspace: Option<&'a BTreeMap<String, Table>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scheme: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    times: Option<&'a BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant: Option<&'a BTreeMap<String, BTreeMap<String, String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aspects: Option<&'a str>,
}

/// A TOML key as the user would write it in a dotted path: bare when TOML
/// allows, else quoted (JSON's escaping is TOML's for every character a
/// connector name can hold).
fn quoted(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if bare {
        name.to_owned()
    } else {
        serde_json::to_string(name).unwrap_or_else(|_| format!("\"{name}\""))
    }
}

/// Whether `image` is a link (`scheme://...`), not a path: anything with a
/// scheme passes through to scootbg untouched. Paths take precedence only
/// where they cannot be links: an absolute path, or `~`.
fn is_url(image: &str) -> bool {
    !image.starts_with('/') && !image.starts_with('~') && image.contains("://")
}

/// Resolving the section's paths: `~` and `~/...` against `HOME`, a relative
/// path against the config file's directory.
struct Paths<'a> {
    /// The directory the config file is in, made absolute against the
    /// working directory (never through symlinks: a home-manager config is
    /// a link into the Nix store, and a relative image means the directory
    /// the user sees, not the store's). `None` when that cannot be done (an
    /// unreadable working directory), which only matters to a relative path.
    dir: Option<PathBuf>,
    home: Option<&'a OsStr>,
}

impl<'a> Paths<'a> {
    fn new(config_path: &Path, home: Option<&'a OsStr>) -> Self {
        let dir = std::path::absolute(config_path)
            .ok()
            .and_then(|path| path.parent().map(Path::to_owned));
        Self {
            dir,
            home: home.filter(|home| !home.is_empty()),
        }
    }

    fn table(&self, mut table: Table, at: &str) -> Result<Table, String> {
        if let Some(image) = table.image.take() {
            table.image = Some(self.image(&image, at)?);
        }
        Ok(table)
    }

    fn image(&self, image: &str, at: &str) -> Result<String, String> {
        if image.is_empty() {
            return Err(format!("`{at}.image` is empty"));
        }
        // A link, not a file: scootbg downloads and caches it. Passed
        // through untouched (no `~` expansion, no resolution against the
        // config directory); scootbg validates the scheme and the hash.
        if is_url(image) {
            return Ok(image.to_owned());
        }
        let path = self.resolve(image, &format!("{at}.image"))?;
        path.into_os_string()
            .into_string()
            .map_err(|path| format!("`{at}.image` resolves to {path:?}, which is not UTF-8"))
    }

    /// `command`: a bare name stays a name (the spawn searches `PATH`); a
    /// path is resolved like an image.
    fn command(&self, command: &str) -> Result<OsString, String> {
        if command.is_empty() {
            return Err("`wallpaper.command` is empty".to_owned());
        }
        if command.contains('\0') {
            return Err("`wallpaper.command` contains a NUL byte".to_owned());
        }
        if command != "~" && !command.contains('/') {
            return Ok(OsString::from(command));
        }
        Ok(self.resolve(command, "wallpaper.command")?.into_os_string())
    }

    fn resolve(&self, path: &str, key: &str) -> Result<PathBuf, String> {
        let joined = if path == "~" || path.starts_with("~/") {
            let Some(home) = self.home else {
                return Err(format!(
                    "`{key}` starts with `~` but HOME is not set, so it cannot be expanded"
                ));
            };
            let rest = path
                .strip_prefix('~')
                .unwrap_or(path)
                .trim_start_matches('/');
            Path::new(home).join(rest)
        } else if Path::new(path).is_absolute() {
            PathBuf::from(path)
        } else {
            let Some(dir) = &self.dir else {
                return Err(format!(
                    "`{key}` is a relative path, and the config file's directory cannot be \
                     made absolute to resolve it against"
                ));
            };
            dir.join(path)
        };
        // Drops `.` components (`./hills.jpg` reads `/dir/hills.jpg`, not
        // `/dir/./hills.jpg`) and repeated slashes. `..` is kept: resolving
        // it lexically would be wrong across a symlinked directory.
        Ok(joined
            .components()
            .filter(|component| !matches!(component, Component::CurDir))
            .collect())
    }
}

impl<'de> Deserialize<'de> for WallpaperConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(SectionVisitor)
    }
}

struct SectionVisitor;

impl<'de> Visitor<'de> for SectionVisitor {
    type Value = WallpaperConfig;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the [wallpaper] table")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut config = WallpaperConfig::default();
        while let Some(key) = map.next_key::<String>()? {
            if key == TOML_DATETIME {
                map.next_value_seed(Drain::TOP)?;
                return Ok(not_a_table("a date/time"));
            }
            match key.as_str() {
                "command" => {
                    let value = map.next_value::<Text>()?;
                    config.command = value.into_string("wallpaper.command", &mut config.problems);
                }
                "output" => {
                    let outputs = map.next_value::<Outputs>()?;
                    config.problems.extend(outputs.problems);
                    config.outputs = outputs.tables;
                }
                "workspace" => {
                    let workspaces = map.next_value_seed(WorkspaceList { at: "wallpaper" })?;
                    config.problems.extend(workspaces.problems);
                    config.workspaces = workspaces.tables;
                }
                "scheme" => {
                    let value = map.next_value::<Text>()?;
                    config.scheme = value.into_string("wallpaper.scheme", &mut config.problems);
                }
                "aspects" => {
                    let value = map.next_value::<Text>()?;
                    config.aspects = value.into_string("wallpaper.aspects", &mut config.problems);
                }
                "times" => {
                    let times = map.next_value_seed(Leaves {
                        at: "wallpaper.times",
                        keys: TIME_KEYS,
                        problems: &mut config.problems,
                    })?;
                    config.times =
                        times.and_then(|times| check_times(times, &mut config.dropped_times));
                }
                "variant" => {
                    config.variants = map.next_value_seed(VariantList {
                        problems: &mut config.problems,
                    })?;
                }
                _ => {
                    if !read_table_key(
                        &mut map,
                        &key,
                        "wallpaper",
                        &mut config.top,
                        &mut config.problems,
                    )? {
                        map.next_value_seed(Drain::TOP)?;
                        config.problems.push(format!(
                            "unknown key `wallpaper.{}` (expected image, color, mode, fill, \
                             filter, sha256, transition, duration-ms, easing, angle, position, \
                             feather, glow, scheme, times, variant, aspects, output, workspace or \
                             command)",
                            quoted(&key)
                        ));
                    }
                }
            }
        }
        Ok(config)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        Drain::TOP.visit_seq(seq)?;
        Ok(not_a_table("an array"))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(not_a_table("a boolean"))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(not_a_table("a number"))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(not_a_table("a number"))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(not_a_table("a number"))
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(not_a_table("a string"))
    }
}

fn not_a_table(what: &str) -> WallpaperConfig {
    WallpaperConfig {
        problems: vec![format!(
            "`wallpaper` must be a table ([wallpaper]), not {what}"
        )],
        ..WallpaperConfig::default()
    }
}

/// Reads `key` into `table` if it is one of the table keys, returning
/// whether it was. `at` is the table's dotted path, for messages.
fn read_table_key<'de, A: MapAccess<'de>>(
    map: &mut A,
    key: &str,
    at: &str,
    table: &mut Table,
    problems: &mut Vec<String>,
) -> Result<bool, A::Error> {
    let slot = match key {
        "image" => &mut table.image,
        "color" => &mut table.color,
        "mode" => &mut table.mode,
        "fill" => &mut table.fill,
        "filter" => &mut table.filter,
        "sha256" => &mut table.sha256,
        "transition" => &mut table.transition,
        "duration-ms" => &mut table.duration_ms,
        "easing" => &mut table.easing,
        "angle" => &mut table.angle,
        "position" => &mut table.position,
        "feather" => &mut table.feather,
        "glow" => &mut table.glow,
        _ => return Ok(false),
    };
    let value = map.next_value::<Text>()?;
    *slot = value.into_string(&format!("{at}.{key}"), problems);
    Ok(true)
}

/// A value that should be a string: the string, or what it was instead.
enum Text {
    String(String),
    Other(&'static str),
}

impl Text {
    fn into_string(self, key: &str, problems: &mut Vec<String>) -> Option<String> {
        match self {
            Self::String(string) => Some(string),
            Self::Other(what) => {
                problems.push(format!("`{key}` must be a string, not {what}"));
                None
            }
        }
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(TextVisitor)
    }
}

struct TextVisitor;

impl<'de> Visitor<'de> for TextVisitor {
    type Value = Text;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string")
    }

    fn visit_str<E>(self, value: &str) -> Result<Text, E> {
        Ok(Text::String(value.to_owned()))
    }

    fn visit_string<E>(self, value: String) -> Result<Text, E> {
        Ok(Text::String(value))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Text, E> {
        Ok(Text::Other("a boolean"))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Text, E> {
        Ok(Text::Other("a number"))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Text, E> {
        Ok(Text::Other("a number"))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Text, E> {
        Ok(Text::Other("a number"))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Text, A::Error> {
        Drain::TOP.visit_seq(seq)?;
        Ok(Text::Other("an array"))
    }

    // A TOML date or time arrives as a one-entry map too.
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Text, A::Error> {
        let Some(key) = map.next_key::<String>()? else {
            return Ok(Text::Other("a table"));
        };
        let datetime = key == TOML_DATETIME;
        // This map is the skipped value, so its entries are one level in.
        map.next_value_seed(Drain::TOP.deeper::<A::Error>()?)?;
        Drain::TOP.visit_map(map)?;
        Ok(Text::Other(if datetime {
            "a date/time"
        } else {
            "a table"
        }))
    }
}

/// `output`: a table of per-output tables, with its own problems.
struct Outputs {
    tables: Option<BTreeMap<String, OutputConfig>>,
    problems: Vec<String>,
}

impl<'de> Deserialize<'de> for Outputs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(OutputsVisitor)
    }
}

struct OutputsVisitor;

impl OutputsVisitor {
    fn wrong(what: &str) -> Outputs {
        Outputs {
            tables: None,
            problems: vec![format!(
                "`wallpaper.output` must be a table of tables ([wallpaper.output.\"NAME\"]), \
                 not {what}"
            )],
        }
    }
}

impl<'de> Visitor<'de> for OutputsVisitor {
    type Value = Outputs;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a table of per-output tables")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Outputs, A::Error> {
        let mut tables = BTreeMap::new();
        let mut problems = Vec::new();
        while let Some(name) = map.next_key::<String>()? {
            if name == TOML_DATETIME {
                map.next_value_seed(Drain::TOP)?;
                return Ok(Self::wrong("a date/time"));
            }
            let at = format!("wallpaper.output.{}", quoted(&name));
            let table = map.next_value_seed(OutputSeed {
                at: &at,
                problems: &mut problems,
            })?;
            if let Some(table) = table {
                // TOML itself refuses a key given twice, so this never
                // replaces an entry.
                tables.insert(name, table);
            }
        }
        Ok(Outputs {
            tables: Some(tables),
            problems,
        })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Outputs, A::Error> {
        Drain::TOP.visit_seq(seq)?;
        Ok(Self::wrong("an array"))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Outputs, E> {
        Ok(Self::wrong("a boolean"))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Outputs, E> {
        Ok(Self::wrong("a number"))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Outputs, E> {
        Ok(Self::wrong("a number"))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Outputs, E> {
        Ok(Self::wrong("a number"))
    }

    fn visit_str<E>(self, _: &str) -> Result<Outputs, E> {
        Ok(Self::wrong("a string"))
    }
}

/// One `[wallpaper.output."NAME"]` table: `None` (with a problem) when it is
/// not a table at all.
struct OutputSeed<'p> {
    at: &'p str,
    problems: &'p mut Vec<String>,
}

impl<'de> de::DeserializeSeed<'de> for OutputSeed<'_> {
    type Value = Option<OutputConfig>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl OutputSeed<'_> {
    fn wrong(self, what: &str) -> Option<OutputConfig> {
        self.problems
            .push(format!("`{}` must be a table, not {what}", self.at));
        None
    }
}

impl<'de> Visitor<'de> for OutputSeed<'_> {
    type Value = Option<OutputConfig>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a per-output wallpaper table")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut table = Table::default();
        let mut workspaces: Option<BTreeMap<String, Table>> = None;
        let mut workspace_problems = Vec::new();
        while let Some(key) = map.next_key::<String>()? {
            if key == TOML_DATETIME {
                map.next_value_seed(Drain::TOP)?;
                return Ok(self.wrong("a date/time"));
            }
            if key == "workspace" {
                let list = map.next_value_seed(WorkspaceList { at: self.at })?;
                workspace_problems.extend(list.problems);
                workspaces = list.tables;
                continue;
            }
            if !read_table_key(&mut map, &key, self.at, &mut table, self.problems)? {
                map.next_value_seed(Drain::TOP)?;
                self.problems.push(format!(
                    "unknown key `{}.{}` (an output's table takes image, color, mode, fill, \
                     filter, sha256, transition, duration-ms, easing, angle, position, \
                     feather, glow and workspace)",
                    self.at,
                    quoted(&key)
                ));
            }
        }
        self.problems.extend(workspace_problems);
        Ok(Some(OutputConfig { table, workspaces }))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        Drain::TOP.visit_seq(seq)?;
        Ok(self.wrong("an array"))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(self.wrong("a boolean"))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(self.wrong("a string"))
    }
}

/// A `workspace` table of per-workspace tables, with its own problems.
/// `at` is the table holding it (`wallpaper`, or `wallpaper.output.NAME`),
/// for messages.
struct WorkspaceList<'p> {
    at: &'p str,
}

struct Workspaces {
    tables: Option<BTreeMap<String, Table>>,
    problems: Vec<String>,
}

impl<'de> de::DeserializeSeed<'de> for WorkspaceList<'_> {
    type Value = Workspaces;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'p> WorkspaceList<'p> {
    fn table_at(&self, name: &str) -> String {
        format!("{}.workspace.{}", self.at, quoted(name))
    }
}

impl<'de> Visitor<'de> for WorkspaceList<'_> {
    type Value = Workspaces;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a table of per-workspace tables")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut tables = BTreeMap::new();
        let mut problems = Vec::new();
        while let Some(name) = map.next_key::<String>()? {
            if name == TOML_DATETIME {
                map.next_value_seed(Drain::TOP)?;
                return Ok(self.wrong("a date/time"));
            }
            let at = self.table_at(&name);
            let table = map.next_value_seed(WorkspaceSeed {
                at: &at,
                problems: &mut problems,
            })?;
            if let Some(table) = table {
                tables.insert(name, table);
            }
        }
        Ok(Workspaces {
            tables: Some(tables),
            problems,
        })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        Drain::TOP.visit_seq(seq)?;
        Ok(self.wrong("an array"))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(self.wrong("a boolean"))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(self.wrong("a string"))
    }
}

impl<'p> WorkspaceList<'p> {
    fn wrong(self, what: &str) -> Workspaces {
        let expect = if self.at == "wallpaper" {
            "`wallpaper.workspace` must be a table of tables ([wallpaper.workspace.\"NAME\"]), not "
        } else {
            "must be a table of tables"
        };
        // For a nested workspace the full `at` is already in the message
        // through the caller; keep it short but named.
        let message = if self.at == "wallpaper" {
            format!("{expect}{what}")
        } else {
            format!(
                "`{}.workspace` must be a table of tables ([{}.workspace.\"NAME\"]), not {what}",
                self.at, self.at
            )
        };
        Workspaces {
            tables: None,
            problems: vec![message],
        }
    }
}

/// One per-workspace table: `None` (with a problem) when it is not a table
/// at all.
struct WorkspaceSeed<'p> {
    at: &'p str,
    problems: &'p mut Vec<String>,
}

impl<'de> de::DeserializeSeed<'de> for WorkspaceSeed<'_> {
    type Value = Option<Table>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl WorkspaceSeed<'_> {
    fn wrong(self, what: &str) -> Option<Table> {
        self.problems
            .push(format!("`{}` must be a table, not {what}", self.at));
        None
    }
}

impl<'de> Visitor<'de> for WorkspaceSeed<'_> {
    type Value = Option<Table>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a per-workspace wallpaper table")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut table = Table::default();
        while let Some(key) = map.next_key::<String>()? {
            if key == TOML_DATETIME {
                map.next_value_seed(Drain::TOP)?;
                return Ok(self.wrong("a date/time"));
            }
            if !read_table_key(&mut map, &key, self.at, &mut table, self.problems)? {
                map.next_value_seed(Drain::TOP)?;
                self.problems.push(format!(
                    "unknown key `{}.{}` (a workspace's table takes image, color, mode, fill, \
                     filter, sha256, transition, duration-ms, easing, angle, position, \
                     feather and glow)",
                    self.at,
                    quoted(&key)
                ));
            }
        }
        Ok(Some(table))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        Drain::TOP.visit_seq(seq)?;
        Ok(self.wrong("an array"))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(self.wrong("a boolean"))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(self.wrong("a string"))
    }
}

/// Skips a value this section has no use for, building nothing, and
/// refuses one nested more than [`MAX_DRAIN_DEPTH`] levels deep with a
/// deserialize error instead of recursing (see the module doc). The `usize`
/// is how many arrays and tables enclose the value being drained, counted
/// from the value the section skips.
#[derive(Clone, Copy)]
struct Drain(usize);

impl Drain {
    /// A skipped value itself.
    const TOP: Self = Self(0);

    /// The drain for a value one level inside this one, or the error that
    /// ends the parse.
    fn deeper<E: de::Error>(self) -> Result<Self, E> {
        if self.0 >= MAX_DRAIN_DEPTH {
            return Err(E::custom(format!(
                "a value in [wallpaper] nests more than {MAX_DRAIN_DEPTH} levels of arrays \
                 and tables deep"
            )));
        }
        Ok(Self(self.0 + 1))
    }
}

impl<'de> DeserializeSeed<'de> for Drain {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Drain {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any value")
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_i128<E>(self, _: i128) -> Result<(), E> {
        Ok(())
    }

    fn visit_u128<E>(self, _: u128) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }

    fn visit_bytes<E>(self, _: &[u8]) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_none<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self.deeper::<D::Error>()?)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let inner = self.deeper::<A::Error>()?;
        while seq.next_element_seed(inner)?.is_some() {}
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let inner = self.deeper::<A::Error>()?;
        // Keys are strings in TOML: nothing to descend into.
        while map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value_seed(inner)?;
        }
        Ok(())
    }
}

/// A table of string leaves (`[wallpaper.times]`, one
/// `[wallpaper.variant."NAME"]`): the leaves it knows, by name, `None`
/// (with a problem) when it is not a table; each unknown key or value of
/// the wrong type is a problem, as for the other tables.
struct Leaves<'p> {
    at: &'p str,
    keys: &'static [&'static str],
    problems: &'p mut Vec<String>,
}

impl<'de> de::DeserializeSeed<'de> for Leaves<'_> {
    type Value = Option<BTreeMap<String, String>>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl Leaves<'_> {
    fn wrong(self, what: &str) -> Option<BTreeMap<String, String>> {
        self.problems
            .push(format!("`{}` must be a table, not {what}", self.at));
        None
    }
}

impl<'de> Visitor<'de> for Leaves<'_> {
    type Value = Option<BTreeMap<String, String>>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a table of strings")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut leaves = BTreeMap::new();
        while let Some(key) = map.next_key::<String>()? {
            if key == TOML_DATETIME {
                map.next_value_seed(Drain::TOP)?;
                return Ok(self.wrong("a date/time"));
            }
            if !self.keys.contains(&key.as_str()) {
                map.next_value_seed(Drain::TOP)?;
                self.problems.push(format!(
                    "unknown key `{}.{}` (expected {})",
                    self.at,
                    quoted(&key),
                    self.keys.join(", ")
                ));
                continue;
            }
            let value = map.next_value::<Text>()?;
            if let Some(value) = value.into_string(&format!("{}.{key}", self.at), self.problems) {
                leaves.insert(key, value);
            }
        }
        Ok(Some(leaves))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        Drain::TOP.visit_seq(seq)?;
        Ok(self.wrong("an array"))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(self.wrong("a boolean"))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(self.wrong("a string"))
    }
}

/// `variant`: a table of `[wallpaper.variant."NAME"]` tables, `None` (with
/// a problem) when it is not a table.
struct VariantList<'p> {
    problems: &'p mut Vec<String>,
}

type Variants = Option<BTreeMap<String, BTreeMap<String, String>>>;

impl<'de> de::DeserializeSeed<'de> for VariantList<'_> {
    type Value = Variants;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl VariantList<'_> {
    fn wrong(self, what: &str) -> Variants {
        self.problems.push(format!(
            "`wallpaper.variant` must be a table of tables ([wallpaper.variant.\"NAME\"]), not {what}"
        ));
        None
    }
}

impl<'de> Visitor<'de> for VariantList<'_> {
    type Value = Variants;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a table of variant tables")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut tables = BTreeMap::new();
        while let Some(name) = map.next_key::<String>()? {
            if name == TOML_DATETIME {
                map.next_value_seed(Drain::TOP)?;
                return Ok(self.wrong("a date/time"));
            }
            let at = format!("wallpaper.variant.{}", quoted(&name));
            let table = map.next_value_seed(Leaves {
                at: &at,
                keys: VARIANT_KEYS,
                problems: self.problems,
            })?;
            if let Some(table) = table {
                tables.insert(name, table);
            }
        }
        Ok(Some(tables))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        Drain::TOP.visit_seq(seq)?;
        Ok(self.wrong("an array"))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(self.wrong("a boolean"))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(self.wrong("a number"))
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(self.wrong("a string"))
    }
}
