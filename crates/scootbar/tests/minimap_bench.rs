//! The minimap's cost, as a measurement and not a check (`#[ignore]`: it
//! asserts nothing about speed, it prints `BENCH key=value` lines). Run it
//! against the build being measured, release for published numbers:
//!
//! ```sh
//! cargo build --release -p scoot
//! cargo test -p scootbar --release --test minimap_bench -- --ignored --nocapture --test-threads 1
//! ```
//!
//! Each row runs the same headless scoot session twice, once with a bar
//! placing `workspaces` and `window-title` (`without`) and once with the
//! minimap between them (`with`): idle wakeups and RSS of the bar with three
//! windows open, and the CPU the bar and the compositor spend over a run of
//! focus changes (each one a `columns` event and a minimap redraw in the
//! `with` row).

#![cfg(feature = "minimap")]

mod common;

use std::fs;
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
const HEIGHT: u32 = 36;
const FOCUS_CHANGES: u32 = 400;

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

fn cpu_ns(pid: u32) -> u64 {
    fs::read_to_string(format!("/proc/{pid}/schedstat"))
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn rss_kb(pid: u32) -> u64 {
    fs::read_to_string(format!("/proc/{pid}/status"))
        .unwrap()
        .lines()
        .find_map(|l| {
            l.strip_prefix("VmRSS:")?
                .trim()
                .strip_suffix("kB")?
                .trim()
                .parse()
                .ok()
        })
        .unwrap_or(0)
}

/// The session's compositor: the `scoot --headless` whose command line
/// names this session's socket.
fn compositor_pid(session: &Session) -> Option<u32> {
    let socket = session.runtime_dir().join("scoot.sock");
    let socket = socket.to_str()?;
    fs::read_dir("/proc").ok()?.flatten().find_map(|entry| {
        let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
        let cmdline = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        let cmdline = String::from_utf8_lossy(&cmdline);
        (cmdline.contains("--headless") && cmdline.contains(socket)).then_some(pid)
    })
}

/// Waits until `pid`'s wakeup count stops moving for half a second.
fn settle(pid: u32) -> u64 {
    let mut last = wakeups(pid);
    loop {
        thread::sleep(Duration::from_millis(500));
        let now = wakeups(pid);
        if now == last {
            return now;
        }
        last = now;
    }
}

fn row(name: &str, left: &str) {
    let Some(session) = Session::scoot(
        &common::scootbar_bin(),
        &format!("minimap-bench-{name}"),
        1,
        "",
    ) else {
        return;
    };
    let file = session.runtime_dir().join("bar.toml");
    fs::write(
        &file,
        format!("left = [{left}]\n[bar]\nheight = {HEIGHT}\n[colors]\nbackground = \"{BAR}\"\n"),
    )
    .unwrap();
    let mut bar = Reaper(session.bar(&["--config", file.to_str().unwrap()]));
    session.wait_for(&mut bar.0, "the bar drawn", |session| {
        (session.scoot_screenshot(1).at(0, 0) == rgb(BAR)).then_some(())
    });
    let toys: Vec<ToyWindow> = (0..3)
        .map(|_| ToyWindow::open(session.wayland_socket()))
        .collect();
    session.wait_for(&mut bar.0, "three windows", |session| {
        let reply = session.scoot_ipc(r#"{"type":"windows"}"#);
        (reply["windows"].as_array()?.len() == 3).then_some(())
    });
    let pid = bar.0.id();
    let scoot_pid = compositor_pid(&session);
    settle(pid);
    let before = wakeups(pid);
    thread::sleep(Duration::from_secs(10));
    let idle = wakeups(pid) - before;
    println!(
        "BENCH row={name} idle_wakeups_10s={idle} rss_kb={}",
        rss_kb(pid)
    );
    // Focus changes, alternating left and right: each moves the focused
    // column (a `columns` event, a minimap redraw where placed).
    let (bar_cpu, scoot_cpu) = (cpu_ns(pid), scoot_pid.map(cpu_ns));
    for i in 0..FOCUS_CHANGES {
        let direction = if i % 2 == 0 { "left" } else { "right" };
        let reply = session.scoot_ipc(&format!(
            r#"{{"type":"action","action":"focus_column","direction":"{direction}"}}"#
        ));
        assert_eq!(reply["type"], "ok", "{reply}");
        thread::sleep(Duration::from_millis(20));
    }
    settle(pid);
    let bar_spent = cpu_ns(pid) - bar_cpu;
    let scoot_spent = scoot_pid.zip(scoot_cpu).map(|(p, c)| cpu_ns(p) - c);
    println!(
        "BENCH row={name} focus_changes={FOCUS_CHANGES} bar_cpu_us_per_change={:.1} scoot_cpu_us_per_change={}",
        bar_spent as f64 / 1000.0 / f64::from(FOCUS_CHANGES),
        scoot_spent.map_or("n/a".into(), |s| format!(
            "{:.1}",
            s as f64 / 1000.0 / f64::from(FOCUS_CHANGES)
        )),
    );
    for toy in toys {
        toy.close();
    }
}

#[test]
#[ignore = "a measurement: run with --ignored --nocapture"]
fn without_and_with() {
    row("without", "\"workspaces\", \"window-title\"");
    row("with", "\"workspaces\", \"minimap\", \"window-title\"");
}
