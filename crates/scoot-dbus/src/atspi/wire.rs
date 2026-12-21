//! The bytes: answers to a screen reader's calls, worked out from the
//! table alone, and the bodies of the signals that say what changed. Pure:
//! the bridge sends what this writes.

use std::fmt::Write as _;

use super::role;
use super::tree::{NO_PARENT, NodeId, Text, TextKind, Tree, char_slice};
use crate::proto::{Reader, Writer};

/// The application's object, as AT-SPI names it.
pub const ROOT_PATH: &str = "/org/a11y/atspi/accessible/root";
/// Every other node's object is this and its id.
pub const NODE_PREFIX: &str = "/org/a11y/atspi/accessible/";
/// The reference to nothing (`GetChildAtIndex` past the end).
pub const NULL_PATH: &str = "/org/a11y/atspi/null";

pub const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
pub const APPLICATION: &str = "org.a11y.atspi.Application";
pub const COMPONENT: &str = "org.a11y.atspi.Component";
pub const TEXT: &str = "org.a11y.atspi.Text";
pub const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
pub const PEER: &str = "org.freedesktop.DBus.Peer";
pub const EVENT_OBJECT: &str = "org.a11y.atspi.Event.Object";
pub const EVENT_WINDOW: &str = "org.a11y.atspi.Event.Window";

pub const UNKNOWN_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";
pub const UNKNOWN_OBJECT: &str = "org.freedesktop.DBus.Error.UnknownObject";
pub const UNKNOWN_PROPERTY: &str = "org.freedesktop.DBus.Error.UnknownProperty";
pub const INVALID_ARGS: &str = "org.freedesktop.DBus.Error.InvalidArgs";

/// `Component.GetLayer`'s answers (`AtspiComponentLayer`).
const LAYER_WIDGET: u32 = 3;
const LAYER_WINDOW: u32 = 7;

/// What the answers need besides the table.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// Our unique name on the accessibility bus.
    pub unique: String,
    /// The registry's desktop: the application's parent, once embedded.
    pub desktop: (String, String),
    /// The id the registry gave the application (`Application.Id`).
    pub id: i32,
    /// `Application.ToolkitName`.
    pub toolkit: &'static str,
    /// `Application.Version`.
    pub version: &'static str,
    /// `Accessible.Locale` and `Application.GetLocale`.
    pub locale: String,
}

/// How to answer a call.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// A method return with this body.
    Return(&'static str, Vec<u8>),
    /// An error of this name.
    Error(&'static str),
    /// `Application.Id` was set to this: a method return with no body.
    SetId(i32),
}

/// The node an object path names.
pub fn node_of(path: &str) -> Option<NodeId> {
    if path == ROOT_PATH {
        return Some(0);
    }
    let digits = path.strip_prefix(NODE_PREFIX)?;
    if digits.is_empty() || digits.len() > 5 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // "0" is the root's, which has a name of its own; no leading zeros.
    if digits.starts_with('0') {
        return None;
    }
    digits.parse().ok()
}

/// Node `id`'s object path, into `out`.
pub fn path_of(id: NodeId, out: &mut String) {
    out.clear();
    if id == 0 {
        out.push_str(ROOT_PATH);
    } else {
        out.push_str(NODE_PREFIX);
        let _ = write!(out, "{id}");
    }
}

/// A reference, `(so)`.
pub fn write_ref(w: &mut Writer, bus: &str, path: &str) {
    w.open_struct();
    w.str(bus);
    w.str(path);
    w.close_struct();
}

fn write_node_ref(w: &mut Writer, ctx: &Context, id: NodeId, scratch: &mut String) {
    path_of(id, scratch);
    write_ref(w, &ctx.unique, scratch);
}

/// Node `id`'s parent as a reference: the desktop for the application.
fn write_parent(w: &mut Writer, tree: &Tree, ctx: &Context, id: NodeId, scratch: &mut String) {
    match tree.get(id).map(|node| node.parent) {
        Some(parent) if parent != NO_PARENT => write_node_ref(w, ctx, parent, scratch),
        _ if id == 0 && !ctx.desktop.0.is_empty() => write_ref(w, &ctx.desktop.0, &ctx.desktop.1),
        _ => write_ref(w, "", NULL_PATH),
    }
}

/// The interfaces node `id` answers on.
fn interfaces(tree: &Tree, id: NodeId) -> &'static [&'static str] {
    if id == 0 {
        &[ACCESSIBLE, APPLICATION, COMPONENT]
    } else if has_text(tree, id) {
        &[ACCESSIBLE, COMPONENT, TEXT]
    } else {
        &[ACCESSIBLE, COMPONENT]
    }
}

/// Whether node `id` is a field, with a `Text` interface.
fn has_text(tree: &Tree, id: NodeId) -> bool {
    tree.get(id)
        .is_some_and(|node| node.text.kind != TextKind::None)
}

/// A return's body was written into the writer handed in.
#[derive(Debug, PartialEq, Eq)]
pub struct Written;

/// How to answer a call, the body (for a return) in the writer
/// [`answer_into`] was handed.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    Return(&'static str, Written),
    Error(&'static str),
    SetId(i32),
}

fn put(w: &mut Writer, build: impl FnOnce(&mut Writer)) -> Written {
    build(w);
    Written
}

/// The answer to `member` of `interface` on `path`, with `args` (of
/// `signature`), from `tree`.
pub fn answer(
    tree: &Tree,
    ctx: &Context,
    path: &str,
    interface: &str,
    member: &str,
    signature: &str,
    args: &[u8],
) -> Answer {
    let mut w = Writer::new();
    let mut scratch = String::new();
    match answer_into(
        tree,
        ctx,
        path,
        interface,
        member,
        signature,
        args,
        &mut w,
        &mut scratch,
    ) {
        Reply::Return(sig, Written) => Answer::Return(sig, w.take_body().unwrap_or_default()),
        Reply::Error(name) => Answer::Error(name),
        Reply::SetId(id) => Answer::SetId(id),
    }
}

/// As [`answer`], with a return's body written into `w` (emptied
/// first) and `scratch` for the paths: a bridge that keeps both answers
/// with no allocation once they have grown.
#[allow(clippy::too_many_arguments)]
pub fn answer_into(
    tree: &Tree,
    ctx: &Context,
    path: &str,
    interface: &str,
    member: &str,
    signature: &str,
    args: &[u8],
    w: &mut Writer,
    scratch: &mut String,
) -> Reply {
    w.reset();
    if interface == PEER {
        return match member {
            "Ping" => Reply::Return("", Written),
            _ => Reply::Error(UNKNOWN_METHOD),
        };
    }
    let Some(id) = node_of(path).filter(|&id| usize::from(id) < tree.len()) else {
        return Reply::Error(UNKNOWN_OBJECT);
    };
    let mut args = Reader::le(args);
    match (interface, member, signature) {
        (PROPERTIES, "Get", "ss") => {
            let (Ok(iface), Ok(name)) = (args.str(), args.str()) else {
                return Reply::Error(INVALID_ARGS);
            };
            if !property(w, tree, ctx, id, iface, name, scratch) {
                return Reply::Error(UNKNOWN_PROPERTY);
            }
            Reply::Return("v", Written)
        }
        (PROPERTIES, "GetAll", "s") => {
            let Ok(iface) = args.str() else {
                return Reply::Error(INVALID_ARGS);
            };
            let names: &[&str] = match iface {
                ACCESSIBLE => &[
                    "Name",
                    "Description",
                    "Parent",
                    "ChildCount",
                    "Locale",
                    "AccessibleId",
                    "HelpText",
                ],
                APPLICATION if id == 0 => &[
                    "ToolkitName",
                    "Version",
                    "ToolkitVersion",
                    "AtspiVersion",
                    "InterfaceVersion",
                    "Id",
                ],
                TEXT if has_text(tree, id) => &["CharacterCount", "CaretOffset"],
                _ => &[],
            };
            Reply::Return(
                "a{sv}",
                put(w, |w| {
                    if let Some(array) = w.open_array(8) {
                        for name in names {
                            w.open_struct();
                            w.str(name);
                            property(w, tree, ctx, id, iface, name, scratch);
                            w.close_struct();
                        }
                        w.close_array(array);
                    }
                }),
            )
        }
        (PROPERTIES, "Set", "ssv") => {
            let (Ok(iface), Ok(name), Ok(value)) = (args.str(), args.str(), args.variant_raw())
            else {
                return Reply::Error(INVALID_ARGS);
            };
            if id != 0 || iface != APPLICATION || name != "Id" || value.signature() != "i" {
                return Reply::Error(UNKNOWN_PROPERTY);
            }
            match value.read().i32() {
                Ok(new) => Reply::SetId(new),
                Err(()) => Reply::Error(INVALID_ARGS),
            }
        }
        (ACCESSIBLE, _, _) => accessible(w, tree, ctx, id, member, signature, &mut args, scratch),
        (APPLICATION, _, _) if id == 0 => match (member, signature) {
            ("GetLocale", "u") => Reply::Return("s", put(w, |w| w.str(&ctx.locale))),
            // No peer-to-peer connection: everything goes over the bus.
            ("GetApplicationBusAddress", "") => Reply::Return("s", put(w, |w| w.str(""))),
            _ => Reply::Error(UNKNOWN_METHOD),
        },
        (COMPONENT, _, _) => component(w, tree, id, member, signature),
        (TEXT, _, _) => match tree.get(id).map(|node| &node.text) {
            Some(text) if text.kind != TextKind::None => {
                self::text(w, text, member, signature, &mut args, scratch)
            }
            _ => Reply::Error(UNKNOWN_METHOD),
        },
        _ => Reply::Error(UNKNOWN_METHOD),
    }
}

/// `AtspiTextGranularity`'s character (`GetStringAtOffset`), and
/// `AtspiTextBoundaryType`'s character (`GetTextAtOffset` and the like).
const BY_CHAR: u32 = 0;
/// `AtspiTextGranularity`'s word, and `AtspiTextBoundaryType`'s word
/// start and end.
const BY_WORD: u32 = 1;
const WORD_START: u32 = 1;
const WORD_END: u32 = 2;

/// A field's `Text`: what its text is, as GTK answers for a single-line
/// entry, from the text the table holds (a password field's: its mask
/// characters, never what was typed). A field has no place on the screen
/// a client could use (as [`component`]), and nothing here edits it.
fn text(
    w: &mut Writer,
    text: &Text,
    member: &str,
    signature: &str,
    args: &mut Reader<'_>,
    scratch: &mut String,
) -> Reply {
    let len = text.chars as i32;
    // Clamped as GTK clamps: a start past the end is the end, and an end
    // below zero or past the end is the end.
    let range = |start: i32, end: i32| {
        let start = start.clamp(0, len);
        let end = if end < 0 || end > len { len } else { end };
        (start, end.max(start))
    };
    let with_range = |w: &mut Writer, s: &str, start: i32, end: i32| {
        w.str(s);
        w.i32(start);
        w.i32(end);
    };
    match (member, signature) {
        ("GetText", "ii") => {
            let (Ok(start), Ok(end)) = (args.i32(), args.i32()) else {
                return Reply::Error(INVALID_ARGS);
            };
            let (start, end) = range(start, end);
            let s = text.slice(start as u32, (end - start) as u32, scratch);
            Reply::Return("s", put(w, |w| w.str(s)))
        }
        ("GetCharacterAtOffset", "i") => {
            let Ok(at) = args.i32() else {
                return Reply::Error(INVALID_ARGS);
            };
            let c = if (0..len).contains(&at) {
                text.slice(at as u32, 1, scratch)
                    .chars()
                    .next()
                    .map_or(0, u32::from)
            } else {
                0
            };
            Reply::Return("i", put(w, |w| w.i32(c as i32)))
        }
        ("GetStringAtOffset", "iu") | ("GetTextAtOffset", "iu") => {
            let (Ok(at), Ok(unit)) = (args.i32(), args.u32()) else {
                return Reply::Error(INVALID_ARGS);
            };
            let words = if member == "GetStringAtOffset" {
                unit == BY_WORD
            } else {
                unit == WORD_START || unit == WORD_END
            };
            let (start, end) = if unit == BY_CHAR {
                if (0..len).contains(&at) {
                    (at, at + 1)
                } else {
                    (at.clamp(0, len), at.clamp(0, len))
                }
            } else if words {
                word_at(text, at.clamp(0, len))
            } else {
                // A sentence, a line, a paragraph: a single-line field is
                // one of each.
                (0, len)
            };
            let s = text.slice(start as u32, (end - start) as u32, scratch);
            Reply::Return("sii", put(w, |w| with_range(w, s, start, end)))
        }
        ("GetTextBeforeOffset", "iu") | ("GetTextAfterOffset", "iu") => {
            let (Ok(at), Ok(unit)) = (args.i32(), args.u32()) else {
                return Reply::Error(INVALID_ARGS);
            };
            let at = if member == "GetTextBeforeOffset" {
                at - 1
            } else {
                at + 1
            };
            let (start, end) = if unit == BY_CHAR && (0..len).contains(&at) {
                (at, at + 1)
            } else {
                (0, 0)
            };
            let s = text.slice(start as u32, (end - start) as u32, scratch);
            Reply::Return("sii", put(w, |w| with_range(w, s, start, end)))
        }
        ("GetNSelections", "") => {
            Reply::Return("i", put(w, |w| w.i32(i32::from(text.all_selected))))
        }
        ("GetSelection", "i") => {
            let Ok(n) = args.i32() else {
                return Reply::Error(INVALID_ARGS);
            };
            let end = if n == 0 && text.all_selected { len } else { 0 };
            Reply::Return(
                "ii",
                put(w, |w| {
                    w.i32(0);
                    w.i32(end);
                }),
            )
        }
        ("GetCharacterExtents", "iu") | ("GetRangeExtents", "iiu") => Reply::Return(
            "iiii",
            put(w, |w| {
                for _ in 0..4 {
                    w.i32(0);
                }
            }),
        ),
        ("GetOffsetAtPoint", "iiu") => Reply::Return("i", put(w, |w| w.i32(-1))),
        ("GetAttributes", "i") | ("GetAttributeRun", "ib") => Reply::Return(
            "a{ss}ii",
            put(w, |w| {
                if let Some(array) = w.open_array(8) {
                    w.close_array(array);
                }
                w.i32(0);
                w.i32(len);
            }),
        ),
        ("GetDefaultAttributes" | "GetDefaultAttributeSet", "") => Reply::Return(
            "a{ss}",
            put(w, |w| {
                if let Some(array) = w.open_array(8) {
                    w.close_array(array);
                }
            }),
        ),
        ("GetAttributeValue", "is") => Reply::Return("s", put(w, |w| w.str(""))),
        ("SetCaretOffset", "i")
        | ("SetSelection", "iii")
        | ("AddSelection", "ii")
        | ("RemoveSelection", "i")
        | ("ScrollSubstringTo", "iiu")
        | ("ScrollSubstringToPoint", "iiuii") => Reply::Return("b", put(w, |w| w.boolean(false))),
        _ => Reply::Error(UNKNOWN_METHOD),
    }
}

/// The word around `at`: the run of characters between spaces it is in
/// (a masked text, with none, is one word, as GTK's is).
fn word_at(text: &Text, at: i32) -> (i32, i32) {
    let len = text.chars as i32;
    if text.kind != TextKind::Plain {
        return (0, len);
    }
    let space = |n: i32| {
        char_slice(&text.plain, n as u32, 1)
            .chars()
            .next()
            .is_some_and(char::is_whitespace)
    };
    let mut start = at;
    while start > 0 && !space(start - 1) {
        start -= 1;
    }
    let mut end = at;
    while end < len && !space(end) {
        end += 1;
    }
    (start, end)
}

#[allow(clippy::too_many_arguments)]
fn accessible(
    w: &mut Writer,
    tree: &Tree,
    ctx: &Context,
    id: NodeId,
    member: &str,
    signature: &str,
    args: &mut Reader<'_>,
    scratch: &mut String,
) -> Reply {
    let node = tree.get(id).map_or(0, |node| node.role);
    match (member, signature) {
        ("GetChildAtIndex", "i") => {
            let Ok(index) = args.i32() else {
                return Reply::Error(INVALID_ARGS);
            };
            Reply::Return(
                "(so)",
                put(w, |w| match tree.child_at(id, index) {
                    Some(child) => write_node_ref(w, ctx, child, scratch),
                    None => write_ref(w, "", NULL_PATH),
                }),
            )
        }
        ("GetChildren", "") => Reply::Return(
            "a(so)",
            put(w, |w| {
                if let Some(array) = w.open_array(8) {
                    for child in tree.children(id) {
                        write_node_ref(w, ctx, child, scratch);
                    }
                    w.close_array(array);
                }
            }),
        ),
        ("GetIndexInParent", "") => {
            let index = if id == 0 { 0 } else { tree.index_in_parent(id) };
            Reply::Return("i", put(w, |w| w.i32(index)))
        }
        ("GetRelationSet", "") => Reply::Return(
            "a(ua(so))",
            put(w, |w| {
                if let Some(array) = w.open_array(8) {
                    w.close_array(array);
                }
            }),
        ),
        ("GetRole", "") => Reply::Return("u", put(w, |w| w.u32(node))),
        ("GetRoleName" | "GetLocalizedRoleName", "") => {
            Reply::Return("s", put(w, |w| w.str(role::name(node))))
        }
        ("GetState", "") => {
            let states = tree.states(id);
            Reply::Return(
                "au",
                put(w, |w| {
                    if let Some(array) = w.open_array(4) {
                        w.u32(states as u32);
                        w.u32((states >> 32) as u32);
                        w.close_array(array);
                    }
                }),
            )
        }
        ("GetAttributes", "") => Reply::Return(
            "a{ss}",
            put(w, |w| {
                if let Some(array) = w.open_array(8) {
                    w.close_array(array);
                }
            }),
        ),
        ("GetApplication", "") => {
            Reply::Return("(so)", put(w, |w| write_node_ref(w, ctx, 0, scratch)))
        }
        ("GetInterfaces", "") => Reply::Return(
            "as",
            put(w, |w| {
                if let Some(array) = w.open_array(4) {
                    for name in interfaces(tree, id) {
                        w.str(name);
                    }
                    w.close_array(array);
                }
            }),
        ),
        _ => Reply::Error(UNKNOWN_METHOD),
    }
}

/// The screen's controls have no place a client could use: under
/// Wayland nobody knows where a window is. Every extent is empty, and
/// nothing moves.
fn component(w: &mut Writer, tree: &Tree, id: NodeId, member: &str, signature: &str) -> Reply {
    let frame = tree.get(id).is_some_and(|node| node.role == role::FRAME);
    match (member, signature) {
        ("GetExtents", "u") => Reply::Return(
            "(iiii)",
            put(w, |w| {
                w.open_struct();
                for _ in 0..4 {
                    w.i32(0);
                }
                w.close_struct();
            }),
        ),
        ("GetPosition", "u") | ("GetSize", "") => Reply::Return(
            "ii",
            put(w, |w| {
                w.i32(0);
                w.i32(0);
            }),
        ),
        ("Contains", "iiu") => Reply::Return("b", put(w, |w| w.boolean(false))),
        ("GetAccessibleAtPoint", "iiu") => {
            Reply::Return("(so)", put(w, |w| write_ref(w, "", NULL_PATH)))
        }
        ("GetLayer", "") => Reply::Return(
            "u",
            put(w, |w| {
                w.u32(if frame { LAYER_WINDOW } else { LAYER_WIDGET })
            }),
        ),
        ("GetMDIZOrder", "") => Reply::Return("n", put(w, |w| w.i16(0))),
        ("GetAlpha", "") => Reply::Return("d", put(w, |w| w.u64(1.0f64.to_bits()))),
        ("GrabFocus", "")
        | ("SetExtents", "iiiiu")
        | ("SetPosition", "iiu")
        | ("SetSize", "ii")
        | ("ScrollTo", "u")
        | ("ScrollToPoint", "uii") => Reply::Return("b", put(w, |w| w.boolean(false))),
        _ => Reply::Error(UNKNOWN_METHOD),
    }
}

/// Writes property `name` of `iface` on node `id` as a variant; false
/// for one there is not.
fn property(
    w: &mut Writer,
    tree: &Tree,
    ctx: &Context,
    id: NodeId,
    iface: &str,
    name: &str,
    scratch: &mut String,
) -> bool {
    let Some(node) = tree.get(id) else {
        return false;
    };
    match (iface, name) {
        (ACCESSIBLE, "Name") => {
            w.variant("s");
            w.str(&node.name);
        }
        (ACCESSIBLE, "Description") => {
            w.variant("s");
            w.str(&node.description);
        }
        (ACCESSIBLE, "Parent") => {
            w.variant("(so)");
            write_parent(w, tree, ctx, id, scratch);
        }
        (ACCESSIBLE, "ChildCount") => {
            w.variant("i");
            w.i32(tree.child_count(id));
        }
        (ACCESSIBLE, "Locale") => {
            w.variant("s");
            w.str(&ctx.locale);
        }
        (ACCESSIBLE, "AccessibleId") => {
            scratch.clear();
            let _ = write!(scratch, "{id}");
            w.variant("s");
            w.str(scratch);
        }
        (ACCESSIBLE, "HelpText") => {
            w.variant("s");
            w.str("");
        }
        (TEXT, _) if node.text.kind == TextKind::None => return false,
        (TEXT, "CharacterCount") => {
            w.variant("i");
            w.i32(node.text.chars as i32);
        }
        (TEXT, "CaretOffset") => {
            w.variant("i");
            w.i32(node.text.caret as i32);
        }
        (APPLICATION, _) if id != 0 => return false,
        (APPLICATION, "ToolkitName") => {
            w.variant("s");
            w.str(ctx.toolkit);
        }
        (APPLICATION, "Version" | "ToolkitVersion") => {
            w.variant("s");
            w.str(ctx.version);
        }
        (APPLICATION, "AtspiVersion") => {
            w.variant("s");
            w.str("2.1");
        }
        (APPLICATION, "InterfaceVersion") => {
            w.variant("u");
            w.u32(0);
        }
        (APPLICATION, "Id") => {
            w.variant("i");
            w.i32(ctx.id);
        }
        _ => return false,
    }
    true
}

/// What an event carries besides its name and details (`any_data`).
#[derive(Debug, Clone, Copy)]
pub enum Data<'a> {
    Int(i32),
    Str(&'a str),
    Ref(&'a str, &'a str),
}

/// An event's body, `(siiva{sv})` flattened: its detail, two numbers,
/// the data and no properties.
pub fn event(detail: &str, detail1: i32, detail2: i32, data: Data<'_>) -> Vec<u8> {
    let mut w = Writer::new();
    event_into(&mut w, detail, detail1, detail2, data);
    w.take_body().unwrap_or_default()
}

/// As [`event`], into `w` (emptied first): read it with
/// [`Writer::body`].
pub fn event_into(w: &mut Writer, detail: &str, detail1: i32, detail2: i32, data: Data<'_>) {
    w.reset();
    put(w, |w| {
        w.str(detail);
        w.i32(detail1);
        w.i32(detail2);
        match data {
            Data::Int(value) => {
                w.variant("i");
                w.i32(value);
            }
            Data::Str(value) => {
                w.variant("s");
                w.str(value);
            }
            Data::Ref(bus, path) => {
                w.variant("(so)");
                write_ref(w, bus, path);
            }
        }
        if let Some(array) = w.open_array(8) {
            w.close_array(array);
        }
    });
}

/// The signature of every event body.
pub const EVENT_SIGNATURE: &str = "siiva{sv}";
