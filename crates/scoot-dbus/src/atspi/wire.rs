//! The bytes: answers to a screen reader's calls, worked out from the
//! table alone, and the bodies of the signals that say what changed. Pure:
//! the bridge sends what this writes.

use std::fmt::Write as _;

use super::role;
use super::tree::{NO_PARENT, NodeId, Tree};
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
fn interfaces(id: NodeId) -> &'static [&'static str] {
    if id == 0 {
        &[ACCESSIBLE, APPLICATION, COMPONENT]
    } else {
        &[ACCESSIBLE, COMPONENT]
    }
}

fn body(build: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::new();
    build(&mut w);
    w.take_body().unwrap_or_default()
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
    if interface == PEER {
        return match member {
            "Ping" => Answer::Return("", Vec::new()),
            _ => Answer::Error(UNKNOWN_METHOD),
        };
    }
    let Some(id) = node_of(path).filter(|&id| usize::from(id) < tree.len()) else {
        return Answer::Error(UNKNOWN_OBJECT);
    };
    let mut args = Reader::le(args);
    let mut scratch = String::new();
    match (interface, member, signature) {
        (PROPERTIES, "Get", "ss") => {
            let (Ok(iface), Ok(name)) = (args.str(), args.str()) else {
                return Answer::Error(INVALID_ARGS);
            };
            let mut w = Writer::new();
            if !property(&mut w, tree, ctx, id, iface, name, &mut scratch) {
                return Answer::Error(UNKNOWN_PROPERTY);
            }
            Answer::Return("v", w.take_body().unwrap_or_default())
        }
        (PROPERTIES, "GetAll", "s") => {
            let Ok(iface) = args.str() else {
                return Answer::Error(INVALID_ARGS);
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
                _ => &[],
            };
            Answer::Return(
                "a{sv}",
                body(|w| {
                    if let Some(array) = w.open_array(8) {
                        for name in names {
                            w.open_struct();
                            w.str(name);
                            property(w, tree, ctx, id, iface, name, &mut scratch);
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
                return Answer::Error(INVALID_ARGS);
            };
            if id != 0 || iface != APPLICATION || name != "Id" || value.signature() != "i" {
                return Answer::Error(UNKNOWN_PROPERTY);
            }
            match value.read().i32() {
                Ok(new) => Answer::SetId(new),
                Err(()) => Answer::Error(INVALID_ARGS),
            }
        }
        (ACCESSIBLE, _, _) => accessible(tree, ctx, id, member, signature, &mut args, &mut scratch),
        (APPLICATION, _, _) if id == 0 => match (member, signature) {
            ("GetLocale", "u") => Answer::Return("s", body(|w| w.str(&ctx.locale))),
            // No peer-to-peer connection: everything goes over the bus.
            ("GetApplicationBusAddress", "") => Answer::Return("s", body(|w| w.str(""))),
            _ => Answer::Error(UNKNOWN_METHOD),
        },
        (COMPONENT, _, _) => component(tree, id, member, signature),
        _ => Answer::Error(UNKNOWN_METHOD),
    }
}

fn accessible(
    tree: &Tree,
    ctx: &Context,
    id: NodeId,
    member: &str,
    signature: &str,
    args: &mut Reader<'_>,
    scratch: &mut String,
) -> Answer {
    let node = tree.get(id).map_or(0, |node| node.role);
    match (member, signature) {
        ("GetChildAtIndex", "i") => {
            let Ok(index) = args.i32() else {
                return Answer::Error(INVALID_ARGS);
            };
            Answer::Return(
                "(so)",
                body(|w| match tree.child_at(id, index) {
                    Some(child) => write_node_ref(w, ctx, child, scratch),
                    None => write_ref(w, "", NULL_PATH),
                }),
            )
        }
        ("GetChildren", "") => Answer::Return(
            "a(so)",
            body(|w| {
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
            Answer::Return("i", body(|w| w.i32(index)))
        }
        ("GetRelationSet", "") => Answer::Return(
            "a(ua(so))",
            body(|w| {
                if let Some(array) = w.open_array(8) {
                    w.close_array(array);
                }
            }),
        ),
        ("GetRole", "") => Answer::Return("u", body(|w| w.u32(node))),
        ("GetRoleName" | "GetLocalizedRoleName", "") => {
            Answer::Return("s", body(|w| w.str(role::name(node))))
        }
        ("GetState", "") => {
            let states = tree.states(id);
            Answer::Return(
                "au",
                body(|w| {
                    if let Some(array) = w.open_array(4) {
                        w.u32(states as u32);
                        w.u32((states >> 32) as u32);
                        w.close_array(array);
                    }
                }),
            )
        }
        ("GetAttributes", "") => Answer::Return(
            "a{ss}",
            body(|w| {
                if let Some(array) = w.open_array(8) {
                    w.close_array(array);
                }
            }),
        ),
        ("GetApplication", "") => Answer::Return(
            "(so)",
            body(|w| write_node_ref(w, ctx, 0, scratch)),
        ),
        ("GetInterfaces", "") => Answer::Return(
            "as",
            body(|w| {
                if let Some(array) = w.open_array(4) {
                    for name in interfaces(id) {
                        w.str(name);
                    }
                    w.close_array(array);
                }
            }),
        ),
        _ => Answer::Error(UNKNOWN_METHOD),
    }
}

/// The screen's controls have no place a client could use: under
/// Wayland nobody knows where a window is. Every extent is empty, and
/// nothing moves.
fn component(tree: &Tree, id: NodeId, member: &str, signature: &str) -> Answer {
    let frame = tree.get(id).is_some_and(|node| node.role == role::FRAME);
    match (member, signature) {
        ("GetExtents", "u") => Answer::Return(
            "(iiii)",
            body(|w| {
                w.open_struct();
                for _ in 0..4 {
                    w.i32(0);
                }
                w.close_struct();
            }),
        ),
        ("GetPosition", "u") | ("GetSize", "") => Answer::Return(
            "ii",
            body(|w| {
                w.i32(0);
                w.i32(0);
            }),
        ),
        ("Contains", "iiu") => Answer::Return("b", body(|w| w.boolean(false))),
        ("GetAccessibleAtPoint", "iiu") => {
            Answer::Return("(so)", body(|w| write_ref(w, "", NULL_PATH)))
        }
        ("GetLayer", "") => Answer::Return(
            "u",
            body(|w| w.u32(if frame { LAYER_WINDOW } else { LAYER_WIDGET })),
        ),
        ("GetMDIZOrder", "") => Answer::Return("n", body(|w| w.i16(0))),
        ("GetAlpha", "") => Answer::Return("d", body(|w| w.u64(1.0f64.to_bits()))),
        ("GrabFocus", "")
        | ("SetExtents", "iiiiu")
        | ("SetPosition", "iiu")
        | ("SetSize", "ii")
        | ("ScrollTo", "u")
        | ("ScrollToPoint", "uii") => Answer::Return("b", body(|w| w.boolean(false))),
        _ => Answer::Error(UNKNOWN_METHOD),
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
    body(|w| {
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
    })
}

/// The signature of every event body.
pub const EVENT_SIGNATURE: &str = "siiva{sv}";
