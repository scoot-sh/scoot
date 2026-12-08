//! The control protocol: one JSON object per line, each way.
//!
//! A request names the protocol it speaks and what it asks for:
//!
//! ```text
//! {"protocol":1,"type":"query"}
//! ```
//!
//! and gets exactly one reply line, an object tagged by `type`:
//!
//! ```text
//! {"type":"modules","modules":[{"id":"clock","section":"center","output":"DP-1","text":"3:07 pm","class":"normal"}]}
//! {"type":"version","protocol":1,"version":"0.1.0"}
//! {"type":"ok"}
//! {"type":"bar","visible":false}
//! {"type":"error","message":"..."}
//! ```
//!
//! A `reload-look` re-reads only the look layer under a snapshot of the
//! config file, so a look swap never applies pending edits. A plain
//! `reload` re-reads both (a `reload` with `"scope":"look"` reads only the
//! layer too, kept for older clients; new clients send `reload-look`). Any
//! other scope is refused by name, never silently treated as a plain
//! reload (which would apply those edits).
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
//! (The shape follows scootbg's `protocol.rs`: line framing, versioned
//! envelope, borrowed parse, buffered replies. The requests are the bar's
//! own.)

use std::borrow::Cow;
use std::fmt;

use scoot_rt::fade::{Easing, Fade, MAX_DURATION_MS};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

/// Bumped whenever a wire change would make an old client or daemon
/// misread a new one.
pub const PROTOCOL_VERSION: u32 = 1;

/// A `toast`'s full scale when the request names none: full volume, full
/// brightness.
pub const TOAST_MAX_DEFAULT: u32 = 100;
/// The most a `toast`'s `max` takes. Past it a request is refused by name:
/// the bar draws the value on a track, and a nonsensical bound is a bug, not
/// a scale.
pub const TOAST_MAX_LIMIT: u32 = 1000;

/// What a client can ask for.
///
/// ```text
/// {"protocol":1,"type":"query"}
/// {"protocol":1,"type":"reload"}
/// {"protocol":1,"type":"reload","scope":"look"}
/// {"protocol":1,"type":"reload-look"}
/// {"protocol":1,"type":"reload-look","fade-ms":500,"easing":"ease-out"}
/// {"protocol":1,"type":"hide"}
/// {"protocol":1,"type":"show"}
/// {"protocol":1,"type":"toggle"}
/// {"protocol":1,"type":"version"}
/// {"protocol":1,"type":"kill"}
/// {"protocol":1,"type":"set","id":"clock","value":{...}}
/// {"protocol":1,"type":"query","id":"status"}
/// {"protocol":1,"type":"layout"}
/// {"protocol":1,"type":"invoke","id":"volume","action":"raise","arg":5,"output":"DP-1"}
/// {"protocol":1,"type":"toast","source":"volume","value":49,"max":100}
/// {"protocol":1,"type":"toast","source":"volume","value":49,"max":100,"muted":true}
/// {"protocol":1,"type":"highlight-window","window":12,"hue":280}
/// {"protocol":1,"type":"highlight-window"}
/// {"protocol":1,"type":"subscribe","events":["module","output"]}
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request<'a> {
    /// Each placed module's current state, as JSON; only module `id`'s when
    /// one is named.
    Query { id: Option<Cow<'a, str>> },
    /// Each placed module's rectangle on every output, as last drawn.
    Layout,
    /// Run module `id`'s action `action` (a module-defined action, or a
    /// trigger: `click`, `right-click`, `middle-click`, `scroll-up`,
    /// `scroll-down`, which runs the configured binding) exactly as a click
    /// or scroll would, with `arg` (a whole number, a scroll's steps) on
    /// `output` (by default the first that shows the module).
    Invoke {
        id: Cow<'a, str>,
        action: Cow<'a, str>,
        arg: Option<i32>,
        output: Option<Cow<'a, str>>,
    },
    /// A short, history-free toast: `value` of `max` for the module `source`
    /// (a placed module's id), emerging from that module's rectangle on the
    /// bar and sliding back into it. Without that module placed on the
    /// chosen output it enters from the bar's usual corner; with no bar at
    /// all the request is an error (the caller falls back to the OSD).
    /// `muted` appends "(muted)" to the line. Answered `ok` once the toast
    /// exists; a burst of requests keeps one popup and extends its hold.
    Toast {
        source: Cow<'a, str>,
        value: u32,
        max: u32,
        muted: bool,
    },
    /// Mark the minimap column whose focused window is `window` (a
    /// notification card's source) in `hue`, the card's app color in
    /// degrees; without a `window` it clears the mark. A bar without the
    /// minimap, or with `app-colors = false`, accepts it and marks
    /// nothing (or in the accent). Best effort: scootnotify sends it on
    /// hover and does not wait for the reply.
    HighlightWindow {
        window: Option<u64>,
        hue: Option<u32>,
    },
    /// Dedicate this connection to events of these kinds.
    Subscribe { events: Vec<EventKind> },
    /// Re-read the config file and live-apply it. Without a scope both
    /// the file and the look layer are re-read; with `"look"` only the
    /// look layer is, under a snapshot of the file.
    Reload { scope: Option<ReloadScope> },
    /// Re-read only the look layer under a snapshot of the config file, as
    /// [`Request::Reload`] with the look scope does. A distinct verb rather
    /// than a field: a bar older than the look scope ignores unknown fields
    /// and would run a *plain* reload on `reload` + `scope`, applying the
    /// pending edits the scope exists to skip, before the client could
    /// refuse. An old bar answers this verb with an ordinary
    /// unknown-request `error`, which refuses the swap with nothing applied.
    ///
    /// `fade` is the look change's timing (`fade-ms`, `easing`: the
    /// compositor's, from the look's `[wallpaper]` transition), over which
    /// the bar cross-fades its palette; without one the new look lands at
    /// once. The two fields are additive: a bar older than them ignores
    /// them and lands the look at once, as before.
    ReloadLook { fade: Option<Fade> },
    /// Destroy every bar surface and buffer, releasing the exclusive zone.
    Hide,
    /// Make the bars again.
    Show,
    /// [`Request::Hide`] if shown, [`Request::Show`] if hidden.
    Toggle,
    /// Stop the daemon.
    Kill,
    /// The daemon's version and protocol.
    Version,
    /// A value for module `id` ([`crate::modules::Module::on_set`]): only a
    /// `push` module takes one; any other is refused loudly.
    Set { id: Cow<'a, str>, value: Value },
}

/// A `reload`'s scope: what it re-reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadScope {
    /// Only the look layer, under a snapshot of the config file from the
    /// last successful plain load: a look swap that never applies pending
    /// edits.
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
    /// A module's view changed (`{"type":"module", ...}`, as `query` lists it).
    Module,
    /// An output was added or removed (`{"type":"output", ...}`).
    Output,
}

impl EventKind {
    pub const ALL: [Self; 2] = [Self::Module, Self::Output];

    pub fn name(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Output => "output",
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
            Self::Query { .. } => "query",
            Self::Layout => "layout",
            Self::Toast { .. } => "toast",
            Self::HighlightWindow { .. } => "highlight-window",
            Self::Invoke { .. } => "invoke",
            Self::Subscribe { .. } => "subscribe",
            Self::Reload { .. } => "reload",
            Self::ReloadLook { .. } => "reload-look",
            Self::Hide => "hide",
            Self::Show => "show",
            Self::Toggle => "toggle",
            Self::Kill => "kill",
            Self::Version => "version",
            Self::Set { .. } => "set",
        }
    }

    /// The request line a client sends, newline included. Strings are
    /// JSON-escaped, so any id round-trips; the value goes over raw.
    pub fn line(&self) -> String {
        #[derive(Serialize)]
        struct Line<'r> {
            protocol: u32,
            #[serde(rename = "type")]
            kind: &'static str,
            #[serde(skip_serializing_if = "Option::is_none")]
            id: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            value: Option<Value>,
            #[serde(skip_serializing_if = "Option::is_none")]
            source: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            max: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            muted: Option<bool>,
            #[serde(skip_serializing_if = "Option::is_none")]
            window: Option<u64>,
            #[serde(skip_serializing_if = "Option::is_none")]
            hue: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            action: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            arg: Option<i32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            output: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            scope: Option<&'r str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            events: Option<Vec<&'static str>>,
            #[serde(skip_serializing_if = "Option::is_none", rename = "fade-ms")]
            fade_ms: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            easing: Option<&'static str>,
        }
        let mut line = Line {
            protocol: PROTOCOL_VERSION,
            kind: self.name(),
            id: None,
            value: None,
            source: None,
            max: None,
            muted: None,
            window: None,
            hue: None,
            action: None,
            arg: None,
            output: None,
            scope: None,
            events: None,
            fade_ms: None,
            easing: None,
        };
        match self {
            Self::Set { id, value } => {
                line.id = Some(id.as_ref());
                line.value = Some(value.clone());
            }
            Self::Query { id } => line.id = id.as_deref(),
            Self::Toast {
                source,
                value,
                max,
                muted,
            } => {
                line.source = Some(source.as_ref());
                line.value = Some(Value::from(*value));
                line.max = Some(*max);
                line.muted = Some(*muted);
            }
            Self::HighlightWindow { window, hue } => {
                line.window = *window;
                line.hue = *hue;
            }
            Self::Invoke {
                id,
                action,
                arg,
                output,
            } => {
                line.id = Some(id.as_ref());
                line.action = Some(action.as_ref());
                line.arg = *arg;
                line.output = output.as_deref();
            }
            Self::Subscribe { events } => {
                line.events = Some(events.iter().map(|kind| kind.name()).collect());
            }
            Self::Layout | Self::Hide | Self::Show | Self::Toggle | Self::Kill | Self::Version => {}
            Self::ReloadLook { fade } => {
                line.fade_ms = fade.map(Fade::duration_ms);
                line.easing = fade.map(|fade| fade.easing.name());
            }
            Self::Reload { scope } => {
                line.scope = scope.map(|scope| scope.name());
            }
        }
        // Serializing strings and numbers into a `String` cannot fail; if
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
    /// read the struct from an array such as `[1, "kill"]`, which is not
    /// this protocol.
    NotAnObject,
    NoProtocol,
    WrongProtocol(u32),
    NoType,
    Unknown(String),
    /// `set` without an `id`.
    NoId,
    /// `set` without a `value`.
    NoValue,
    /// `invoke` without an `action`.
    NoAction,
    /// `invoke`'s `arg` is not a whole number that fits.
    BadArg,
    /// `toast` without a `source`.
    NoSource,
    /// `toast`'s `value` is not a whole number that fits.
    BadToastValue,
    /// `toast`'s `max` is not 1 to [`TOAST_MAX_LIMIT`].
    BadToastMax,
    /// `highlight-window`'s `window` is not a whole number that fits.
    BadWindow,
    /// `highlight-window`'s `hue` is not a whole number that fits.
    BadHue,
    /// `subscribe` names a kind that does not exist.
    UnknownEvent(String),
    /// `reload` names a scope that does not exist.
    UnknownScope(String),
    /// `reload-look`'s `fade-ms` is not a whole number of milliseconds
    /// within range.
    BadFade,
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
                "`set` and `invoke` need an `id` (a module id, as `query` lists them)"
            ),
            Self::NoValue => write!(f, "`set` needs a `value` (a JSON value for the module)"),
            Self::NoAction => write!(
                f,
                "`invoke` needs an `action` (a module's action, or click, right-click, \
                 middle-click, scroll-up or scroll-down)"
            ),
            Self::BadArg => write!(f, "`arg` takes a whole number"),
            Self::NoSource => write!(
                f,
                "`toast` needs a `source` (the module id it emerges from)"
            ),
            Self::BadToastValue => write!(f, "`toast`'s `value` takes a whole number"),
            Self::BadToastMax => write!(
                f,
                "`toast`'s `max` takes a whole number, 1 to {TOAST_MAX_LIMIT}"
            ),
            Self::BadWindow => write!(f, "`highlight-window`'s `window` takes a whole window id"),
            Self::BadHue => write!(
                f,
                "`highlight-window`'s `hue` takes a whole number of degrees"
            ),
            Self::UnknownEvent(kind) => write!(
                f,
                "unknown event kind `{}` (they are: module, output)",
                kind.escape_debug()
            ),
            Self::UnknownScope(scope) => write!(
                f,
                "unknown reload scope `{}` (the scopes are: look)",
                scope.escape_debug()
            ),
            Self::BadFade => write!(
                f,
                "`fade-ms` takes a whole number of milliseconds, 0 to {MAX_DURATION_MS}"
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
    #[serde(borrow)]
    id: Option<Cow<'a, str>>,
    /// Present even when `null` (a `push` module's way to clear): serde
    /// would read `"value": null` as absent into an `Option<Value>`.
    #[serde(default, deserialize_with = "present")]
    value: Option<Value>,
    #[serde(borrow)]
    action: Option<Cow<'a, str>>,
    /// A `toast`'s module id: the module it emerges from.
    #[serde(borrow)]
    source: Option<Cow<'a, str>>,
    /// A `toast`'s full-scale bound: any JSON number, checked like `arg`.
    max: Option<Value>,
    /// A `toast`'s mute note.
    muted: Option<bool>,
    /// A `highlight-window`'s source window: any JSON value, checked like
    /// `arg`, and `null` or absent clears.
    window: Option<Value>,
    /// A `highlight-window`'s app hue in degrees: any JSON number, checked
    /// like `arg`.
    hue: Option<Value>,
    /// Any JSON number: whether it is a whole number that fits is checked,
    /// so a float or a huge one is refused by name, not as malformed.
    arg: Option<Value>,
    #[serde(borrow)]
    output: Option<Cow<'a, str>>,
    /// A `reload`'s scope, absent for a plain reload.
    #[serde(borrow)]
    scope: Option<Cow<'a, str>>,
    events: Option<Vec<String>>,
    /// A `reload-look`'s cross-fade length: any JSON value, checked like
    /// `arg`, so a float or a string is refused by name.
    #[serde(rename = "fade-ms")]
    fade_ms: Option<Value>,
    /// A `reload-look`'s cross-fade curve, by name.
    #[serde(borrow)]
    easing: Option<Cow<'a, str>>,
}

/// A `reload-look`'s fade: `None` without `fade-ms` (or with `0`: the look
/// lands at once). An easing this build does not know is the default curve
/// rather than a refusal: a newer compositor may name a newer one, and a
/// refused reload would roll the whole look change back over a curve.
fn fade(fade_ms: Option<&Value>, easing: Option<&str>) -> Result<Option<Fade>, RequestError> {
    let Some(value) = fade_ms.filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let ms = value
        .as_u64()
        .and_then(|ms| u32::try_from(ms).ok())
        .filter(|&ms| ms <= MAX_DURATION_MS)
        .ok_or(RequestError::BadFade)?;
    let easing = easing.and_then(Easing::from_name).unwrap_or_default();
    Ok(Fade::new(ms, easing))
}

/// A value that is there, whatever it is, `null` included.
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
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
        "query" => Ok(Request::Query { id: envelope.id }),
        "layout" => Ok(Request::Layout),
        "toast" => {
            let source = envelope.source.ok_or(RequestError::NoSource)?;
            let value = match envelope.value {
                Some(value) => value
                    .as_u64()
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or(RequestError::BadToastValue)?,
                None => return Err(RequestError::BadToastValue),
            };
            let max = match envelope.max {
                None | Some(Value::Null) => TOAST_MAX_DEFAULT,
                Some(value) => value
                    .as_u64()
                    .and_then(|max| u32::try_from(max).ok())
                    .filter(|&max| (1..=TOAST_MAX_LIMIT).contains(&max))
                    .ok_or(RequestError::BadToastMax)?,
            };
            Ok(Request::Toast {
                source,
                value,
                max,
                muted: envelope.muted.unwrap_or(false),
            })
        }
        "highlight-window" => {
            let window = match envelope.window {
                None | Some(Value::Null) => None,
                Some(value) => Some(value.as_u64().ok_or(RequestError::BadWindow)?),
            };
            let hue = match envelope.hue {
                None | Some(Value::Null) => None,
                Some(value) => Some(
                    value
                        .as_u64()
                        .and_then(|hue| u32::try_from(hue).ok())
                        .ok_or(RequestError::BadHue)?,
                ),
            };
            Ok(Request::HighlightWindow { window, hue })
        }
        "invoke" => {
            let id = envelope.id.ok_or(RequestError::NoId)?;
            let action = envelope.action.ok_or(RequestError::NoAction)?;
            let arg = match envelope.arg {
                None | Some(Value::Null) => None,
                Some(value) => Some(
                    value
                        .as_i64()
                        .and_then(|n| i32::try_from(n).ok())
                        .ok_or(RequestError::BadArg)?,
                ),
            };
            Ok(Request::Invoke {
                id,
                action,
                arg,
                output: envelope.output,
            })
        }
        "subscribe" => {
            let mut events = Vec::new();
            match envelope.events {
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
        // The look-scoped reload as its own verb (see the variant's docs):
        // an old bar has no such arm and answers `Unknown`, which refuses
        // cleanly with nothing applied.
        "reload-look" => Ok(Request::ReloadLook {
            fade: fade(envelope.fade_ms.as_ref(), envelope.easing.as_deref())?,
        }),
        "hide" => Ok(Request::Hide),
        "show" => Ok(Request::Show),
        "toggle" => Ok(Request::Toggle),
        "kill" => Ok(Request::Kill),
        "version" => Ok(Request::Version),
        "set" => {
            let id = envelope.id.ok_or(RequestError::NoId)?;
            let value = envelope.value.ok_or(RequestError::NoValue)?;
            Ok(Request::Set { id, value })
        }
        _ => Err(RequestError::Unknown(kind.into_owned())),
    }
}

/// One placed module's state on one output, as a `query` reply lists it.
/// Every key but `icon` is always present, `null` when not known (yet):
/// `output` is null where the compositor never named the output. `icon`
/// is absent where the module shows none. New keys may be added; none is
/// removed or changes meaning within a protocol version.
#[derive(Debug, Serialize)]
pub struct ModuleView<'a> {
    /// The module id, as `--left`/`--center`/`--right` (and `query`) name
    /// it.
    pub id: &'a str,
    /// Where it is placed: `left`, `center` or `right`.
    pub section: &'static str,
    /// `wl_output.name` (`DP-1`), if the compositor sent one.
    pub output: Option<&'a str>,
    /// What it shows.
    pub text: &'a str,
    /// Its state class: `normal`, `warn`, `urgent` or `muted`.
    pub class: &'static str,
    /// A glyph shown before the text, if it shows one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<char>,
    /// Its tooltip, where it has one (absent while empty).
    #[serde(skip_serializing_if = "is_empty")]
    pub tooltip: &'a str,
    /// What it holds that is not text, where it has something (the
    /// workspaces module: `{"active": 2, "workspaces": [1, 2, 3]}`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}

/// One rectangle, logical pixels in the compositor's global space (the
/// space `scoot msg pointer` takes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// One module's place on one output's bar.
#[derive(Debug, Serialize)]
pub struct PlacedRect<'a> {
    pub id: &'a str,
    pub section: &'static str,
    #[serde(flatten)]
    pub rect: Rect,
}

/// A size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Extent {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// An event on a subscribed connection.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event<'a> {
    /// A module's view changed, shown as `query` lists it.
    Module(ModuleView<'a>),
    /// An output came or went.
    Output {
        change: &'static str,
        name: Option<&'a str>,
    },
}

/// The last line a subscriber the daemon is about to drop can be sent:
/// the shared connection's, re-exported so the bar's client and tests
/// name the same line the daemon writes.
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
    Ok {
        /// The scoped-reload receipt: a look-scoped reload carries one
        /// (`"look"`), so the CLI can tell a scoped reply from a plain one.
        /// Plain reloads leave this absent, keeping their reply
        /// byte-identical (`{"type":"ok"}`). The scoped reload travels as
        /// the `reload-look` verb, so a bar older than the look scope never
        /// sends `ok` here at all: it answers the unknown verb with an
        /// `error`.
        #[serde(skip_serializing_if = "Option::is_none")]
        scope: Option<&'a str>,
    },
    /// Whether the bars are shown now, after a `hide`, `show` or `toggle`.
    Bar {
        visible: bool,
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

/// For `skip_serializing_if`, which hands over a reference to the field.
fn is_empty(text: &&str) -> bool {
    text.is_empty()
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
