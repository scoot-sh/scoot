//! scoot's `columns` event on the wire, read without allocating.
//!
//! **Hand-read, not `scoot-ipc`'s types**, for the reason `crate::scoot`
//! gives: linking the protocol crate's `Response` costs the bar 10% of its
//! binary. And unlike a click's one reply, these lines arrive on every
//! strip change, so they are read in place: [`parse`] fills the module's
//! reused [`Strip`] and name buffer through a [`DeserializeSeed`], so a
//! steady stream of snapshots allocates nothing once the buffers have
//! grown to the largest strip seen. The tests encode the same events with
//! `scoot-ipc` (a dev-dependency) and read them back here, so the two
//! cannot drift unnoticed.
//!
//! Unknown fields are skipped, so a later scoot that adds one still reads.

use std::fmt;

use serde::Deserialize;
use serde::de::{self, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};

#[cfg(test)]
mod tests;

/// The most columns kept per output: past it the rest are dropped and the
/// strip says so ([`Strip::truncated`]), drawn as an overflow hint. Far
/// past anything a screen holds; it bounds the memory a hostile or broken
/// line can make the bar keep.
pub const MAX_COLUMNS: usize = 512;

/// The longest connector name kept, in bytes; longer ones are cut (scoot's
/// are a few bytes: `DP-1`, `headless-2`).
pub const MAX_NAME: usize = 64;

/// The longest error message kept from a refusal, in bytes.
pub const MAX_MESSAGE: usize = 256;

/// One column, as the event carries it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct Column {
    /// The left edge, in strip coordinates.
    pub x: i32,
    /// The width, logical pixels.
    pub width: i32,
    /// How many windows the column stacks.
    pub windows: u32,
    /// The column's focused window, the id `focus_window_id` takes.
    pub window: u64,
    /// Its app's hue (`scoot_look::app_color::app_hue` of the window's
    /// `app_id`, protocol 15), read straight off the line with no copy of
    /// the name; `None` when the window set no `app_id` or scoot is older.
    #[serde(default, rename = "app_id", deserialize_with = "app_hue")]
    pub hue: Option<u32>,
}

/// Reads an `app_id` string as its app's hue without keeping the string:
/// borrowed from the line when it has no escapes, else the one decoded
/// copy serde makes. An empty `app_id` is no hue.
fn app_hue<'de, D: de::Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    struct Hue;
    impl Visitor<'_> for Hue {
        type Value = Option<u32>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an app id")
        }

        fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
            Ok((!value.trim().is_empty()).then(|| scoot_look::app_color::app_hue(value)))
        }

        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
    }
    deserializer.deserialize_any(Hue)
}

/// One output's active strip, as the last event said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Strip {
    pub workspace: u64,
    /// Index into `columns`; `None` with no columns.
    pub focused: Option<usize>,
    pub view_x: i32,
    pub view_width: i32,
    pub columns: Vec<Column>,
    /// More columns than [`MAX_COLUMNS`] arrived; the rest were dropped.
    pub truncated: bool,
}

/// What one line was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// A whole `columns` event: the strip and the name are filled.
    Columns,
    /// The `subscribed` answer.
    Subscribed,
    /// An `error` answer: the message is filled. What an older scoot that
    /// knows no `columns` kind answers the subscription with.
    Error,
    /// Any other reply, or a `columns` event missing a field: skipped.
    Other,
}

/// Reads `line` (one JSON object, no newline needed) into `strip`, `name`
/// and `message`, reusing their buffers. A `columns` event missing any of
/// its fields is [`Line::Other`], never a half-filled strip taken as whole.
pub fn parse(
    line: &[u8],
    strip: &mut Strip,
    name: &mut String,
    message: &mut String,
) -> Result<Line, serde_json::Error> {
    let mut deserializer = serde_json::Deserializer::from_slice(line);
    let line = LineSeed {
        strip,
        name,
        message,
    }
    .deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok(line)
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "snake_case")]
enum Key {
    Type,
    Name,
    Workspace,
    Focused,
    ViewX,
    ViewWidth,
    Columns,
    Message,
    #[serde(other)]
    Other,
}

/// The fields a `columns` event must carry, one bit each.
const NAME: u8 = 1;
const WORKSPACE: u8 = 1 << 1;
const FOCUSED: u8 = 1 << 2;
const VIEW_X: u8 = 1 << 3;
const VIEW_WIDTH: u8 = 1 << 4;
const COLUMNS: u8 = 1 << 5;
const ALL: u8 = NAME | WORKSPACE | FOCUSED | VIEW_X | VIEW_WIDTH | COLUMNS;

struct LineSeed<'a> {
    strip: &'a mut Strip,
    name: &'a mut String,
    message: &'a mut String,
}

impl<'de> DeserializeSeed<'de> for LineSeed<'_> {
    type Value = Line;

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<Line, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for LineSeed<'_> {
    type Value = Line;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a scoot reply object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Line, A::Error> {
        let mut kind = Line::Other;
        let mut seen = 0u8;
        while let Some(key) = map.next_key::<Key>()? {
            match key {
                Key::Type => kind = map.next_value_seed(KindSeed)?,
                Key::Name => {
                    map.next_value_seed(TextSeed {
                        into: self.name,
                        max: MAX_NAME,
                    })?;
                    seen |= NAME;
                }
                Key::Message => map.next_value_seed(TextSeed {
                    into: self.message,
                    max: MAX_MESSAGE,
                })?,
                Key::Workspace => {
                    self.strip.workspace = map.next_value()?;
                    seen |= WORKSPACE;
                }
                Key::Focused => {
                    self.strip.focused = map.next_value()?;
                    seen |= FOCUSED;
                }
                Key::ViewX => {
                    self.strip.view_x = map.next_value()?;
                    seen |= VIEW_X;
                }
                Key::ViewWidth => {
                    self.strip.view_width = map.next_value()?;
                    seen |= VIEW_WIDTH;
                }
                Key::Columns => {
                    self.strip.truncated = map.next_value_seed(ColumnsSeed {
                        into: &mut self.strip.columns,
                    })?;
                    seen |= COLUMNS;
                }
                Key::Other => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(match kind {
            Line::Columns if seen & ALL != ALL => Line::Other,
            Line::Columns => {
                // A focus past the columns kept (a truncated strip, or a
                // broken event) is no focus: never an index out of range.
                if self
                    .strip
                    .focused
                    .is_some_and(|focused| focused >= self.strip.columns.len())
                {
                    self.strip.focused = None;
                }
                Line::Columns
            }
            other => other,
        })
    }
}

/// The `type` tag, read borrowed or not, never kept.
struct KindSeed;

impl<'de> DeserializeSeed<'de> for KindSeed {
    type Value = Line;

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<Line, D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl Visitor<'_> for KindSeed {
    type Value = Line;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a reply type")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Line, E> {
        Ok(match text {
            "columns" => Line::Columns,
            "subscribed" => Line::Subscribed,
            "error" => Line::Error,
            _ => Line::Other,
        })
    }
}

/// A string copied into a reused buffer, cut at `max` bytes (on a
/// character boundary).
struct TextSeed<'a> {
    into: &'a mut String,
    max: usize,
}

impl<'de> DeserializeSeed<'de> for TextSeed<'_> {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl Visitor<'_> for TextSeed<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<(), E> {
        let mut cut = text.len().min(self.max);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        self.into.clear();
        self.into.push_str(text.get(..cut).unwrap_or(""));
        Ok(())
    }
}

/// The column list, read into a reused `Vec`: answers whether columns past
/// [`MAX_COLUMNS`] were dropped.
struct ColumnsSeed<'a> {
    into: &'a mut Vec<Column>,
}

impl<'de> DeserializeSeed<'de> for ColumnsSeed<'_> {
    type Value = bool;

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<bool, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for ColumnsSeed<'_> {
    type Value = bool;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list of columns")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<bool, A::Error> {
        self.into.clear();
        let mut truncated = false;
        while let Some(column) = seq.next_element::<Column>()? {
            if self.into.len() < MAX_COLUMNS {
                self.into.push(column);
            } else {
                truncated = true;
            }
        }
        Ok(truncated)
    }
}
