//! A compositor that offers everything scootlock binds except
//! `ext_session_lock_manager_v1`: scootlock refuses to lock, says why, and
//! exits 1 (did not lock), with nothing asked of the compositor.
//!
//! The compositor is a stand-in served from this test (headless scoot
//! always offers the lock manager): `wl_compositor`, `wl_subcompositor` and
//! `wl_shm`, on a socket in the test's scratch directory. The locker is this
//! test binary re-executed into `common::child`, as in `lock.rs`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use scootui::test_support::{Reaper, Scratch, wait_exit};
use wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use wayland_server::protocol::{wl_compositor, wl_shm, wl_subcompositor};
use wayland_server::{
    Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, ListeningSocket, New,
};

mod common;

/// The re-executed locker (`common::child`). A no-op in a normal run.
#[test]
fn child() {
    common::child();
}

/// The stand-in compositor's state: nothing; it only answers the registry.
struct Fake;

struct Connected;

impl ClientData for Connected {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

/// A global the locker may bind and must never use: binding is answered,
/// and any request would be a test failure in the locker's log.
macro_rules! inert_global {
    ($interface:ty) => {
        impl GlobalDispatch<$interface, ()> for Fake {
            fn bind(
                _: &mut Fake,
                _: &DisplayHandle,
                _: &Client,
                resource: New<$interface>,
                _: &(),
                init: &mut DataInit<'_, Fake>,
            ) {
                init.init(resource, ());
            }
        }

        impl Dispatch<$interface, ()> for Fake {
            fn request(
                _: &mut Fake,
                _: &Client,
                _: &$interface,
                request: <$interface as wayland_server::Resource>::Request,
                _: &(),
                _: &DisplayHandle,
                _: &mut DataInit<'_, Fake>,
            ) {
                panic!("the locker used the compositor: {request:?}");
            }
        }
    };
}

inert_global!(wl_compositor::WlCompositor);
inert_global!(wl_subcompositor::WlSubcompositor);
inert_global!(wl_shm::WlShm);

/// Serve the stand-in on `socket` until `stop` is set.
fn serve(socket: &Path, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    let listener = ListeningSocket::bind_absolute(socket.to_owned()).unwrap();
    std::thread::spawn(move || {
        let mut display: Display<Fake> = Display::new().unwrap();
        let mut handle = display.handle();
        handle.create_global::<Fake, wl_compositor::WlCompositor, ()>(6, ());
        handle.create_global::<Fake, wl_subcompositor::WlSubcompositor, ()>(1, ());
        handle.create_global::<Fake, wl_shm::WlShm, ()>(1, ());
        let mut state = Fake;
        while !stop.load(Ordering::Relaxed) {
            if let Some(stream) = listener.accept().unwrap() {
                handle.insert_client(stream, Arc::new(Connected)).unwrap();
            }
            display.dispatch_clients(&mut state).unwrap();
            display.flush_clients().unwrap();
            std::thread::sleep(Duration::from_millis(2));
        }
    })
}

#[test]
fn a_compositor_without_the_lock_manager_is_refused_with_status_one() {
    let scratch = Scratch::new("nomgr");
    let stop = Arc::new(AtomicBool::new(false));
    let server = serve(&scratch.0.join("fake-0"), stop.clone());
    let log = scratch.0.join("locker.log");
    let exe = std::env::current_exe().unwrap();
    let mut command = scratch.command(&exe);
    command
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env("WAYLAND_DISPLAY", "fake-0")
        .env("SCOOTLOCK_CHILD", "password:x")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            common::no_session_bus(&scratch.0),
        )
        .env("SCOOTLOCK_CHILD_FONT", scratch.font())
        .stdout(std::process::Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap());
    let mut child = Reaper(command.spawn().unwrap());
    let status = wait_exit(&mut child.0);
    stop.store(true, Ordering::Relaxed);
    server
        .join()
        .expect("the stand-in compositor saw no request");
    let log = std::fs::read_to_string(&log).unwrap();
    assert_eq!(status.code(), Some(1), "status: {status:?}; log:\n{log}");
    assert!(
        log.contains("the compositor does not offer ext-session-lock-v1; not locking"),
        "the refusal says why:\n{log}"
    );
}
