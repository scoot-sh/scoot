//! The control protocol: one JSON object per line, each way.
//!
//! A request names the protocol it speaks and what it asks for:
//!
//! ```text
//! {"protocol":3,"type":"list"}
//! ```
//!
//! and gets exactly one reply line, an object tagged by `type`:
//!
//! ```text
//! {"type":"notifications","notifications":[{...}]}
//! {"type":"history","history":[{...}]}
//! {"type":"dnd","dnd":"on"}
//! {"type":"version","protocol":3,"version":"0.3.1"}
//! {"type":"subscribed","events":["notify","close"]}
//! {"type":"ok"}
//! {"type":"ok","scope":"look"}
//! {"type":"stack","open":true,"cards":[{...}]}
//! {"type":"error","message":"..."}
//! ```
//!
//! A `reload` re-reads the config file and the look layer, and answers
//! applied or refused; with `"scope":"look"` only the look layer is
//! re-read, under no user file at all, so a look swap never applies a
//! half-edited one. Any other scope is refused by name, never silently
//! treated as a plain reload (which would apply those edits).
//!
//! A request whose `protocol` differs from [`PROTOCOL_VERSION`] is refused
//! with an error reply, so a client and a daemon from different builds
//! disagree loudly rather than misread each other. Unknown fields are
//! ignored, which leaves room for the arguments later requests carry.
//!
//! Parsing borrows from the line and allocates nothing unless a string in
//! it contains escapes; replies are written straight into the
//! connection's reused output buffer.
//!
//! (The shape follows scootbar's `control/protocol.rs`: line framing, a
//! versioned envelope, borrowed parse, buffered replies. The requests are
//! the notifier's own. There is deliberately no `reload-look` verb: that
//! verb exists so an old bar never misreads a scoped reload as a plain
//! one, and this socket has no old daemons.)

use std::borrow::Cow;
use std::fmt;
use std::time::Instant;

use serde::{Deserialize, Serialize, Serializer};

pub use crate::center::anchor::BellAt;
use serde_json::Value;

use crate::bus::hints::Urgency;
use crate::config::Edge;
use crate::model::history::HistoryEntry;
use crate::model::store::{CloseReason, Notification};
use crate::popup::view::StackView;

/// Bumped whenever a wire change would make an old client or daemon
/// misread a new one. Compatibility rides on this number, never on the
/// crate version. 2 adds `dnd`, `history` and `restore` (with the `dnd`
/// event and reply). 3 adds the notification center (`center`, its
/// event and reply), `clear`, history entry keys (`restore` and
/// `invoke` take an `entry`), and quiet hours in the `dnd` reply and
/// event; `stack` (its reply) is additive and keeps the number. A client
/// asking a daemon of another version is refused with a
/// mismatch error, as is any speaker the daemon does not match — nothing
/// is ever misread as something else.
pub const PROTOCOL_VERSION: u32 = 3;

/// What a client can ask for.
///
/// ```text
/// {"protocol":3,"type":"list"}
/// {"protocol":3,"type":"dismiss","id":3}
/// {"protocol":3,"type":"dismiss","all":true}
/// {"protocol":3,"type":"invoke","id":3}
/// {"protocol":3,"type":"invoke","id":3,"action":"default"}
/// {"protocol":3,"type":"invoke","entry":12,"action":"reply"}
/// {"protocol":3,"type":"reload"}
/// {"protocol":3,"type":"reload","scope":"look"}
/// {"protocol":3,"type":"subscribe","events":["notify","close"]}
/// {"protocol":3,"type":"dnd"}
/// {"protocol":3,"type":"dnd","mode":"toggle"}
/// {"protocol":3,"type":"history"}
/// {"protocol":3,"type":"restore"}
/// {"protocol":3,"type":"restore","entry":12}
/// {"protocol":3,"type":"clear","entry":12}
/// {"protocol":3,"type":"clear","app":"Signal"}
/// {"protocol":3,"type":"clear","all":true}
/// {"protocol":3,"type":"center","op":"toggle","edge":"top","output":"DP-1"}
/// {"protocol":3,"type":"center"}
/// {"protocol":3,"type":"stack"}
/// {"protocol":3,"type":"version"}
/// ```
///
/// (`wait` is not a verb: `scootnotify msg wait` subscribes, reads the
/// baseline `list`, and matches client-side.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request<'a> {
    /// The live notifications, oldest first, as JSON.
    List,
    /// Close one card (`id`), or every live card (`all`), with reason 2,
    /// as a click would. Unknown ids are refused loudly, never a silent
    /// ok. A request carrying both an `id` and `"all":true` (only over
    /// the raw socket; the CLI refuses the combination) dismisses that id.
    Dismiss { id: Option<u32>, all: bool },
    /// "Go" to card `id` as a click on its body does: focus the window it
    /// came from (under scoot), then invoke `default`, or dismiss without
    /// one. The newest card without an id. Unknown ids are refused loudly.
    Go { id: Option<u32> },
    /// Run card `id`'s `action` as a click would (`default` when absent),
    /// emitting `ActionInvoked` and closing with reason 2 unless the card
    /// is `resident`. Unknown ids and unknown keys are refused loudly.
    Invoke { id: u32, action: Cow<'a, str> },
    /// Run the `action` of history entry `entry` (`default` when absent),
    /// which must still be open (held, never closed): `ActionInvoked` for
    /// the id the client still holds, and its close (reason 2) unless
    /// `resident`. A closed entry is refused by name: its id is gone.
    InvokeEntry { entry: u64, action: Cow<'a, str> },
    /// Re-read the config file and the look layer and live-apply them.
    /// Without a scope both are re-read; with `"look"` only the look
    /// layer is, and the user file is never touched.
    Reload { scope: Option<ReloadScope> },
    /// Dedicate this connection to events of these kinds.
    Subscribe { events: Vec<EventKind> },
    /// The DND mode: read it (no `mode`), or set it (`on`, `off`,
    /// `toggle`). Answers — and, to subscribers, emits — the mode.
    Dnd { mode: Option<DndMode> },
    /// The history ring, oldest first, as JSON.
    History,
    /// Re-show history entry `entry` (the newest when absent): a closed
    /// one as a new card with a new id, an open one as itself. Refused
    /// loudly when there is no such entry.
    Restore { entry: Option<u64> },
    /// Clear history: one entry (`entry`), one app's (`app`) or all
    /// (`all`), closing the open ones with reason 2.
    Clear(ClearWhat<'a>),
    /// The notification center: `op` opens, closes, toggles or (absent)
    /// reads it. `edge` and `output` place an opening panel (the config's
    /// `[center] edge` and the compositor's choice when absent), `bell`
    /// (`[center, width]`, what the bar's bell passes) where across the
    /// output it opens under.
    Center {
        op: Option<CenterOp>,
        edge: Option<Edge>,
        output: Option<Cow<'a, str>>,
        bell: Option<BellAt>,
    },
    /// The card stack: the surface's placement and the rectangle of every
    /// card, its close box and its buttons, so an agent can aim at what
    /// it means as `center` lets it aim at the panel's rows. Refused
    /// loudly, never an empty stack, when the daemon runs headless.
    Stack,
    /// The daemon's version and protocol.
    Version,
}

/// What one `clear` removes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClearWhat<'a> {
    Entry(u64),
    App(Cow<'a, str>),
    All,
}

/// What one `center` request does to the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenterOp {
    Open,
    Close,
    Toggle,
}

impl CenterOp {
    /// The `op` string on the wire.
    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Close => "close",
            Self::Toggle => "toggle",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "open" => Some(Self::Open),
            "close" => Some(Self::Close),
            "toggle" => Some(Self::Toggle),
            _ => None,
        }
    }
}

/// How one `dnd` request steers the mode: set it (`on`, `off`), flip it
/// (`toggle`), or read it (absent).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndMode {
    On,
    Off,
    Toggle,
}

impl DndMode {
    /// The `mode` string on the wire.
    pub fn name(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::Toggle => "toggle",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "on" => Some(Self::On),
            "off" => Some(Self::Off),
            "toggle" => Some(Self::Toggle),
            _ => None,
        }
    }
}

/// A `reload`'s scope: what it re-reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadScope {
    /// Only the look layer: a look swap that never applies pending edits
    /// to the user file.
    Look,
}

impl ReloadScope {
    /// The `scope` string on the wire.
    pub fn name(self) -> &'static str {
        match self {
            Self::Look => "look",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "look" => Some(Self::Look),
            _ => None,
        }
    }
}

/// What a subscriber can ask to be told about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// A notification arrived
    /// (`{"type":"notify","notification":{...}}`, the object as `list`
    /// shows it).
    Notify,
    /// A card closed
    /// (`{"type":"close","id":N,"reason":"expired|dismissed|closed|evicted"}`).
    Close,
    /// An action was invoked through `msg invoke` or a click
    /// (`{"type":"invoke","id":N,"action":"..."}`).
    Invoke,
    /// DND changed (`{"type":"dnd","dnd":"on|off","source":...,"until":...}`).
    Dnd,
    /// The notification center opened or closed
    /// (`{"type":"center","open":true}`).
    Center,
}

impl EventKind {
    pub const ALL: [Self; 5] = [
        Self::Notify,
        Self::Close,
        Self::Invoke,
        Self::Dnd,
        Self::Center,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Notify => "notify",
            Self::Close => "close",
            Self::Invoke => "invoke",
            Self::Dnd => "dnd",
            Self::Center => "center",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

impl Request<'_> {
    /// The `type` string on the wire.
    pub fn name(&self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Dismiss { .. } => "dismiss",
            Self::Go { .. } => "go",
            Self::Invoke { .. } => "invoke",
            Self::Reload { .. } => "reload",
            Self::Subscribe { .. } => "subscribe",
            Self::Dnd { .. } => "dnd",
            Self::History => "history",
            Self::Restore { .. } => "restore",
            Self::InvokeEntry { .. } => "invoke",
            Self::Clear(_) => "clear",
            Self::Center { .. } => "center",
            Self::Stack => "stack",
            Self::Version => "version",
        }
    }

    /// The request line a client sends, newline included. Strings are
    /// JSON-escaped, so any action round-trips.
    pub fn line(&self) -> String {
        #[derive(Serialize)]
        struct Line<'r> {
            protocol: u32,
            #[serde(rename = "type")]
            kind: &'static str,
            #[serde(skip_serializing_if = "Option::is_none")]
            id: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            entry: Option<u64>,
            #[serde(skip_serializing_if = "Option::is_none")]
            app: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            all: Option<bool>,
            #[serde(skip_serializing_if = "Option::is_none")]
            op: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            edge: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            output: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            bell: Option<[u32; 2]>,
            #[serde(skip_serializing_if = "Option::is_none")]
            action: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            scope: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            mode: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            events: Option<Vec<&'static str>>,
        }
        let mut line = Line {
            protocol: PROTOCOL_VERSION,
            kind: self.name(),
            id: None,
            entry: None,
            app: None,
            all: None,
            op: None,
            edge: None,
            output: None,
            bell: None,
            action: None,
            scope: None,
            mode: None,
            events: None,
        };
        match self {
            Self::List | Self::Version | Self::History | Self::Stack => {}
            Self::Restore { entry } => line.entry = *entry,
            Self::InvokeEntry { entry, action } => {
                line.entry = Some(*entry);
                line.action = Some(action.as_ref());
            }
            Self::Clear(what) => match what {
                ClearWhat::Entry(entry) => line.entry = Some(*entry),
                ClearWhat::App(app) => line.app = Some(app.as_ref()),
                ClearWhat::All => line.all = Some(true),
            },
            Self::Center {
                op,
                edge,
                output,
                bell,
            } => {
                line.op = op.map(|op| op.name());
                line.edge = edge.map(|edge| edge.name());
                line.output = output.as_deref();
                line.bell = bell.map(|bell| [bell.center, bell.width]);
            }
            Self::Dismiss { id, all } => {
                line.id = *id;
                line.all = (*all).then_some(true);
            }
            Self::Go { id } => line.id = *id,
            Self::Invoke { id, action } => {
                line.id = Some(*id);
                line.action = Some(action.as_ref());
            }
            Self::Reload { scope } => {
                line.scope = scope.map(|scope| scope.name());
            }
            Self::Dnd { mode } => {
                line.mode = mode.map(|mode| mode.name());
            }
            Self::Subscribe { events } => {
                line.events = Some(events.iter().map(|kind| kind.name()).collect());
            }
        }
        // Serializing numbers and strings into a `String` cannot fail; if
        // it ever did, the empty line gets a "malformed" reply, not a panic.
        let mut text = serde_json::to_string(&line).unwrap_or_default();
        text.push('\n');
        text
    }
}

/// Why a request line was refused. Each becomes an error reply; the
/// connection stays open (the next line is still a request).
#[derive(Debug)]
pub enum RequestError {
    Malformed(serde_json::Error),
    /// Valid JSON, but not an object: the derived `Deserialize` would also
    /// read the struct from an array such as `[1, "list"]`, which is not
    /// this protocol.
    NotAnObject,
    NoProtocol,
    WrongProtocol(u32),
    NoType,
    Unknown(String),
    /// `dismiss` without an `id` (and without `"all":true`), or `invoke`
    /// without an `id`.
    NoId,
    /// An `id` that is not a whole number that fits a `u32`.
    BadId,
    /// `reload` names a scope that does not exist.
    UnknownScope(String),
    /// `subscribe` names a kind that does not exist.
    UnknownEvent(String),
    /// `dnd` names a mode that does not exist.
    UnknownMode(String),
    /// An `entry` that is not a whole number from 1 up.
    BadEntry,
    /// `clear` names none of `entry`, `app` and `all`, or more than one.
    ClearWhat,
    /// `center` names an `op` that does not exist.
    UnknownOp(String),
    /// `center` names an `edge` that does not exist.
    UnknownEdge(String),
    /// An `app` or `output` that is empty or past 256 bytes.
    BadName(&'static str),
    /// A `bell` that is not `[center, width]` with the center no further
    /// than a width that is not 0.
    BadBell,
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(error) => write!(f, "malformed request: {error}"),
            Self::NotAnObject => write!(f, "a request is one JSON object"),
            Self::NoProtocol => write!(f, "request has no `protocol` field"),
            Self::WrongProtocol(got) => write!(
                f,
                "protocol mismatch: the request speaks {got}, this daemon speaks \
                 {PROTOCOL_VERSION}"
            ),
            Self::NoType => write!(f, "request has no `type` field"),
            Self::Unknown(name) => write!(f, "unknown request `{name}`"),
            Self::NoId => write!(
                f,
                "`dismiss` needs an `id` (or `\"all\":true`), `invoke` needs an `id`"
            ),
            Self::BadId => write!(f, "`id` takes a whole number from 1 to 4294967295"),
            Self::UnknownScope(scope) => write!(
                f,
                "unknown reload scope `{}` (the scopes are: look)",
                scope.escape_debug()
            ),
            Self::UnknownEvent(kind) => write!(
                f,
                "unknown event kind `{}` (they are: notify, close, invoke, dnd, center)",
                kind.escape_debug()
            ),
            Self::UnknownMode(mode) => write!(
                f,
                "unknown dnd mode `{}` (it takes: on, off, toggle, or nothing to read)",
                mode.escape_debug()
            ),
            Self::BadEntry => write!(
                f,
                "`entry` takes a history entry key, a whole number from 1"
            ),
            Self::ClearWhat => write!(
                f,
                "`clear` takes exactly one of `entry`, `app` or `\"all\":true`"
            ),
            Self::UnknownOp(op) => write!(
                f,
                "unknown center op `{}` (it takes: open, close, toggle, or nothing to read)",
                op.escape_debug()
            ),
            Self::UnknownEdge(edge) => write!(
                f,
                "unknown center edge `{}` (it takes: top, bottom)",
                edge.escape_debug()
            ),
            Self::BadName(key) => write!(f, "`{key}` takes 1 to 256 bytes"),
            Self::BadBell => write!(
                f,
                "`bell` takes [center, width]: whole numbers, the center no further than a width that is not 0"
            ),
        }
    }
}

/// The fields a request may have. Strings borrow from the line when they
/// have no escapes; any other field is ignored.
#[derive(Deserialize)]
struct Envelope<'a> {
    protocol: Option<u32>,
    #[serde(borrow, rename = "type")]
    kind: Option<Cow<'a, str>>,
    /// Any JSON number: whether it is a whole number that fits is checked,
    /// so a float or a huge one is refused by name, not as malformed.
    id: Option<Value>,
    /// A history entry key: any JSON number, checked like `id`.
    entry: Option<Value>,
    #[serde(borrow)]
    app: Option<Cow<'a, str>>,
    all: Option<Value>,
    #[serde(borrow)]
    op: Option<Cow<'a, str>>,
    #[serde(borrow)]
    edge: Option<Cow<'a, str>>,
    #[serde(borrow)]
    output: Option<Cow<'a, str>>,
    /// A `center` request's `[center, width]`: any JSON value, checked.
    bell: Option<Value>,
    #[serde(borrow)]
    action: Option<Cow<'a, str>>,
    /// A `reload`'s scope, absent for a plain reload.
    #[serde(borrow)]
    scope: Option<Cow<'a, str>>,
    /// A `dnd` request's mode, absent to read the mode.
    #[serde(borrow)]
    mode: Option<Cow<'a, str>>,
    events: Option<Vec<String>>,
}

/// Reads a `center` request's `[center, width]`.
fn read_bell(value: &Value) -> Option<BellAt> {
    let [center, width] = value.as_array()?.as_slice() else {
        return None;
    };
    let read = |value: &Value| value.as_u64().and_then(|n| u32::try_from(n).ok());
    BellAt::new(read(center)?, read(width)?)
}

/// Reads a `u32` id from its JSON value: whole numbers that fit, nothing
/// else (no floats, no strings, no negatives).
fn read_id(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|id| *id != 0)
}

/// Reads a history entry key from its JSON value: whole numbers from 1.
fn read_entry(value: &Value) -> Option<u64> {
    value.as_u64().filter(|key| *key != 0)
}

/// A name a request carries (`app`, `output`): 1 to 256 bytes.
fn read_name<'a>(value: Cow<'a, str>, key: &'static str) -> Result<Cow<'a, str>, RequestError> {
    if value.is_empty() || value.len() > 256 {
        return Err(RequestError::BadName(key));
    }
    Ok(value)
}

/// Parses one request line (without its newline).
pub fn parse(line: &[u8]) -> Result<Request<'_>, RequestError> {
    // JSON whitespace is these four bytes; an object is the only value
    // that starts with `{`. Anything else is refused before serde, which
    // would otherwise accept the array form of the struct.
    let first = line
        .iter()
        .find(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r'));
    if first != Some(&b'{') {
        // Keep "malformed" for what is not JSON at all (an empty line
        // included), so the message says what is wrong.
        return Err(
            match serde_json::from_slice::<serde::de::IgnoredAny>(line) {
                Err(error) => RequestError::Malformed(error),
                Ok(_) => RequestError::NotAnObject,
            },
        );
    }
    let envelope: Envelope<'_> = serde_json::from_slice(line).map_err(RequestError::Malformed)?;
    match envelope.protocol {
        None => return Err(RequestError::NoProtocol),
        Some(PROTOCOL_VERSION) => {}
        Some(other) => return Err(RequestError::WrongProtocol(other)),
    }
    let kind = envelope.kind.ok_or(RequestError::NoType)?;
    match &*kind {
        "list" => Ok(Request::List),
        "dismiss" => {
            let all = matches!(envelope.all, Some(Value::Bool(true)));
            match envelope.id {
                Some(value) => Ok(Request::Dismiss {
                    id: Some(read_id(&value).ok_or(RequestError::BadId)?),
                    all,
                }),
                None if all => Ok(Request::Dismiss { id: None, all }),
                None => Err(RequestError::NoId),
            }
        }
        "go" => match envelope.id {
            Some(value) => Ok(Request::Go {
                id: Some(read_id(&value).ok_or(RequestError::BadId)?),
            }),
            None => Ok(Request::Go { id: None }),
        },
        "invoke" => {
            // A history entry instead of a live id: `entry` wins only when
            // no `id` is given (the CLI never sends both).
            if envelope.id.is_none()
                && let Some(value) = envelope.entry
            {
                return Ok(Request::InvokeEntry {
                    entry: read_entry(&value).ok_or(RequestError::BadEntry)?,
                    action: envelope.action.unwrap_or(Cow::Borrowed("default")),
                });
            }
            let id = match envelope.id {
                Some(value) => read_id(&value).ok_or(RequestError::BadId)?,
                None => return Err(RequestError::NoId),
            };
            // Absent is `default` (what `msg invoke ID` sends); an
            // unknown key is the daemon's to refuse, with the card's keys
            // named.
            Ok(Request::Invoke {
                id,
                action: envelope.action.unwrap_or(Cow::Borrowed("default")),
            })
        }
        "reload" => {
            let scope = match envelope.scope.as_deref() {
                None => None,
                Some(name) => Some(
                    ReloadScope::parse(name)
                        .ok_or_else(|| RequestError::UnknownScope(name.to_owned()))?,
                ),
            };
            Ok(Request::Reload { scope })
        }
        "subscribe" => {
            let mut events = Vec::new();
            match envelope.events {
                // None named: every kind (a bare `scootnotify msg subscribe`).
                None => events.extend(EventKind::ALL),
                Some(names) if names.is_empty() => events.extend(EventKind::ALL),
                Some(names) => {
                    for name in names {
                        let kind =
                            EventKind::parse(&name).ok_or(RequestError::UnknownEvent(name))?;
                        if !events.contains(&kind) {
                            events.push(kind);
                        }
                    }
                }
            }
            Ok(Request::Subscribe { events })
        }
        "dnd" => {
            let mode = match envelope.mode.as_deref() {
                None => None,
                Some(name) => Some(
                    DndMode::parse(name)
                        .ok_or_else(|| RequestError::UnknownMode(name.to_owned()))?,
                ),
            };
            Ok(Request::Dnd { mode })
        }
        "history" => Ok(Request::History),
        "restore" => Ok(Request::Restore {
            entry: match envelope.entry {
                Some(value) => Some(read_entry(&value).ok_or(RequestError::BadEntry)?),
                None => None,
            },
        }),
        "clear" => {
            let all = matches!(envelope.all, Some(Value::Bool(true)));
            match (envelope.entry, envelope.app, all) {
                (Some(value), None, false) => Ok(Request::Clear(ClearWhat::Entry(
                    read_entry(&value).ok_or(RequestError::BadEntry)?,
                ))),
                (None, Some(app), false) => {
                    Ok(Request::Clear(ClearWhat::App(read_name(app, "app")?)))
                }
                (None, None, true) => Ok(Request::Clear(ClearWhat::All)),
                _ => Err(RequestError::ClearWhat),
            }
        }
        "center" => {
            let op = match envelope.op.as_deref() {
                None => None,
                Some(name) => Some(
                    CenterOp::parse(name)
                        .ok_or_else(|| RequestError::UnknownOp(name.to_owned()))?,
                ),
            };
            let edge = match envelope.edge.as_deref() {
                None => None,
                Some(name) => Some(
                    Edge::parse(name).ok_or_else(|| RequestError::UnknownEdge(name.to_owned()))?,
                ),
            };
            let output = match envelope.output {
                None => None,
                Some(name) => Some(read_name(name, "output")?),
            };
            let bell = match envelope.bell {
                None | Some(Value::Null) => None,
                Some(value) => Some(read_bell(&value).ok_or(RequestError::BadBell)?),
            };
            Ok(Request::Center {
                op,
                edge,
                output,
                bell,
            })
        }
        "version" => Ok(Request::Version),
        "stack" => Ok(Request::Stack),
        _ => Err(RequestError::Unknown(kind.into_owned())),
    }
}

/// One action, as the JSON view lists it.
#[derive(Debug, Serialize)]
pub struct ActionView<'a> {
    pub key: &'a str,
    pub label: &'a str,
}

/// One icon, as the JSON view lists it: a name, a path, or the size of
/// decoded pixels. Pixels never cross the socket.
#[derive(Debug, Serialize)]
pub struct IconView<'a> {
    /// `name`, `path` or `data`.
    pub kind: &'static str,
    pub value: Cow<'a, str>,
}

/// One live notification, as `list` shows it and `notify` events carry
/// it. Every key but `icon` is always present, `null` where not known:
/// `shown` is null until first presented, `expires` null where the card
/// never expires, `output` null where the compositor chooses. `icon` is
/// absent where the card shows none. New keys may be added; none is
/// removed or changes meaning within a protocol version.
#[derive(Debug, Serialize)]
pub struct NotificationView<'a> {
    pub id: u32,
    pub app_name: &'a str,
    pub desktop_entry: &'a str,
    pub summary: &'a str,
    /// The body with markup stripped.
    pub body: &'a str,
    /// `low`, `normal` or `critical`.
    pub urgency: &'static str,
    pub category: &'a str,
    pub actions: Vec<ActionView<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<IconView<'a>>,
    /// CLOCK_REALTIME ms at arrival.
    pub created: u64,
    /// CLOCK_REALTIME ms at first presentation, `None` until shown.
    pub shown: Option<u64>,
    /// CLOCK_REALTIME ms when the card expires, `None` where it never
    /// does (or until shown). Hover and input-idle pauses push the real
    /// deadline past this; it is recomputed from the running clock on
    /// every read.
    pub expires: Option<u64>,
    /// The pinned output, or `None` where the compositor chooses.
    pub output: Option<&'a str>,
    /// The window the card came from and its column (what a click
    /// focuses), resolved against scoot's windows when `list` asks:
    /// `scoot msg action focus-window-id WINDOW` goes there. Absent where
    /// it is not known, and always in `notify` events (an arrival never
    /// waits on scoot).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceView>,
}

/// Where a card came from, in the JSON view.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SourceView {
    /// The scoot window id.
    pub window: u64,
    /// Its column, 1-based left to right on its workspace (0: floating).
    pub column: u32,
}

/// The JSON view of one live card: `list` shows these, `notify` events
/// carry one. `output` is the pinned output name, if any.
pub fn view<'a>(
    note: &'a Notification,
    now: Instant,
    now_ms: u64,
    output: Option<&'a str>,
    source: Option<crate::origin::Source>,
) -> NotificationView<'a> {
    NotificationView {
        id: note.id,
        app_name: &note.app_name,
        desktop_entry: &note.desktop_entry,
        summary: &note.summary,
        body: &note.plain_body,
        urgency: match note.urgency {
            Urgency::Low => "low",
            Urgency::Normal => "normal",
            Urgency::Critical => "critical",
        },
        category: &note.category,
        actions: note
            .actions
            .iter()
            .map(|pair| ActionView {
                key: &pair.key,
                label: &pair.label,
            })
            .collect(),
        icon: match note.shown_icon() {
            crate::model::store::Icon::None => None,
            crate::model::store::Icon::Name(name) => Some(IconView {
                kind: "name",
                value: Cow::Borrowed(name),
            }),
            crate::model::store::Icon::Path(path) => Some(IconView {
                kind: "path",
                value: Cow::Borrowed(path),
            }),
            crate::model::store::Icon::Data(image) => Some(IconView {
                kind: "data",
                // The size, never the pixels.
                value: Cow::Owned(format!("{}x{}", image.width, image.height)),
            }),
        },
        created: note.created_ms,
        shown: note.shown_ms,
        expires: note.clock.deadline().map(|at| {
            now_ms.saturating_add(
                at.saturating_duration_since(now)
                    .as_millis()
                    .min(u128::from(u64::MAX)) as u64,
            )
        }),
        output,
        source: source.map(|source| SourceView {
            window: source.window,
            column: source.column,
        }),
    }
}

/// One history entry, as `history` shows it: what a closed or held
/// card left behind. `key` names it to `clear`, `restore` and `invoke`.
/// `id` is the id the client was told: `open` says whether it is still
/// the client's (a card DND or a rule held, never closed; only then are
/// `actions` listed and invokable). A closed entry's id was invalidated
/// by its `NotificationClosed`, so `restore` re-shows it under a new id.
/// New keys may be added; none is removed or changes meaning within a
/// protocol version.
#[derive(Debug, Serialize)]
pub struct HistoryView<'a> {
    pub key: u64,
    pub id: u32,
    pub open: bool,
    /// An open entry's actions; empty for a closed one.
    pub actions: Vec<ActionView<'a>>,
    pub app_name: &'a str,
    pub desktop_entry: &'a str,
    pub summary: &'a str,
    /// The body with markup stripped.
    pub body: &'a str,
    /// `low`, `normal` or `critical`.
    pub urgency: &'static str,
    pub category: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<IconView<'a>>,
    /// CLOCK_REALTIME ms at arrival.
    pub created: u64,
    /// Whether the entry has been seen: shown in the open center, or its
    /// card was on screen and closed for a reason other than expiry (an
    /// expiry is put away unseen).
    pub seen: bool,
}

/// The JSON view of one history entry.
pub fn history_view(entry: &HistoryEntry) -> HistoryView<'_> {
    use crate::model::history::IconName;
    HistoryView {
        key: entry.key,
        id: entry.id,
        open: entry.open,
        actions: entry
            .actions
            .iter()
            .map(|pair| ActionView {
                key: &pair.key,
                label: &pair.label,
            })
            .collect(),
        app_name: &entry.app_name,
        desktop_entry: &entry.desktop_entry,
        summary: &entry.summary,
        body: &entry.body,
        urgency: match entry.urgency {
            Urgency::Low => "low",
            Urgency::Normal => "normal",
            Urgency::Critical => "critical",
        },
        category: &entry.category,
        icon: match &entry.icon {
            None => None,
            Some(IconName::Name(name)) => Some(IconView {
                kind: "name",
                value: Cow::Borrowed(name),
            }),
            Some(IconName::Path(path)) => Some(IconView {
                kind: "path",
                value: Cow::Borrowed(path),
            }),
        },
        created: entry.created_ms,
        seen: entry.seen,
    }
}

/// An event on a subscribed connection.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event<'a> {
    /// A notification arrived, shown as `list` shows it. Boxed: the
    /// view is the enum's largest variant by far, and events are rare
    /// (bounded by the sender rate limit), so the indirection costs
    /// nothing measurable.
    Notify {
        notification: Box<NotificationView<'a>>,
    },
    /// A card closed: `expired`, `dismissed`, `closed`
    /// (`CloseNotification`) or `evicted` (the live cap).
    Close { id: u32, reason: &'static str },
    /// An action was invoked, through `msg invoke` or a click.
    Invoke { id: u32, action: &'a str },
    /// DND changed, through `msg dnd`, a bind, the bar, the center or
    /// quiet hours: the mode, what set it (`manual`, `schedule`,
    /// `default`), and when it next changes by itself (CLOCK_REALTIME ms,
    /// null when nothing will).
    Dnd {
        dnd: &'a str,
        source: &'static str,
        until: Option<u64>,
    },
    /// The notification center opened or closed.
    Center { open: bool },
}

impl CloseReason {
    /// The event's reason string.
    pub fn name(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Dismissed => "dismissed",
            Self::Closed => "closed",
            Self::Evicted => "evicted",
        }
    }
}

/// The last line a subscriber the daemon is about to drop can be sent:
/// the shared connection's, re-exported so the client's and tests name
/// the same line the daemon writes.
pub use scootui::control::DROPPED;

/// Appends `event` and its newline to `out`.
pub fn write_event(out: &mut Vec<u8>, event: &Event<'_>) {
    let start = out.len();
    if serde_json::to_writer(&mut *out, event).is_err() {
        out.truncate(start);
        return;
    }
    out.push(b'\n');
}

/// A reply line.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Reply<'a> {
    /// The answer to `list`: the live cards, oldest first.
    Notifications {
        notifications: Vec<NotificationView<'a>>,
    },
    /// The answer to `history`: the ring, oldest first.
    History {
        history: Vec<HistoryView<'a>>,
    },
    /// The answer to `dnd`: the mode after the request ran, what set it,
    /// when it next changes by itself (CLOCK_REALTIME ms, or null), and
    /// quiet hours (`{"from":"22:00","to":"07:00"}`, or null).
    Dnd {
        dnd: &'a str,
        source: &'static str,
        until: Option<u64>,
        schedule: Option<ScheduleView>,
    },
    /// The answer to `restore`: the id the card shows under.
    Restored {
        id: u32,
    },
    /// The answer to `invoke` with an `entry`: the id the action went
    /// out for.
    Invoked {
        id: u32,
    },
    /// The answer to `clear`: how many entries went.
    Cleared {
        count: usize,
    },
    /// The answer to `center`: where the panel stands after the request,
    /// with its rows' rectangles.
    Center(Box<crate::center::view::CenterView>),
    /// The answer to `stack`: the surface's placement and every card's
    /// rectangles, at rest.
    Stack(Box<StackView>),
    Ok {
        /// The scoped-reload receipt: a look-scoped reload carries one
        /// (`"look"`), so the CLI can tell a scoped reply from a plain one.
        /// Plain reloads leave this absent, keeping their reply
        /// byte-identical (`{"type":"ok"}`).
        #[serde(skip_serializing_if = "Option::is_none")]
        scope: Option<&'a str>,
    },
    Version {
        protocol: u32,
        version: &'a str,
    },
    /// The answer to `subscribe`: the kinds this connection now carries.
    Subscribed {
        events: Vec<&'static str>,
    },
    Error {
        #[serde(serialize_with = "display")]
        message: &'a dyn fmt::Display,
    },
}

/// Quiet hours, as the `dnd` reply shows them.
#[derive(Debug, Serialize)]
pub struct ScheduleView {
    pub from: String,
    pub to: String,
}

impl ScheduleView {
    /// The view of `schedule`.
    pub fn of(schedule: crate::model::schedule::Schedule) -> Self {
        use crate::model::schedule::hhmm;
        let text = |minutes| String::from_utf8_lossy(&hhmm(minutes)).into_owned();
        Self {
            from: text(schedule.from_minutes()),
            to: text(schedule.to_minutes()),
        }
    }
}

/// Serializes through `Display` without an intermediate `String`.
fn display<S: Serializer>(value: &&dyn fmt::Display, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(*value)
}

/// Appends `reply` and its newline to `out`.
pub fn write_reply(out: &mut Vec<u8>, reply: &Reply<'_>) {
    let start = out.len();
    if serde_json::to_writer(&mut *out, reply).is_err() {
        // Writing into a `Vec` cannot fail and every field serializes, so
        // this is unreachable; if it ever happened, a fixed line beats a
        // half-written one.
        out.truncate(start);
        out.extend_from_slice(br#"{"type":"error","message":"internal: reply failed to encode"}"#);
    }
    out.push(b'\n');
}
