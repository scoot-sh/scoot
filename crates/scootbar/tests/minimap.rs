//! The minimap module on headless scoot with two outputs: each bar shows
//! its own output's columns from scoot's `columns` event (an empty
//! workspace keeps the capsule's room with nothing drawn), the focused
//! column in the accent, a click on a block focuses that column, a closed
//! window takes its block away (and the last one the outline with it), and
//! an idle bar wakes for nothing. (Layout arithmetic, the wire, the draw and
//! the failure paths go through the harness in
//! `src/modules/minimap/tests.rs`.)
//!
//! There is no window client on the test machines (no `foot`), so the
//! windows are mapped by a tiny `xdg_toplevel` client in a helper thread
//! ([`Toy`]), as the workspaces tests do.

#![cfg(feature = "minimap")]

mod common;

use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use common::{Reaper, Session, rgb, wakeups};
use rustix::event::{PollFd, PollFlags};
use rustix::time::Timespec;
use serde_json::Value;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::xdg::shell::client::xdg_surface::{self, XdgSurface};
use wayland_protocols::xdg::shell::client::xdg_toplevel::{self, XdgToplevel};
use wayland_protocols::xdg::shell::client::xdg_wm_base::{self, XdgWmBase};

const BAR: &str = "#102030";
const ACCENT: &str = "#f9e2af";
const DIM: &str = "#7f8c99";
const HEIGHT: u32 = 40;

/// A 64x64 `xdg_toplevel` window: mapped while its thread runs, gone when
/// it stops. The compositor tiles it; the tests never look at it, only at
/// what its workspace does to the bar.
struct Toy {
    surface: WlSurface,
    buffer: WlBuffer,
    /// Kept open: the buffer reads from it.
    _file: std::fs::File,
    attached: bool,
}

impl Dispatch<WlRegistry, GlobalListContents> for Toy {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wayland_client::protocol::wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgWmBase, ()> for Toy {
    fn event(
        _: &mut Self,
        wm_base: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, ()> for Toy {
    fn event(
        state: &mut Self,
        xdg_surface: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            xdg_surface.ack_configure(serial);
            if !state.attached {
                // The first commit went out with no buffer (the compositor
                // refuses a buffer before the initial configure is acked);
                // attach it now.
                state.surface.attach(Some(&state.buffer), 0, 0);
                state.attached = true;
            }
            state.surface.commit();
        }
    }
}

impl Dispatch<XdgToplevel, ()> for Toy {
    fn event(
        _: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let _ = event;
    }
}

delegate_noop!(Toy: ignore WlCompositor);
delegate_noop!(Toy: ignore WlShm);
delegate_noop!(Toy: ignore WlShmPool);
delegate_noop!(Toy: ignore WlSurface);
delegate_noop!(Toy: ignore WlBuffer);

/// A mapped window on `socket`, gone on [`ToyWindow::close`].
struct ToyWindow {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ToyWindow {
    fn open(socket: PathBuf) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let stop = stop.clone();
            thread::spawn(move || toy_main(&socket, &stop))
        };
        Self {
            stop,
            thread: Some(thread),
        }
    }

    fn close(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().unwrap().join().unwrap();
    }
}

fn toy_main(socket: &PathBuf, stop: &AtomicBool) {
    let stream = UnixStream::connect(socket).expect("toy: no compositor socket");
    let conn = Connection::from_socket(stream).expect("toy: no connection");
    let (globals, mut queue) = registry_queue_init::<Toy>(&conn).expect("toy: no globals");
    let qh = queue.handle();
    let compositor: WlCompositor = globals.bind(&qh, 4..=6, ()).expect("toy: no compositor");
    let shm: WlShm = globals.bind(&qh, 1..=1, ()).expect("toy: no shm");
    let wm_base: XdgWmBase = globals.bind(&qh, 1..=3, ()).expect("toy: no xdg_wm_base");
    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surface.get_toplevel(&qh, ());
    toplevel.set_title("toy".to_owned());
    // One small buffer: the window is never looked at.
    let len: u64 = 64 * 64 * 4;
    let fd = rustix::fs::memfd_create(c"toy", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
    rustix::fs::ftruncate(&fd, len).unwrap();
    let mut file = std::fs::File::from(fd);
    std::io::Write::write_all(&mut file, &vec![0x33u8; len as usize]).unwrap();
    let pool = shm.create_pool(file.as_fd(), len as i32, &qh, ());
    let buffer = pool.create_buffer(0, 64, 64, 64 * 4, wl_shm::Format::Xrgb8888, &qh, ());
    // No buffer yet: the compositor sends the initial configure for the
    // empty commit, which the loop acks before attaching anything.
    surface.commit();
    conn.flush().unwrap();
    let mut toy = Toy {
        surface,
        buffer,
        _file: file,
        attached: false,
    };
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: 50_000_000,
    };
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if conn.flush().is_err() {
            break;
        }
        let Some(guard) = queue.prepare_read() else {
            // Events arrived meanwhile: dispatch them.
            if queue.dispatch_pending(&mut toy).is_err() {
                break;
            }
            continue;
        };
        let mut fds = [PollFd::from_borrowed_fd(
            guard.connection_fd(),
            PollFlags::IN,
        )];
        if rustix::event::poll(&mut fds, Some(&timeout)).is_err() {
            drop(guard);
            continue;
        }
        let readable = fds[0]
            .revents()
            .intersects(PollFlags::IN | PollFlags::HUP | PollFlags::ERR);
        if readable {
            if guard.read().is_err() {
                break;
            }
        } else {
            drop(guard);
        }
        if queue.dispatch_pending(&mut toy).is_err() {
            break;
        }
    }
}

fn json(session: &Session, args: &[&str]) -> Value {
    let out = session.scootbar().arg("msg").args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// Starts scoot with two outputs and a bar placing only the minimap.
fn two_outputs(tag: &str) -> Option<(Session, Reaper)> {
    let session = Session::scoot(&common::scootbar_bin(), tag, 2, "")?;
    let file = session.runtime_dir().join("bar.toml");
    std::fs::write(
        &file,
        format!(
            "left = [\"minimap\"]\n[bar]\nheight = {HEIGHT}\n[colors]\nbackground = \"{BAR}\"\naccent = \"{ACCENT}\"\ndim = \"{DIM}\"\n"
        ),
    )
    .unwrap();
    let mut bar = Reaper(session.bar(&["--config", file.to_str().unwrap()]));
    for id in [1, 2] {
        session.wait_for(&mut bar.0, "the bar drawn", |session| {
            (session.scoot_screenshot(id).at(0, 0) == rgb(BAR)).then_some(())
        });
    }
    Some((session, bar))
}

/// Each output's minimap value from `query`: `(output, value)`.
fn strips(session: &Session) -> Vec<(String, Value)> {
    json(session, &["query", "minimap"])["modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["output"].as_str().unwrap_or("").to_owned(),
                entry["value"].clone(),
            )
        })
        .collect()
}

/// The minimap's rectangle on output `index` (layout order), in that
/// output's own pixels: `(x, y, width, height)`. The layout reply's module
/// rectangles are global, so the output's origin comes off.
fn span(session: &Session, index: usize) -> Option<(i64, i64, i64, i64)> {
    let layout = json(session, &["layout"]);
    let output = layout["outputs"].as_array()?.get(index)?.clone();
    let module = output["modules"]
        .as_array()?
        .iter()
        .find(|module| module["id"] == "minimap")?
        .clone();
    Some((
        module["x"].as_i64()? - output["origin"]["x"].as_i64()?,
        module["y"].as_i64()? - output["origin"]["y"].as_i64()?,
        module["width"].as_i64()?,
        module["height"].as_i64()?,
    ))
}

/// How many pixels of the minimap's span on output `id` pass `keep`.
fn count_where(session: &Session, id: u64, index: usize, keep: impl Fn([u8; 3]) -> bool) -> usize {
    let Some((x, y, w, h)) = span(session, index) else {
        return 0;
    };
    let shot = session.scoot_screenshot(id);
    let mut n = 0;
    for py in y..y + h {
        for px in x..x + w {
            if keep(shot.at(px as u32, py as u32)) {
                n += 1;
            }
        }
    }
    n
}

/// How many pixels of `color` the minimap's span holds on output `id`.
fn count(session: &Session, id: u64, index: usize, color: &str) -> usize {
    count_where(session, id, index, |pixel| pixel == rgb(color))
}

/// How many pixels of the minimap's span on output `id` are not the bar's
/// background: an outline in any color (`dim`, or `hover` under the
/// pointer), a block or a dot.
fn drawn(session: &Session, id: u64, index: usize) -> usize {
    count_where(session, id, index, |pixel| pixel != rgb(BAR))
}

fn focused_window(session: &Session) -> Option<i64> {
    session.scoot_ipc(r#"{"type":"windows"}"#)["windows"]
        .as_array()?
        .iter()
        .find(|w| w["focused"] == true)
        .and_then(|w| w["id"].as_i64())
}

#[test]
fn each_output_shows_its_columns_and_a_click_focuses_one() {
    let Some((session, mut bar)) = two_outputs("minimap-columns") else {
        return;
    };
    // Both empty: the capsule keeps its room, with no outline and no
    // accent on either.
    let shown = session.wait_for(&mut bar.0, "both snapshots", |session| {
        let strips = strips(session);
        (strips.len() == 2
            && strips
                .iter()
                .all(|(_, v)| v["columns"] == Value::Array(vec![])))
        .then_some(strips)
    });
    assert_eq!(shown.len(), 2);
    for index in 0..2 {
        assert!(
            span(&session, index).is_some_and(|(_, _, w, _)| w > 0),
            "the empty capsule keeps its width"
        );
    }
    for index in 0..2 {
        let id = index as u64 + 1;
        assert_eq!(drawn(&session, id, index), 0, "no outline around nothing");
    }

    let first = ToyWindow::open(session.wayland_socket());
    let second = ToyWindow::open(session.wayland_socket());
    let home = session.wait_for(&mut bar.0, "two columns", |session| {
        strips(session).into_iter().find(|(_, v)| {
            v["columns"].as_array().is_some_and(|c| c.len() == 2) && v["focused"] == 1
        })
    });
    // The other output still shows its own, empty, strip.
    assert!(
        strips(&session)
            .iter()
            .any(|(output, v)| *output != home.0 && v["columns"] == Value::Array(vec![]))
    );
    let index = json(&session, &["layout"])["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .position(|o| o["output"] == home.0.as_str())
        .unwrap();
    let id = index as u64 + 1;
    session.wait_for(&mut bar.0, "the focused block drawn", |session| {
        (count(session, id, index, ACCENT) > 20).then_some(())
    });
    assert!(
        count(&session, id, index, DIM) > 0,
        "the outline comes with the first window"
    );

    // A click on the first block focuses the first column's window.
    let first_window = home.1["columns"][0]["window"].as_i64().unwrap();
    assert_ne!(focused_window(&session), Some(first_window));
    let (x, y, _, h) = span(&session, index).unwrap();
    let layout = json(&session, &["layout"]);
    let origin = layout["outputs"][index]["origin"]["x"].as_i64().unwrap();
    // The capsule starts a padding in; its first block a few pixels more.
    let click_x = origin + x + 8 + 6;
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"click","x":{click_x},"y":{},"button":"left"}}"#,
        y + h / 2
    ));
    assert_eq!(reply["type"], "ok", "{reply}");
    session.wait_for(
        &mut bar.0,
        "the click focused the first column",
        |session| {
            let focused = strips(session)
                .into_iter()
                .find(|(output, _)| *output == home.0)
                .map(|(_, v)| v["focused"].clone());
            (focused_window(session) == Some(first_window) && focused == Some(Value::from(0)))
                .then_some(())
        },
    );

    // The agent interface: focus the second column again.
    let out = session
        .scootbar()
        .args([
            "msg", "invoke", "minimap", "focus", "2", "--output", &home.0,
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    session.wait_for(&mut bar.0, "invoke focused the second column", |session| {
        strips(session)
            .into_iter()
            .find(|(output, v)| *output == home.0 && v["focused"] == 1)
    });

    // The accent block on an unfocused output's bar: the strip's focus is
    // not the keyboard's, so the click still focuses that column. Focus
    // moves to the other (empty) output first.
    let second_window = home.1["columns"][1]["window"].as_i64().unwrap();
    let away = 1 - index;
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"action","action":"focus_output_index","index":{away}}}"#
    ));
    assert_eq!(reply["type"], "ok", "{reply}");
    session.wait_for(&mut bar.0, "focus left the home output", |session| {
        (focused_window(session).is_none()).then_some(())
    });
    let accent_x = origin + x + 8 + 56 - 6;
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"click","x":{accent_x},"y":{},"button":"left"}}"#,
        y + h / 2
    ));
    assert_eq!(reply["type"], "ok", "{reply}");
    session.wait_for(
        &mut bar.0,
        "the accent block focused its column",
        |session| (focused_window(session) == Some(second_window)).then_some(()),
    );

    // A closed window takes its block away.
    second.close();
    session.wait_for(&mut bar.0, "one column left", |session| {
        strips(session).into_iter().find(|(output, v)| {
            *output == home.0 && v["columns"].as_array().is_some_and(|c| c.len() == 1)
        })
    });
    // The pointer leaves the bar (the clicks left it over the minimap,
    // which strokes the outline in `hover`), and the last column still has
    // its outline.
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"pointer_move","x":{},"y":{}}}"#,
        origin + 200,
        HEIGHT * 10
    ));
    assert_eq!(reply["type"], "ok", "{reply}");
    session.wait_for(&mut bar.0, "the last column's outline", |session| {
        (count(session, id, index, DIM) > 0).then_some(())
    });

    // The last window takes the outline with it: the capsule keeps its
    // width with nothing drawn in it.
    first.close();
    session.wait_for(
        &mut bar.0,
        "the outline gone with the last window",
        |session| {
            let empty = strips(session)
                .into_iter()
                .any(|(output, v)| *output == home.0 && v["columns"] == Value::Array(vec![]));
            (empty && drawn(session, id, index) == 0).then_some(())
        },
    );
    assert!(
        span(&session, index).is_some_and(|(_, _, w, _)| w > 0),
        "the emptied capsule keeps its width"
    );
    assert!(session.bar_stderr().is_empty(), "{}", session.bar_stderr());
}

#[test]
fn idle_the_minimap_makes_no_wakeups() {
    let Some((session, mut bar)) = two_outputs("minimap-idle") else {
        return;
    };
    let toy = ToyWindow::open(session.wayland_socket());
    session.wait_for(&mut bar.0, "one column", |session| {
        strips(session)
            .into_iter()
            .find(|(_, v)| v["columns"].as_array().is_some_and(|c| c.len() == 1))
    });
    let pid = bar.0.id();
    let mut last = wakeups(pid);
    loop {
        thread::sleep(Duration::from_millis(500));
        let now = wakeups(pid);
        if now == last {
            break;
        }
        last = now;
    }
    thread::sleep(Duration::from_secs(3));
    assert_eq!(wakeups(pid), last, "scootbar woke up while idle");
    toy.close();
}
