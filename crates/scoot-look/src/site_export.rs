//! What the docs site checks its snippets against, exported by tests: the
//! key lists in `site/config-keys/` and the help text in `site/cli-help/`.
//! Each app's own test renders its file and [`pin`]s it, so the site's
//! checks need no Rust toolchain and the files cannot drift from the code.
//!
//! [`key_paths`] lists every key a serde-read TOML file accepts, as dotted
//! paths. It drives a type's own `Deserialize` with a recording
//! deserializer instead of a file. A struct hands over its field names
//! (serialized names, renames applied), so the list comes from the types
//! the apps read and cannot drift from them. The paths use three shapes:
//!
//! - `layout.gap`: a fixed key.
//! - `binds.*`: a key the user names (a map's key, one segment).
//! - `binds.*.**`: a value whose shape the type does not declare (a
//!   `toml::Value`, an untagged enum, a hand-written `Deserialize`), so
//!   anything under it passes.
//!
//! An array of tables adds no segment: `[[outputs]] name = ...` is
//! `outputs.name`, as one entry of it reads. An enum's value is a string, not
//! a key, but a variant that holds data is a table keyed by the variant:
//! `shape = { rounded = { radius = 4 } }` is `shape.rounded.radius`.
//!
//! The walk feeds every leaf a placeholder (`false`, `1`, `""`). A type
//! whose own `Deserialize` refuses the placeholder fails there; the walk
//! then retries with that path left out, keeping what it already
//! recorded, so a validating leaf costs nothing but its own subtree. An enum
//! shows one variant a pass, so the walk runs again for each one left. A
//! cold path for tests and tooling, never the apps' read path.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;
use serde::de::{self, DeserializeSeed, IntoDeserializer, Visitor};

/// The most passes the walk takes, one per enum variant and refusing leaf:
/// far above any real schema, so hitting it means the walk is stuck, not
/// slow.
const MAX_ATTEMPTS: usize = 4096;

/// Every key path `T` accepts, sorted, one per entry (see the module docs
/// for the shapes).
///
/// # Panics
///
/// If the top-level type itself refuses the walk (it is not a table), or
/// the walk needs more than [`MAX_ATTEMPTS`] passes.
pub fn key_paths<T: for<'de> Deserialize<'de>>() -> Vec<String> {
    let walk = Walk::default();
    // The enum this pass shows another variant of, when the pass before it
    // succeeded: a failure anywhere else is then that variant's doing.
    let mut trying: Option<EnumAt> = None;
    for _ in 0..MAX_ATTEMPTS {
        walk.open.borrow_mut().clear();
        if T::deserialize(Recorder {
            walk: &walk,
            path: String::new(),
        })
        .is_ok()
        {
            trying = walk.next_variant();
            if trying.is_some() {
                continue;
            }
            let mut paths: Vec<String> = walk.found.into_inner().into_iter().collect();
            paths.retain(|path| !path.is_empty());
            return paths;
        }
        let mut failed = walk.open.borrow().last().cloned().unwrap_or_default();
        let refusing = trying
            .take()
            .filter(|at| !walk.inside_variant(at, &failed))
            .or_else(|| walk.enum_refusing(&failed));
        if let Some(at) = refusing {
            match walk.pass_over(&at) {
                Passed::Trying => {
                    trying = Some(at);
                    continue;
                }
                Passed::Settled => continue,
                Passed::NoneTaken => failed = at.0,
            }
        }
        assert!(
            !failed.is_empty(),
            "key_paths: the top-level type refused the walk"
        );
        assert!(
            walk.skip.borrow_mut().insert(failed.clone()),
            "key_paths: `{failed}` refused the walk twice"
        );
    }
    panic!("key_paths: more than {MAX_ATTEMPTS} passes");
}

/// An enum in the walked type: its path and its type's name.
type EnumAt = (String, &'static str);

/// Which variant of one enum each pass shows.
struct Turn {
    variants: &'static [&'static str],
    /// The variant this pass shows.
    now: usize,
    /// The last variant a whole pass took.
    taken: Option<usize>,
    /// The first variant not shown yet.
    next: usize,
}

/// What [`Walk::pass_over`] left the enum showing.
enum Passed {
    /// The next variant, after one a whole pass took.
    Trying,
    /// The first variant still to be taken, or the last one that was.
    Settled,
    /// Nothing: it refused every variant.
    NoneTaken,
}

/// What one walk shares across its recorders and passes.
#[derive(Default)]
struct Walk {
    /// Every path recorded so far, kept across passes.
    found: RefCell<BTreeSet<String>>,
    /// Paths left out after they refused a placeholder.
    skip: RefCell<BTreeSet<String>>,
    /// The paths entered and not yet left: after a failure, the last one is
    /// where it failed.
    open: RefCell<Vec<String>>,
    /// Every enum met so far.
    enums: RefCell<BTreeMap<EnumAt, Turn>>,
    /// The enums each pass met, in order: an enum comes before any inside its
    /// variant, and the last pass's come last.
    met: RefCell<Vec<EnumAt>>,
}

impl Walk {
    fn record(&self, path: String) {
        self.found.borrow_mut().insert(path);
    }

    fn skipped(&self, path: &str) -> bool {
        self.skip.borrow().contains(path)
    }

    /// The variant this pass shows of the enum `at`.
    fn variant(&self, at: EnumAt, variants: &'static [&'static str]) -> Option<&'static str> {
        let mut enums = self.enums.borrow_mut();
        let turn = enums.entry(at.clone()).or_insert(Turn {
            variants,
            now: 0,
            taken: None,
            next: 1,
        });
        self.met.borrow_mut().push(at);
        turn.variants.get(turn.now).copied()
    }

    /// After a pass that succeeded: moves one enum on to a variant not shown
    /// yet, or returns `None` when every variant was. The last enum met goes
    /// first, so one inside a variant is done before that variant gives way.
    fn next_variant(&self) -> Option<EnumAt> {
        let mut enums = self.enums.borrow_mut();
        let met = self.met.borrow();
        for at in met.iter() {
            if let Some(turn) = enums.get_mut(at) {
                turn.taken = Some(turn.now);
            }
        }
        met.iter().rev().find_map(|at| {
            let turn = enums.get_mut(at)?;
            (turn.next < turn.variants.len()).then(|| {
                turn.now = turn.next;
                turn.next += 1;
                at.clone()
            })
        })
    }

    /// The path of the variant the enum `at` shows.
    fn variant_path(&self, at: &EnumAt) -> Option<String> {
        let enums = self.enums.borrow();
        let turn = enums.get(at)?;
        Some(child(&at.0, turn.variants.get(turn.now)?))
    }

    /// Whether `path` is below the variant the enum `at` shows.
    fn inside_variant(&self, at: &EnumAt, path: &str) -> bool {
        self.variant_path(at)
            .and_then(|variant| path.strip_prefix(variant.as_str()))
            .is_some_and(|rest| rest.starts_with('.'))
    }

    /// The enum that refused its variant, when the walk failed at `path`.
    fn enum_refusing(&self, path: &str) -> Option<EnumAt> {
        let met = self.met.borrow();
        met.iter()
            .rev()
            .find(|at| at.0 == path || self.variant_path(at).as_deref() == Some(path))
            .cloned()
    }

    /// Moves the enum `at` past a variant that refused the walk.
    fn pass_over(&self, at: &EnumAt) -> Passed {
        let mut enums = self.enums.borrow_mut();
        let Some(turn) = enums.get_mut(at) else {
            return Passed::NoneTaken;
        };
        if turn.next < turn.variants.len() {
            turn.now = turn.next;
            turn.next += 1;
            return if turn.taken.is_some() {
                Passed::Trying
            } else {
                Passed::Settled
            };
        }
        match turn.taken {
            Some(taken) if taken != turn.now => {
                turn.now = taken;
                Passed::Settled
            }
            _ => Passed::NoneTaken,
        }
    }
}

fn child(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

/// The walk's error: the placeholder refused, or the type wanted more.
#[derive(Debug)]
pub struct Refused(String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

impl de::Error for Refused {
    fn custom<M: fmt::Display>(message: M) -> Self {
        Self(message.to_string())
    }
}

/// The deserializer for the value at `path`.
struct Recorder<'w> {
    walk: &'w Walk,
    path: String,
}

impl<'w> Recorder<'w> {
    /// Runs `visit` with `path` open: it stays open if the visit fails, so
    /// the retry knows where.
    fn enter<V>(&self, visit: impl FnOnce() -> Result<V, Refused>) -> Result<V, Refused> {
        self.walk.open.borrow_mut().push(self.path.clone());
        let value = visit()?;
        self.walk.open.borrow_mut().pop();
        Ok(value)
    }

    fn at(&self, path: String) -> Recorder<'w> {
        Recorder {
            walk: self.walk,
            path,
        }
    }
}

macro_rules! leaf {
    ($($method:ident => $visit:ident($($value:expr)?)),* $(,)?) => {
        $(
            fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
                self.enter(|| visitor.$visit($($value)?))
            }
        )*
    };
}

impl<'de> de::Deserializer<'de> for Recorder<'_> {
    type Error = Refused;

    leaf! {
        deserialize_bool => visit_bool(false),
        deserialize_i8 => visit_i8(1),
        deserialize_i16 => visit_i16(1),
        deserialize_i32 => visit_i32(1),
        deserialize_i64 => visit_i64(1),
        deserialize_u8 => visit_u8(1),
        deserialize_u16 => visit_u16(1),
        deserialize_u32 => visit_u32(1),
        deserialize_u64 => visit_u64(1),
        deserialize_f32 => visit_f32(1.0),
        deserialize_f64 => visit_f64(1.0),
        deserialize_char => visit_char('a'),
        deserialize_str => visit_str(""),
        deserialize_string => visit_str(""),
        deserialize_bytes => visit_bytes(&[]),
        deserialize_byte_buf => visit_bytes(&[]),
        deserialize_unit => visit_unit(),
        deserialize_identifier => visit_str(""),
        deserialize_ignored_any => visit_unit(),
    }

    /// A value the type does not describe: anything under it passes.
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        self.walk.record(child(&self.path, "**"));
        self.enter(|| visitor.visit_str(""))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        let inner = self.at(self.path.clone());
        self.enter(|| visitor.visit_some(inner))
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Refused> {
        self.enter(|| visitor.visit_unit())
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Refused> {
        let inner = self.at(self.path.clone());
        self.enter(|| visitor.visit_newtype_struct(inner))
    }

    /// One element, at the array's own path: an array of tables adds no
    /// segment.
    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        let left = usize::from(!self.walk.skipped(&self.path));
        let seq = Elements {
            recorder: self.at(self.path.clone()),
            left,
        };
        self.enter(|| visitor.visit_seq(seq))
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        len: usize,
        visitor: V,
    ) -> Result<V::Value, Refused> {
        let seq = Elements {
            recorder: self.at(self.path.clone()),
            left: len,
        };
        self.enter(|| visitor.visit_seq(seq))
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        len: usize,
        visitor: V,
    ) -> Result<V::Value, Refused> {
        self.deserialize_tuple(len, visitor)
    }

    /// A map's keys are the user's: one entry, keyed `*`.
    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        let key = child(&self.path, "*");
        self.walk.record(key.clone());
        let keys = if self.walk.skipped(&self.path) {
            Vec::new()
        } else {
            vec![("*", key)]
        };
        let map = Entries {
            walk: self.walk,
            keys: keys.into_iter(),
            next: None,
        };
        self.enter(|| visitor.visit_map(map))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Refused> {
        let mut keys = Vec::with_capacity(fields.len());
        for field in fields {
            let path = child(&self.path, field);
            self.walk.record(path.clone());
            if !self.walk.skipped(&path) {
                keys.push((*field, path));
            }
        }
        let map = Entries {
            walk: self.walk,
            keys: keys.into_iter(),
            next: None,
        };
        self.enter(|| visitor.visit_map(map))
    }

    /// One variant a pass. A plain variant is a string, the value and not a
    /// key; one that holds data is a table keyed by its name.
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Refused> {
        let Some(variant) = self.walk.variant((self.path.clone(), name), variants) else {
            return Err(de::Error::custom("an enum with no variants"));
        };
        let access = Variant {
            recorder: self.at(child(&self.path, variant)),
            name: variant,
        };
        self.enter(|| visitor.visit_enum(access))
    }
}

/// A struct's fields or a map's one entry, each value at its own path.
struct Entries<'w> {
    walk: &'w Walk,
    keys: std::vec::IntoIter<(&'static str, String)>,
    next: Option<String>,
}

impl<'de> de::MapAccess<'de> for Entries<'_> {
    type Error = Refused;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Refused> {
        let Some((key, path)) = self.keys.next() else {
            return Ok(None);
        };
        self.next = Some(path);
        seed.deserialize(key.into_deserializer()).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Refused> {
        let path = self
            .next
            .take()
            .ok_or_else(|| de::Error::custom("a value before its key"))?;
        seed.deserialize(Recorder {
            walk: self.walk,
            path,
        })
    }
}

/// An array's elements, all at the array's path.
struct Elements<'w> {
    recorder: Recorder<'w>,
    left: usize,
}

impl<'de> de::SeqAccess<'de> for Elements<'_> {
    type Error = Refused;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Refused> {
        if self.left == 0 {
            return Ok(None);
        }
        self.left -= 1;
        seed.deserialize(self.recorder.at(self.recorder.path.clone()))
            .map(Some)
    }
}

/// One variant of an enum, at the variant's own path.
struct Variant<'w> {
    recorder: Recorder<'w>,
    name: &'static str,
}

impl<'de, 'w> de::EnumAccess<'de> for Variant<'w> {
    type Error = Refused;
    type Variant = Recorder<'w>;

    fn variant_seed<S: DeserializeSeed<'de>>(
        self,
        seed: S,
    ) -> Result<(S::Value, Recorder<'w>), Refused> {
        let value = seed.deserialize(self.name.into_deserializer())?;
        Ok((value, self.recorder))
    }
}

impl<'de> de::VariantAccess<'de> for Recorder<'_> {
    type Error = Refused;

    fn unit_variant(self) -> Result<(), Refused> {
        Ok(())
    }

    fn newtype_variant_seed<S: DeserializeSeed<'de>>(self, seed: S) -> Result<S::Value, Refused> {
        self.walk.record(self.path.clone());
        seed.deserialize(self)
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, Refused> {
        self.walk.record(self.path.clone());
        de::Deserializer::deserialize_tuple(self, len, visitor)
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Refused> {
        self.walk.record(self.path.clone());
        de::Deserializer::deserialize_struct(self, "", fields, visitor)
    }
}

/// Writes `paths` one per line, the form `site/config-keys/` keeps.
pub fn render_key_paths(paths: &[String]) -> String {
    let mut text = String::new();
    for path in paths {
        text.push_str(path);
        text.push('\n');
    }
    text
}

/// The line that opens each help page in a `site/cli-help/` copy: the
/// command the page belongs to follows it (`@@ page: scoot msg`). The site
/// looks a command word up on its parent's page only.
pub const PAGE_MARK: &str = "@@ page: ";

/// Joins help pages into one `site/cli-help/` copy, each under a
/// [`PAGE_MARK`] line naming its command (several pages may share one).
pub fn render_pages<'a>(
    pages: impl IntoIterator<Item = (&'a str, std::borrow::Cow<'a, str>)>,
) -> String {
    let mut text = String::new();
    for (command, page) in pages {
        text.push_str(PAGE_MARK);
        text.push_str(command);
        text.push('\n');
        text.push_str(&page);
        if !page.ends_with('\n') {
            text.push('\n');
        }
    }
    text
}

/// The line that lists the command words one command takes, at the top of
/// a `site/cli-help/` copy: `@@ commands: scoot msg: version windows ...`.
/// A command with no such line takes no command word (what follows it is
/// a value); one listed with no words takes none at all.
pub const COMMANDS_MARK: &str = "@@ commands: ";

/// Renders the command tree a binary takes: one [`COMMANDS_MARK`] line per
/// command, its words space-separated. The caller checks each list against
/// its real parser before pinning it.
pub fn render_commands(tree: &[(&str, Vec<&str>)]) -> String {
    let mut text = String::new();
    for (command, words) in tree {
        text.push_str(COMMANDS_MARK);
        text.push_str(command);
        text.push(':');
        for word in words {
            text.push(' ');
            text.push_str(word);
        }
        text.push('\n');
    }
    text
}

/// Checks a command tree against the parser it describes: each command must
/// take every word listed for it and refuse each word listed only for
/// another command, and one no command has. `refused` gets the arguments
/// after the binary's name and says whether the parser refuses the last one.
///
/// # Panics
///
/// On the first word the parser and the tree disagree about.
pub fn check_commands(tree: &[(&str, Vec<&str>)], refused: impl Fn(&[&str]) -> bool) {
    let mut every: BTreeSet<&str> = tree.iter().flat_map(|(_, words)| words).copied().collect();
    every.insert("zz-not-a-command");
    for (command, words) in tree {
        for word in &every {
            let args: Vec<&str> = command.split(' ').skip(1).chain([*word]).collect();
            let listed = words.contains(word);
            assert!(
                refused(&args) != listed,
                "`{command}` {} `{word}`",
                if listed {
                    "lists but refuses"
                } else {
                    "takes but does not list"
                }
            );
        }
    }
}

/// The variable that makes [`pin`] rewrite its file instead of comparing.
pub const UPDATE_VAR: &str = "SCOOT_UPDATE_SITE";

/// Fails unless the file at `path` (relative to the repository root) holds
/// exactly `content`; with `SCOOT_UPDATE_SITE=1` set, writes it instead.
/// `manifest_dir` is the calling crate's `CARGO_MANIFEST_DIR`.
///
/// # Panics
///
/// When the file is stale or missing (naming the command that refreshes
/// it), or cannot be written.
pub fn pin(manifest_dir: &str, path: &str, content: &str) {
    let full = std::path::Path::new(manifest_dir).join("../..").join(path);
    if std::env::var_os(UPDATE_VAR).is_some_and(|value| value == "1") {
        std::fs::write(&full, content)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", full.display()));
        return;
    }
    let committed = std::fs::read_to_string(&full).unwrap_or_default();
    assert!(
        committed == content,
        "{path} is stale: refresh it with `{UPDATE_VAR}=1 cargo nextest run --workspace site_copy` and commit the change"
    );
}

#[cfg(test)]
mod tests;
