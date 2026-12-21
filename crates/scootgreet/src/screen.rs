//! `scootgreet greet`: the login screen. A Wayland client that covers every
//! output with the lock screen's design (`scootui::auth_screen`), asks who
//! and then whatever PAM asks, and has greetd start a session.
//!
//! **It always comes up.** A setting, look, font or picture that cannot be
//! used leaves its default, with a line in the system log and one on the
//! screen. Only what it cannot log in without ends it: no compositor, no
//! login service address. It then exits non-zero and the text login follows
//! (`supervisor`), as it does after a crash or a hang. With no session
//! installed (and no `fallback-session`) it comes up closed: it says where
//! it looked, and Escape leaves for the text login.
//!
//! **One thread, one `poll`**: the Wayland socket, greetd's
//! (`greetd::link`), a timer for whatever comes next by itself, the clock's,
//! and the key repeat's while a key is held. At rest it wakes once a minute
//! for the clock and, under the supervisor, twice for the heartbeat, which
//! draws nothing.
//!
//! **Exit 0 means one thing**: greetd has a session, which it starts once
//! this is gone.

use std::path::PathBuf;
use std::time::Instant;

use rustix::event::{PollFd, PollFlags};
use rustix::process::{Signal, getppid, set_parent_process_death_signal};
use scootui::auth_screen::clock::{ClockText, HourCycle};
use scootui::auth_screen::input::{self, Input};
use scootui::auth_screen::timer::{ClockTimer, Timer};
use scootui::auth_screen::{bake, view};
use scootui::bound_text::GREETER_MESSAGE;
use scootui::entry::{Avatar, MessageLine, PasswordFieldState, SecretBuf};
use scootui::text::Text;
use wayland_client::globals::registry_queue_init;
use wayland_client::{Connection, EventQueue};

use crate::cli::GreetArgs;
use crate::greetd::secret::MAX_ANSWER;
use crate::login::Env;
use crate::protect;
use alive::Alive;
use app::{App, Line, Ui};
use flow::Ending;
use people::People;
use power::Power;

mod a11y;
mod alive;
mod app;
mod choice;
mod config;
mod dispatch;
mod flow;
mod people;
mod pick;
mod picking;
mod power;
pub mod reader;
mod switch;
mod wallpaper;

/// Exit status: greetd has a session to start.
const ACCEPTED: i32 = 0;
/// Exit status: the screen ended without a login.
const FAILED: i32 = 1;
/// Exit status: it could not start.
const SETUP: i32 = 2;

/// Stops before the first sign of life, for the test of what the supervisor
/// makes of a login screen that hangs.
const TEST_HANG: &str = "SCOOTGREET_TEST_HANG";

/// Runs the login screen; the process exit status.
pub fn run(args: &GreetArgs, env: &Env) -> i32 {
    // Before this opens a descriptor of its own.
    let alive = Alive::from_process().unwrap_or_else(|why| {
        crate::say::warning(format_args!("scootgreet: {why}; going on without it"));
        Alive::alone()
    });
    go_with_cage();
    if std::env::var_os(TEST_HANG).is_some_and(|value| value == "1") {
        loop {
            std::thread::park();
        }
    }
    // A refusal here must not cost anyone the login.
    if let Err(why) = protect::refuse_dumps() {
        crate::say::warning(format_args!("scootgreet: {why}; going on"));
    }
    match start(args, env, alive) {
        Ok((conn, mut queue, mut app)) => drive(&conn, &mut queue, &mut app),
        Err(why) => {
            crate::say::error(format_args!("scootgreet: {why}"));
            SETUP
        }
    }
}

/// Has the kernel stop this with cage, whatever it is doing then. When the
/// supervisor dies it takes only cage along, and a screen that hangs would
/// not see that its display is gone: it would run on beside the text login.
fn go_with_cage() {
    let cage = getppid();
    let asked = set_parent_process_death_signal(Some(Signal::KILL));
    if let Err(why) = asked {
        crate::say::warning(format_args!(
            "scootgreet: staying when cage goes ({why}); going on"
        ));
    } else if getppid() != cage {
        // Gone in between: nobody would send the signal.
        std::process::exit(FAILED);
    }
}

fn start(
    args: &GreetArgs,
    env: &Env,
    alive: Alive,
) -> Result<(Connection, EventQueue<App>, App), String> {
    let greetd = env
        .greetd_sock
        .as_deref()
        .filter(|sock| !sock.is_empty())
        .map(PathBuf::from)
        .ok_or("GREETD_SOCK is not set; greetd starts this through scootgreet-greeter")?;
    let (config, mut notes) = config::load(&args.config);
    let hidden = SecretBuf::locked(MAX_ANSWER);
    if !hidden.protection().is_complete() {
        crate::say::warning(format_args!(
            "scootgreet: a typed password is not fully protected in memory; going on"
        ));
    }
    let (flow, people, note) = People::load(&config, env.xdg_data_dirs.as_deref(), hidden);
    notes.extend(note);
    for note in &notes {
        crate::say::warning(format_args!("scootgreet: settings: {note}"));
    }
    let conn = Connection::connect_to_env().map_err(|error| format!("no compositor: {error}"))?;
    let (globals, queue) = registry_queue_init::<App>(&conn)
        .map_err(|error| format!("the compositor's globals: {error}"))?;
    let now = Instant::now();
    let mut clock = ClockText::default();
    clock.set_cycle(HourCycle::from_env());
    let tz = scoot_rt::tz::zone::load(&scoot_rt::tz::zone::Spec::from_env()).tz;
    clock.update(wall_seconds(), &tz);
    let (text, why) = load_font(&config.look);
    notes.extend(why);
    let power = Power::new(config.power.clone(), Power::system_bus());
    let app_reader_settings = config.screen_reader.clone();
    let switch = std::env::var("XKB_DEFAULT_OPTIONS")
        .ok()
        .and_then(|options| switch::keys(&options));
    let mut app = App {
        qh: queue.handle(),
        compositor: None,
        subcompositor: None,
        shm: None,
        wm_base: None,
        presentation: None,
        seat: None,
        keyboard: None,
        outputs: Vec::new(),
        focus: None,
        input: Input::new("scootgreet", input::session_locale()),
        flow,
        line: Line::new(),
        greetd,
        ui: Ui {
            wallpaper: wallpaper::Wallpaper::new(config.wallpaper.clone()),
            text,
            clock,
            tz,
            trouble: notes.first().map(|note| trouble(note)),
            switch,
            avatar: Avatar::new("", ""),
            avatar_of: String::new(),
            row: MessageLine::new(GREETER_MESSAGE),
            epoch: now,
            field: scootui::auth_screen::drive::FieldDrive::default(),
            state: (PasswordFieldState::Idle, now),
            config,
            people,
        },
        power,
        alive,
        row_wake: None,
        field_wake: None,
        armed: None,
        users_row: None,
        users_dirty: true,
        users_ring: false,
        a11y: a11y::A11y::new(screen_reader_bridge()),
        reader: reader::Reader::new(app_reader_settings),
    };
    app.sync_choice();
    app.ui
        .row
        .set_reduced_motion(app.ui.config.look.reduced_motion());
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
    if app.compositor.is_none()
        || app.subcompositor.is_none()
        || app.shm.is_none()
        || app.wm_base.is_none()
    {
        return Err(
            "the compositor lacks wl_compositor, wl_subcompositor, wl_shm or \
                    xdg_wm_base"
                .to_owned(),
        );
    }
    app.cover_all();
    if !app.flow.is_closed() {
        app.connect(now);
    }
    Ok((conn, queue, app))
}

/// What the screen says about a setting that was not used.
fn trouble(note: &str) -> String {
    format!("Settings problem, using the default: {note}")
}

/// The look's font, or the first that can be found. Without any, the screen
/// still takes a login: the field draws its dots. With it, what was wrong
/// with the look's, for the screen.
fn load_font(look: &scootui::auth_screen::look::Look) -> (Option<Text>, Option<String>) {
    let spec = scootui::font::Spec {
        file: look.font_file.as_deref(),
        family: &look.font_family,
        weights: &view::WEIGHTS,
        display: &[view::time_weight(bake::is_dark(look.background))],
        display_family: &look.display_family,
        ..scootui::font::Spec::default()
    };
    match scootui::font::text_with(&spec) {
        Ok((text, note)) => {
            let note = note.map(|note| format!("font: {note}"));
            if let Some(note) = &note {
                crate::say::warning(format_args!("scootgreet: {note}"));
            }
            (Some(text), note)
        }
        Err(error) => {
            crate::say::warning(format_args!(
                "scootgreet: no font ({error}); the login screen draws without text"
            ));
            (None, None)
        }
    }
}

/// The wall clock, in Unix seconds.
fn wall_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .unwrap_or(0)
}

/// Runs the screen to its end; the process exit status.
fn drive(conn: &Connection, queue: &mut EventQueue<App>, app: &mut App) -> i32 {
    let (mut timer, mut clock_timer) = match (Timer::new(), ClockTimer::new()) {
        (Ok(timer), Ok(clock_timer)) => (timer, clock_timer),
        (Err(error), _) | (_, Err(error)) => {
            crate::say::error(format_args!("scootgreet: no timer: {error}"));
            return FAILED;
        }
    };
    loop {
        if queue.dispatch_pending(app).is_err() {
            return gone();
        }
        if let Some(ending) = app.flow.ending() {
            return end(app, ending);
        }
        app.hang_wallpaper();
        app.present_all();
        app.tell_screen_reader();
        let mut wants_write = false;
        if scootui::wayland::flush(conn, &mut wants_write).is_err() {
            return gone();
        }
        // The end of the minute shown, not the next one now: a minute that
        // turned since the text was written is redrawn at once.
        clock_timer.arm_for(&app.ui.clock);
        // A key handed to a screen reader holds what it did until the
        // reader has it, at most until the bridge's due.
        let deadline = [app.arm(), app.alive.due(), app.a11y.bridge.due()]
            .into_iter()
            .flatten()
            .min();
        timer.arm(deadline, Instant::now());
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let ready = match wait(app, &guard, wants_write, &timer, &clock_timer) {
            Ok(ready) => ready,
            Err(error) => {
                crate::say::error(format_args!("scootgreet: poll: {error}"));
                return FAILED;
            }
        };
        if scootui::wayland::connection_gone(&guard, ready.wayland)
            || scootui::wayland::read_after_poll(guard, ready.wayland).is_err()
        {
            return gone();
        }
        if ready.greetd {
            app.greetd_ready();
        }
        if ready.timer {
            timer.drain();
            app.tick(Instant::now());
        }
        if ready.clock {
            clock_timer.drain();
            if app.ui.clock.update(wall_seconds(), &app.ui.tz) {
                app.dirty_clock();
            }
        }
        if ready.repeat {
            app.key_repeat();
        }
        for (source, flags) in ready.power.into_iter().flatten() {
            app.power.on_ready(source, flags);
        }
        for (source, flags) in ready.a11y.into_iter().flatten() {
            app.a11y.bridge.on_ready(source, flags);
        }
    }
}

/// The way to a screen reader, through the session bus, dialled after the
/// first frame (`App::shown`).
fn screen_reader_bridge() -> scoot_dbus::atspi::Bridge {
    let session = std::env::var_os("DBUS_SESSION_BUS_ADDRESS");
    let locale = scootui::auth_screen::input::session_locale();
    scoot_dbus::atspi::Bridge::new(
        "screen reader",
        a11y::NODES,
        scoot_dbus::atspi::Bridge::session_addr(session.as_deref()),
        "scootgreet",
        env!("CARGO_PKG_VERSION"),
        &locale.to_string_lossy(),
    )
}

/// The most descriptors the screen reader's bridge adds to the `poll`.
const A11Y_FDS: usize = 2;

/// What a `poll` found.
struct Ready {
    wayland: PollFlags,
    greetd: bool,
    timer: bool,
    clock: bool,
    repeat: bool,
    /// The power row's sources that have something.
    power: [Option<(power::Source, PollFlags)>; power::MAX_FDS],
    /// The screen reader's.
    a11y: [Option<(usize, PollFlags)>; A11Y_FDS],
}

fn wait(
    app: &App,
    guard: &wayland_client::backend::ReadEventsGuard,
    wants_write: bool,
    timer: &Timer,
    clock_timer: &ClockTimer,
) -> Result<Ready, rustix::io::Errno> {
    let wayland = guard.connection_fd();
    let mut wayland_flags = PollFlags::IN;
    wayland_flags.set(PollFlags::OUT, wants_write);
    let link = app.line.link.as_ref();
    let repeat = app.input.repeat_fd();
    // A slot with nothing to wait for asks for nothing of the Wayland
    // socket: the array stays one size, and nothing allocates.
    let flags = |there: bool| {
        if there {
            PollFlags::IN
        } else {
            PollFlags::empty()
        }
    };
    let link_fd = link.map_or(wayland, std::os::fd::AsFd::as_fd);
    let repeat_fd = repeat.unwrap_or(wayland);
    // The power row's: its bus and its commands, each in a slot of its own.
    let mut theirs = [None; power::MAX_FDS];
    let mut taken = 0;
    app.power.watch(&mut |fd, flags, source| {
        if let Some(slot) = theirs.get_mut(taken) {
            *slot = Some((fd, flags, source));
            taken += 1;
        }
    });
    let power_fds = theirs.map(|slot| slot.map_or(wayland, |(fd, _, _)| fd));
    let mut reader = [None; A11Y_FDS];
    let mut taken = 0;
    app.a11y.bridge.watch(&mut |fd, flags, source| {
        if let Some(slot) = reader.get_mut(taken) {
            *slot = Some((fd, flags, source));
            taken += 1;
        }
    });
    let reader_fds = reader.map(|slot| slot.map_or(wayland, |(fd, _, _)| fd));
    let mut fds = [
        PollFd::new(&wayland, wayland_flags),
        PollFd::new(&link_fd, flags(link.is_some())),
        PollFd::new(timer, PollFlags::IN),
        PollFd::new(clock_timer, PollFlags::IN),
        PollFd::new(&repeat_fd, flags(repeat.is_some())),
        PollFd::new(&power_fds[0], theirs[0].map_or(PollFlags::empty(), |s| s.1)),
        PollFd::new(&power_fds[1], theirs[1].map_or(PollFlags::empty(), |s| s.1)),
        PollFd::new(&power_fds[2], theirs[2].map_or(PollFlags::empty(), |s| s.1)),
        PollFd::new(&power_fds[3], theirs[3].map_or(PollFlags::empty(), |s| s.1)),
        PollFd::new(&power_fds[4], theirs[4].map_or(PollFlags::empty(), |s| s.1)),
        PollFd::new(
            &reader_fds[0],
            reader[0].map_or(PollFlags::empty(), |s| s.1),
        ),
        PollFd::new(
            &reader_fds[1],
            reader[1].map_or(PollFlags::empty(), |s| s.1),
        ),
    ];
    match rustix::event::poll(&mut fds, None) {
        Ok(_) | Err(rustix::io::Errno::INTR) => {}
        Err(error) => return Err(error),
    }
    let mut power = [None; power::MAX_FDS];
    for (at, slot) in theirs.iter().enumerate() {
        let revents = fds.get(5 + at).map_or(PollFlags::empty(), PollFd::revents);
        if let (Some((_, _, source)), Some(out)) = (slot, power.get_mut(at))
            && !revents.is_empty()
        {
            *out = Some((*source, revents));
        }
    }
    let mut a11y = [None; A11Y_FDS];
    for (at, slot) in reader.iter().enumerate() {
        let revents = fds
            .get(5 + power::MAX_FDS + at)
            .map_or(PollFlags::empty(), PollFd::revents);
        if let (Some((_, _, source)), Some(out)) = (slot, a11y.get_mut(at))
            && !revents.is_empty()
        {
            *out = Some((*source, revents));
        }
    }
    Ok(Ready {
        wayland: fds[0].revents(),
        greetd: link.is_some() && !fds[1].revents().is_empty(),
        timer: !fds[2].revents().is_empty(),
        clock: !fds[3].revents().is_empty(),
        repeat: repeat.is_some() && !fds[4].revents().is_empty(),
        power,
        a11y,
    })
}

fn end(app: &mut App, ending: Ending) -> i32 {
    match ending {
        Ending::Accepted => {
            // greetd already has the session either way.
            let alive = &mut app.alive;
            app.ui.people.accept(&app.flow, || alive.accepted());
            ACCEPTED
        }
        Ending::Unknown => {
            crate::say::error(format_args!(
                "scootgreet: the connection broke while greetd was starting the session; it \
                 may or may not start"
            ));
            FAILED
        }
        Ending::GaveUp(why) => {
            crate::say::error(format_args!(
                "scootgreet: {why}; leaving for the text login"
            ));
            FAILED
        }
    }
}

fn gone() -> i32 {
    crate::say::error(format_args!("scootgreet: lost the compositor"));
    FAILED
}
