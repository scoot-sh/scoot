//! The locker: connect, lock first, then everything slow, then one poll
//! loop until the password is accepted.
//!
//! ## Order matters
//!
//! The account is looked up and the auth thread started before anything
//! touches the compositor: without them the lock could never be undone, so
//! failing there refuses to lock rather than stranding the session. Then
//! the lock request goes out (with a lock surface per known output) and is
//! flushed **before** the look, the font or any picture is read: the
//! screen is covered by the compositor's own opaque lock backdrop from that
//! moment, whatever the rest costs.
//!
//! ## The loop
//!
//! One `poll` over the Wayland socket, the auth thread's eventfd, the
//! timerfd, (only while a key is held) the key-repeat timerfd, (only
//! once a frame is up and while a bus is being dialled or served) the
//! screen reader's bus descriptors (`a11y.rs`) and (only while a screen
//! reader Super+Alt+S started runs, or one is stopping) its pidfds and
//! report pipe (`screen_reader.rs`), with no timeout. The
//! timerfd is armed for the earliest of the next minute (the clock), the
//! policy's own deadline (the progress line, the lockout countdown), while
//! the message row fades from one line to the next its next frame, and while the field moves (a tween, the spinner, the
//! failure shake; `auth_screen::drive`) its next frame; it is re-armed only when
//! that changes. At idle, with no key held, no check running, no fade and
//! a still field, the locker wakes once a minute.
//!
//! ## Ready
//!
//! With `--ready-fd`, the loop writes the ready line once the lock is
//! confirmed and shown on every output, or the grace after `locked` ends
//! (`ready.rs`); the grace's deadline joins the timerfd's. Any exit before
//! that closes the descriptor with nothing written.
//!
//! ## Exiting
//!
//! Only `App::unlock` sets exit 0, after `unlock_and_destroy`. Every other
//! way out exits non-zero without unlocking: before the lock request goes
//! out, `exit::NOT_LOCKED` (nothing was locked); a refused lock,
//! `exit::REFUSED`; after the request (the compositor gone, the auth
//! thread gone, the lock ended), `exit::LEFT_LOCKED`: the compositor keeps
//! the session locked (scoot paints it red and accepts a new locker).

mod a11y;
#[cfg(test)]
mod a11y_tests;
mod app;
mod dispatch;
#[cfg(test)]
mod finish_tests;
mod output;
mod ready;
mod screen_reader;
#[cfg(test)]
mod screen_reader_tests;

pub use app::exit;

use std::ffi::CString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags};
use scoot_rt::print::warn;
use scootui::bound_text::LOCK_MESSAGE;
use scootui::entry::{Avatar, MessageLine, PasswordEntry};
use wayland_client::globals::registry_queue_init;
use wayland_client::{Connection, EventQueue};

use crate::auth::Authenticator;
use crate::auth::policy::Policy;
use crate::auth::worker::Worker;
use crate::clock::{self, ClockText};
use crate::input::{self, Input};
use crate::secret::{self, MAX_SECRET_BYTES};
use crate::sys::passwd;
use crate::sys::ready::ReadyFd;
use crate::{avatar, backdrop, look};
use app::{App, IDLE_CLEAR, Phase, Ui};
use scootui::auth_screen::timer::{ClockTimer, Timer};

/// What the command line chose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// `--font PATH`: the text's font file, over the look's.
    pub font: Option<PathBuf>,
    /// `--ready-fd FD`: the inherited descriptor to write the ready line to.
    pub ready_fd: Option<i32>,
    /// `--output NAME`: the output that shows the field while it is
    /// there, whichever output has the keyboard.
    pub output: Option<String>,
    /// Where the user's picture is read: AccountsService's
    /// [`avatar::ICONS_DIR`] when `None`. Not on the command line; the
    /// integration tests point it at a fixture.
    pub icons: Option<PathBuf>,
    /// How long a half-typed password stays with no key: [`IDLE_CLEAR`]
    /// when `None`. Not on the command line; the integration tests that
    /// look at a typed field lengthen it, so a slow screenshot of one
    /// does not find it wiped.
    pub idle_clear: Option<Duration>,
    /// The binary Super+Alt+S starts as the screen reader's stage
    /// (`crate::reader`): this one (`/proc/self/exe`) when `None`. Not on
    /// the command line; the integration tests, whose locker is the test
    /// binary, point it at the built scootlock.
    pub reader_exe: Option<PathBuf>,
}

/// Lock, authenticate through `make_auth(login)`, unlock. Returns the
/// process's exit code ([`exit`]).
pub fn run<A: Authenticator>(options: &Options, make_auth: impl FnOnce(CString) -> A) -> i32 {
    // 0. No core dump and no ptrace from other same-uid processes, before
    // anything reads a key: libpam's PAM_AUTHTOK copy, the conversation's
    // malloc'd reply and the Wayland receive buffer are ordinary heap.
    harden();
    // The ready descriptor first, before this process opens anything of
    // its own (so the number can only name what the caller passed). One
    // that cannot be used is a bad command line: nothing is locked.
    let ready = match options.ready_fd.map(ReadyFd::take).transpose() {
        Ok(ready) => ready,
        Err(error) => {
            warn(format_args!("scootlock: {error}; not locking"));
            return exit::USAGE;
        }
    };
    // 1. What unlocking needs, before anything is locked.
    let uid = rustix::process::getuid().as_raw();
    let account = match passwd::lookup(uid) {
        Ok(account) => account,
        Err(error) => {
            warn(format_args!(
                "scootlock: {error}; not locking (the password could not be checked)"
            ));
            return exit::NOT_LOCKED;
        }
    };
    let field = match secret::locked(MAX_SECRET_BYTES) {
        Ok(field) => field,
        Err(error) => {
            warn(format_args!(
                "scootlock: {error}; not locking (the password would sit in ordinary memory)"
            ));
            return exit::NOT_LOCKED;
        }
    };
    if let Some(weak) = secret::weakness(field.protection()) {
        warn(format_args!("scootlock: the password field {weak}"));
    }
    let name = account
        .gecos
        .clone()
        .unwrap_or_else(|| account.login.to_string_lossy().into_owned());
    let worker = match Worker::spawn(make_auth(account.login.clone())) {
        Ok(worker) => worker,
        Err(error) => {
            warn(format_args!(
                "scootlock: cannot start the auth thread: {error}"
            ));
            return exit::NOT_LOCKED;
        }
    };

    if let Some(weak) = worker.secret_protection().and_then(secret::weakness) {
        warn(format_args!(
            "scootlock: the auth thread's password copy {weak}"
        ));
    }

    // 2. The compositor, and the lock, first.
    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(error) => {
            warn(format_args!("scootlock: no Wayland compositor: {error}"));
            return exit::NOT_LOCKED;
        }
    };
    let (globals, mut queue) = match registry_queue_init::<App>(&conn) {
        Ok(pair) => pair,
        Err(error) => {
            warn(format_args!("scootlock: the compositor's globals: {error}"));
            return exit::NOT_LOCKED;
        }
    };
    let mut app = App {
        qh: queue.handle(),
        compositor: None,
        subcompositor: None,
        shm: None,
        manager: None,
        presentation: None,
        output_power: None,
        seat: None,
        keyboard: None,
        lock: None,
        phase: Phase::Requested,
        locked_at: None,
        ready,
        outputs: Vec::new(),
        focus: None,
        start_output: options.output.clone(),
        entry: PasswordEntry::new(field),
        notes: crate::auth::AttemptNotes::default(),
        last_key: None,
        idle_clear: options.idle_clear.unwrap_or(IDLE_CLEAR),
        input: Input::new("scootlock", input::session_locale()),
        policy: Policy::new(),
        worker,
        ui: Ui {
            look: look::Look::default(),
            text: None,
            clock: ClockText::default(),
            tz: scoot_rt::tz::tzif::Tz::utc(),
            name,
            // The tile until `load_ui` reads the picture.
            avatar: Avatar::new(
                &account.login.to_string_lossy(),
                account.gecos.as_deref().unwrap_or(""),
            ),
            message: None,
            row: MessageLine::new(LOCK_MESSAGE),
            epoch: Instant::now(),
            field: scootui::auth_screen::drive::FieldDrive::default(),
            backdrops: None,
        },
        exit: None,
        row_wake: None,
        field_wake: None,
        a11y: a11y::A11y::new(screen_reader_bridge()),
        screen_reader: screen_reader::ScreenReader::new(
            options
                .reader_exe
                .clone()
                .unwrap_or_else(|| PathBuf::from("/proc/self/exe")),
        ),
    };
    globals.contents().with_list(|list| {
        for global in list {
            dispatch::bind_global(
                &mut app,
                globals.registry(),
                global.name,
                &global.interface,
                global.version,
            );
        }
    });
    let Some(manager) = app.manager.clone() else {
        warn(format_args!(
            "scootlock: the compositor does not offer ext-session-lock-v1; not locking"
        ));
        return exit::NOT_LOCKED;
    };
    if app.compositor.is_none() || app.subcompositor.is_none() || app.shm.is_none() {
        warn(format_args!(
            "scootlock: the compositor offers no wl_compositor, wl_subcompositor or wl_shm; \
             not locking"
        ));
        return exit::NOT_LOCKED;
    }
    app.lock = Some(app::ExtSessionLock {
        proxy: manager.lock(&app.qh, ()),
    });
    app.cover_all();
    if let Err(error) = conn.flush() {
        warn(format_args!("scootlock: the lock request: {error}"));
        return exit::LEFT_LOCKED;
    }

    // 3. Everything slow, behind the compositor's blank.
    load_ui(&mut app, options, &account);
    let timer = match Timer::new() {
        Ok(timer) => timer,
        Err(error) => {
            // Locked already: stopping now leaves the session locked.
            warn(format_args!("scootlock: no timer: {error}"));
            return exit::LEFT_LOCKED;
        }
    };
    let clock_timer = match ClockTimer::new() {
        Ok(timer) => timer,
        Err(error) => {
            warn(format_args!("scootlock: no clock timer: {error}"));
            return exit::LEFT_LOCKED;
        }
    };
    drive(&conn, &mut queue, &mut app, timer, clock_timer)
}

/// The way to the session's screen reader, through the session bus.
/// Nothing is dialled here: [`App::frame_shown`] begins it.
fn screen_reader_bridge() -> scoot_dbus::atspi::Bridge {
    let session = std::env::var_os("DBUS_SESSION_BUS_ADDRESS");
    let locale = input::session_locale();
    scoot_dbus::atspi::Bridge::new(
        "screen reader",
        a11y::NODES,
        scoot_dbus::atspi::Bridge::session_addr(session.as_deref()),
        "scootlock",
        env!("CARGO_PKG_VERSION"),
        &locale.to_string_lossy(),
    )
}

/// The most descriptors the screen reader's bridge adds to the `poll`.
const A11Y_FDS: usize = 2;

/// Make the process undumpable (`PR_SET_DUMPABLE` 0: no core file, no
/// `ptrace` attach or `/proc/PID/mem` read by other same-uid processes)
/// and its core limit 0. Failures are said once and tolerated: they
/// weaken hygiene, never the lock.
pub fn harden() {
    if let Err(error) =
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        warn(format_args!(
            "scootlock: cannot make the process undumpable: {error}"
        ));
    }
    let none = rustix::process::Rlimit {
        current: Some(0),
        maximum: Some(0),
    };
    if let Err(error) = rustix::process::setrlimit(rustix::process::Resource::Core, none) {
        warn(format_args!(
            "scootlock: cannot turn core dumps off: {error}"
        ));
    }
}

/// The look, the font, the zone and the backdrop directory.
fn load_ui(app: &mut App, options: &Options, account: &passwd::Account) {
    let (look, notes) = look::load(None);
    for note in notes {
        warn(format_args!("scootlock: look: {note}"));
    }
    let spec = scootui::font::Spec {
        given: options.font.as_deref(),
        file: look.font_file.as_deref(),
        family: &look.font_family,
        fallbacks: &[],
        // The weights the screen draws besides the body's regular
        // (`view::WEIGHTS`: 450, 500 and 600).
        weights: &crate::view::WEIGHTS,
        // The time at the display optical size (Inter's opsz axis), at
        // the one weight this look's time draws (`view::time_weight`).
        display: &[crate::view::time_weight(crate::bake::is_dark(
            look.background,
        ))],
        // The look's clock family (`fonts.display`), else the text
        // family's own display size.
        display_family: &look.display_family,
        ..scootui::font::Spec::default()
    };
    app.ui.text = match scootui::font::text_with(&spec) {
        Ok((text, note)) => {
            if let Some(note) = note {
                warn(format_args!("scootlock: font: {note}"));
            }
            Some(text)
        }
        Err(error) => {
            warn(format_args!(
                "scootlock: no font ({error}); the lock screen draws without text"
            ));
            None
        }
    };
    app.ui.look = look;
    let zone = scoot_rt::tz::zone::load(&scoot_rt::tz::zone::Spec::from_env());
    app.ui.tz = zone.tz;
    app.ui.backdrops = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .and_then(|dir| {
            backdrop::lockscreen_dir(&dir, std::env::var_os("WAYLAND_DISPLAY").as_deref())
        });
    // The user's picture: read and decoded once, here, after the lock was
    // asked for; a missing or refused file leaves the tile.
    let icons = options
        .icons
        .as_deref()
        .unwrap_or(std::path::Path::new(avatar::ICONS_DIR));
    app.ui.avatar = avatar::avatar(
        icons,
        account.login.as_bytes(),
        account.gecos.as_deref().unwrap_or(""),
    );
    app.ui.clock.set_cycle(clock::HourCycle::from_env());
    let (now_s, _) = wall_now();
    let tz = &app.ui.tz;
    app.ui.clock.update(now_s, tz);
}

/// The wall clock: Unix seconds and milliseconds.
fn wall_now() -> (i64, u64) {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX),
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX),
    )
}

/// The poll loop (see the module docs).
fn drive(
    conn: &Connection,
    queue: &mut EventQueue<App>,
    app: &mut App,
    mut timer: Timer,
    mut clock_timer: ClockTimer,
) -> i32 {
    loop {
        if queue.dispatch_pending(app).is_err() {
            return gone(app);
        }
        if let Some(code) = app.exit {
            return finish(conn, queue, app, code);
        }
        app.present_all();
        app.tell_screen_reader();
        let mut wants_write = false;
        if scootui::wayland::flush(conn, &mut wants_write).is_err() {
            return gone(app);
        }
        let now = Instant::now();
        let ready_due = app.check_ready(now);
        // The end of the minute shown, not the next one now: a minute that
        // turned since the text was written is redrawn at once.
        clock_timer.arm_for(&app.ui.clock);
        let deadline = [
            app.policy.next_deadline(now),
            app.idle_clear_deadline(),
            app.row_wake,
            app.field_wake,
            ready_due,
            app.screen_reader.deadline(),
            // What a key typed is said once the screen reader has the key.
            app.a11y.bridge.due(),
        ]
        .into_iter()
        .flatten()
        .min();
        timer.arm(deadline, now);
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let (
            wayland_ready,
            worker_ready,
            timer_ready,
            clock_ready,
            repeat_ready,
            a11y_ready,
            reader_exited,
        ) = {
            let wayland = guard.connection_fd();
            let worker = app.worker.wake_fd();
            let repeat = app.input.repeat_fd();
            let mut wayland_flags = PollFlags::IN;
            if wants_write {
                wayland_flags |= PollFlags::OUT;
            }
            // With no key held the fourth slot is a placeholder asking for
            // nothing: the array stays fixed-size (no allocation).
            let repeat_flags = if repeat.is_some() {
                PollFlags::IN
            } else {
                PollFlags::empty()
            };
            let repeat_fd = repeat.unwrap_or(wayland);
            // The screen reader's, each in a slot of its own; an unused
            // slot asks nothing of the Wayland socket, as above.
            let mut reader = [None; A11Y_FDS];
            let mut taken = 0;
            app.a11y.bridge.watch(&mut |fd, flags, source| {
                if let Some(slot) = reader.get_mut(taken) {
                    *slot = Some((fd, flags, source));
                    taken += 1;
                }
            });
            let reader_fds = reader.map(|slot| slot.map_or(wayland, |(fd, _, _)| fd));
            let reader_flags = reader.map(|slot| slot.map_or(PollFlags::empty(), |(_, f, _)| f));
            // The screen reader this lock screen started (its pidfd and
            // report pipe) and one stopping, each in a slot of its own.
            let reader_child = app.screen_reader.fds();
            let child_flags =
                reader_child.map(|fd| fd.map_or(PollFlags::empty(), |_| PollFlags::IN));
            let child_fds = reader_child.map(|fd| fd.unwrap_or(wayland));
            let mut fds = [
                PollFd::new(&wayland, wayland_flags),
                PollFd::new(&worker, PollFlags::IN),
                PollFd::new(&timer, PollFlags::IN),
                PollFd::new(&clock_timer, PollFlags::IN),
                PollFd::new(&repeat_fd, repeat_flags),
                PollFd::new(&reader_fds[0], reader_flags[0]),
                PollFd::new(&reader_fds[1], reader_flags[1]),
                PollFd::new(&child_fds[0], child_flags[0]),
                PollFd::new(&child_fds[1], child_flags[1]),
                PollFd::new(&child_fds[2], child_flags[2]),
            ];
            match rustix::event::poll(&mut fds, None) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => {}
                Err(error) => {
                    warn(format_args!("scootlock: poll: {error}"));
                    return gone(app);
                }
            }
            let mut a11y_ready = [None; A11Y_FDS];
            for (at, slot) in reader.iter().enumerate() {
                let revents = fds.get(5 + at).map_or(PollFlags::empty(), PollFd::revents);
                if let (Some((_, _, source)), Some(out)) = (slot, a11y_ready.get_mut(at))
                    && !revents.is_empty()
                {
                    *out = Some((*source, revents));
                }
            }
            (
                fds[0].revents(),
                !fds[1].revents().is_empty(),
                !fds[2].revents().is_empty(),
                !fds[3].revents().is_empty(),
                repeat.is_some() && !fds[4].revents().is_empty(),
                a11y_ready,
                std::array::from_fn::<bool, { screen_reader::FDS }, _>(|at| {
                    !child_flags[at].is_empty()
                        && fds.get(7 + at).is_some_and(|fd| !fd.revents().is_empty())
                }),
            )
        };
        if scootui::wayland::connection_gone(&guard, wayland_ready) {
            return gone(app);
        }
        if scootui::wayland::read_after_poll(guard, wayland_ready).is_err() {
            return gone(app);
        }
        if worker_ready {
            app.worker_ready();
        }
        if timer_ready {
            timer.drain();
            let now = Instant::now();
            app.policy.tick(now);
            app.screen_reader.tick(now);
            app.clear_if_idle(now);
            app.dirty_card();
        }
        if clock_ready {
            // An expiry or a clock jump (ECANCELED): recompute either way.
            clock_timer.drain();
            let (now_s, _) = wall_now();
            if app.ui.clock.update(now_s, &app.ui.tz) {
                app.dirty_clock();
            }
        }
        if repeat_ready {
            app.key_repeat();
        }
        for (source, flags) in a11y_ready.into_iter().flatten() {
            app.a11y.bridge.on_ready(source, flags);
        }
        for (slot, ready) in reader_exited.into_iter().enumerate() {
            if ready {
                app.screen_reader_ready(slot);
            }
        }
    }
}

/// The compositor connection failed. Nothing to unlock with: exit
/// non-zero (the compositor, if it lives, keeps the session locked).
fn gone(app: &mut App) -> i32 {
    // Never 0 from here, even after `unlock_and_destroy` was queued: only
    // `finish`'s flush and roundtrip prove the compositor took it.
    let _ = app;
    warn(format_args!("scootlock: lost the compositor connection"));
    exit::LEFT_LOCKED
}

/// Leave: make sure an unlock reached the compositor before the process
/// (and its connection) goes. Generic over the queue's state only so its
/// tests can drive it without an `App`.
fn finish<D>(conn: &Connection, queue: &mut EventQueue<D>, state: &mut D, code: i32) -> i32 {
    if code == exit::UNLOCKED {
        // A roundtrip: the compositor has processed `unlock_and_destroy`
        // when it answers. If it cannot answer, the session may still be
        // locked, which is the safe side; say so.
        if conn.flush().is_err() || queue.roundtrip(state).is_err() {
            warn(format_args!(
                "scootlock: could not confirm the unlock with the compositor"
            ));
            return exit::LEFT_LOCKED;
        }
    } else {
        let _ = conn.flush();
    }
    code
}
