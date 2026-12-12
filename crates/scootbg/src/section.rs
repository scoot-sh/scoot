//! A `[wallpaper]` section from scoot's config, as `scootbg apply-config`
//! takes it: JSON, validated strictly, and fingerprinted over a canonical
//! encoding (https://linear.app/yackey-labs/issue/YAC-399).
//!
//! ```text
//! {"image":"/home/me/hills.jpg","mode":"fill",
//!  "output":{"DP-2":{"color":"#101014"}},
//!  "command":"/nix/store/...-scootbg/bin/scootbg"}
//! ```
//!
//! **The schema.** One object. At the top, the wallpaper for every output:
//! `image` (an absolute path, or an `http(s)` URL, downloaded once and
//! cached: `crate::fetch`) or `color` (`#rrggbb`), never both, with `mode`,
//! `fill` and `filter` for an image only, as `scootbg set` takes them, and
//! `sha256` (64 hex digits, pinning a download's bytes) for a URL image
//! only. Neither is nothing: the compositor's own background. `transition`
//! (`none`, `fade`, `wipe`, `grow`, `bloom`, `curtain`, `dawn` or `dusk`),
//! with `duration-ms` (milliseconds as digits), `easing`, `angle`,
//! `position`, `feather` and `glow` for any kind but `none`, says how the
//! next change through the table arrives, as `scootbg set` takes them;
//! without a `transition` the rest are refused, with an explicit `none`
//! they are ignored. `output` is
//! an object of per-output tables, by connector name, each the same thirteen
//! keys and nothing else, plus an optional `workspace` object of
//! per-workspace tables for that output; an empty one means nothing on that
//! output. `workspace` is an object of per-workspace tables by workspace
//! name, for every output, each the same thirteen keys and nothing else.
//! **Each table stands alone**, as a `scootbg set` does: an output's image
//! does not take the top level's `mode`, a workspace's image does not take
//! its output's or the top level's, and no table's change takes another's
//! `transition`. `command` is scoot's (where to
//! find the binary): accepted, and ignored.
//!
//! A workspace table is the wallpaper while that workspace is active
//! (by name, as `scootbg set --workspace` takes it): `workspace."2"` for
//! every output, `output."DP-1".workspace."2"` for one output alone; where
//! both name one output within one section the per-output table wins (it is
//! applied after the global one); against `set --workspace` the newest change
//! wins, as for every other choice.
//! An
//! empty workspace table is no mapping there (the output's own wallpaper
//! shows): writing one takes a mapping back off, as `scootbg clear
//! --workspace` does. Absent tables leave live mappings alone, as an
//! absent output table does for its output.
//!
//! `aspects` (top level only, beside a file `image`) lists the shapes the
//! image comes in, `"16:9,16:10,21:9,9:16"`: the first is the image's own,
//! each other a file beside it named for its shape (`wallpaper.21x9.webp`,
//! and beside each variant's image, `wallpaper.night.21x9.webp`). Each
//! output draws the file nearest its own shape (`crate::aspect`); a
//! missing one draws the image itself, cover-scaled, with a warning. It
//! changes which file is decoded, never the choice: saved state, `shows`
//! and the per-output and workspace tables are as without it.
//!
//! **Strict.** Anything else is refused, so a typo is an error rather than a
//! setting silently not applied: an unknown key (at either level), a key
//! given twice, a `null` or a value of the wrong type, an array where an
//! object belongs, a relative path (scoot resolves `~/` and relative paths
//! against its config file before sending; scootbg's working directory is
//! not the config's), a URL that is not `http(s)`, a path with a NUL byte or
//! longer than Linux opens (`PATH_MAX`), a URL past [`crate::fetch::MAX_URL`],
//! a malformed color or hash, an unknown mode or filter, an empty
//! output or workspace name, a workspace name past 256 bytes or with a NUL
//! byte, more than [`MAX_OUTPUTS`] outputs, more than
//! [`crate::choices::MAX_WORKSPACES`] workspace mappings in all, or more than
//! [`MAX_SECTION`] bytes of JSON.
//!
//! **The fingerprint** is SHA-256, in lowercase hex, of the canonical
//! encoding: the section re-encoded as compact JSON, table keys in byte
//! order with `output` then `workspace` last at each level that has them,
//! tables sorted by name, strings as given (a color's case included) and
//! escaped the way `serde_json` escapes them, `command` left out, and every
//! other key present in the input present in it (an `output` of `{}` or a
//! `workspace` of `{}` included). So the sender's key order never matters
//! (scoot's tables come from sorted maps), while a change to any value
//! does (`aspects` follows the top-level keys, and only when given, so a section
//! without it fingerprints as it always did), and `command` (a store path that changes with every upgrade under
//! home-manager) never does.

use std::fmt;
use std::path::Path;

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, de::value::MapAccessDeserializer};

use crate::aspect::{self, Candidates};
use crate::color::{Color, ColorError};
use crate::fetch::{Fetch, MAX_URL, is_url};
use crate::image::render::Look;
use crate::image::{Filter, Mode};
use crate::protocol::{DEFAULT_FILL, MAX_REQUEST_LINE, PROTOCOL_VERSION};
use crate::state::Profile;
use crate::state::format::{MAX_OUTPUTS, Pick, Record};
use crate::transition::{self, Kind, Spec};
use crate::variant::{self, MAX_VARIANTS, Scheme, TimeOfDay, Times};

#[cfg(test)]
mod aspect_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod variant_tests;

/// The most JSON a section may be, in bytes: what fits one request line
/// with room for the rest of it. The canonical encoding is never longer
/// than the JSON it came from (it drops whitespace, and escapes nothing a
/// JSON string did not have to escape already).
pub const MAX_SECTION: usize = MAX_REQUEST_LINE - 1024;

/// The longest image path, in bytes: Linux's `PATH_MAX` less its NUL.
pub const MAX_PATH: usize = 4095;

/// A validated section.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    all: Table,
    /// `None` when the section has no `output` key; sorted by name.
    outputs: Option<Vec<(String, OutputTable)>>,
    /// `None` when the section has no `workspace` key; sorted by name.
    workspaces: Option<Vec<(String, Table)>>,
    /// `scheme`, `times` and `variant` as given, for the canonical
    /// encoding.
    variant_raw: VariantRaw,
    /// The variants, when the section has any.
    plan: Option<VariantPlan>,
    /// `aspects` as given, for the canonical encoding.
    aspects_raw: Option<String>,
    /// The files by aspect of each image the section owns, when it has
    /// `aspects`.
    aspects: Option<AspectPlan>,
}

/// A section's aspects (`crate::aspect`): the files by aspect of the base
/// image and of each variant's image, made once when it is parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AspectPlan {
    /// By image path: the base first, then each variant's.
    files: Vec<(String, std::sync::Arc<Candidates>)>,
}

impl AspectPlan {
    /// The files of `image` by aspect, when the section owns it.
    pub fn for_image(&self, image: &str) -> Option<&std::sync::Arc<Candidates>> {
        self.files
            .iter()
            .find(|(path, _)| path == image)
            .map(|(_, candidates)| candidates)
    }
}

/// `scheme`, `times` and `variant` as given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct VariantRaw {
    scheme: Option<String>,
    times: Option<RawTimes>,
    /// Sorted by name as read.
    variant: Option<Vec<(String, RawVariant)>>,
}

/// `times` as given. Field order is the canonical key order (and the
/// order through the day).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTimes {
    #[serde(default, deserialize_with = "present")]
    dawn: Option<String>,
    #[serde(default, deserialize_with = "present")]
    day: Option<String>,
    #[serde(default, deserialize_with = "present")]
    dusk: Option<String>,
    #[serde(default, deserialize_with = "present")]
    night: Option<String>,
}

impl RawTimes {
    fn pairs(&self) -> [(&'static str, Option<&str>); 4] {
        [
            ("dawn", self.dawn.as_deref()),
            ("day", self.day.as_deref()),
            ("dusk", self.dusk.as_deref()),
            ("night", self.night.as_deref()),
        ]
    }
}

/// One variant as given. Field order is the canonical key order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawVariant {
    image: String,
    #[serde(default, deserialize_with = "present")]
    scheme: Option<String>,
    #[serde(default, deserialize_with = "present")]
    time: Option<String>,
}

/// A section's variants, validated: the base image and its look, the
/// look's scheme, the times of day, and each variant.
#[derive(Debug, Clone, PartialEq)]
pub struct VariantPlan {
    base: String,
    look: Look,
    scheme: Option<Scheme>,
    times: Times,
    /// Sorted by name.
    list: Vec<Variant>,
}

/// One variant: a file beside the base, and when it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    name: String,
    image: String,
    time: Option<TimeOfDay>,
    scheme: Option<Scheme>,
}

impl Variant {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn image(&self) -> &str {
        &self.image
    }
}

impl VariantPlan {
    /// The top-level image: what shows when no variant matches.
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The top-level look, which every variant shows with.
    pub fn look(&self) -> Look {
        self.look
    }

    pub fn times(&self) -> &Times {
        &self.times
    }

    pub fn list(&self) -> &[Variant] {
        &self.list
    }

    /// Whether a variant names a time of day: only then is the clock
    /// watched.
    pub fn timed(&self) -> bool {
        self.list.iter().any(|variant| variant.time.is_some())
    }

    /// The variant that shows at `time` (unknown when `None`), by the
    /// shared rule ([`variant::select`]); `None` is the base.
    pub fn select(&self, time: Option<TimeOfDay>) -> Option<&Variant> {
        let now = variant::Conditions {
            scheme: self.scheme.map(Scheme::as_str),
            time: time.map(TimeOfDay::as_str),
            season: None,
        };
        let index = variant::select(
            self.list.iter().map(|v| variant::Conditions {
                scheme: v.scheme.map(Scheme::as_str),
                time: v.time.map(TimeOfDay::as_str),
                season: None,
            }),
            now,
        )?;
        self.list.get(index)
    }

    /// Whether `path` is one of the plan's images, the base or a variant.
    pub fn owns(&self, path: &str) -> bool {
        self.base == path || self.list.iter().any(|variant| variant.image == path)
    }
}

/// One per-output table: the wallpaper for that output, and the workspace
/// wallpapers for that output alone.
#[derive(Debug, Clone, PartialEq)]
struct OutputTable {
    base: Table,
    /// `None` when the output has no `workspace` key; sorted by name.
    workspaces: Option<Vec<(String, Table)>>,
}

/// One table: the strings as given, for the canonical encoding, and what
/// they mean.
#[derive(Debug, Clone, PartialEq)]
struct Table {
    raw: Raw,
    pick: Chosen,
    transition: Spec,
}

/// What one table chooses, validated but not yet resolved: a URL becomes
/// its cache file only in [`Section::record`], once the cache directory is
/// known (resolving it at parse time would freeze one machine's
/// `XDG_CACHE_HOME` into the choice).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Chosen {
    Clear,
    Color(Color),
    Image { source: ImageSource, look: Look },
}

/// Where a chosen image comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ImageSource {
    Path(String),
    Url {
        url: String,
        sha256: Option<[u8; 32]>,
    },
}

impl Chosen {
    /// Resolves the choice into a [`Pick`]: a URL into its file in
    /// `cache`.
    fn record(&self, cache: &Path) -> Pick {
        match self {
            Self::Clear => Pick::Clear,
            Self::Color(color) => Pick::Color(*color),
            Self::Image { source, look } => match source {
                ImageSource::Path(path) => Pick::Image {
                    path: path.clone(),
                    look: *look,
                    fetch: None,
                },
                ImageSource::Url { url, sha256 } => Pick::Image {
                    path: crate::fetch::cached_path(cache, url)
                        .to_string_lossy()
                        .into_owned(),
                    look: *look,
                    fetch: Some(Fetch {
                        url: url.clone(),
                        sha256: *sha256,
                    }),
                },
            },
        }
    }
}

/// A table's keys as given. Field order is the canonical key order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[serde(default, deserialize_with = "present")]
    angle: Option<String>,
    #[serde(default, deserialize_with = "present")]
    color: Option<String>,
    #[serde(default, deserialize_with = "present", rename = "duration-ms")]
    duration_ms: Option<String>,
    #[serde(default, deserialize_with = "present")]
    easing: Option<String>,
    #[serde(default, deserialize_with = "present")]
    feather: Option<String>,
    #[serde(default, deserialize_with = "present")]
    fill: Option<String>,
    #[serde(default, deserialize_with = "present")]
    filter: Option<String>,
    #[serde(default, deserialize_with = "present")]
    glow: Option<String>,
    #[serde(default, deserialize_with = "present")]
    image: Option<String>,
    #[serde(default, deserialize_with = "present")]
    mode: Option<String>,
    #[serde(default, deserialize_with = "present")]
    position: Option<String>,
    #[serde(default, deserialize_with = "present")]
    sha256: Option<String>,
    #[serde(default, deserialize_with = "present")]
    transition: Option<String>,
}

/// The top level as given: a table's keys, `output` and `command`.
/// (Spelled out rather than `#[serde(flatten)]`, which does not work with
/// `deny_unknown_fields`.)
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSection {
    #[serde(default, deserialize_with = "present")]
    angle: Option<String>,
    #[serde(default, deserialize_with = "present")]
    color: Option<String>,
    #[serde(default, deserialize_with = "present", rename = "duration-ms")]
    duration_ms: Option<String>,
    #[serde(default, deserialize_with = "present")]
    easing: Option<String>,
    #[serde(default, deserialize_with = "present")]
    feather: Option<String>,
    #[serde(default, deserialize_with = "present")]
    fill: Option<String>,
    #[serde(default, deserialize_with = "present")]
    filter: Option<String>,
    #[serde(default, deserialize_with = "present")]
    glow: Option<String>,
    #[serde(default, deserialize_with = "present")]
    image: Option<String>,
    #[serde(default, deserialize_with = "present")]
    mode: Option<String>,
    #[serde(default, deserialize_with = "present")]
    position: Option<String>,
    #[serde(default, deserialize_with = "present")]
    sha256: Option<String>,
    #[serde(default, deserialize_with = "present")]
    transition: Option<String>,
    #[serde(default, deserialize_with = "outputs")]
    output: Option<Vec<(String, RawOutput)>>,
    #[serde(default, deserialize_with = "workspaces")]
    workspace: Option<Vec<(String, Raw)>>,
    #[serde(default, deserialize_with = "present")]
    scheme: Option<String>,
    #[serde(default, deserialize_with = "times")]
    times: Option<RawTimes>,
    #[serde(default, deserialize_with = "variants")]
    variant: Option<Vec<(String, RawVariant)>>,
    #[serde(default, deserialize_with = "present")]
    aspects: Option<String>,
    /// scoot's; accepted and ignored (never part of the fingerprint).
    #[serde(default, deserialize_with = "present", rename = "command")]
    _command: Option<String>,
}

/// One per-output table as given: a table's keys, plus `workspace`.
/// (Spelled out rather than `#[serde(flatten)]`, which does not work with
/// `deny_unknown_fields`.)
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutput {
    #[serde(default, deserialize_with = "present")]
    angle: Option<String>,
    #[serde(default, deserialize_with = "present")]
    color: Option<String>,
    #[serde(default, deserialize_with = "present", rename = "duration-ms")]
    duration_ms: Option<String>,
    #[serde(default, deserialize_with = "present")]
    easing: Option<String>,
    #[serde(default, deserialize_with = "present")]
    feather: Option<String>,
    #[serde(default, deserialize_with = "present")]
    fill: Option<String>,
    #[serde(default, deserialize_with = "present")]
    filter: Option<String>,
    #[serde(default, deserialize_with = "present")]
    glow: Option<String>,
    #[serde(default, deserialize_with = "present")]
    image: Option<String>,
    #[serde(default, deserialize_with = "present")]
    mode: Option<String>,
    #[serde(default, deserialize_with = "present")]
    position: Option<String>,
    #[serde(default, deserialize_with = "present")]
    sha256: Option<String>,
    #[serde(default, deserialize_with = "present")]
    transition: Option<String>,
    #[serde(default, deserialize_with = "workspaces")]
    workspace: Option<Vec<(String, Raw)>>,
}

/// A string that is there: `null` is refused, not read as absent (only a
/// missing key is absent, through `#[serde(default)]`).
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}

/// `times`: an object of times of day.
fn times<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<RawTimes>, D::Error> {
    Object::<RawTimes>::deserialize(deserializer).map(|Object(times)| Some(times))
}

/// Whether `name` is a variant's name, as the look format takes it: a
/// lowercase letter, then up to 31 lowercase letters, digits or hyphens.
pub fn is_variant_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes.len() <= 32
        && bytes
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `variant`: an object of variants, by name, kept sorted by name as read.
/// A name given twice, one that is not a variant name, or more than
/// [`MAX_VARIANTS`] is refused, the last as soon as it is seen.
fn variants<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<(String, RawVariant)>>, D::Error> {
    struct Variants;
    impl<'de> Visitor<'de> for Variants {
        type Value = Vec<(String, RawVariant)>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object of wallpaper variants, by name")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut list: Vec<(String, RawVariant)> = Vec::new();
            while let Some(name) = map.next_key::<String>()? {
                if !is_variant_name(&name) {
                    return Err(de::Error::custom(format_args!(
                        "{name:?} is not a variant name: a lowercase letter, then up to 31 \
                         lowercase letters, digits or hyphens"
                    )));
                }
                let Err(at) = list.binary_search_by(|(n, _)| n.as_str().cmp(&name)) else {
                    return Err(de::Error::custom(format_args!(
                        "variant {name:?} is given twice"
                    )));
                };
                if list.len() == MAX_VARIANTS {
                    return Err(de::Error::custom(format_args!(
                        "more than {MAX_VARIANTS} variants; at most {MAX_VARIANTS} are taken"
                    )));
                }
                let Object(variant) = map.next_value::<Object<RawVariant>>()?;
                list.insert(at, (name, variant));
            }
            Ok(list)
        }
    }
    deserializer.deserialize_map(Variants).map(Some)
}

/// `T` from a JSON object and nothing else: a derived `Deserialize` would
/// also read a struct from an array (`["/a.png"]`).
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Only<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Only<T> {
            type Value = Object<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }
        deserializer.deserialize_map(Only(std::marker::PhantomData))
    }
}

/// `workspace`: an object of per-workspace tables, by workspace name, kept
/// sorted by name as read. A name given twice, an empty name, one past
/// [`crate::choices::MAX_WORKSPACE_NAME`] bytes or with a NUL byte, or more
/// than [`crate::choices::MAX_WORKSPACES`] names is refused, the last as
/// soon as it is seen, so the work stays bounded.
fn workspaces<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<(String, Raw)>>, D::Error> {
    struct Tables;
    impl<'de> Visitor<'de> for Tables {
        type Value = Vec<(String, Raw)>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object of per-workspace tables, by workspace name")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut tables: Vec<(String, Raw)> = Vec::new();
            while let Some(name) = map.next_key::<String>()? {
                if name.is_empty() {
                    return Err(de::Error::custom("a workspace name is empty"));
                }
                if name.len() > crate::choices::MAX_WORKSPACE_NAME {
                    return Err(de::Error::custom(format_args!(
                        "the workspace name {name:?} is past {} bytes",
                        crate::choices::MAX_WORKSPACE_NAME,
                    )));
                }
                if name.contains('\0') {
                    return Err(de::Error::custom(format_args!(
                        "the workspace name {name:?} has a NUL byte"
                    )));
                }
                let Err(at) = tables.binary_search_by(|(n, _)| n.as_str().cmp(&name)) else {
                    return Err(de::Error::custom(format_args!(
                        "workspace {name:?} is given twice"
                    )));
                };
                if tables.len() == crate::choices::MAX_WORKSPACES {
                    return Err(de::Error::custom(format_args!(
                        "more than {} workspace mappings",
                        crate::choices::MAX_WORKSPACES,
                    )));
                }
                let Object(table) = map.next_value::<Object<Raw>>()?;
                tables.insert(at, (name, table));
            }
            Ok(tables)
        }
    }
    deserializer.deserialize_map(Tables).map(Some)
}

/// `output`: an object of per-output tables, by connector name, kept sorted
/// by name as read. Each output table is [`RawOutput`]: the thirteen keys plus
/// an optional nested `workspace` object. A name given twice, an empty name,
/// or more than [`MAX_OUTPUTS`] names is refused, as for [`workspaces`].
fn outputs<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<(String, RawOutput)>>, D::Error> {
    struct OutputTables;
    impl<'de> Visitor<'de> for OutputTables {
        type Value = Vec<(String, RawOutput)>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object of per-output tables, by connector name")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut tables: Vec<(String, RawOutput)> = Vec::new();
            while let Some(name) = map.next_key::<String>()? {
                if name.is_empty() {
                    return Err(de::Error::custom("an output name is empty"));
                }
                let Err(at) = tables.binary_search_by(|(n, _)| n.as_str().cmp(&name)) else {
                    return Err(de::Error::custom(format_args!(
                        "output {name:?} is given twice"
                    )));
                };
                if tables.len() == MAX_OUTPUTS {
                    return Err(de::Error::custom(format_args!(
                        "more than {MAX_OUTPUTS} outputs"
                    )));
                }
                let Object(table) = map.next_value::<Object<RawOutput>>()?;
                tables.insert(at, (name, table));
            }
            Ok(tables)
        }
    }
    deserializer.deserialize_map(OutputTables).map(Some)
}

/// Why a section was refused, past what JSON parsing itself says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionError {
    /// Over [`MAX_SECTION`] bytes.
    TooLarge(usize),
    /// Not JSON, or not this schema (serde's message).
    Json(String),
    /// A table with an `image` and a `color`.
    Both(At),
    /// `mode`, `fill` or `filter` in a table without an `image`.
    ImageOnly(At, &'static str),
    RelativePath(At, String),
    PathNul(At),
    PathTooLong(At, usize),
    Color {
        at: At,
        key: &'static str,
        text: String,
        error: ColorError,
    },
    Mode(At, String),
    Filter(At, String),
    /// A `sha256` that is not 64 hex digits.
    Sha(At, String),
    /// A `transition` that is not one.
    TransitionKind(At, String),
    /// An `easing` that is not one.
    TransitionEasing(At, String),
    /// A `duration-ms` that is not milliseconds as digits.
    TransitionDuration(At, String),
    /// An `angle` that is not degrees as a number.
    TransitionAngle(At, String),
    /// A `position` that is not two fractions as `X,Y`.
    TransitionPosition(At, String),
    /// A `feather` that is not pixels as digits.
    TransitionFeather(At, String),
    /// A transition parameter (`duration-ms`, `easing`, `angle`,
    /// `position`, `feather` or `glow`) without a `transition`.
    TransitionOnly(At, String),
    /// A `sha256` with a file: it pins a download. (With a color it is
    /// the generic image-only refusal, like `mode`.)
    ShaImageOnly(At),
    /// An image URL that is not `http(s)`.
    Scheme(At, String),
    /// A URL past [`crate::fetch::MAX_URL`].
    UrlTooLong(At, usize),
    /// A URL with a NUL byte.
    UrlNul(At),
    /// More than [`crate::choices::MAX_WORKSPACES`] workspace mappings in
    /// all (every output's plus each output's own).
    TooManyWorkspaces(usize),
    /// A `scheme` that is not `dark` or `light`.
    LookScheme(String),
    /// `times` that are not times of day in order.
    Times(variant::TimesError),
    /// `variant` without a file `image` at the top level for its base.
    VariantBase,
    /// One variant, by name, and what is wrong with it.
    Variant(String, String),
    /// `aspects` that are not a list of aspects.
    Aspects(aspect::AspectError),
    /// `aspects` without a file `image` at the top level.
    AspectBase,
}

/// Which table, for a message: the top level, an output's, a workspace's
/// for every output, or a workspace's for one output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct At {
    output: Option<String>,
    workspace: Option<String>,
}

impl At {
    fn top() -> Self {
        Self {
            output: None,
            workspace: None,
        }
    }

    fn output(name: String) -> Self {
        Self {
            output: Some(name),
            workspace: None,
        }
    }

    fn workspace(output: Option<String>, workspace: String) -> Self {
        Self {
            output,
            workspace: Some(workspace),
        }
    }
}

impl fmt::Display for At {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.output, &self.workspace) {
            (None, None) => f.write_str("[wallpaper]"),
            (Some(name), None) => write!(f, "[wallpaper.output.{name:?}]"),
            (None, Some(workspace)) => write!(f, "[wallpaper.workspace.{workspace:?}]"),
            (Some(name), Some(workspace)) => {
                write!(f, "[wallpaper.output.{name:?}.workspace.{workspace:?}]")
            }
        }
    }
}

impl fmt::Display for SectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge(len) => write!(
                f,
                "the section is {len} bytes of JSON; at most {MAX_SECTION} are taken"
            ),
            Self::Json(message) => write!(f, "{message}"),
            Self::Both(at) => write!(f, "{at}: `image` or `color`, not both"),
            Self::ImageOnly(at, key) => {
                write!(f, "{at}: `{key}` applies to an `image`, and there is none")
            }
            Self::RelativePath(at, path) => write!(
                f,
                "{at}: the image path {path:?} is not absolute (scoot makes `~/` and \
                 relative paths absolute before it runs apply-config)"
            ),
            Self::PathNul(at) => write!(f, "{at}: the image path has a NUL byte"),
            Self::PathTooLong(at, len) => write!(
                f,
                "{at}: the image path is {len} bytes, longer than Linux opens ({MAX_PATH})"
            ),
            Self::Color {
                at,
                key,
                text,
                error,
            } => write!(f, "{at}: `{key}` {text:?}: {error}"),
            Self::Mode(at, mode) => write!(
                f,
                "{at}: unknown mode {mode:?}: fill, fit, stretch, center or tile"
            ),
            Self::Filter(at, filter) => write!(
                f,
                "{at}: unknown filter {filter:?}: lanczos3, catmull-rom, bilinear or nearest"
            ),
            Self::Sha(at, text) => write!(
                f,
                "{at}: the sha256 {text:?} is not 64 hex digits (as `sha256sum` prints)"
            ),
            Self::TransitionKind(at, text) => write!(
                f,
                "{at}: unknown transition {text:?}: none, fade, wipe, grow, bloom, curtain, \
                 dawn or dusk"
            ),
            Self::TransitionEasing(at, text) => write!(
                f,
                "{at}: unknown easing {text:?}: linear, ease-in, ease-out, ease-in-out or smooth"
            ),
            Self::TransitionDuration(at, text) => write!(
                f,
                "{at}: bad duration-ms {text:?}: milliseconds as digits, 0 to {}",
                transition::MAX_DURATION_MS
            ),
            Self::TransitionAngle(at, text) => {
                write!(f, "{at}: bad angle {text:?}: degrees as a number")
            }
            Self::TransitionPosition(at, text) => write!(
                f,
                "{at}: bad position {text:?}: two fractions of the width and height as `X,Y`"
            ),
            Self::TransitionFeather(at, text) => write!(
                f,
                "{at}: bad feather {text:?}: pixels as digits, 0 to {} (0 is a hard edge)",
                transition::MAX_FEATHER_PX
            ),
            Self::TransitionOnly(at, key) => write!(
                f,
                "{at}: `{key}` applies to a transition, and there is none"
            ),
            Self::ShaImageOnly(at) => write!(
                f,
                "{at}: `sha256` pins a downloaded image, and this one is not a URL"
            ),
            Self::Scheme(at, url) => {
                let scheme = url.split("://").next().unwrap_or_default();
                if scheme == "file" {
                    write!(
                        f,
                        "{at}: the image {url:?} is a `file://` URL: give the path itself \
                         (it starts with `/`)"
                    )
                } else {
                    write!(
                        f,
                        "{at}: the image URL scheme {scheme:?} is not fetched (`http` and \
                         `https` are)"
                    )
                }
            }
            Self::UrlTooLong(at, len) => write!(
                f,
                "{at}: the image URL is {len} bytes, longer than the {} taken",
                crate::fetch::MAX_URL
            ),
            Self::UrlNul(at) => write!(f, "{at}: the image URL has a NUL byte"),
            Self::TooManyWorkspaces(count) => write!(
                f,
                "the section names {count} workspace wallpapers; at most {} are taken",
                crate::choices::MAX_WORKSPACES,
            ),
            Self::LookScheme(text) => {
                write!(f, "[wallpaper]: unknown `scheme` {text:?}: dark or light")
            }
            Self::Times(error) => write!(f, "[wallpaper]: {error}"),
            Self::VariantBase => f.write_str(
                "[wallpaper]: `variant` needs a file `image` at the top level, the base the \
                 variants stand in for",
            ),
            Self::Variant(name, why) => write!(f, "[wallpaper]: variant {name:?}: {why}"),
            Self::Aspects(error) => write!(f, "[wallpaper]: {error}"),
            Self::AspectBase => f.write_str(
                "[wallpaper]: `aspects` needs a file `image` at the top level: each aspect is \
                 a file beside it",
            ),
        }
    }
}

impl std::error::Error for SectionError {}

impl Section {
    /// Parses and validates `json`, a whole section.
    pub fn parse(json: &[u8]) -> Result<Self, SectionError> {
        if json.len() > MAX_SECTION {
            return Err(SectionError::TooLarge(json.len()));
        }
        serde_json::from_slice::<Self>(json).map_err(|error| SectionError::Json(error.to_string()))
    }

    fn validate(raw: RawSection) -> Result<Self, SectionError> {
        let table = Raw {
            angle: raw.angle,
            color: raw.color,
            duration_ms: raw.duration_ms,
            easing: raw.easing,
            feather: raw.feather,
            fill: raw.fill,
            filter: raw.filter,
            glow: raw.glow,
            image: raw.image,
            mode: raw.mode,
            position: raw.position,
            sha256: raw.sha256,
            transition: raw.transition,
        };
        let all = Table::validate(table, At::top())?;
        let variant_raw = VariantRaw {
            scheme: raw.scheme,
            times: raw.times,
            variant: raw.variant,
        };
        let plan = variant_plan(&all, &variant_raw)?;
        let aspects = aspect_plan(&all, plan.as_ref(), raw.aspects.as_deref())?;
        let outputs = match raw.output {
            None => None,
            // Sorted by name as read (`outputs`).
            Some(tables) => {
                let mut valid = Vec::with_capacity(tables.len());
                for (name, table) in tables {
                    let at = At::output(name.clone());
                    let base = Table::validate(
                        Raw {
                            angle: table.angle,
                            color: table.color,
                            duration_ms: table.duration_ms,
                            easing: table.easing,
                            feather: table.feather,
                            fill: table.fill,
                            filter: table.filter,
                            glow: table.glow,
                            image: table.image,
                            mode: table.mode,
                            position: table.position,
                            sha256: table.sha256,
                            transition: table.transition,
                        },
                        at,
                    )?;
                    let nested = match table.workspace {
                        None => None,
                        Some(tables) => {
                            let mut valid = Vec::with_capacity(tables.len());
                            for (workspace, table) in tables {
                                let table = Table::validate(
                                    table,
                                    At::workspace(Some(name.clone()), workspace.clone()),
                                )?;
                                valid.push((workspace, table));
                            }
                            Some(valid)
                        }
                    };
                    valid.push((
                        name,
                        OutputTable {
                            base,
                            workspaces: nested,
                        },
                    ));
                }
                Some(valid)
            }
        };
        let workspaces = match raw.workspace {
            None => None,
            Some(tables) => {
                let mut valid = Vec::with_capacity(tables.len());
                for (workspace, table) in tables {
                    let table = Table::validate(table, At::workspace(None, workspace.clone()))?;
                    valid.push((workspace, table));
                }
                Some(valid)
            }
        };
        let count = workspaces.as_ref().map_or(0, Vec::len)
            + outputs.as_ref().map_or(0, |tables| {
                tables
                    .iter()
                    .map(|(_, table)| table.workspaces.as_ref().map_or(0, Vec::len))
                    .sum::<usize>()
            });
        if count > crate::choices::MAX_WORKSPACES {
            return Err(SectionError::TooManyWorkspaces(count));
        }
        Ok(Self {
            all,
            outputs,
            workspaces,
            variant_raw,
            plan,
            aspects_raw: raw.aspects,
            aspects,
        })
    }

    /// The canonical encoding (see the module docs).
    pub fn canonical(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push('{');
        let mut first = true;
        self.all.raw.encode(&mut out, &mut first);
        self.variant_raw.encode(&mut out, &mut first);
        if let Some(aspects) = &self.aspects_raw {
            key(&mut out, &mut first, "aspects");
            string(&mut out, aspects);
        }
        if let Some(outputs) = &self.outputs {
            key(&mut out, &mut first, "output");
            out.push('{');
            let mut first_output = true;
            for (name, table) in outputs {
                key(&mut out, &mut first_output, name);
                out.push('{');
                let mut first_key = true;
                table.base.raw.encode(&mut out, &mut first_key);
                if let Some(workspaces) = &table.workspaces {
                    key(&mut out, &mut first_key, "workspace");
                    out.push('{');
                    let mut first_workspace = true;
                    for (workspace, table) in workspaces {
                        key(&mut out, &mut first_workspace, workspace);
                        out.push('{');
                        let mut first_table_key = true;
                        table.raw.encode(&mut out, &mut first_table_key);
                        out.push('}');
                    }
                    out.push('}');
                }
                out.push('}');
            }
            out.push('}');
        }
        if let Some(workspaces) = &self.workspaces {
            key(&mut out, &mut first, "workspace");
            out.push('{');
            let mut first_workspace = true;
            for (workspace, table) in workspaces {
                key(&mut out, &mut first_workspace, workspace);
                out.push('{');
                let mut first_key = true;
                table.raw.encode(&mut out, &mut first_key);
                out.push('}');
            }
            out.push('}');
        }
        out.push('}');
        out
    }

    /// The fingerprint: SHA-256 of [`Section::canonical`], in hex.
    pub fn fingerprint(&self) -> String {
        crate::sha256::hex(self.canonical().as_bytes())
    }

    /// Nothing to show anywhere: no `image` or `color` at the top, no
    /// per-output table, and no per-workspace table (`{}`, or only
    /// `command`).
    pub fn is_empty(&self) -> bool {
        self.all.pick == Chosen::Clear
            && self.outputs.as_ref().is_none_or(Vec::is_empty)
            && self.workspaces.as_ref().is_none_or(Vec::is_empty)
    }

    /// The transition the table for `output` asks the next change through
    /// it to arrive with (the top level's for `None`): `none` when it names
    /// none. An output with no table of its own follows the top level, as
    /// for the wallpaper itself; a table with no transition key animates
    /// nothing, even when the top level names one.
    pub fn transition(&self, output: Option<&str>) -> Spec {
        match output {
            None => self.all.transition,
            Some(name) => self
                .outputs
                .as_ref()
                .and_then(|tables| tables.iter().find(|(n, _)| n == name))
                .map(|(_, table)| table.base.transition)
                .unwrap_or(self.all.transition),
        }
    }

    /// The longest transition any of its tables animates through, in
    /// milliseconds (0 when none animates): how much longer than a plain
    /// change its reply may take, since the reply waits for the last frame.
    pub fn longest_transition_ms(&self) -> u32 {
        let mut tables: Vec<&Table> = vec![&self.all];
        for (_, output) in self.outputs.iter().flatten() {
            tables.push(&output.base);
            tables.extend(output.workspaces.iter().flatten().map(|(_, table)| table));
        }
        tables.extend(self.workspaces.iter().flatten().map(|(_, table)| table));
        tables
            .into_iter()
            .filter(|table| !table.transition.is_instant())
            .map(|table| table.transition.duration_ms)
            .max()
            .unwrap_or(0)
    }

    /// What it chooses, as the state file would record it: the choice for
    /// every output (nothing, when it names none), then each output's, then
    /// each workspace mapping (every output's, then each output's own).
    /// `cache` turns a URL into its file; a file choice needs no cache.
    /// Each table stands alone, as parsed: a workspace table never takes
    /// another table's look or transition.
    #[cfg(test)]
    pub fn record(&self, cache: &Path) -> Record {
        self.record_choosing(cache, None)
    }

    /// [`Section::record`] with `variant`, a variant's image, in place of
    /// the top-level image (`None`: the base). The look is the top level's.
    pub fn record_choosing(&self, cache: &Path, variant: Option<&str>) -> Record {
        let mut workspaces = Vec::new();
        for (workspace, table) in self.workspaces.iter().flatten() {
            workspaces.push((
                None,
                workspace.clone(),
                table.pick.record(cache),
                table.transition,
            ));
        }
        for (output, table) in self.outputs.iter().flatten() {
            for (workspace, table) in table.workspaces.iter().flatten() {
                workspaces.push((
                    Some(output.clone()),
                    workspace.clone(),
                    table.pick.record(cache),
                    table.transition,
                ));
            }
        }
        Record {
            profile: None,
            fingerprint: None,
            all: Some(match (variant, self.all.pick.record(cache)) {
                (Some(image), Pick::Image { look, .. }) => Pick::Image {
                    path: image.to_owned(),
                    look,
                    fetch: None,
                },
                (_, pick) => pick,
            }),
            named: self
                .outputs
                .iter()
                .flatten()
                .map(|(name, table)| (name.clone(), table.base.pick.record(cache)))
                .collect(),
            workspaces,
        }
    }

    /// The section's variants, if it has any.
    pub fn variants(&self) -> Option<&VariantPlan> {
        self.plan.as_ref()
    }

    /// The section's aspects, if it has `aspects`.
    pub fn aspects(&self) -> Option<&AspectPlan> {
        self.aspects.as_ref()
    }

    /// The `apply-config` request line for `profile`, newline included.
    pub fn request_line(&self, profile: &Profile) -> String {
        let mut line = String::with_capacity(128);
        line.push_str("{\"protocol\":");
        line.push_str(&PROTOCOL_VERSION.to_string());
        line.push_str(",\"type\":\"apply-config\",\"profile\":");
        string(&mut line, profile.as_str());
        line.push_str(",\"config\":");
        line.push_str(&self.canonical());
        line.push_str("}\n");
        line
    }
}

impl<'de> Deserialize<'de> for Section {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Object(raw) = Object::<RawSection>::deserialize(deserializer)?;
        Self::validate(raw).map_err(de::Error::custom)
    }
}

impl Table {
    fn validate(raw: Raw, at: At) -> Result<Self, SectionError> {
        let transition = parse_transition(&raw, &at)?;
        let pick = match (&raw.image, &raw.color) {
            (Some(_), Some(_)) => return Err(SectionError::Both(at)),
            (None, color) => {
                for (key, given) in [
                    ("mode", &raw.mode),
                    ("fill", &raw.fill),
                    ("filter", &raw.filter),
                    ("sha256", &raw.sha256),
                ] {
                    if given.is_some() {
                        return Err(SectionError::ImageOnly(at, key));
                    }
                }
                match color {
                    None => Chosen::Clear,
                    Some(text) => Chosen::Color(parse_color(&at, "color", text)?),
                }
            }
            (Some(image), None) => {
                let look = parse_look(&raw, &at)?;
                let source = if is_url(image) {
                    if image.contains('\0') {
                        return Err(SectionError::UrlNul(at));
                    }
                    if image.len() > MAX_URL {
                        return Err(SectionError::UrlTooLong(at, image.len()));
                    }
                    let sha256 = match &raw.sha256 {
                        None => None,
                        Some(text) => Some(
                            crate::fetch::parse_sha256(text)
                                .map_err(|_| SectionError::Sha(at.clone(), text.clone()))?,
                        ),
                    };
                    ImageSource::Url {
                        url: image.clone(),
                        sha256,
                    }
                } else {
                    if image.contains("://") {
                        return Err(SectionError::Scheme(at, image.clone()));
                    }
                    if raw.sha256.is_some() {
                        return Err(SectionError::ShaImageOnly(at));
                    }
                    if !image.starts_with('/') {
                        return Err(SectionError::RelativePath(at, image.clone()));
                    }
                    if image.contains('\0') {
                        return Err(SectionError::PathNul(at));
                    }
                    if image.len() > MAX_PATH {
                        return Err(SectionError::PathTooLong(at, image.len()));
                    }
                    ImageSource::Path(image.clone())
                };
                Chosen::Image { source, look }
            }
        };
        Ok(Self {
            raw,
            pick,
            transition,
        })
    }
}

impl Raw {
    /// Appends the keys given, in canonical order, each preceded by a
    /// comma unless `first`.
    fn encode(&self, out: &mut String, first: &mut bool) {
        for (name, value) in [
            ("angle", &self.angle),
            ("color", &self.color),
            ("duration-ms", &self.duration_ms),
            ("easing", &self.easing),
            ("feather", &self.feather),
            ("fill", &self.fill),
            ("filter", &self.filter),
            ("glow", &self.glow),
            ("image", &self.image),
            ("mode", &self.mode),
            ("position", &self.position),
            ("sha256", &self.sha256),
            ("transition", &self.transition),
        ] {
            if let Some(value) = value {
                key(out, first, name);
                string(out, value);
            }
        }
    }
}

/// `transition`, `duration-ms`, `easing`, `angle`, `position`, `feather`
/// and `glow` as a [`Spec`]: what the next change through the table
/// arrives with.
fn parse_transition(raw: &Raw, at: &At) -> Result<Spec, SectionError> {
    use crate::transition::ParseError;
    let kind = match &raw.transition {
        None => None,
        Some(name) => Some(
            Kind::from_name(name)
                .ok_or_else(|| SectionError::TransitionKind(at.clone(), name.clone()))?,
        ),
    };
    transition::assemble(
        kind,
        raw.duration_ms.as_deref(),
        raw.easing.as_deref(),
        raw.angle.as_deref(),
        raw.position.as_deref(),
        raw.feather.as_deref(),
        raw.glow.as_deref(),
        str::to_owned,
    )
    .map_err(|error| match error {
        ParseError::Orphan(key) => SectionError::TransitionOnly(at.clone(), key),
        ParseError::UnknownKind(text) => SectionError::TransitionKind(at.clone(), text),
        ParseError::UnknownEasing(text) => SectionError::TransitionEasing(at.clone(), text),
        ParseError::BadDuration(text) => SectionError::TransitionDuration(at.clone(), text),
        ParseError::BadAngle(text) => SectionError::TransitionAngle(at.clone(), text),
        ParseError::BadPosition(text) => SectionError::TransitionPosition(at.clone(), text),
        ParseError::BadFeather(text) => SectionError::TransitionFeather(at.clone(), text),
        ParseError::BadGlow(text, error) => SectionError::Color {
            at: at.clone(),
            key: "glow",
            text,
            error,
        },
    })
}

/// `mode`, `fill` and `filter` as a [`Look`].
fn parse_look(raw: &Raw, at: &At) -> Result<Look, SectionError> {
    let mode = match &raw.mode {
        None => Mode::default(),
        Some(name) => {
            Mode::from_name(name).ok_or_else(|| SectionError::Mode(at.clone(), name.clone()))?
        }
    };
    let filter = match &raw.filter {
        None => Filter::default(),
        Some(name) => {
            Filter::from_name(name).ok_or_else(|| SectionError::Filter(at.clone(), name.clone()))?
        }
    };
    let fill = match &raw.fill {
        None => DEFAULT_FILL,
        Some(text) => parse_color(at, "fill", text)?,
    };
    Ok(Look { mode, fill, filter })
}

fn parse_color(at: &At, key: &'static str, text: &str) -> Result<Color, SectionError> {
    Color::parse(text).map_err(|error| SectionError::Color {
        at: at.clone(),
        key,
        text: text.to_owned(),
        error,
    })
}

impl VariantRaw {
    /// Appends `scheme`, `times` and `variant`, those given, after the
    /// table's keys (so a section without them encodes as it always did).
    fn encode(&self, out: &mut String, first: &mut bool) {
        if let Some(scheme) = &self.scheme {
            key(out, first, "scheme");
            string(out, scheme);
        }
        if let Some(times) = &self.times {
            key(out, first, "times");
            out.push('{');
            let mut first_time = true;
            for (name, value) in times.pairs() {
                if let Some(value) = value {
                    key(out, &mut first_time, name);
                    string(out, value);
                }
            }
            out.push('}');
        }
        if let Some(list) = &self.variant {
            key(out, first, "variant");
            out.push('{');
            let mut first_variant = true;
            for (name, variant) in list {
                key(out, &mut first_variant, name);
                out.push('{');
                let mut first_key = true;
                key(out, &mut first_key, "image");
                string(out, &variant.image);
                for (name, value) in [("scheme", &variant.scheme), ("time", &variant.time)] {
                    if let Some(value) = value {
                        key(out, &mut first_key, name);
                        string(out, value);
                    }
                }
                out.push('}');
            }
            out.push('}');
        }
    }
}

/// Validates `scheme`, `times` and `variant`; the plan when there is at
/// least one variant. `times` and `scheme` are checked even without one.
fn variant_plan(all: &Table, raw: &VariantRaw) -> Result<Option<VariantPlan>, SectionError> {
    let scheme = match &raw.scheme {
        None => None,
        Some(text) => {
            Some(Scheme::from_name(text).ok_or_else(|| SectionError::LookScheme(text.clone()))?)
        }
    };
    let times = match &raw.times {
        None => Times::default(),
        Some(times) => {
            let mut pairs = [("", ""); 4];
            let mut count = 0;
            for (name, value) in times.pairs() {
                if let Some(value) = value {
                    pairs[count] = (name, value);
                    count += 1;
                }
            }
            Times::parse(&pairs[..count]).map_err(SectionError::Times)?
        }
    };
    let Some(given) = raw.variant.as_ref().filter(|list| !list.is_empty()) else {
        return Ok(None);
    };
    let (base, look) = match &all.pick {
        Chosen::Image {
            source: ImageSource::Path(path),
            look,
        } => (path.clone(), *look),
        _ => return Err(SectionError::VariantBase),
    };
    let mut list: Vec<Variant> = Vec::with_capacity(given.len());
    for (name, variant) in given {
        let refuse = |why: String| SectionError::Variant(name.clone(), why);
        let image = &variant.image;
        if !image.starts_with('/') {
            return Err(refuse(format!(
                "the image {image:?} is not absolute: a variant is a file, and scoot makes \
                 it absolute beside the base before it runs apply-config"
            )));
        }
        if image.contains('\0') {
            return Err(refuse("the image path has a NUL byte".to_owned()));
        }
        if image.len() > MAX_PATH {
            return Err(refuse(format!(
                "the image path is {} bytes, longer than Linux opens ({MAX_PATH})",
                image.len()
            )));
        }
        let time = match &variant.time {
            None => None,
            Some(text) => Some(TimeOfDay::from_name(text).ok_or_else(|| {
                refuse(format!("unknown `time` {text:?}: dawn, day, dusk or night"))
            })?),
        };
        let scheme = match &variant.scheme {
            None => None,
            Some(text) => Some(
                Scheme::from_name(text)
                    .ok_or_else(|| refuse(format!("unknown `scheme` {text:?}: dark or light")))?,
            ),
        };
        if time.is_none() && scheme.is_none() {
            return Err(refuse(
                "it names neither a `time` nor a `scheme`, so it would never show".to_owned(),
            ));
        }
        if let Some(other) = list
            .iter()
            .find(|other| other.time == time && other.scheme == scheme)
        {
            return Err(refuse(format!(
                "its `time` and `scheme` are the same as variant {:?}'s; one of them would \
                 never show",
                other.name
            )));
        }
        list.push(Variant {
            name: name.clone(),
            image: image.clone(),
            time,
            scheme,
        });
    }
    Ok(Some(VariantPlan {
        base,
        look,
        scheme,
        times,
        list,
    }))
}

/// Validates `aspects`: a list (`crate::aspect::parse_list`) beside a
/// file `image` at the top level; the files of the base and of each
/// variant's image by aspect.
fn aspect_plan(
    all: &Table,
    variants: Option<&VariantPlan>,
    raw: Option<&str>,
) -> Result<Option<AspectPlan>, SectionError> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let list = aspect::parse_list(text).map_err(SectionError::Aspects)?;
    let base = match &all.pick {
        Chosen::Image {
            source: ImageSource::Path(path),
            ..
        } => path.as_str(),
        _ => return Err(SectionError::AspectBase),
    };
    let mut files = vec![(
        base.to_owned(),
        std::sync::Arc::new(Candidates::new(base, &list)),
    )];
    for variant in variants.map(VariantPlan::list).unwrap_or_default() {
        files.push((
            variant.image.clone(),
            std::sync::Arc::new(Candidates::new(&variant.image, &list)),
        ));
    }
    Ok(Some(AspectPlan { files }))
}

/// `,"name":` (no comma when `first`, which it then clears).
fn key(out: &mut String, first: &mut bool, name: &str) {
    if !std::mem::take(first) {
        out.push(',');
    }
    string(out, name);
    out.push(':');
}

/// `value` as a JSON string, escaped as `serde_json` escapes it.
fn string(out: &mut String, value: &str) {
    // Serializing a `&str` cannot fail.
    if let Ok(text) = serde_json::to_string(value) {
        out.push_str(&text);
    }
}
