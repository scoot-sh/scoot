//! One turn of the picker's loop, its wait, its draw and its end.

use std::io::Write as _;
use std::os::fd::AsFd as _;
use std::time::{Duration, Instant};

use scoot_rt::print::warn;
use scootui::paint::Shadow;
use scootui::surfaces::Plan;
use scootui::text::Text;
use wayland_client::backend::ReadEventsGuard;
use wayland_client::protocol::wl_shm;
use wayland_client::{Connection, EventQueue, QueueHandle};

use super::app::{App, Exit, Phase};
use super::backdrop::{self, Placement};
use super::ipc::ChoiceView;
use super::keys::{self, Action};
use super::paint::{self, Frame, Painter};
use super::preview::{Ended, Want};

/// A turn: keys repeated, thumbnails arrived, applies ended, a settled
/// focus previewed, the size asked for, a frame drawn, watchers told.
pub fn tick(app: &mut App, qh: &QueueHandle<App>, text: &mut Text) {
    drain_repeats(app);
    if let Some(sampler) = &app.sampler {
        sampler.drain_wake();
        while let Ok(done) = sampler.done.try_recv() {
            if done.max == app.sample_edge {
                app.thumbs.arrived(done.look, done.sampled);
                app.dirty = true;
            }
        }
    }
    if let Some(ended) = app.runner.reap() {
        app.applied(ended);
    }
    if app.font.pending {
        app.font.pending = false;
        swap_font(app, text);
    }
    let now = Instant::now();
    if let Some(want) = app.debounce.due(now, app.runner.running.is_some())
        && let Err(error) = app.runner.start(want, false)
    {
        app.error = Some(error);
        app.watch_dirty = true;
    }
    if app.backdrop_checks.first().is_some_and(|at| *at <= now) {
        app.backdrop_checks.retain(|at| *at > now);
        app.refresh_picture();
    }
    if app.phase == Phase::Ready && app.exit.is_none() {
        let want = app.surface_height();
        if want != app.asked_height
            && let Some(live) = app.live.as_ref()
        {
            live.set_size(0, want);
            live.surface().commit();
            app.asked_height = want;
        }
        let configured_matches = app.configured.is_some_and(|(_, h)| h == app.asked_height);
        if app.dirty && configured_matches {
            draw(app, qh, text);
        }
    }
    super::serve::notify(app);
}

/// How long the loop may sleep: until a preview settles, a lock picture is
/// due, or (no pidfd) a running apply should be looked at; else forever.
pub fn timeout(app: &App) -> Option<Duration> {
    let now = Instant::now();
    let mut next: Option<Instant> = app.debounce.deadline(app.runner.running.is_some());
    if let Some(check) = app.backdrop_checks.first() {
        next = Some(next.map_or(*check, |n| n.min(*check)));
    }
    let mut wait = next.map(|at| at.saturating_duration_since(now));
    if app.runner.needs_ticks() {
        let tick = Duration::from_millis(50);
        wait = Some(wait.map_or(tick, |w| w.min(tick)));
    }
    wait
}

/// Waits on every fd the picker listens to, up to `timeout`.
pub fn wait(app: &App, guard: ReadEventsGuard, timeout: Option<Duration>) {
    use rustix::event::{PollFd, PollFlags};
    let wayland = guard.connection_fd();
    let mut fds: [Option<rustix::fd::BorrowedFd<'_>>; 4] = [
        app.seat.repeat_fd(),
        app.claim.as_ref().map(|claim| claim.as_fd()),
        app.sampler.as_ref().map(|sampler| sampler.fd()),
        app.runner.fd(),
    ];
    let mut polls: [PollFd<'_>; 5] = [
        PollFd::new(&wayland, PollFlags::IN),
        PollFd::new(&wayland, PollFlags::empty()),
        PollFd::new(&wayland, PollFlags::empty()),
        PollFd::new(&wayland, PollFlags::empty()),
        PollFd::new(&wayland, PollFlags::empty()),
    ];
    let mut n = 1;
    for fd in fds.iter_mut().flatten() {
        if let Some(slot) = polls.get_mut(n) {
            *slot = PollFd::from_borrowed_fd(*fd, PollFlags::IN);
            n += 1;
        }
    }
    let timespec = timeout.map(|t| rustix::time::Timespec {
        tv_sec: t.as_secs().min(i64::MAX as u64) as _,
        tv_nsec: t.subsec_nanos() as _,
    });
    let _ = rustix::event::poll(&mut polls[..n], timespec.as_ref());
    if !polls[0].revents().is_empty() {
        let _ = guard.read();
    }
}

/// Emits due key repeats.
fn drain_repeats(app: &mut App) {
    let mut text = [0u8; scootui::keyboard::MIN_TEXT_BYTES];
    while let Some((_, output)) = app.seat.tick(&mut text) {
        let decoded = core::str::from_utf8(&text[..output.text_len]).unwrap_or("");
        let decoded: &str = decoded;
        press(app, output.keysym, decoded);
        if app.exit.is_some() {
            return;
        }
    }
}

/// One key press (or repeat) on the picker.
pub fn press(app: &mut App, keysym: u32, decoded: &str) {
    if app.exit.is_some() {
        return;
    }
    let model = &mut app.model;
    let moved = match keys::action(keysym, app.mods, decoded) {
        Action::None => false,
        Action::Move(dx, 0) => model.move_look(dx),
        Action::Move(_, dy) => model.move_wall(dy),
        Action::Type(text) => {
            let mut changed = false;
            for c in text.chars() {
                changed |= model.type_char(c);
            }
            changed
        }
        Action::Backspace => model.backspace(),
        Action::Keep => {
            if model.choice().is_some() {
                app.exit = Some(Exit::Keep);
            }
            false
        }
        Action::Escape => {
            if model.query().is_empty() {
                app.exit = Some(Exit::Cancel);
                false
            } else {
                model.set_query("");
                true
            }
        }
    };
    if moved {
        app.focus_moved();
    }
}

/// Draws a frame and commits it.
fn draw(app: &mut App, qh: &QueueHandle<App>, text: &mut Text) {
    let Some((width, height)) = app.configured else {
        return;
    };
    let size = scootui::output::Size { width, height };
    let frame = match app.demand.plan(Some(size), app.dirty) {
        Plan::Draw(frame) => frame,
        Plan::Commit => {
            if let Some(live) = app.live.as_ref() {
                live.surface().commit();
                app.demand.committed();
            }
            return;
        }
        Plan::Nothing => return,
    };
    let Some(dims) = app.demand.buffer_dims(frame.size) else {
        return;
    };
    app.relayout();
    app.request_samples();
    let Some(geometry) = app.geometry else {
        return;
    };
    let scale = paint::Scale(frame.scale.factor().max(0.5));
    let pane = Painter::pane_dims(&geometry, scale);
    // The backdrop: once per size, scale, look or lock picture.
    let key = (pane.0, pane.1, app.picture_gen ^ (scale.0.to_bits()));
    if app.painter.backdrop_key != Some(key) {
        if app.picture.is_none() && app.picture_sig.is_none() {
            app.refresh_picture();
        }
        let free = app.free.unwrap_or((width, height));
        let aspect = app.aspect();
        let out_h = f64::from(width) * f64::from(aspect.1) / f64::from(aspect.0.max(1));
        let top = (out_h - f64::from(free.1)).max(0.0) + f64::from(scootui::surface::GAP);
        let placement = Placement {
            output: (f64::from(width) * scale.0, out_h * scale.0),
            x: f64::from(scootui::surface::GAP) * scale.0,
            y: top * scale.0,
        };
        let len = pane.0 as usize * pane.1 as usize * 4;
        app.painter.backdrop.resize(len, 0);
        backdrop::compose(
            app.picture.as_ref(),
            placement,
            app.chrome.surface,
            app.inks.tint,
            &mut app.painter.backdrop,
            pane.0,
            pane.1,
        );
        app.painter.backdrop_key = Some(key);
    }
    let frame_view = Frame {
        model: &app.model,
        geometry: &geometry,
        scale,
        chrome: app.chrome,
        inks: app.inks,
        has_bold: app.has_bold,
    };
    app.painter.paint(&frame_view, &mut app.thumbs, text);
    if app.shadow.is_none()
        && let Some(spec) = app.shadow_style.spec()
    {
        let scaled = scootui::paint::ShadowSpec {
            offset_x: 0,
            offset_y: (f64::from(spec.offset_y) * scale.0).round() as i32,
            blur: (f64::from(spec.blur) * scale.0).round() as u32,
            alpha: spec.alpha,
        };
        let mut shadow = Shadow::new(scaled);
        let radius = scale.px(app.chrome.radius);
        shadow.prepare(radius, [pane]);
        app.shadow = Some((shadow, radius));
    }
    let Some(shm) = app.shm.as_ref() else {
        return;
    };
    let slot = match app
        .buffers
        .take(shm, qh, dims, wl_shm::Format::Argb8888, ())
    {
        Ok(Some(slot)) => slot,
        Ok(None) => return,
        Err(error) => {
            warn(format_args!("scootlaunch: cannot draw the picker: {error}"));
            app.exit = Some(Exit::Failed);
            return;
        }
    };
    paint::present(
        slot.pixels_mut(),
        dims.0,
        dims.1,
        app.painter.pane(),
        pane,
        paint::pane_x(scale),
        app.shadow
            .as_ref()
            .map(|(shadow, radius)| (shadow, *radius)),
    );
    let Some(live) = app.live.as_mut() else {
        return;
    };
    if app.region != Some((geometry.width, geometry.height))
        && let Some(compositor) = app.compositor.as_ref()
    {
        app.region = Some((geometry.width, geometry.height));
        let region = compositor.create_region(qh, ());
        region.add(
            scootui::surface::GAP as i32,
            0,
            geometry.width as i32,
            geometry.height as i32,
        );
        live.surface().set_input_region(Some(&region));
        region.destroy();
    }
    live.surface().attach(Some(slot.buffer()), 0, 0);
    live.surface()
        .damage_buffer(0, 0, dims.0 as i32, dims.1 as i32);
    live.prepare(frame.size, frame.scale);
    live.surface().commit();
    slot.mark_committed();
    app.demand.drew(frame);
    app.thumbs.painted();
    app.dirty = false;
    app.shown = true;
    app.watch_dirty = true;
}

/// Closes the surface, then keeps the focus or puts back what the picker
/// opened on, tells the watchers, and prints the outcome line.
pub fn finish(conn: Connection, queue: EventQueue<App>, mut app: App, exit: Exit) -> i32 {
    app.buffers.clear();
    if let Some(live) = app.live.take() {
        live.destroy();
    }
    let _ = queue.flush();
    let _ = conn.flush();
    let original = app.model.original().clone();
    // The last preview lands before anything else runs.
    if let Some(Ended::Applied(want)) = app.runner.wait() {
        app.debounce.applied = Some(want);
    }
    let (code, kept) = match exit {
        Exit::Keep => match app.model.choice() {
            Some(choice) => {
                let want = Want {
                    look: choice.look.to_owned(),
                    wallpaper: choice.wallpaper.map(str::to_owned),
                };
                match app.runner.run(want.clone(), true) {
                    Ok(()) => (0, Some(want)),
                    Err(error) => {
                        warn(format_args!(
                            "scootlaunch: cannot apply `{}`: {error}",
                            want.look
                        ));
                        restore(&mut app, &original);
                        (1, None)
                    }
                }
            }
            None => (1, None),
        },
        Exit::Cancel | Exit::Failed => {
            restore(&mut app, &original);
            (1, None)
        }
    };
    let kept_view = kept.as_ref().map(|want| ChoiceView {
        look: Some(want.look.clone()),
        wallpaper: want.wallpaper.clone(),
    });
    super::serve::closed(&mut app, kept_view.as_ref());
    let line = match &kept {
        Some(want) => serde_json::json!({
            "kept": { "look": want.look, "wallpaper": want.wallpaper }
        }),
        None if exit == Exit::Failed && code == 1 => {
            serde_json::json!({ "cancelled": true, "failed": true })
        }
        None => serde_json::json!({ "cancelled": true }),
    };
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
    if exit == Exit::Failed { 1 } else { code }
}

/// Puts back what the picker opened on, when a preview moved it.
fn restore(app: &mut App, original: &super::model::Original) {
    let Some(look) = original.look.clone() else {
        return;
    };
    let want = Want {
        look,
        wallpaper: original.wallpaper.clone(),
    };
    if app.debounce.applied.as_ref() == Some(&want) || !app.live_preview {
        return;
    }
    if let Err(error) = app.runner.run(want.clone(), false) {
        warn(format_args!(
            "scootlaunch: cannot put back `{}`: {error}",
            want.look
        ));
    }
}

/// Rebuilds the text in the applied look's font and weight (the font the
/// user named, when they named one). Runs once per preview that changes
/// either, never per key or frame; a font that cannot load keeps the one
/// in use.
fn swap_font(app: &mut App, text: &mut Text) {
    match super::load_text(
        app.font.given.as_deref(),
        app.font.file.as_deref(),
        &app.font.family,
        app.font.weight,
    ) {
        Ok(fresh) => {
            app.has_bold = fresh.has_bold();
            *text = fresh;
            app.dirty = true;
        }
        Err(error) => warn(format_args!("scootlaunch: keeping the font: {error}")),
    }
}
