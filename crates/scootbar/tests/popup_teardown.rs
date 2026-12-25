//! The bar's surface never goes before what hangs off it: xdg-shell asks for
//! a popup to be destroyed before its parent, so each kind of popup (a
//! module's popup, a tray item's menu, a tooltip, a toast) is opened and each
//! path that drops or remakes the bar's surface is taken, and the bar's own
//! protocol trace (`WAYLAND_DEBUG`) says in which order it destroyed them.
//!
//! The compositors here tolerate the wrong order, so a live bar proves
//! nothing about it: the trace is the evidence. Skipped without a `scoot` or
//! `sway` binary (see `common`); `SCOOTBAR_REQUIRE_SCOOT` and
//! `SCOOTBAR_REQUIRE_SWAY` make that a failure.

// Every case opens the volume module's popup, tooltip or toast, so this file
// exists only where both do (crates/scootbar/TESTING.md: the feature matrix).
#![cfg(all(feature = "volume", feature = "popup"))]

mod common;
mod pulse;
mod vpointer;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::{Reaper, Session};

const HEIGHT: u32 = 40;

/// What is hanging off the bar when its surface goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Popup,
    #[cfg(feature = "tray")]
    TrayMenu,
    Tooltip,
    Toast,
}

const KINDS: &[Kind] = &[
    Kind::Popup,
    #[cfg(feature = "tray")]
    Kind::TrayMenu,
    Kind::Tooltip,
    Kind::Toast,
];

/// What takes the bar's surface away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// A look whose shadow needs a taller surface: the bar is remade.
    Look,
    /// The same change in the user's own file: a style-only reload.
    Style,
    /// A new bar height: a full reload.
    Reload,
    Hide,
    /// Its output unplugged (sway only: headless scoot cannot).
    Unplug,
}

/// What the trace's requests did to the bar's surfaces and their popups.
#[derive(Debug, Default, PartialEq, Eq)]
struct Order {
    /// Live popups, each with the bar surface it hangs off.
    live: BTreeMap<u32, u32>,
    /// Bar surfaces destroyed.
    bars_gone: usize,
    /// A bar surface destroyed while a popup still hung off it.
    broken: Vec<String>,
}

/// The number after `prefix` in `text`.
fn id_after(text: &str, prefix: &str) -> Option<u32> {
    let rest = &text[text.find(prefix)? + prefix.len()..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn order(trace: &str) -> Order {
    let mut order = Order::default();
    // The bar writes the trace while it is read: a last line with no end is
    // only half there.
    let whole = trace.rfind('\n').map_or("", |end| &trace[..end]);
    for line in whole.lines() {
        let Some((_, request)) = line.split_once("-> ") else {
            continue;
        };
        if let Some(bar) = id_after(request, "zwlr_layer_surface_v1@") {
            if request.contains(".get_popup(") {
                let popup = id_after(request, "xdg_popup@").expect("get_popup names its popup");
                order.live.insert(popup, bar);
            } else if request.contains(".destroy(") {
                order.bars_gone += 1;
                for (popup, _) in order.live.iter().filter(|(_, parent)| **parent == bar) {
                    order
                        .broken
                        .push(format!("bar {bar} destroyed before its popup {popup}"));
                }
            }
        } else if request.starts_with("xdg_popup@") && request.contains(".destroy(") {
            let popup = id_after(request, "xdg_popup@").unwrap();
            order.live.remove(&popup);
        }
    }
    order
}

#[test]
fn the_trace_reader_tells_the_two_orders_apart() {
    const OPEN: &str = "[1.0] -> zwlr_layer_surface_v1@9.get_popup(xdg_popup@20)\n";
    const POPUP: &str = "[2.0] -> xdg_popup@20.destroy()\n";
    const BAR: &str = "[3.0] -> zwlr_layer_surface_v1@9.destroy()\n";
    let right = order(&format!("{OPEN}{POPUP}{BAR}"));
    assert_eq!((right.bars_gone, right.broken.len()), (1, 0));
    let wrong = order(&format!("{OPEN}{BAR}{POPUP}"));
    assert_eq!((wrong.bars_gone, wrong.broken.len()), (1, 1));
    let half = OPEN.split_once("xdg_popup@").unwrap().0;
    assert_eq!(order(&format!("{BAR}{half}")).bars_gone, 1);
    // Another bar's popup (a second output) is not this bar's business, and
    // an event is not a request.
    let other = "[3.0] -> zwlr_layer_surface_v1@8.destroy()\n";
    assert_eq!(order(&format!("{OPEN}{other}")).broken.len(), 0);
    assert_eq!(order(&BAR.replace("->", "<-")).bars_gone, 0);
}

fn config(height: u32, shadow: &str, layer: &Path) -> String {
    let right = if cfg!(feature = "tray") {
        "right = [\"tray\"]\n"
    } else {
        ""
    };
    format!(
        "{right}[bar]\nheight = {height}\nfont-size = 20\n\
         tooltip-delay = 50\n{shadow}[look]\nlayer = \"{}\"\n",
        layer.display()
    )
}

struct Rig {
    session: Session,
    bar: Reaper,
    _server: pulse::Server,
    file: PathBuf,
    layer: PathBuf,
    /// The output the bar is on, as sway names it; `None` on scoot.
    sway: Option<String>,
    pointer: Option<vpointer::VirtualPointer>,
    #[cfg(feature = "tray")]
    app: Option<tray_app::App>,
}

impl Rig {
    /// A bar on `session`, or `None` (the case skips) for a tray menu with
    /// no `dbus-daemon`.
    fn start(session: Session, kind: Kind, on_sway: bool) -> Option<Self> {
        let server = pulse::Server::start(&session.runtime_dir().join("pulse"));
        let file = session.runtime_dir().join("bar.toml");
        let layer = session.runtime_dir().join("layer.toml");
        fs::write(&layer, "").unwrap();
        fs::write(&file, config(HEIGHT, "", &layer)).unwrap();
        let pulse = server.address();
        // Keeps a toast up until the case ends it, however slow the machine.
        let hold = session.runtime_dir().join("hold-toast");
        fs::write(&hold, "").unwrap();
        // Without a bus of the test's own the tray would find the machine's.
        #[allow(unused_mut)]
        let mut bus = format!("unix:path={}/no-bus", session.runtime_dir().display());
        #[cfg(feature = "tray")]
        let app = if kind == Kind::TrayMenu {
            let app = tray_app::App::start()?;
            bus = app.address();
            Some(app)
        } else {
            None
        };
        let bar = Reaper(session.bar_with_env(
            &["--config", file.to_str().unwrap(), "--center", "volume"],
            &[
                ("PULSE_SERVER", pulse.as_str()),
                ("DBUS_SESSION_BUS_ADDRESS", bus.as_str()),
                ("SCOOTBAR_DEBUG_HOLD_TOAST", hold.to_str().unwrap()),
                ("WAYLAND_DEBUG", "1"),
            ],
        ));
        let sway = on_sway.then(|| session.sway_usable().remove(0).0);
        let mut rig = Self {
            session,
            bar,
            _server: server,
            file,
            layer,
            sway,
            pointer: None,
            #[cfg(feature = "tray")]
            app,
        };
        rig.open(kind);
        Some(rig)
    }

    fn msg(&self, args: &[&str]) -> std::process::Output {
        self.session
            .scootbar()
            .arg("msg")
            .args(args)
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) {
        let out = self.msg(args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Retries `args` until the bar accepts them: the module has something
    /// to show only once its server or its item has answered.
    fn until_ok(&mut self, args: &[&str]) {
        let session = &self.session;
        session.wait_for(&mut self.bar.0, &format!("{args:?} accepted"), |session| {
            let out = session.scootbar().arg("msg").args(args).output().unwrap();
            out.status.success().then_some(())
        });
    }

    /// Opens `kind` and waits until the compositor has placed it.
    fn open(&mut self, kind: Kind) {
        match kind {
            Kind::Popup => self.until_ok(&["invoke", "volume", "popup"]),
            #[cfg(feature = "tray")]
            // Accepted, with nothing to open, until the app has said where
            // its menu is: asked again until there is a popup.
            Kind::TrayMenu => {
                let session = &self.session;
                session.wait_for(&mut self.bar.0, "the tray menu open", |session| {
                    let _ = session
                        .scootbar()
                        .args(["msg", "invoke", "tray", "menu", "0"])
                        .output()
                        .unwrap();
                    (!order(&session.bar_stderr()).live.is_empty()).then_some(())
                });
            }
            Kind::Toast => self.until_ok(&["toast", "volume", "49"]),
            Kind::Tooltip => {
                // A popup opened and closed: the module is on the bar.
                self.until_ok(&["invoke", "volume", "popup"]);
                self.ok(&["invoke", "volume", "popup"]);
                self.hover_the_module();
            }
        }
        self.session
            .wait_for(&mut self.bar.0, "it placed on the bar", |session| {
                let trace = session.bar_stderr();
                let live = order(&trace).live;
                let &popup = live.keys().next()?;
                // Placed: the compositor's configure, after the last popup
                // was made, for a popup that is still there.
                let made = trace.rfind(&format!(".get_popup(xdg_popup@{popup}"))?;
                trace[made..]
                    .contains(&format!("xdg_popup@{popup}.configure"))
                    .then_some(())
            });
    }

    /// Rests the pointer on the volume module, in the middle of the bar.
    fn hover_the_module(&mut self) {
        let Some(name) = self.sway.clone() else {
            let reply = self
                .session
                .scoot_ipc(r#"{"type":"pointer_move","x":800,"y":20}"#);
            assert_eq!(reply["type"], "ok", "{reply}");
            return;
        };
        let shot = self.session.screencopy(&name);
        let mut pointer = vpointer::VirtualPointer::new(
            &self.session.wayland_socket(),
            (shot.width, shot.height),
        );
        // Moving before the bar has a `wl_pointer` is an `enter` it never
        // gets.
        self.session
            .wait_for(&mut self.bar.0, "the bar to take the pointer", |session| {
                session.bar_stderr().contains(".get_pointer(").then_some(())
            });
        // Twice, as a mouse moving on would: sway sends a surface the jump
        // lands on an `enter` alone, and hover starts with a `motion`.
        pointer.move_to(shot.width / 2, HEIGHT / 2);
        pointer.move_to(shot.width / 2 + 1, HEIGHT / 2);
        self.pointer = Some(pointer);
    }

    fn end(&mut self, end: End) {
        const SHADOW: &str = "shadow = \"soft\"\n";
        match end {
            End::Look => {
                fs::write(&self.layer, format!("[bar]\n{SHADOW}")).unwrap();
                self.ok(&["reload", "--look"]);
            }
            End::Style => {
                fs::write(&self.file, config(HEIGHT, SHADOW, &self.layer)).unwrap();
                self.ok(&["reload"]);
            }
            End::Reload => {
                fs::write(&self.file, config(HEIGHT + 1, "", &self.layer)).unwrap();
                self.ok(&["reload"]);
            }
            End::Hide => self.ok(&["hide"]),
            End::Unplug => {
                let name = self.sway.as_ref().expect("only sway unplugs an output");
                self.session.swaymsg(&["output", name, "unplug"]);
            }
        }
    }
}

/// Opens `kind`, takes the bar's surface away by `end`, and returns what
/// the bar destroyed in the wrong order.
fn check(session: Session, kind: Kind, end: End, on_sway: bool) -> Vec<String> {
    let Some(mut rig) = Rig::start(session, kind, on_sway) else {
        return Vec::new();
    };
    let before = order(&rig.session.bar_stderr());
    assert_eq!(
        before.bars_gone, 0,
        "{kind:?} hangs off the first bar surface"
    );
    assert!(!before.live.is_empty(), "{kind:?} is gone already");
    rig.end(end);
    let after = rig
        .session
        .wait_for(&mut rig.bar.0, "the bar's surface gone", |session| {
            let order = order(&session.bar_stderr());
            (order.bars_gone > 0).then_some(order)
        });
    // The bar is still served: a disconnected one exits.
    rig.ok(&["query"]);
    let log = rig.session.bar_stderr();
    assert!(!log.contains("Protocol error"), "{kind:?}, {end:?}: {log}");
    #[cfg(feature = "tray")]
    drop(rig.app.take());
    after
        .broken
        .iter()
        .map(|broken| format!("{kind:?}: {broken}"))
        .collect()
}

fn on_scoot(end: End) {
    let mut broken = Vec::new();
    for &kind in KINDS {
        let Some(session) = Session::scoot(&common::scootbar_bin(), "pt", 1, "") else {
            return;
        };
        broken.extend(check(session, kind, end, false));
    }
    assert!(broken.is_empty(), "{end:?}: {broken:#?}");
}

fn on_sway(end: End) {
    let mut broken = Vec::new();
    for &kind in KINDS {
        let Some(session) = Session::sway(&common::scootbar_bin(), "pt", 1) else {
            return;
        };
        broken.extend(check(session, kind, end, true));
    }
    assert!(broken.is_empty(), "{end:?}: {broken:#?}");
}

#[test]
fn a_look_that_remakes_the_bar_closes_its_popups_first() {
    on_scoot(End::Look);
}

#[test]
fn a_style_reload_that_remakes_the_bar_closes_its_popups_first() {
    on_scoot(End::Style);
}

#[test]
fn a_full_reload_closes_the_popups_before_the_bar() {
    on_scoot(End::Reload);
}

#[test]
fn hiding_the_bar_closes_its_popups_first() {
    on_scoot(End::Hide);
}

#[test]
fn on_sway_a_look_that_remakes_the_bar_closes_its_popups_first() {
    on_sway(End::Look);
}

#[test]
fn on_sway_a_full_reload_closes_the_popups_before_the_bar() {
    on_sway(End::Reload);
}

#[test]
fn on_sway_hiding_the_bar_closes_its_popups_first() {
    on_sway(End::Hide);
}

/// sway closes the bar's surface before it withdraws the output's global, so
/// this covers the `closed` path: the bar's surface and popups are gone by the
/// time `State::global_remove` runs, whose own order no test here reaches.
#[test]
fn on_sway_an_unplugged_output_takes_the_popups_before_the_bar() {
    on_sway(End::Unplug);
}

/// A tray app with a one-row menu, on a private `dbus-daemon`.
#[cfg(feature = "tray")]
mod tray_app {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use scoot_dbus::conn::{self, Conn, Event};
    use scoot_dbus::proto::Writer;
    use scoot_dbus::testdaemon::Daemon;

    const NAME: &str = "org.kde.StatusNotifierItem-7-7";

    pub struct App {
        daemon: Daemon,
        stop: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl App {
        /// `None` without a `dbus-daemon`, after saying so.
        pub fn start() -> Option<Self> {
            let daemon = Daemon::spawn()?;
            let mut conn = conn::connect(&daemon.path()).expect("the app connects");
            let mut body = Writer::new();
            body.str(NAME);
            body.u32(0);
            // Owned before the bar starts, so the bar finds it listed.
            conn.call(
                conn::BUS_NAME,
                conn::BUS_PATH,
                conn::BUS_INTERFACE,
                "RequestName",
                "su",
                &body.take_body().unwrap(),
                0,
                1,
            )
            .unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let stopped = stop.clone();
            let thread = std::thread::spawn(move || {
                while !stopped.load(Ordering::Relaxed) {
                    serve(&mut conn);
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
            Some(Self {
                daemon,
                stop,
                thread: Some(thread),
            })
        }

        pub fn address(&self) -> String {
            format!("unix:path={}", self.daemon.path().display())
        }
    }

    impl Drop for App {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn serve(conn: &mut Conn) {
        let (events, _) = conn.pump();
        for event in events {
            let Event::MethodCall {
                sender,
                member,
                serial,
                ..
            } = event
            else {
                continue;
            };
            match member.as_str() {
                "GetAll" => conn.reply_return(&sender, serial, "a{sv}", &properties()),
                "GetLayout" => conn.reply_return(&sender, serial, "u(ia{sv}av)", &layout()),
                _ => {}
            }
        }
    }

    fn entry(body: &mut Writer, key: &str, signature: &str, value: impl Fn(&mut Writer)) {
        body.open_struct();
        body.str(key);
        body.variant(signature);
        value(body);
        body.close_struct();
    }

    /// The item: a 4 by 4 icon and a menu.
    fn properties() -> Vec<u8> {
        let mut body = Writer::new();
        let all = body.open_array(8).unwrap();
        entry(&mut body, "Status", "s", |w| w.str("Active"));
        entry(&mut body, "Title", "s", |w| w.str("App"));
        entry(&mut body, "IconPixmap", "a(iiay)", |w| {
            let icons = w.open_array(8).unwrap();
            w.open_struct();
            w.u32(4);
            w.u32(4);
            let pixels = w.open_array(1).unwrap();
            w.raw(&[255; 4 * 4 * 4]);
            w.close_array(pixels);
            w.close_struct();
            w.close_array(icons);
        });
        entry(&mut body, "Menu", "o", |w| w.str("/Menu"));
        body.close_array(all);
        body.take_body().unwrap()
    }

    /// The menu: revision 1, a root (0) with one row (10).
    fn layout() -> Vec<u8> {
        let mut body = Writer::new();
        body.u32(1);
        body.open_struct();
        body.i32(0);
        let none = body.open_array(8).unwrap();
        body.close_array(none);
        let rows = body.open_array(1).unwrap();
        body.variant("(ia{sv}av)");
        body.open_struct();
        body.i32(10);
        let properties = body.open_array(8).unwrap();
        entry(&mut body, "label", "s", |w| w.str("Open"));
        body.close_array(properties);
        let none = body.open_array(1).unwrap();
        body.close_array(none);
        body.close_struct();
        body.close_array(rows);
        body.close_struct();
        body.take_body().unwrap()
    }
}
