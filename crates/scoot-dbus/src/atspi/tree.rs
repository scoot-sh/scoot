//! The controls a screen shows, as a fixed table, and what changed from one
//! table to the next. Pure: no bus, no clock.
//!
//! A node's id is its place in the table, fixed for the life of the app
//! (the login screen numbers its controls once, and a list's rows by
//! index), so a screen reader's reference to one stays good. Node 0 is
//! the application. Children are the shown nodes naming a node as their
//! parent, in id order: the app numbers them in the order it draws them.
//!
//! Writing a table again each turn costs no allocation once its strings
//! have grown to their longest: [`Tree::set_name`] reuses the buffer, and
//! [`Tree::copy_from`] copies into the one kept.
//!
//! A field's text is a node's too, two ways ([`TextKind`]): a plain
//! field's text as typed, or a password field's as GTK gives it, one mask
//! character per character typed ([`MASK`]) and nothing else. A masked
//! node holds only how many there are: the password is never in the
//! table, so nothing built from it can say more than the dots on the
//! screen do.

use super::state;

/// A node's place in the table.
pub type NodeId = u16;

/// What a masked field's text is made of, one per character typed: GTK's
/// first choice of invisible character (`find_invisible_char` in
/// `gtktext.c`), and what the field's dots draw.
pub const MASK: char = '\u{25cf}';

/// The most characters a masked field says it holds: more is said as this
/// many (the login and lock screens' stores hold far fewer).
pub const MAX_MASKED: u32 = 4096;

/// What a node's text is ([`Node::text`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextKind {
    /// No text: the node has no `Text` interface.
    #[default]
    None,
    /// The text as typed (a username).
    Plain,
    /// One [`MASK`] per character (a password): only the count is kept.
    Masked,
}

/// A field's text, in characters throughout (as AT-SPI counts offsets).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Text {
    pub kind: TextKind,
    /// The text, for [`TextKind::Plain`]; empty otherwise.
    pub plain: String,
    /// How many characters it has.
    pub chars: u32,
    /// Where the caret is, `0..=chars`.
    pub caret: u32,
    /// The whole text is selected (Ctrl+A): the next key typed replaces it.
    pub all_selected: bool,
}

impl Text {
    /// Into the buffer already here: no allocation once it has grown.
    fn copy_from(&mut self, other: &Self) {
        self.kind = other.kind;
        self.plain.clone_from(&other.plain);
        self.chars = other.chars;
        self.caret = other.caret;
        self.all_selected = other.all_selected;
    }

    /// Characters `start..start + len` of the text (clamped), into
    /// `out` when it must be built (a masked one): the slice.
    pub fn slice<'a>(&'a self, start: u32, len: u32, out: &'a mut String) -> &'a str {
        let start = start.min(self.chars);
        let len = len.min(self.chars - start);
        match self.kind {
            TextKind::None => "",
            TextKind::Plain => char_slice(&self.plain, start, len),
            TextKind::Masked => {
                out.clear();
                for _ in 0..len {
                    out.push(MASK);
                }
                out
            }
        }
    }
}

/// Characters `start..start + len` of `text` (clamped).
pub fn char_slice(text: &str, start: u32, len: u32) -> &str {
    let at = |n: u32| {
        text.char_indices()
            .nth(n as usize)
            .map_or(text.len(), |(at, _)| at)
    };
    let from = at(start);
    let to = at(start.saturating_add(len));
    text.get(from..to).unwrap_or("")
}

/// What one turn did to a field's text, as GTK says an edit: what went,
/// at its offset in the text before, then what came, at its offset in the
/// text after; each `(start, len)` in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Edit {
    pub deleted: Option<(u32, u32)>,
    pub inserted: Option<(u32, u32)>,
}

/// What changed from `old` to `new`. A plain text by what the two share
/// at each end. A masked one has only its count, its caret and whether it
/// was all selected: what grew came just before the caret, what shrank
/// went from the caret on, and a selection that went with the count
/// changing was replaced whole. (One case cannot be told apart: a whole
/// selection replaced by as many characters, which says nothing.)
pub fn edit(old: &Text, new: &Text) -> Edit {
    let mut edit = Edit::default();
    let some = |start: u32, len: u32| (len > 0).then_some((start, len));
    if old.kind != new.kind {
        edit.deleted = some(0, old.chars);
        edit.inserted = some(0, new.chars);
        return edit;
    }
    match new.kind {
        TextKind::None => {}
        TextKind::Plain => {
            if old.plain == new.plain {
                return edit;
            }
            let prefix = old
                .plain
                .chars()
                .zip(new.plain.chars())
                .take_while(|(a, b)| a == b)
                .count() as u32;
            let room = old.chars.min(new.chars) - prefix.min(old.chars.min(new.chars));
            let suffix = (old.plain.chars().rev())
                .zip(new.plain.chars().rev())
                .take(room as usize)
                .take_while(|(a, b)| a == b)
                .count() as u32;
            edit.deleted = some(prefix, old.chars.saturating_sub(prefix + suffix));
            edit.inserted = some(prefix, new.chars.saturating_sub(prefix + suffix));
        }
        TextKind::Masked => {
            let (was, is) = (old.chars, new.chars);
            if was == is {
                return edit;
            }
            if old.all_selected && !new.all_selected {
                edit.deleted = some(0, was);
                edit.inserted = some(0, is);
            } else if is > was {
                let grew = is - was;
                edit.inserted = some(new.caret.saturating_sub(grew).min(was), grew);
            } else {
                edit.deleted = some(new.caret.min(is), was - is);
            }
        }
    }
    edit
}

/// The parent of a node with none in the table: the application's, whose
/// parent is the registry's desktop.
pub const NO_PARENT: NodeId = NodeId::MAX;

/// One control.
#[derive(Debug, PartialEq, Eq)]
pub struct Node {
    pub role: u32,
    pub name: String,
    pub description: String,
    /// The states the app gives it; `SHOWING` and `VISIBLE` follow
    /// whether it is shown, and a node that is not shown is never
    /// `FOCUSED` ([`Tree::states`]).
    pub states: u64,
    pub parent: NodeId,
    /// Drawn now: a node not shown is no parent's child.
    pub shown: bool,
    /// Its text, for a field ([`TextKind::None`] for the rest).
    pub text: Text,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            role: 0,
            name: String::new(),
            description: String::new(),
            states: 0,
            parent: NO_PARENT,
            shown: false,
            text: Text::default(),
        }
    }
}

impl Clone for Node {
    fn clone(&self) -> Self {
        let mut node = Self::default();
        node.clone_from(self);
        node
    }

    /// Into the buffers already here: no allocation once they have grown.
    fn clone_from(&mut self, other: &Self) {
        self.role = other.role;
        self.name.clone_from(&other.name);
        self.description.clone_from(&other.description);
        self.states = other.states;
        self.parent = other.parent;
        self.shown = other.shown;
        self.text.copy_from(&other.text);
    }
}

/// The table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    nodes: Vec<Node>,
}

/// What changed from one table to the next, in the order it is said
/// ([`changes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Name(NodeId),
    Description(NodeId),
    /// `state` is one of [`state::SIGNALLED`], with its name.
    State {
        id: NodeId,
        state: u64,
        name: &'static str,
        on: bool,
    },
    /// `child` is shown under `parent`, at `index` among its children.
    ChildAdded {
        parent: NodeId,
        index: i32,
        child: NodeId,
    },
    /// `child` is no longer shown under `parent`, where it was at
    /// `index`.
    ChildRemoved {
        parent: NodeId,
        index: i32,
        child: NodeId,
    },
    /// The node's text changed ([`edit`] says how).
    Text(NodeId),
    /// The node's caret moved.
    Caret(NodeId),
}

impl Tree {
    /// `len` nodes, none shown.
    pub fn new(len: usize) -> Self {
        let len = len.min(usize::from(NO_PARENT));
        let mut nodes = Vec::with_capacity(len);
        nodes.resize_with(len, Node::default);
        Self { nodes }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(usize::from(id))
    }

    /// Node `id`'s role, parent, whether it is shown and its states, all
    /// at once (its name and description stay).
    pub fn put(&mut self, id: NodeId, role: u32, parent: NodeId, shown: bool, states: u64) {
        if let Some(node) = self.nodes.get_mut(usize::from(id)) {
            node.role = role;
            node.parent = parent;
            node.shown = shown;
            node.states = states;
        }
    }

    /// Node `id`'s name, into the buffer it has.
    pub fn set_name(&mut self, id: NodeId, name: &str) {
        if let Some(node) = self.nodes.get_mut(usize::from(id))
            && node.name != name
        {
            node.name.clear();
            node.name.push_str(name);
        }
    }

    /// Node `id`'s description, into the buffer it has.
    pub fn set_description(&mut self, id: NodeId, description: &str) {
        if let Some(node) = self.nodes.get_mut(usize::from(id))
            && node.description != description
        {
            node.description.clear();
            node.description.push_str(description);
        }
    }

    /// Node `id`'s text, as typed, with the caret `caret` characters in.
    pub fn set_text(&mut self, id: NodeId, text: &str, caret: usize, all_selected: bool) {
        if let Some(node) = self.nodes.get_mut(usize::from(id)) {
            let t = &mut node.text;
            t.kind = TextKind::Plain;
            if t.plain != text {
                t.plain.clear();
                t.plain.push_str(text);
            }
            t.chars = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
            t.caret = u32::try_from(caret).unwrap_or(u32::MAX).min(t.chars);
            t.all_selected = all_selected && t.chars > 0;
        }
    }

    /// Node `id`'s text as a password field's: `chars` mask characters
    /// (at most [`MAX_MASKED`]), the caret `caret` of them in. What was
    /// typed is never handed in, only how much.
    pub fn set_masked(&mut self, id: NodeId, chars: usize, caret: usize, all_selected: bool) {
        if let Some(node) = self.nodes.get_mut(usize::from(id)) {
            let t = &mut node.text;
            t.kind = TextKind::Masked;
            t.plain.clear();
            t.chars = u32::try_from(chars).unwrap_or(u32::MAX).min(MAX_MASKED);
            t.caret = u32::try_from(caret).unwrap_or(u32::MAX).min(t.chars);
            t.all_selected = all_selected && t.chars > 0;
        }
    }

    /// Node `id` has no text.
    pub fn set_no_text(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.get_mut(usize::from(id)) {
            node.text.kind = TextKind::None;
            node.text.plain.clear();
            node.text.chars = 0;
            node.text.caret = 0;
            node.text.all_selected = false;
        }
    }

    /// Becomes `other` (of the same length), in the buffers it has.
    pub fn copy_from(&mut self, other: &Self) {
        self.nodes.clone_from(&other.nodes);
    }

    /// Whether `id` is shown, and every node above it.
    pub fn is_shown(&self, id: NodeId) -> bool {
        let mut at = id;
        // A parent chain no longer than the table: a loop is not shown.
        for _ in 0..=self.nodes.len() {
            let Some(node) = self.get(at) else {
                return false;
            };
            if !node.shown {
                return false;
            }
            if node.parent == NO_PARENT {
                return true;
            }
            at = node.parent;
        }
        false
    }

    /// Node `id`'s states as said: the app's, with `SHOWING` and
    /// `VISIBLE` while it is shown, and none of those or `FOCUSED` while
    /// it is not.
    pub fn states(&self, id: NodeId) -> u64 {
        let Some(node) = self.get(id) else {
            return 0;
        };
        if self.is_shown(id) {
            node.states | state::SHOWING | state::VISIBLE
        } else {
            node.states & !(state::SHOWING | state::VISIBLE | state::FOCUSED)
        }
    }

    /// Node `id`'s children: the shown nodes naming it, in id order.
    pub fn children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes
            .iter()
            .enumerate()
            .filter(move |(_, node)| node.shown && node.parent == id)
            .filter_map(|(at, _)| NodeId::try_from(at).ok())
    }

    pub fn child_count(&self, id: NodeId) -> i32 {
        i32::try_from(self.children(id).count()).unwrap_or(i32::MAX)
    }

    pub fn child_at(&self, id: NodeId, index: i32) -> Option<NodeId> {
        self.children(id).nth(usize::try_from(index).ok()?)
    }

    /// Where `id` is among its parent's children; -1 when it is none.
    pub fn index_in_parent(&self, id: NodeId) -> i32 {
        let Some(node) = self.get(id).filter(|node| node.shown) else {
            return -1;
        };
        if node.parent == NO_PARENT {
            return -1;
        }
        self.children(node.parent)
            .position(|child| child == id)
            .and_then(|at| i32::try_from(at).ok())
            .unwrap_or(-1)
    }

    /// The node with focus, if one has.
    pub fn focused(&self) -> Option<NodeId> {
        (0..self.nodes.len())
            .filter_map(|at| NodeId::try_from(at).ok())
            .find(|&id| self.states(id) & state::FOCUSED != 0)
    }

    fn ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        (0..self.nodes.len()).filter_map(|at| NodeId::try_from(at).ok())
    }
}

/// What changed from `old` to `new` (of the same length), handed to
/// `out` in the order a screen reader should hear it: names and
/// descriptions first (a name a client caches is right before anything
/// points at it), then the nodes that appeared, every state change but
/// focus arriving, text edits and then caret moves (as GTK says a
/// typed key), the nodes that went, and last the focus arriving, so
/// the control a screen reader names is complete when it does. A change
/// is said whether the node is shown or not, since a client may hold it
/// in its cache from when it was: a list's selected row, moved while the
/// list is closed, is right when the list opens again. A hidden node's
/// `SHOWING`, `VISIBLE` and `FOCUSED` are never on ([`Tree::states`]),
/// so hiding a node says those once and nothing after.
pub fn changes(old: &Tree, new: &Tree, out: &mut dyn FnMut(Change)) {
    if old.len() != new.len() {
        return;
    }
    for id in new.ids() {
        let (Some(was), Some(is)) = (old.get(id), new.get(id)) else {
            continue;
        };
        if was.name != is.name {
            out(Change::Name(id));
        }
        if was.description != is.description {
            out(Change::Description(id));
        }
    }
    for id in new.ids() {
        if let Some((parent, index)) = appeared(old, new, id) {
            out(Change::ChildAdded {
                parent,
                index,
                child: id,
            });
        }
    }
    for id in new.ids() {
        states(old, new, id, out, false);
    }
    for id in new.ids() {
        let (Some(was), Some(is)) = (old.get(id), new.get(id)) else {
            continue;
        };
        if edit(&was.text, &is.text) != Edit::default() {
            out(Change::Text(id));
        }
        if is.text.kind != TextKind::None && was.text.caret != is.text.caret {
            out(Change::Caret(id));
        }
    }
    for id in new.ids() {
        if let Some((parent, index)) = appeared(new, old, id) {
            out(Change::ChildRemoved {
                parent,
                index,
                child: id,
            });
        }
    }
    for id in new.ids() {
        states(old, new, id, out, true);
    }
}

/// Whether `id` is shown in `new` and not in `old` under a parent shown
/// in both (a parent that comes or goes says so itself): its parent and
/// its index in `new`.
fn appeared(old: &Tree, new: &Tree, id: NodeId) -> Option<(NodeId, i32)> {
    let node = new.get(id)?;
    let parent = node.parent;
    let moved = old
        .get(id)
        .is_some_and(|was| was.parent != parent && was.shown);
    let came = new.is_shown(id) && (!old.is_shown(id) || moved);
    (came && parent != NO_PARENT && old.is_shown(parent) && new.is_shown(parent))
        .then(|| (parent, new.index_in_parent(id)))
}

/// `id`'s state changes: focus arriving alone when `focus_in`, every
/// other one otherwise.
fn states(old: &Tree, new: &Tree, id: NodeId, out: &mut dyn FnMut(Change), focus_in: bool) {
    let (was, is) = (old.states(id), new.states(id));
    if was == is {
        return;
    }
    for (bit, name) in state::SIGNALLED {
        let on = is & bit != 0;
        if (was & bit != 0) == on {
            continue;
        }
        let arriving = bit == state::FOCUSED && on;
        if arriving == focus_in {
            out(Change::State {
                id,
                state: bit,
                name,
                on,
            });
        }
    }
}
