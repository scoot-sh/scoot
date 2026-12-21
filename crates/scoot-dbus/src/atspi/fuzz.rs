//! What the atspi fuzz target checks, written once: `crates/scoot-dbus/fuzz`
//! compiles this file by `#[path]`, with `role`, `state`, `tree` and
//! `wire` beside it and [`crate::proto`] (all `std` only), and the stable
//! test beside it replays the committed seed corpus and every past finding
//! through the same function on every `cargo test`. A panic is a finding:
//! the login and lock screens' release profiles are `panic = "abort"`, and
//! a lock screen that aborts leaves the session locked behind scoot's red
//! screen.
//!
//! The input is two tables of controls (any roles, names, states and
//! parents, loops and dangling parents included) and then a run of calls,
//! each a path, an interface, a member, a signature and arguments, as a
//! screen reader on the accessibility bus sends them: the names the
//! server answers and others, well-formed arguments for the signature or
//! raw bytes. Each call goes through [`wire::answer_into`] with the one
//! writer and scratch string the bridge keeps, as `bridge.rs`'s `reply`
//! does for every call `Serve::work` takes, and `Application.Id` set by
//! one call is what the next ones read. Every return must read back as
//! the signature it claims. The difference between the two tables goes
//! through [`tree::changes`] and each change's signal body through
//! [`wire::event_into`], as the bridge says it, and each body must read
//! back as an event's; a text change's slices must be as long as they
//! say, and a password field's only masks. Last, the whole input is parsed as one D-Bus
//! message and, when it is a method call, answered the same way.
//!
//! The bridge's connection (`Serve::work`'s own registry replies and
//! signals) is not driven here, for the reason `src/fuzz.rs` gives for
//! `Conn`: it needs crates this target does not have. Its reads of a
//! body are [`crate::proto`]'s `Reader`, which the dbus target fuzzes.

use super::role;
use super::state;
use super::tree::{self, Change, NO_PARENT, NodeId, Tree};
use super::wire::{self, Context, Data, Reply, Written};
use crate::proto::{Kind, Message, Reader, Writer};

#[cfg(test)]
mod tests;

/// Past what a login or lock screen has (scootlock's 8, scootgreet's
/// users list), and small enough to keep each run quick.
const MAX_NODES: usize = 40;
/// Calls in one input.
const MAX_CALLS: usize = 64;

const ROLES: [u32; 21] = [
    0,
    role::ALERT,
    role::COMBO_BOX,
    role::DIALOG,
    role::FRAME,
    role::LABEL,
    role::LIST,
    role::LIST_ITEM,
    role::MENU,
    role::MENU_ITEM,
    role::PANEL,
    role::PASSWORD_TEXT,
    role::PUSH_BUTTON,
    role::STATUS_BAR,
    role::HEADING,
    role::APPLICATION,
    role::ENTRY,
    role::LIST_BOX,
    role::NOTIFICATION,
    1000,
    u32::MAX,
];

const INTERFACES: [&str; 9] = [
    wire::ACCESSIBLE,
    wire::APPLICATION,
    wire::COMPONENT,
    wire::PROPERTIES,
    wire::PEER,
    "",
    "org.a11y.atspi.Text",
    "org.a11y.atspi.Action",
    "org.a11y.atspi.Socket",
];

const MEMBERS: [&str; 45] = [
    "Get",
    "GetAll",
    "Set",
    "Ping",
    "GetMachineId",
    "GetChildAtIndex",
    "GetChildren",
    "GetIndexInParent",
    "GetRelationSet",
    "GetRole",
    "GetRoleName",
    "GetLocalizedRoleName",
    "GetState",
    "GetAttributes",
    "GetApplication",
    "GetInterfaces",
    "GetLocale",
    "GetApplicationBusAddress",
    "GetExtents",
    "GetPosition",
    "GetSize",
    "Contains",
    "GetAccessibleAtPoint",
    "GetLayer",
    "GetMDIZOrder",
    "GetAlpha",
    "GrabFocus",
    "SetExtents",
    "SetPosition",
    "SetSize",
    "ScrollTo",
    "ScrollToPoint",
    "GetText",
    "GetCharacterAtOffset",
    "GetStringAtOffset",
    "GetTextAtOffset",
    "GetTextBeforeOffset",
    "GetTextAfterOffset",
    "GetNSelections",
    "GetSelection",
    "GetCharacterExtents",
    "GetRangeExtents",
    "GetOffsetAtPoint",
    "SetCaretOffset",
    "",
];

const SIGNATURES: [&str; 18] = [
    "", "s", "ss", "ssv", "i", "u", "iiu", "iiiiu", "ii", "uii", "v", "sv", "ssvs", "as", "x",
    "(so)", "iu", "ib",
];

const PROPERTIES: [&str; 16] = [
    "Name",
    "Description",
    "Parent",
    "ChildCount",
    "Locale",
    "AccessibleId",
    "HelpText",
    "ToolkitName",
    "Version",
    "ToolkitVersion",
    "AtspiVersion",
    "InterfaceVersion",
    "Id",
    "Text",
    "CharacterCount",
    "CaretOffset",
];

/// The input, read a piece at a time; past its end every read is zero
/// or empty.
struct Input<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Input<'a> {
    fn more(&self) -> bool {
        self.at < self.data.len()
    }

    fn byte(&mut self) -> u8 {
        let byte = self.data.get(self.at).copied().unwrap_or(0);
        self.at = self.at.saturating_add(1);
        byte
    }

    fn u16(&mut self) -> u16 {
        u16::from_le_bytes([self.byte(), self.byte()])
    }

    fn u32(&mut self) -> u32 {
        u32::from_le_bytes([self.byte(), self.byte(), self.byte(), self.byte()])
    }

    fn u64(&mut self) -> u64 {
        u64::from(self.u32()) | (u64::from(self.u32()) << 32)
    }

    /// Mostly small numbers, either sign, and sometimes any.
    fn i32(&mut self) -> i32 {
        match self.byte() % 4 {
            0 => self.u32() as i32,
            _ => i32::from(self.byte() as i8),
        }
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[usize::from(self.byte()) % from.len()]
    }

    /// Up to 255 bytes, as many as are valid UTF-8 from the start.
    fn text(&mut self) -> &'a str {
        let raw = self.bytes();
        match core::str::from_utf8(raw) {
            Ok(text) => text,
            Err(e) => core::str::from_utf8(&raw[..e.valid_up_to()]).unwrap_or(""),
        }
    }

    /// Up to 255 bytes.
    fn bytes(&mut self) -> &'a [u8] {
        let len = usize::from(self.byte());
        let start = self.at.min(self.data.len());
        let end = start.saturating_add(len).min(self.data.len());
        self.at = end;
        &self.data[start..end]
    }
}

/// Any bytes as two tables and a screen reader's calls; how many calls
/// were answered with a return (what the corpus replay holds each seed
/// to, so a seed that stops reaching the answers fails it).
pub fn atspi(data: &[u8]) -> usize {
    let mut input = Input { data, at: 0 };
    let len = 1 + usize::from(input.byte()) % MAX_NODES;
    let mut old = Tree::new(len);
    let mut said = Tree::new(len);
    fill(&mut input, &mut old);
    fill(&mut input, &mut said);
    walk(&old);
    walk(&said);
    let mut ctx = Context {
        unique: input.text().to_owned(),
        desktop: (input.text().to_owned(), input.text().to_owned()),
        id: input.i32(),
        toolkit: "scoot",
        version: "0.0.0",
        locale: input.text().to_owned(),
    };
    let mut w = Writer::new();
    let mut path = String::new();
    let mut scratch = String::new();
    tree::changes(&old, &said, &mut |change| {
        signal(&mut w, &old, &said, &ctx, &mut path, &mut scratch, change);
    });
    let mut args = Writer::new();
    let mut returned = 0;
    for _ in 0..MAX_CALLS {
        if !input.more() {
            break;
        }
        returned += usize::from(call(
            &mut input,
            &said,
            &mut ctx,
            &mut w,
            &mut args,
            &mut path,
            &mut scratch,
        ));
    }
    if let Ok(message) = Message::parse(data)
        && message.kind == Kind::MethodCall
    {
        returned += usize::from(serve(
            &said,
            &mut ctx,
            message.path.unwrap_or(""),
            message.interface.unwrap_or(""),
            message.member.unwrap_or(""),
            message.signature,
            message.body.rest(),
            &mut w,
            &mut scratch,
        ));
    }
    returned
}

/// A table from the input: any role, parent, states, name and
/// description for each node, shown or not.
fn fill(input: &mut Input<'_>, tree: &mut Tree) {
    for at in 0..tree.len() {
        let Ok(id) = NodeId::try_from(at) else {
            break;
        };
        let role = input.pick(&ROLES);
        let parent = match input.byte() {
            0xff => NO_PARENT,
            0xfe => input.u16(),
            byte => NodeId::from(byte),
        };
        let shown = input.byte() & 1 == 1;
        let states = match input.byte() % 3 {
            0 => input.u64(),
            1 => state::USABLE | state::FOCUSABLE | (u64::from(input.byte() & 1) << 12),
            _ => 0,
        };
        tree.put(id, role, parent, shown, states);
        let name = input.text();
        let description = input.text();
        tree.set_name(id, name);
        tree.set_description(id, description);
        // A field's text, as the screens give it, from what the table
        // already holds (so the seed corpus reads as it was written): an
        // entry's is its name, a password field's that many masks, their
        // caret and selection from the states' high bits (past the end
        // included).
        let caret = usize::from((states >> 48) as u16);
        let all_selected = states & (1 << 47) != 0;
        if role == role::ENTRY {
            tree.set_text(id, name, caret, all_selected);
        } else if role == role::PASSWORD_TEXT {
            let chars = name.chars().count() + usize::from(description.len() > 100) * 5000;
            tree.set_masked(id, chars, caret, all_selected);
        } else {
            tree.set_no_text(id);
        }
    }
}

/// What the bridge reads of a table, each answer consistent with the
/// others.
fn walk(tree: &Tree) {
    let _ = tree.focused();
    for at in 0..tree.len() {
        let Ok(id) = NodeId::try_from(at) else {
            break;
        };
        let _ = tree.is_shown(id);
        let states = tree.states(id);
        if !tree.is_shown(id) {
            assert_eq!(
                states & state::FOCUSED,
                0,
                "node {id}, not shown, has focus"
            );
        }
        let count = tree.child_count(id);
        for (index, child) in tree.children(id).enumerate() {
            let index = i32::try_from(index).unwrap_or(i32::MAX);
            assert_eq!(
                tree.child_at(id, index),
                Some(child),
                "node {id}'s child {index}"
            );
            assert_eq!(
                tree.index_in_parent(child),
                index,
                "node {child} under {id}"
            );
        }
        for index in [-1, count, i32::MAX, i32::MIN] {
            assert_eq!(tree.child_at(id, index), None, "node {id}'s child {index}");
        }
    }
}

/// One change's signal bodies, as the bridge's `emit` writes them.
fn signal(
    w: &mut Writer,
    old: &Tree,
    tree: &Tree,
    ctx: &Context,
    path: &mut String,
    scratch: &mut String,
    change: Change,
) {
    let node = |id: NodeId| tree.get(id);
    match change {
        Change::Text(id) => {
            let (Some(was), Some(is)) = (old.get(id), tree.get(id)) else {
                return;
            };
            let edit = tree::edit(&was.text, &is.text);
            for (what, text, range) in [
                ("delete", &was.text, edit.deleted),
                ("insert", &is.text, edit.inserted),
            ] {
                let Some((start, len)) = range else {
                    continue;
                };
                let slice = text.slice(start, len, scratch);
                if text.kind == tree::TextKind::Masked {
                    assert!(
                        slice.chars().all(|c| c == tree::MASK),
                        "node {id}'s masked {what} said {slice:?}"
                    );
                }
                assert_eq!(
                    slice.chars().count(),
                    len as usize,
                    "node {id}'s {what} of {len} at {start}"
                );
                wire::event_into(w, what, start as i32, len as i32, wire::Data::Str(slice));
                if let Some(body) = w.body() {
                    reads_as(body, wire::EVENT_SIGNATURE, "an event");
                }
            }
            return;
        }
        Change::Caret(id) => {
            let caret = node(id).map_or(0, |n| n.text.caret);
            wire::event_into(w, "", caret as i32, 0, Data::Int(0));
        }
        Change::Name(id) => {
            let name = node(id).map_or("", |n| n.name.as_str());
            wire::event_into(w, "accessible-name", 0, 0, Data::Str(name));
        }
        Change::Description(id) => {
            let description = node(id).map_or("", |n| n.description.as_str());
            wire::event_into(w, "accessible-description", 0, 0, Data::Str(description));
        }
        Change::State { name, on, .. } => {
            wire::event_into(w, name, i32::from(on), 0, Data::Int(0));
        }
        Change::ChildAdded { index, child, .. } | Change::ChildRemoved { index, child, .. } => {
            let added = matches!(change, Change::ChildAdded { .. });
            wire::path_of(child, path);
            let what = if added { "add" } else { "remove" };
            wire::event_into(w, what, index, 0, Data::Ref(&ctx.unique, path));
        }
    }
    if let Some(body) = w.body() {
        reads_as(body, wire::EVENT_SIGNATURE, "an event");
    }
}

/// One call from the input: where to, what, and its arguments; whether
/// it was answered with a return.
#[allow(clippy::too_many_arguments)]
fn call(
    input: &mut Input<'_>,
    tree: &Tree,
    ctx: &mut Context,
    w: &mut Writer,
    args: &mut Writer,
    path: &mut String,
    scratch: &mut String,
) -> bool {
    match input.byte() % 6 {
        0 => wire::path_of(0, path),
        1 => wire::path_of(input.u16() % 48, path),
        2 => wire::path_of(input.u16(), path),
        3 => {
            path.clear();
            path.push_str(wire::NULL_PATH);
        }
        4 => {
            path.clear();
            path.push_str(input.text());
        }
        _ => {
            path.clear();
            path.push_str(wire::NODE_PREFIX);
            path.push_str(input.text());
        }
    }
    let interface = match input.byte() % 8 {
        0 => input.text(),
        _ => input.pick(&INTERFACES),
    };
    let member = match input.byte() % 8 {
        0 => input.text(),
        _ => input.pick(&MEMBERS),
    };
    let signature = match input.byte() % 8 {
        0 => input.text(),
        _ => input.pick(&SIGNATURES),
    };
    let raw;
    let body: &[u8] = match input.byte() % 4 {
        0 => {
            raw = input.bytes();
            raw
        }
        mode => {
            arguments(input, args, signature);
            let built = args.body().unwrap_or(&[]);
            if mode == 1 {
                let cut = usize::from(input.byte());
                &built[..cut.min(built.len())]
            } else {
                built
            }
        }
    };
    serve(
        tree, ctx, path, interface, member, signature, body, w, scratch,
    )
}

/// Well-formed arguments for `signature`'s plain types, from the input:
/// mostly the names a screen reader asks for.
fn arguments(input: &mut Input<'_>, args: &mut Writer, signature: &str) {
    args.reset();
    for code in signature.bytes() {
        match code {
            b's' => match input.byte() % 4 {
                0 => args.str(input.text()),
                1 => args.str(input.pick(&PROPERTIES)),
                _ => args.str(input.pick(&INTERFACES)),
            },
            b'i' => args.i32(input.i32()),
            b'u' => args.u32(input.u32()),
            b'v' => match input.byte() % 3 {
                0 => {
                    args.variant("i");
                    args.i32(input.i32());
                }
                1 => {
                    args.variant("s");
                    args.str(input.text());
                }
                _ => {
                    args.variant("u");
                    args.u32(input.u32());
                }
            },
            _ => {}
        }
    }
}

/// One call answered as `bridge.rs`'s `reply` does, with
/// `Application.Id` kept for the next; whether it was a return.
#[allow(clippy::too_many_arguments)]
fn serve(
    tree: &Tree,
    ctx: &mut Context,
    path: &str,
    interface: &str,
    member: &str,
    signature: &str,
    body: &[u8],
    w: &mut Writer,
    scratch: &mut String,
) -> bool {
    match wire::answer_into(
        tree, ctx, path, interface, member, signature, body, w, scratch,
    ) {
        Reply::Return(returned, Written) => {
            if let Some(body) = w.body() {
                reads_as(body, returned, member);
            }
            true
        }
        Reply::Error(_) => false,
        Reply::SetId(id) => {
            ctx.id = id;
            false
        }
    }
}

/// `body` reads whole as `signature`, one complete type after another:
/// what a client parsing the reply relies on.
fn reads_as(body: &[u8], signature: &str, what: &str) {
    let mut reader = Reader::le(body);
    let mut at = 0;
    while at < signature.len() {
        let end = complete_type(signature.as_bytes(), at);
        let one = signature.get(at..end).unwrap_or("");
        assert!(
            reader.skip(one).is_ok(),
            "{what}: a body that does not read as {signature:?} at {one:?}: {body:?}"
        );
        at = end;
    }
    assert!(
        reader.exhausted(),
        "{what}: bytes past {signature:?}: {body:?}"
    );
}

/// Where the complete type starting at `at` ends: the server's own
/// signatures, which are well-formed.
fn complete_type(sig: &[u8], at: usize) -> usize {
    match sig.get(at) {
        Some(b'a') => complete_type(sig, at + 1),
        Some(&open @ (b'(' | b'{')) => {
            let close = if open == b'(' { b')' } else { b'}' };
            let mut next = at + 1;
            while next < sig.len() && sig[next] != close {
                next = complete_type(sig, next);
            }
            next + 1
        }
        Some(_) => at + 1,
        None => sig.len(),
    }
}
