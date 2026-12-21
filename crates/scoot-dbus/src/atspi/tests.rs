//! The table's changes, the answers and the bridge's life, the last on a
//! real `dbus-daemon` with stand-ins for the accessibility stack.

use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::bridge::{Bridge, Politeness};
use super::tree::{Change, NO_PARENT, Tree, changes};
use super::wire::{self, Answer, Context};
use super::{role, state};
use crate::link::Addr;
use crate::proto::{Reader, Writer};
use crate::testdaemon::Daemon;
use crate::testdaemon::a11y::{Client, Stack};

/// The application, a frame, a field and two buttons, the second hidden.
pub(super) fn small() -> Tree {
    let mut tree = Tree::new(5);
    tree.put(0, role::APPLICATION, NO_PARENT, true, 0);
    tree.set_name(0, "app");
    tree.put(1, role::FRAME, 0, true, state::ACTIVE);
    tree.set_name(1, "Login");
    tree.put(
        2,
        role::PASSWORD_TEXT,
        1,
        true,
        state::FOCUSABLE | state::FOCUSED,
    );
    tree.set_name(2, "Password");
    tree.put(3, role::PUSH_BUTTON, 1, true, state::FOCUSABLE);
    tree.set_name(3, "Suspend");
    tree.put(4, role::PUSH_BUTTON, 1, false, state::FOCUSABLE);
    tree.set_name(4, "Restart");
    tree
}

fn all(old: &Tree, new: &Tree) -> Vec<Change> {
    let mut out = Vec::new();
    changes(old, new, &mut |change| out.push(change));
    out
}

#[test]
fn an_unchanged_table_says_nothing() {
    assert!(all(&small(), &small()).is_empty());
}

#[test]
fn focus_leaves_before_anything_else_changes_and_arrives_last() {
    let old = small();
    let mut new = small();
    new.put(2, role::PASSWORD_TEXT, 1, true, state::FOCUSABLE);
    new.put(
        3,
        role::PUSH_BUTTON,
        1,
        true,
        state::FOCUSABLE | state::FOCUSED,
    );
    new.set_name(3, "Suspend now");
    new.put(4, role::PUSH_BUTTON, 1, true, state::FOCUSABLE);
    let said = all(&old, &new);
    assert_eq!(said.first(), Some(&Change::Name(3)));
    assert_eq!(
        said.last(),
        Some(&Change::State {
            id: 3,
            state: state::FOCUSED,
            name: "focused",
            on: true
        })
    );
    let left = said
        .iter()
        .position(|c| {
            matches!(
                c,
                Change::State {
                    id: 2,
                    name: "focused",
                    on: false,
                    ..
                }
            )
        })
        .expect("focus leaves the field");
    let added = said
        .iter()
        .position(|c| {
            matches!(
                c,
                Change::ChildAdded {
                    parent: 1,
                    index: 2,
                    child: 4
                }
            )
        })
        .expect("Restart comes, third under the frame");
    assert!(added < left, "{said:?}");
    assert!(said.contains(&Change::State {
        id: 4,
        state: state::SHOWING,
        name: "showing",
        on: true
    }));
}

#[test]
fn a_node_that_goes_is_removed_at_its_old_index_and_loses_focus() {
    let mut old = small();
    old.put(
        4,
        role::PUSH_BUTTON,
        1,
        true,
        state::FOCUSABLE | state::FOCUSED,
    );
    old.put(2, role::PASSWORD_TEXT, 1, true, state::FOCUSABLE);
    let mut new = old.clone();
    new.put(3, role::PUSH_BUTTON, 1, false, state::FOCUSABLE);
    new.put(
        4,
        role::PUSH_BUTTON,
        1,
        false,
        state::FOCUSABLE | state::FOCUSED,
    );
    let said = all(&old, &new);
    assert!(
        said.contains(&Change::ChildRemoved {
            parent: 1,
            index: 1,
            child: 3
        }),
        "{said:?}"
    );
    assert!(
        said.contains(&Change::ChildRemoved {
            parent: 1,
            index: 2,
            child: 4
        }),
        "{said:?}"
    );
    assert!(said.contains(&Change::State {
        id: 4,
        state: state::FOCUSED,
        name: "focused",
        on: false
    }));
    assert_eq!(new.focused(), None, "a node not shown has no focus");
}

#[test]
fn a_hidden_node_says_its_name_and_its_states_so_a_cache_is_right_when_it_shows() {
    let old = small();
    let mut new = small();
    new.set_name(4, "Reboot");
    new.put(
        4,
        role::PUSH_BUTTON,
        1,
        false,
        state::FOCUSABLE | state::SELECTED,
    );
    assert_eq!(
        all(&old, &new),
        vec![
            Change::Name(4),
            Change::State {
                id: 4,
                state: state::SELECTED,
                name: "selected",
                on: true
            }
        ]
    );
    // Shown again with nothing else changed: only the showing is said,
    // the selection having been said while it was hidden.
    let mut shown = new.clone();
    shown.put(
        4,
        role::PUSH_BUTTON,
        1,
        true,
        state::FOCUSABLE | state::SELECTED,
    );
    assert!(
        all(&new, &shown).iter().all(|change| !matches!(
            change,
            Change::State {
                state: state::SELECTED,
                ..
            }
        )),
        "{:?}",
        all(&new, &shown)
    );
    // Focus never reaches a hidden node, so it is never said there.
    let mut focused = new.clone();
    focused.put(
        4,
        role::PUSH_BUTTON,
        1,
        false,
        state::FOCUSABLE | state::SELECTED | state::FOCUSED,
    );
    assert!(all(&new, &focused).is_empty());
}

#[test]
fn a_node_under_a_hidden_parent_is_not_shown_and_not_a_child_added() {
    let mut old = small();
    old.put(1, role::FRAME, 0, false, state::ACTIVE);
    let mut new = old.clone();
    new.put(4, role::PUSH_BUTTON, 1, true, state::FOCUSABLE);
    assert!(!new.is_shown(4));
    assert!(all(&old, &new).is_empty());
}

#[test]
fn children_are_the_shown_nodes_of_a_parent_in_id_order() {
    let tree = small();
    assert_eq!(tree.children(1).collect::<Vec<_>>(), [2, 3]);
    assert_eq!(tree.child_at(1, 1), Some(3));
    assert_eq!(tree.child_at(1, 2), None);
    assert_eq!(tree.child_at(1, -1), None);
    assert_eq!(tree.index_in_parent(3), 1);
    assert_eq!(tree.index_in_parent(4), -1);
    assert_eq!(tree.index_in_parent(0), -1);
    assert_eq!(tree.focused(), Some(2));
}

#[test]
fn a_parent_loop_is_never_shown() {
    let mut tree = Tree::new(3);
    tree.put(1, role::PANEL, 2, true, 0);
    tree.put(2, role::PANEL, 1, true, 0);
    assert!(!tree.is_shown(1));
    assert!(!tree.is_shown(2));
}

#[test]
fn copying_a_table_into_one_kept_reuses_its_buffers() {
    let mut kept = small();
    let next = small();
    let before = kept.get(3).map(|n| n.name.as_ptr());
    kept.copy_from(&next);
    assert_eq!(kept, next);
    assert_eq!(kept.get(3).map(|n| n.name.as_ptr()), before);
}

#[test]
fn object_paths_name_nodes_and_nothing_else() {
    assert_eq!(wire::node_of(wire::ROOT_PATH), Some(0));
    assert_eq!(wire::node_of("/org/a11y/atspi/accessible/7"), Some(7));
    for bad in [
        "/org/a11y/atspi/accessible/0",
        "/org/a11y/atspi/accessible/07",
        "/org/a11y/atspi/accessible/",
        "/org/a11y/atspi/accessible/x",
        "/org/a11y/atspi/accessible/999999",
        "/org/a11y/atspi/accessible/70000",
        "/elsewhere/7",
    ] {
        assert_eq!(wire::node_of(bad), None, "{bad}");
    }
    let mut path = String::new();
    wire::path_of(0, &mut path);
    assert_eq!(path, wire::ROOT_PATH);
    wire::path_of(12, &mut path);
    assert_eq!(path, "/org/a11y/atspi/accessible/12");
}

fn ctx() -> Context {
    Context {
        unique: ":1.5".to_owned(),
        desktop: (
            "org.a11y.atspi.Registry".to_owned(),
            wire::ROOT_PATH.to_owned(),
        ),
        id: 3,
        toolkit: "scoot",
        version: "1",
        locale: "C".to_owned(),
    }
}

fn ask(tree: &Tree, path: &str, interface: &str, member: &str, sig: &str, args: &[u8]) -> Answer {
    wire::answer(tree, &ctx(), path, interface, member, sig, args)
}

fn returned(answer: Answer) -> (&'static str, Vec<u8>) {
    match answer {
        Answer::Return(sig, body) => (sig, body),
        other => panic!("not a return: {other:?}"),
    }
}

#[test]
fn the_answers_name_roles_states_and_children() {
    let tree = small();
    let (sig, body) = returned(ask(
        &tree,
        "/org/a11y/atspi/accessible/2",
        wire::ACCESSIBLE,
        "GetRole",
        "",
        &[],
    ));
    assert_eq!(sig, "u");
    assert_eq!(Reader::le(&body).u32(), Ok(role::PASSWORD_TEXT));
    let (_, body) = returned(ask(
        &tree,
        "/org/a11y/atspi/accessible/2",
        wire::ACCESSIBLE,
        "GetState",
        "",
        &[],
    ));
    let mut words = Reader::le(&body).elements(4).unwrap();
    let low = u64::from(words.u32().unwrap()) | u64::from(words.u32().unwrap()) << 32;
    assert_eq!(
        low,
        state::FOCUSABLE | state::FOCUSED | state::SHOWING | state::VISIBLE
    );
    let (sig, body) = returned(ask(
        &tree,
        "/org/a11y/atspi/accessible/1",
        wire::ACCESSIBLE,
        "GetChildren",
        "",
        &[],
    ));
    assert_eq!(sig, "a(so)");
    let mut refs = Reader::le(&body).elements(8).unwrap();
    let mut seen = Vec::new();
    while !refs.exhausted() {
        refs.enter_struct().unwrap();
        assert_eq!(refs.str(), Ok(":1.5"));
        seen.push(refs.str().unwrap().to_owned());
        refs.leave_struct();
    }
    assert_eq!(
        seen,
        [
            "/org/a11y/atspi/accessible/2",
            "/org/a11y/atspi/accessible/3"
        ]
    );
    let mut name = Writer::new();
    name.str(wire::ACCESSIBLE);
    name.str("Name");
    let (sig, body) = returned(ask(
        &tree,
        "/org/a11y/atspi/accessible/3",
        wire::PROPERTIES,
        "Get",
        "ss",
        &name.take_body().unwrap(),
    ));
    assert_eq!(sig, "v");
    let variant = Reader::le(&body).variant_raw().unwrap();
    assert_eq!(variant.read().str(), Ok("Suspend"));
}

#[test]
fn the_application_s_parent_is_the_desktop_and_its_id_can_be_set() {
    let tree = small();
    let mut parent = Writer::new();
    parent.str(wire::ACCESSIBLE);
    parent.str("Parent");
    let (_, body) = returned(ask(
        &tree,
        wire::ROOT_PATH,
        wire::PROPERTIES,
        "Get",
        "ss",
        &parent.take_body().unwrap(),
    ));
    let variant = Reader::le(&body).variant_raw().unwrap();
    assert_eq!(variant.signature(), "(so)");
    let mut reader = variant.read();
    reader.enter_struct().unwrap();
    assert_eq!(reader.str(), Ok("org.a11y.atspi.Registry"));
    let mut set = Writer::new();
    set.str(wire::APPLICATION);
    set.str("Id");
    set.variant("i");
    set.i32(42);
    assert_eq!(
        ask(
            &tree,
            wire::ROOT_PATH,
            wire::PROPERTIES,
            "Set",
            "ssv",
            &set.take_body().unwrap()
        ),
        Answer::SetId(42)
    );
    let mut set = Writer::new();
    set.str(wire::APPLICATION);
    set.str("Id");
    set.variant("i");
    set.i32(42);
    assert_eq!(
        ask(
            &tree,
            "/org/a11y/atspi/accessible/1",
            wire::PROPERTIES,
            "Set",
            "ssv",
            &set.take_body().unwrap()
        ),
        Answer::Error(wire::UNKNOWN_PROPERTY),
        "only the application has an id"
    );
}

#[test]
fn every_property_getall_names_is_one_get_answers() {
    let tree = small();
    for (iface, path) in [
        (wire::ACCESSIBLE, "/org/a11y/atspi/accessible/2"),
        (wire::APPLICATION, wire::ROOT_PATH),
    ] {
        let mut args = Writer::new();
        args.str(iface);
        let (sig, body) = returned(ask(
            &tree,
            path,
            wire::PROPERTIES,
            "GetAll",
            "s",
            &args.take_body().unwrap(),
        ));
        assert_eq!(sig, "a{sv}");
        let mut entries = Reader::le(&body).elements(8).unwrap();
        let mut count = 0;
        while !entries.exhausted() {
            entries.enter_struct().unwrap();
            let name = entries.str().unwrap().to_owned();
            entries.skip("v").unwrap();
            entries.leave_struct();
            let mut get = Writer::new();
            get.str(iface);
            get.str(&name);
            assert!(
                matches!(
                    ask(
                        &tree,
                        path,
                        wire::PROPERTIES,
                        "Get",
                        "ss",
                        &get.take_body().unwrap()
                    ),
                    Answer::Return("v", _)
                ),
                "{iface}.{name}"
            );
            count += 1;
        }
        assert!(count >= 6, "{iface}: {count}");
    }
}

#[test]
fn what_is_not_there_is_an_error_not_silence() {
    let tree = small();
    assert_eq!(
        ask(
            &tree,
            "/org/a11y/atspi/accessible/9",
            wire::ACCESSIBLE,
            "GetRole",
            "",
            &[]
        ),
        Answer::Error(wire::UNKNOWN_OBJECT)
    );
    assert_eq!(
        ask(
            &tree,
            "/org/a11y/atspi/cache",
            "org.a11y.atspi.Cache",
            "GetItems",
            "",
            &[]
        ),
        Answer::Error(wire::UNKNOWN_OBJECT)
    );
    assert_eq!(
        ask(
            &tree,
            "/org/a11y/atspi/accessible/2",
            "org.a11y.atspi.Text",
            "GetText",
            "ii",
            &[]
        ),
        Answer::Error(wire::UNKNOWN_METHOD),
        "no node has a text interface"
    );
    assert_eq!(
        ask(
            &tree,
            "/org/a11y/atspi/accessible/2",
            wire::ACCESSIBLE,
            "GetChildAtIndex",
            "i",
            &[]
        ),
        Answer::Error(wire::INVALID_ARGS)
    );
    assert!(matches!(
        ask(&tree, "/anywhere", wire::PEER, "Ping", "", &[]),
        Answer::Return("", _)
    ));
}

#[test]
fn the_interfaces_said_are_the_ones_answered() {
    let tree = small();
    for (path, want) in [
        (
            wire::ROOT_PATH,
            vec![wire::ACCESSIBLE, wire::APPLICATION, wire::COMPONENT],
        ),
        (
            "/org/a11y/atspi/accessible/2",
            vec![wire::ACCESSIBLE, wire::COMPONENT],
        ),
    ] {
        let (_, body) = returned(ask(&tree, path, wire::ACCESSIBLE, "GetInterfaces", "", &[]));
        let mut names = Reader::le(&body).elements(4).unwrap();
        let mut got = Vec::new();
        while !names.exhausted() {
            got.push(names.str().unwrap().to_owned());
        }
        assert_eq!(got, want);
    }
    assert!(matches!(
        ask(
            &tree,
            "/org/a11y/atspi/accessible/2",
            wire::COMPONENT,
            "GetExtents",
            "u",
            &[0, 0, 0, 0]
        ),
        Answer::Return("(iiii)", _)
    ));
    assert_eq!(
        ask(
            &tree,
            "/org/a11y/atspi/accessible/2",
            wire::APPLICATION,
            "GetLocale",
            "u",
            &[0, 0, 0, 0]
        ),
        Answer::Error(wire::UNKNOWN_METHOD),
        "only the root is the application"
    );
}

/// One turn of `bridge`'s descriptors: up to 20 ms of `poll`, then
/// what was ready, then `shown` told while someone reads it, as an
/// app's loop does.
pub(super) fn turn(bridge: &mut Bridge, shown: &Tree) {
    let mut ready: Vec<(usize, PollFlags)> = Vec::new();
    {
        let mut fds = Vec::new();
        let mut sources = Vec::new();
        bridge.watch(&mut |fd, flags, source| {
            fds.push(PollFd::from_borrowed_fd(fd, flags));
            sources.push(source);
        });
        let timeout = Timespec {
            tv_sec: 0,
            tv_nsec: 20_000_000,
        };
        let _ = poll(&mut fds, Some(&timeout));
        for (fd, source) in fds.iter().zip(sources) {
            if !fd.revents().is_empty() {
                ready.push((source, fd.revents()));
            }
        }
    }
    for (source, flags) in ready {
        bridge.on_ready(source, flags);
    }
    if bridge.wanted() {
        bridge.tree_mut().copy_from(shown);
        bridge.commit();
    }
}

/// Turns `bridge` until `done` holds, or fails.
#[track_caller]
fn drive(bridge: &mut Bridge, what: &str, mut done: impl FnMut(&mut Bridge) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let shown = small();
    while !done(bridge) {
        assert!(Instant::now() < deadline, "never {what}");
        turn(bridge, &shown);
    }
}

pub(super) fn bridge_on(daemon: &Daemon) -> Bridge {
    let mut bridge = Bridge::new(
        "test",
        5,
        Some(Addr::Path(daemon.path())),
        "scoot",
        "1",
        "C",
    );
    bridge.begin();
    bridge
}

/// `bridge` turning on a thread of its own, as an app's loop would, until
/// dropped: the test's client blocks on its calls meanwhile.
pub(super) struct Running {
    /// The bridge, and the table its app shows.
    bridge: std::sync::Arc<std::sync::Mutex<(Bridge, Tree)>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Running {
    pub(super) fn start(bridge: Bridge) -> Self {
        use std::sync::atomic::Ordering;
        let bridge = std::sync::Arc::new(std::sync::Mutex::new((bridge, small())));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let thread = {
            let bridge = std::sync::Arc::clone(&bridge);
            let stop = std::sync::Arc::clone(&stop);
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    {
                        let (bridge, shown) = &mut *bridge.lock().unwrap();
                        turn(bridge, shown);
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
            })
        };
        Self {
            bridge,
            stop,
            thread: Some(thread),
        }
    }

    pub(super) fn with<T>(&self, work: impl FnOnce(&mut Bridge) -> T) -> T {
        work(&mut self.bridge.lock().unwrap().0)
    }

    /// The bridge and the table shown, together: a change to both is
    /// one turn's.
    pub(super) fn with_shown<T>(&self, work: impl FnOnce(&mut Bridge, &mut Tree) -> T) -> T {
        let (bridge, shown) = &mut *self.bridge.lock().unwrap();
        work(bridge, shown)
    }

    #[track_caller]
    pub(super) fn wait(&self, what: &str, done: impl Fn(&Bridge) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.with(|b| done(b)) {
            assert!(Instant::now() < deadline, "never {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[test]
fn the_bridge_registers_and_a_client_reads_the_table_and_hears_its_changes() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    running.wait("told whole", |b| b.wanted() && b.said() == &small());
    let app = stack.wait_embedded();
    client.wait_for("the window activated and the field focused", |heard| {
        heard
            .iter()
            .any(|h| h.member == "Activate" && h.path.ends_with("/1"))
            && heard
                .iter()
                .any(|h| h.detail == "focused" && h.detail1 == 1 && h.path.ends_with("/2"))
    });
    let seen = client.walk(&app);
    let names: Vec<_> = seen.iter().map(|s| (s.role, s.name.as_str())).collect();
    assert_eq!(
        names,
        [
            (role::APPLICATION, "app"),
            (role::FRAME, "Login"),
            (role::PASSWORD_TEXT, "Password"),
            (role::PUSH_BUTTON, "Suspend"),
        ]
    );
    assert_eq!(seen[2].parent, "/org/a11y/atspi/accessible/1");
    client.clear();
    running.with_shown(|bridge, shown| {
        let mut next = small();
        next.put(2, role::PASSWORD_TEXT, 1, true, state::FOCUSABLE);
        next.put(
            3,
            role::PUSH_BUTTON,
            1,
            true,
            state::FOCUSABLE | state::FOCUSED,
        );
        bridge.tree_mut().copy_from(&next);
        bridge.announce(2, "Wrong password", Politeness::Polite);
        bridge.announce(2, "Try again", Politeness::Assertive);
        bridge.commit();
        *shown = next;
    });
    client.wait_for("focus on Suspend and one announcement", |heard| {
        heard
            .iter()
            .any(|h| h.detail == "focused" && h.detail1 == 1 && h.path.ends_with("/3"))
            && heard.iter().any(|h| h.member == "Announcement")
    });
    client.listen(Duration::from_millis(200));
    let announcements: Vec<_> = client
        .heard()
        .iter()
        .filter(|h| h.member == "Announcement")
        .map(|h| (h.detail1, h.text.clone()))
        .collect();
    assert_eq!(
        announcements,
        [(
            Politeness::Assertive as i32,
            Some("Wrong password. Try again".to_owned())
        )]
    );
    let last = client.heard().last().unwrap();
    assert_eq!(
        last.member, "Announcement",
        "the announcement comes after the focus"
    );
    assert_eq!(
        client.states(&app, "/org/a11y/atspi/accessible/3") & state::FOCUSED,
        state::FOCUSED
    );
}

#[test]
fn with_no_screen_reader_listening_nothing_is_said_and_a_question_is_answered_from_a_table_built_for_it()
 {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect_unregistered(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    let app = stack.wait_embedded();
    client.listen(Duration::from_millis(200));
    assert!(running.with(|b| !b.wanted()), "kept with no one listening");
    assert_eq!(
        running.with(|b| b.said().get(1).map(|n| n.role)),
        Some(0),
        "no table was built"
    );
    // Asked anyway: answered from the table as shown now.
    let seen = client.walk(&app);
    let names: Vec<_> = seen.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["app", "Login", "Password", "Suspend"]);
    // A change with no one listening is not said.
    running.with_shown(|_, shown| {
        shown.put(2, role::PASSWORD_TEXT, 1, true, state::FOCUSABLE);
        shown.put(
            3,
            role::PUSH_BUTTON,
            1,
            true,
            state::FOCUSABLE | state::FOCUSED,
        );
    });
    client.listen(Duration::from_millis(200));
    assert!(
        client
            .heard()
            .iter()
            .all(|h| h.member != "StateChanged" && h.member != "Activate"),
        "said with no one listening: {:?}",
        client.heard()
    );
    // A screen reader starts: told the table whole, as it is now.
    client.register();
    client.wait_for("the window activated and Suspend focused", |heard| {
        heard
            .iter()
            .any(|h| h.member == "Activate" && h.path.ends_with("/1"))
            && heard
                .iter()
                .any(|h| h.detail == "focused" && h.detail1 == 1 && h.path.ends_with("/3"))
    });
    assert!(running.with(|b| b.wanted() && b.listening()));
    // It stops: the table is not kept again.
    client.deregister();
    running.wait("not kept once the reader left", |b| !b.wanted());
}

/// Heard: the window activated and the field focused, the table told
/// whole.
pub(super) fn told_whole(heard: &[crate::testdaemon::a11y::Heard]) -> bool {
    heard
        .iter()
        .any(|h| h.member == "Activate" && h.path.ends_with("/1"))
        && heard
            .iter()
            .any(|h| h.detail == "focused" && h.detail1 == 1 && h.path.ends_with("/2"))
}

#[test]
fn a_screen_reader_that_starts_after_another_left_is_told_the_table_whole() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let _stack = Stack::start(&daemon);
    let mut first = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    first.wait_for("the table told whole to the first", told_whole);
    first.deregister();
    running.wait("not kept once the first left", |b| !b.wanted());
    let mut second = Client::connect_unregistered(&daemon.path());
    second.register();
    second.wait_for("the table told whole to the second", told_whole);
}

#[test]
fn a_registry_that_restarts_is_joined_again_and_who_listened_through_the_old_one_is_forgotten() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let mut stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    client.wait_for("the table told whole", told_whole);
    stack.restart_registry();
    let app = stack.wait_embedded();
    running.wait("the old listeners forgotten", |b| {
        !b.listening() && !b.wanted()
    });
    // A question to the app while none listens through the new registry
    // is still answered.
    let seen = client.walk(&app);
    assert_eq!(seen.len(), 4, "{seen:?}");
    client.clear();
    client.register();
    client.wait_for("the table told whole through the new registry", told_whole);
}

#[test]
fn a_registry_handed_straight_to_the_next_in_one_signal_is_joined_again() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let mut stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    client.wait_for("the table told whole", told_whole);
    stack.queue_registry();
    // The bus moves the name from the old owner to the queued one in one
    // NameOwnerChanged: no owner-less moment to rejoin from.
    stack.hand_over();
    stack.wait_embedded();
    running.wait("no one counted listening", |b| !b.listening());
    client.clear();
    client.register();
    client.wait_for("the table told whole through the new registry", told_whole);
    assert_eq!(stack.embedded().len(), 1);
}

#[test]
fn listeners_past_the_count_keep_the_table_kept_until_the_registry_says_none_are_left() {
    use super::bridge::MAX_LISTENERS;
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    let name = |i: usize| format!(":9.{i}");
    for i in 0..=MAX_LISTENERS {
        stack.say_registered(&name(i), "object:");
    }
    running.wait("listening", |b| b.wanted() && b.listening());
    // The counted ones go; one past the count is left.
    for i in 0..MAX_LISTENERS {
        stack.say_deregistered(&name(i), "");
    }
    let until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until {
        assert!(
            running.with(|b| b.listening()),
            "stopped listening with one left"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    stack.say_deregistered(&name(MAX_LISTENERS), "");
    running.wait("not kept once none is left", |b| {
        !b.listening() && !b.wanted()
    });
}

#[test]
fn a_registry_that_dies_with_the_registration_unanswered_is_joined_again_once_another_comes() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let mut stack = Stack::start_silent(&daemon);
    let running = Running::start(bridge_on(&daemon));
    stack.wait_embedded();
    // Gone with Embed and GetRegisteredEvents owed: the bus answers both
    // with NoReply, which is the old registry's, not a refusal.
    stack.restart_registry();
    stack.wait_embedded();
    let mut client = Client::connect(&daemon.path());
    client.wait_for("the table told whole through the new registry", told_whole);
    assert!(
        running.with(|b| !b.is_off()),
        "turned off by the old registry"
    );
}

#[test]
fn listeners_past_the_count_in_the_registry_s_list_keep_the_table_kept_until_none_are_left() {
    use super::bridge::MAX_LISTENERS;
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let name = |i: usize| format!(":9.{i}");
    // Registered before the bridge asks: it learns them from the list.
    // The signals said for them have gone out before the bridge is on
    // the bus, so the list alone counts them.
    for i in 0..=MAX_LISTENERS {
        stack.say_registered(&name(i), "object:");
    }
    std::thread::sleep(Duration::from_millis(300));
    let running = Running::start(bridge_on(&daemon));
    running.wait("listening", |b| b.wanted() && b.listening());
    for i in 0..MAX_LISTENERS {
        stack.say_deregistered(&name(i), "");
    }
    let until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until {
        assert!(
            running.with(|b| b.listening()),
            "stopped listening with one left"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    stack.say_deregistered(&name(MAX_LISTENERS), "");
    running.wait("not kept once none is left", |b| {
        !b.listening() && !b.wanted()
    });
}

#[test]
fn a_registry_the_bus_starts_for_the_first_call_is_joined_once() {
    let dir = tempfile_dir();
    let started = dir.join("started");
    // The bus starts "the registry" (its pid noted, then a wait) on the
    // first call to its name and holds the calls until the test's
    // stand-in owns it, as a session bus does at-spi2-registryd. It
    // waits while the bus's socket is there (at most 30 s): the bus does
    // not stop what it started when it goes, so this ends itself.
    let note = crate::testdaemon::sh_quote(&started.to_string_lossy());
    let script = format!(
        "echo $$ > {note}.new && mv {note}.new {note}\n\
         bus=${{DBUS_STARTER_ADDRESS#unix:path=}}; bus=${{bus%%,*}}\n\
         n=0; while [ -S \"$bus\" ] && [ $n -lt 300 ]; do sleep 0.1; n=$((n + 1)); done\n"
    );
    let Some(daemon) = Daemon::spawn_activating(crate::testdaemon::a11y::REGISTRY, &script) else {
        return;
    };
    let mut stack = Stack::start_without_registry(&daemon);
    let running = Running::start(bridge_on(&daemon));
    let deadline = Instant::now() + Duration::from_secs(10);
    let started_pid = loop {
        if let Some(pid) = std::fs::read_to_string(&started)
            .ok()
            .and_then(|pid| pid.trim().parse::<i32>().ok())
        {
            break pid;
        }
        assert!(
            Instant::now() < deadline,
            "the bus never started the registry"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    stack.restart_registry();
    stack.wait_embedded();
    let mut client = Client::connect(&daemon.path());
    client.wait_for("the table told whole", told_whole);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(stack.embedded().len(), 1, "registered more than once");
    assert!(running.with(|b| !b.is_off()));
    drop((running, client, stack, daemon));
    let deadline = Instant::now() + Duration::from_secs(5);
    while std::path::Path::new(&format!("/proc/{started_pid}")).exists() {
        assert!(
            Instant::now() < deadline,
            "what the bus started outlived it"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_session_bus_that_never_answers_holds_up_no_turn() {
    let dir = tempfile_dir();
    let path = dir.join("bus");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let mut bridge = Bridge::new("test", 5, Some(Addr::Path(path)), "scoot", "1", "C");
    let started = Instant::now();
    bridge.begin();
    assert!(
        started.elapsed() < Duration::from_millis(100),
        "dialling took {:?}",
        started.elapsed()
    );
    let (_held, _) = listener.accept().unwrap();
    let shown = small();
    let mut slowest = Duration::ZERO;
    for _ in 0..20 {
        let at = Instant::now();
        turn(&mut bridge, &shown);
        slowest = slowest.max(at.elapsed());
    }
    assert!(
        slowest < Duration::from_millis(200),
        "a turn took {slowest:?}"
    );
    assert!(!bridge.wanted() && !bridge.is_off());
    let mut count = 0;
    bridge.watch(&mut |_, _, _| count += 1);
    assert_eq!(count, 1, "the set-up's one socket");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_accessibility_bus_that_never_answers_holds_up_no_turn() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let dir = tempfile_dir();
    let path = dir.join("a11y");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let stack = Stack::start_at(&daemon, format!("unix:path={}", path.display()));
    let mut bridge = bridge_on(&daemon);
    let shown = small();
    // Every turn timed, the one that dials the accessibility bus too.
    let mut slowest = Duration::ZERO;
    let mut dialled = None;
    let deadline = Instant::now() + Duration::from_secs(10);
    for _ in 0..1000 {
        let at = Instant::now();
        turn(&mut bridge, &shown);
        slowest = slowest.max(at.elapsed());
        if dialled.is_none() {
            dialled = listener.accept().ok();
        }
        if dialled.is_some() && stack.asks().len() == 1 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the accessibility bus never dialled"
        );
    }
    for _ in 0..20 {
        let at = Instant::now();
        turn(&mut bridge, &shown);
        slowest = slowest.max(at.elapsed());
    }
    assert!(dialled.is_some());
    assert!(
        slowest < Duration::from_millis(200),
        "a turn took {slowest:?}"
    );
    assert!(!bridge.wanted() && !bridge.is_off());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn without_the_accessibility_service_the_bridge_is_off_and_watches_nothing() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let mut bridge = bridge_on(&daemon);
    drive(&mut bridge, "off", |b| b.is_off());
    let mut count = 0;
    bridge.watch(&mut |_, _, _| count += 1);
    assert_eq!(count, 0, "nothing left to wake for");
    assert!(!bridge.wanted());
    bridge.announce(0, "unheard", Politeness::Polite);
    bridge.commit();
}

#[test]
fn without_a_session_bus_the_bridge_waits_on_one_descriptor_and_wants_nothing() {
    let dir = tempfile_dir();
    let mut bridge = Bridge::new(
        "test",
        5,
        Some(Addr::Path(dir.join("bus"))),
        "scoot",
        "1",
        "C",
    );
    let started = Instant::now();
    bridge.begin();
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "no bus costs no wait"
    );
    let mut count = 0;
    bridge.watch(&mut |_, _, _| count += 1);
    assert!(count <= 1, "{count}");
    assert!(!bridge.wanted());
    let _ = std::fs::remove_dir_all(&dir);
    let mut none = Bridge::new("test", 5, None, "scoot", "1", "C");
    none.begin();
    assert!(none.is_off());
}

fn tempfile_dir() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "scoot-atspi-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
