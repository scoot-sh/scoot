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

use super::state;

/// A node's place in the table.
pub type NodeId = u16;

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
/// focus arriving, the nodes that went, and last the focus arriving, so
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
