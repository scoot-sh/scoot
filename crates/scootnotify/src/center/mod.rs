//! The notification center: history grouped by app in a panel that slides
//! out from the bar's edge, opened from the bar's bell or `msg center`.
//!
//! It lives in the daemon, which owns the history it shows: a second
//! process would need the whole ring over the control socket on every
//! change, and its actions (invoke, restore, clear) are the daemon's to
//! carry out anyway. The bar only shows the bell and runs
//! `scootnotify msg center toggle` on a click.
//!
//! **Nothing at idle.** Closed, the center is this struct and nothing
//! else: no connection, no surface, no buffer, no font (the
//! [`Surface`] and the text are made at each open and dropped at each
//! close). Open and at rest it draws nothing: it redraws on a change (the
//! ring, do-not-disturb, a key, the pointer) and during the entrance, one
//! frame per frame callback.
//!
//! **Its pieces.** [`groups`] groups the ring, [`nav`] is the keyboard,
//! [`layout`] the geometry, [`render`] the paint, [`surface`] the
//! Wayland half and [`view`] what `msg center` reports. This module ties
//! them together and turns input into [`Action`]s the daemon carries out
//! on the store (so the bus signals go out exactly as for `msg`).

pub mod groups;
pub mod layout;
pub mod nav;
pub mod render;
pub mod surface;
pub mod view;

#[cfg(test)]
mod test_support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use scoot_rt::print::warn;
use scootui::density::Scale;
use scootui::output::Size;
use scootui::paint::{Pad, Shadow};
use scootui::text::Text;

use self::layout::{Input as LayoutInput, Panel};
use self::nav::{Command, Nav, Target};
use self::render::{Marks, Moon};
use self::surface::{Input, Spec, Surface};
use self::view::{CenterView, TargetView};
use crate::config::{Config, Edge};
use crate::look::Look;
use crate::model::dnd::Status;
use crate::model::history::History;
use crate::model::schedule::Schedule;
use crate::view::clock::Wall;
use crate::view::dev::Dev;

/// How far the panel slides in from the bar's edge, logical pixels.
pub const SLIDE: f32 = 12.0;

/// A toggle this soon after the compositor closed the panel (a press
/// outside it) leaves it closed: the press on the bell that closed it
/// arrives as a toggle right behind the close.
pub const TOGGLE_GRACE: Duration = Duration::from_millis(400);

/// What the daemon carries out for the center: each is what the same
/// `msg` request does, so the bus signals and control events go out the
/// same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Invoke an open entry's action (its token, if one was minted).
    InvokeEntry {
        key: u64,
        action: String,
        token: Option<String>,
    },
    /// Re-show an entry as a card.
    Restore(u64),
    ClearEntry(u64),
    ClearApp(String),
    ClearAll,
    /// Flip do-not-disturb (a manual choice).
    ToggleDnd,
    /// A frame was shown: everything in it is seen.
    Presented,
    /// The panel's first frame is on screen: its rows are laid out, and
    /// `msg center` reports them (the `center` event says so).
    Shown,
    /// The panel closed (Escape, a press outside, the compositor).
    Closed,
}

/// What the layout was last built from: the center lays out again only
/// when one of these moved.
#[derive(Debug, Clone, PartialEq)]
struct Built {
    revision: u64,
    dnd: Status,
    schedule: Option<Schedule>,
    available: Option<u32>,
    collapsed: usize,
    look: u64,
    now_day: i64,
}

/// What the kept chrome was painted for: the buffer's size, the shadow's
/// key (scale, frame size, radius) and the look's revision.
type ChromeKey = ((u32, u32), (Scale, u32, u32, u32), u64);

/// The notification center (see the module docs).
pub struct Center {
    config: Config,
    look: Look,
    /// Bumped by a re-theme or a reload: the layout reads both.
    look_revision: u64,
    font: Option<PathBuf>,
    /// Open: the panel's connection, its text and its layout.
    open: Option<Open>,
    /// The groups collapsed, by app: kept across opens.
    collapsed: Vec<String>,
    collapsed_revision: usize,
    /// When the compositor last closed the panel (see [`TOGGLE_GRACE`]).
    dismissed_at: Option<Instant>,
    actions: Vec<Action>,
    /// The surface's inputs, swapped in each dispatch (kept, so it never
    /// allocates once grown).
    inputs: Vec<Input>,
}

struct Open {
    surface: Surface,
    text: Text,
    spec: Spec,
    panel: Option<Panel>,
    built: Option<Built>,
    nav: Nav,
    hover: Option<Target>,
    scroll: u32,
    dirty: bool,
    /// The look's shadow in logical pixels: the layout's room for it.
    shadow_room: Pad,
    /// The same shadow at the scale drawn, its corner tables sized to the
    /// panel: rebuilt when the scale, the panel's size or the radius moves
    /// (`shadow_key`), never per frame.
    shadow: Option<Shadow>,
    shadow_key: Option<(Scale, u32, u32, u32)>,
    moon: Moon,
    moon_scale: Option<Scale>,
    /// The panel's chrome (shadow, ring, fill) at the buffer's size, kept
    /// and copied under every repaint; rebuilt when its key (buffer
    /// size, scale, the shadow's key, the look) moves. None until the
    /// first draw. A memfd mapping rather than a heap block, so closing
    /// the panel hands its pages back (a freed heap block of this size
    /// stays in the allocator's arena, resident).
    chrome: Option<scootbg_mem::ShmBuffer>,
    chrome_key: Option<ChromeKey>,
    /// The entrance's start, from the first frame; none once settled.
    entrance: Option<Instant>,
    /// A frame is out and not yet shown.
    frame_pending: bool,
    /// The pointer's place, for hover.
    pointer: Option<(f64, f64)>,
    /// The first frame was shown (and the `center` event sent).
    announced: bool,
    /// Every entry unread at some layout of this open: their dots stay
    /// while it lasts (see [`layout::Input::fresh`]).
    fresh: Vec<u64>,
}

impl Center {
    /// Closed, holding nothing.
    pub fn new(config: &Config, look: &Look, font: Option<&PathBuf>) -> Self {
        Self {
            config: config.clone(),
            look: look.clone(),
            look_revision: 0,
            font: font.cloned(),
            open: None,
            collapsed: Vec::new(),
            collapsed_revision: 0,
            dismissed_at: None,
            actions: Vec::new(),
            inputs: Vec::new(),
        }
    }

    /// Whether the panel is open.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Opens the panel on `edge` (the config's when `None`) and `output`
    /// (the compositor's choice when `None`). Already open: nothing
    /// changes (`Ok(false)`). `Err` is the reason it cannot open (no
    /// compositor, no layer shell, no font), for the reply.
    pub fn open(&mut self, edge: Option<Edge>, output: Option<&str>) -> Result<bool, String> {
        if self.open.is_some() {
            return Ok(false);
        }
        let text = build_text(self.font.as_deref(), &self.look)?;
        let room = shadow_room(&self.look);
        let spec = Spec {
            width: self.config.center.width_px,
            edge: edge.unwrap_or(self.config.center.edge),
            side: self.config.center.side,
            margin: self.config.margin_px,
            output: output.map(str::to_owned),
            pad: room,
        };
        let surface = Surface::open(spec.clone())?;
        self.open = Some(Open {
            surface,
            text,
            spec,
            panel: None,
            built: None,
            nav: Nav::default(),
            hover: None,
            scroll: 0,
            dirty: true,
            shadow_room: room,
            shadow: None,
            shadow_key: None,
            moon: Moon::default(),
            moon_scale: None,
            chrome: None,
            chrome_key: None,
            entrance: None,
            frame_pending: false,
            pointer: None,
            announced: false,
            fresh: Vec::new(),
        });
        Ok(true)
    }

    /// Closes the panel: the connection goes, and everything on it.
    /// Returns whether it was open.
    pub fn close(&mut self) -> bool {
        if self.open.take().is_some() {
            self.actions.push(Action::Closed);
            true
        } else {
            false
        }
    }

    /// Opens a closed panel, closes an open one. A toggle right behind a
    /// press outside that closed it (the bell press itself) stays closed.
    /// Returns whether the panel is open after.
    pub fn toggle(&mut self, edge: Option<Edge>, output: Option<&str>) -> Result<bool, String> {
        if self.open.is_some() {
            self.close();
            return Ok(false);
        }
        if self
            .dismissed_at
            .is_some_and(|at| at.elapsed() < TOGGLE_GRACE)
        {
            self.dismissed_at = None;
            return Ok(false);
        }
        self.open(edge, output)?;
        Ok(true)
    }

    /// A reloaded config: the next open (and the open panel, now) uses it.
    pub fn reconfigure(&mut self, config: &Config) {
        self.config = config.clone();
        self.look_revision = self.look_revision.wrapping_add(1);
        if let Some(open) = self.open.as_mut() {
            open.built = None;
            open.dirty = true;
        }
    }

    /// A new look: the open panel re-themes in place.
    pub fn retheme(&mut self, look: &Look) {
        self.look = look.clone();
        self.look_revision = self.look_revision.wrapping_add(1);
        if let Some(open) = self.open.as_mut() {
            // The font may have changed: build it again, keeping the old
            // one when the new one fails.
            if let Ok(text) = build_text(self.font.as_deref(), &self.look) {
                open.text = text;
            }
            open.shadow_room = shadow_room(&self.look);
            open.surface.set_pad(open.shadow_room);
            open.shadow_key = None;
            open.built = None;
            open.dirty = true;
        }
    }

    /// The connection's fd while open.
    pub fn fd(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.open.as_ref().map(|open| open.surface.fd())
    }

    /// Prepares a read for the daemon's poll.
    pub fn prepare_read(&self) -> Option<wayland_client::backend::ReadEventsGuard> {
        self.open
            .as_ref()
            .and_then(|open| open.surface.prepare_read())
    }

    /// Whether the open panel's compositor went away (it closes; the
    /// daemon carries on).
    fn surface_gone(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.surface.gone())
    }

    /// Dispatches the panel's input into `out` (cleared first): the
    /// actions for the daemon (the focus, hover, scroll and collapse it
    /// handles itself). Buffers swap rather than move, so a turn allocates
    /// nothing once they have grown.
    pub fn dispatch(&mut self, out: &mut Vec<Action>) {
        let mut inputs = std::mem::take(&mut self.inputs);
        inputs.clear();
        if let Some(open) = self.open.as_mut() {
            open.surface.dispatch(&mut inputs);
        }
        for input in inputs.drain(..) {
            self.input(input);
        }
        self.inputs = inputs;
        if self.surface_gone() {
            self.close();
        }
        out.clear();
        std::mem::swap(&mut self.actions, out);
    }

    /// Whether actions wait for the next [`Center::dispatch`] (one the
    /// daemon's own handling queued, such as the close after an invoke).
    pub fn has_actions(&self) -> bool {
        !self.actions.is_empty()
    }

    /// One input.
    fn input(&mut self, input: Input) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        match input {
            Input::Resized => open.dirty = true,
            Input::Presented => {
                open.frame_pending = false;
                if open.entrance.is_some() {
                    open.dirty = true;
                }
                self.actions.push(Action::Presented);
                if !open.announced {
                    open.announced = true;
                    self.actions.push(Action::Shown);
                }
            }
            Input::Dismissed => {
                self.dismissed_at = Some(Instant::now());
                self.close();
            }
            Input::Pointer(x, y) => {
                open.pointer = Some((x, y));
                let hover = open
                    .panel
                    .as_ref()
                    .and_then(|panel| panel.hit(x as i64, y as i64, open.scroll));
                if hover != open.hover {
                    open.hover = hover;
                    open.dirty = true;
                }
            }
            Input::PointerLeft => {
                open.pointer = None;
                if open.hover.take().is_some() {
                    open.dirty = true;
                }
            }
            Input::Scroll(dy) => {
                if let Some(panel) = open.panel.as_ref() {
                    let next = (f64::from(open.scroll) + dy)
                        .clamp(0.0, f64::from(panel.max_scroll()))
                        as u32;
                    if next != open.scroll {
                        open.scroll = next;
                        open.hover = open
                            .pointer
                            .and_then(|(x, y)| panel.hit(x as i64, y as i64, next));
                        open.dirty = true;
                    }
                }
            }
            Input::Press {
                x,
                y,
                primary,
                serial,
            } => {
                let Some(target) = open
                    .panel
                    .as_ref()
                    .and_then(|panel| panel.hit(x as i64, y as i64, open.scroll))
                else {
                    return;
                };
                if let Some(panel) = open.panel.as_ref() {
                    open.nav.set(&target, &panel.target_rows());
                }
                open.dirty = true;
                if primary {
                    self.activate(target, Some(serial));
                } else {
                    self.clear(&target);
                }
            }
            Input::Key(key) => {
                let rows = open
                    .panel
                    .as_ref()
                    .map(Panel::target_rows)
                    .unwrap_or_default();
                match open.nav.key(key, &rows) {
                    None => {}
                    Some(Command::Moved) => {
                        if let (Some(panel), Some(focus)) = (open.panel.as_ref(), open.nav.focus())
                        {
                            open.scroll = panel.scroll_to(focus, open.scroll);
                        }
                        open.dirty = true;
                    }
                    Some(Command::Activate(target)) => {
                        let serial = open.surface.key_serial();
                        self.activate(target, serial);
                    }
                    Some(Command::Clear(target)) => self.clear(&target),
                    Some(Command::Close) => {
                        self.close();
                    }
                }
            }
        }
    }

    /// Activates `target`: what Enter or a left press on it does. An
    /// entry's body invokes `default` when the entry is open and has one,
    /// else restores it as a card; an action button invokes its action. A
    /// token is minted from `serial` for an invoke.
    pub fn activate(&mut self, target: Target, serial: Option<u32>) {
        match target {
            Target::ClearAll => self.actions.push(Action::ClearAll),
            Target::Dnd => self.actions.push(Action::ToggleDnd),
            Target::Group(app) => self.toggle_group(&app),
            Target::GroupClear(app) => self.actions.push(Action::ClearApp(app)),
            Target::Entry(key) => {
                let default = self.open.as_ref().and_then(|open| {
                    open.panel.as_ref().and_then(|panel| {
                        panel.rows.iter().find_map(|row| match &row.kind {
                            layout::RowKind::Entry(entry) if entry.key == key => Some(entry.open),
                            _ => None,
                        })
                    })
                });
                // The layout drops `default` from the buttons; whether the
                // entry carries one is the store's to say, so the daemon
                // tries it first and falls back to a restore.
                if default == Some(true) {
                    let token = self.token(serial);
                    self.actions.push(Action::InvokeEntry {
                        key,
                        action: String::from("default"),
                        token,
                    });
                } else {
                    self.actions.push(Action::Restore(key));
                }
            }
            Target::Action(key, action) => {
                let token = self.token(serial);
                self.actions
                    .push(Action::InvokeEntry { key, action, token });
            }
        }
    }

    /// Clears what `target` belongs to: an entry, or a group.
    fn clear(&mut self, target: &Target) {
        match target {
            Target::Entry(key) | Target::Action(key, _) => {
                self.actions.push(Action::ClearEntry(*key));
            }
            Target::Group(app) | Target::GroupClear(app) => {
                self.actions.push(Action::ClearApp(app.clone()));
            }
            Target::ClearAll | Target::Dnd => {}
        }
    }

    /// Collapses an expanded group, expands a collapsed one.
    pub fn toggle_group(&mut self, app: &str) {
        match self.collapsed.iter().position(|name| name == app) {
            Some(at) => {
                self.collapsed.remove(at);
            }
            None => {
                // Bounded by the ring: forget names no group has any more
                // once the list outgrows it.
                if self.collapsed.len() >= 256 {
                    self.collapsed.remove(0);
                }
                self.collapsed.push(app.to_owned());
            }
        }
        self.collapsed_revision = self.collapsed_revision.wrapping_add(1);
        if let Some(open) = self.open.as_mut() {
            open.dirty = true;
        }
    }

    fn token(&mut self, serial: Option<u32>) -> Option<String> {
        let open = self.open.as_mut()?;
        open.surface.mint_token(serial?)
    }

    /// Lays out again when what it reads moved (the ring's revision,
    /// do-not-disturb, the collapsed groups, the look, the free height,
    /// the local day for the times). Cheap otherwise: a comparison.
    pub fn refresh(
        &mut self,
        history: &History,
        dnd: Status,
        schedule: Option<Schedule>,
        wall: impl FnOnce() -> Wall,
        now_ms: u64,
    ) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let built = Built {
            revision: history.revision(),
            dnd,
            schedule,
            available: open.surface.available(),
            collapsed: self.collapsed_revision,
            look: self.look_revision,
            now_day: i64::try_from(now_ms / 86_400_000).unwrap_or(0),
        };
        if open.built.as_ref() == Some(&built) && open.panel.is_some() {
            return;
        }
        // Not laid out until the probe says how tall the panel may be.
        let Some(available) = built.available else {
            return;
        };
        for entry in history.iter().filter(|entry| !entry.seen) {
            if !open.fresh.contains(&entry.key) {
                open.fresh.push(entry.key);
            }
        }
        // Keys of entries gone from the ring mean nothing any more.
        if open.fresh.len() > history.len() {
            open.fresh
                .retain(|key| history.iter().any(|entry| entry.key == *key));
        }
        let grouped = groups::group(history);
        let pad = open.shadow_room;
        let input = LayoutInput {
            groups: &grouped,
            collapsed: &self.collapsed,
            fresh: &open.fresh,
            dnd,
            schedule,
            width: self.config.center.width_px,
            border: self.config.border_px,
            radius: self.look.card_radius(self.config.radius),
            max_height: available,
            pad,
            now_ms,
        };
        let panel = layout::layout(&input, &open.text, &self.look, &wall());
        open.scroll = open.scroll.min(panel.max_scroll());
        open.nav.retain(&panel.target_rows());
        open.hover = open
            .pointer
            .and_then(|(x, y)| panel.hit(x as i64, y as i64, open.scroll));
        open.surface.ask(Size {
            width: panel.width,
            height: panel.height,
        });
        open.panel = Some(panel);
        open.built = Some(built);
        open.dirty = true;
    }

    /// Draws when something changed: the panel at its configured size,
    /// with the entrance while it runs.
    pub fn draw(&mut self, config: &Config) {
        let look = &self.look;
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if !open.dirty || open.frame_pending && open.entrance.is_some() {
            open.surface.flush();
            return;
        }
        let Some(panel) = open.panel.as_ref() else {
            return;
        };
        if open.surface.size().is_none() {
            return;
        }
        let scale = open.surface.scale();
        let dev = Dev::new(scale);
        if open.moon_scale != Some(scale) {
            open.moon_scale = Some(scale);
            open.moon = Moon::at(dev.len(layout::MOON_PX));
        }
        let key = (
            scale,
            dev.len(panel.frame.width),
            dev.len(panel.frame.height),
            dev.len(panel.radius),
        );
        if open.shadow_key != Some(key) {
            open.shadow_key = Some(key);
            open.shadow = look.shadow.spec().map(|spec| {
                let mut shadow = Shadow::new(dev.shadow(spec));
                shadow.prepare(key.3, [(key.1, key.2)]);
                shadow
            });
        }
        let timing = look.motion.timing();
        let now = Instant::now();
        let (offset, alpha) = match open.entrance {
            _ if !timing.active() => (0, 255),
            None => {
                open.entrance = Some(now);
                (-(SLIDE as i32), 0)
            }
            Some(start) => {
                let left = scootui::motion::Settle::new(SLIDE, start).value(&timing, now);
                if timing.settled(start, now) {
                    open.entrance = None;
                    (0, 255)
                } else {
                    let fraction = (left / SLIDE).clamp(0.0, 1.0);
                    (
                        -(left.round() as i32),
                        ((1.0 - fraction) * 255.0).round() as u8,
                    )
                }
            }
        };
        let offset = match open.spec.edge {
            Edge::Top => offset,
            Edge::Bottom => -offset,
        };
        // The chrome, painted once per size, scale and look and copied
        // under every repaint after.
        if let Some(dims) = open.surface.buffer_dims() {
            let chrome_key = (dims, key, self.look_revision);
            if open.chrome_key != Some(chrome_key) {
                open.chrome_key = None;
                open.chrome =
                    scootbg_mem::ShmBuffer::with_name(dims.0, dims.1, c"scootnotify-chrome")
                        .ok()
                        .map(|mut buffer| {
                            buffer.close_fd();
                            buffer
                        });
                if let Some(buffer) = open.chrome.as_mut()
                    && let Some(mut canvas) =
                        scootui::paint::Canvas::new(buffer.pixels_mut(), dims.0, dims.1)
                {
                    render::paint_chrome(
                        &mut canvas,
                        panel,
                        config,
                        look,
                        open.shadow.as_ref(),
                        dev,
                    );
                    open.chrome_key = Some(chrome_key);
                }
                if open.chrome_key.is_none() {
                    open.chrome = None;
                }
            }
        }
        let marks = Marks {
            focus: open.nav.focus(),
            hover: open.hover.as_ref(),
        };
        let (text, shadow, moon, scroll) = (
            &mut open.text,
            open.shadow.as_ref(),
            &open.moon,
            open.scroll,
        );
        let base = open.chrome.as_ref().map(scootbg_mem::ShmBuffer::pixels);
        let drew = open
            .surface
            .draw((offset, alpha), base, |canvas, scale, based| {
                render::paint(
                    canvas,
                    text,
                    panel,
                    config,
                    look,
                    shadow,
                    moon,
                    marks,
                    scroll,
                    Dev::new(scale),
                    based,
                );
            });
        if drew {
            open.dirty = false;
            open.frame_pending = true;
        }
    }

    /// The panel as `msg center` reports it.
    pub fn view(&self) -> CenterView {
        let edge = self
            .open
            .as_ref()
            .map_or(self.config.center.edge, |open| open.spec.edge);
        let mut view = CenterView {
            open: self.open.is_some(),
            shown: false,
            keyboard: false,
            edge: edge.name(),
            side: self.config.center.side.name(),
            output: None,
            margin: [0; 4],
            size: None,
            scroll: 0,
            focus: None,
            rows: Vec::new(),
        };
        if let Some(open) = self.open.as_ref() {
            view.shown = open.announced;
            view.keyboard = open.surface.has_keyboard();
            view.output = open.surface.output_name().map(str::to_owned);
            view.margin = open.surface.margins();
            view.size = open.surface.size().map(|size| [size.width, size.height]);
            view.scroll = open.scroll;
            view.focus = open.nav.focus().map(TargetView::of);
            if let Some(panel) = open.panel.as_ref() {
                view.rows = view::rows(panel, open.scroll);
            }
        }
        view
    }

    /// Whether the open panel waits on a frame (the entrance runs).
    pub fn animating(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.entrance.is_some())
    }
}

/// The center's text: `--font`, else the look's resolved file, else its
/// family, with the bold face (as the cards').
fn build_text(given: Option<&std::path::Path>, look: &Look) -> Result<Text, String> {
    let spec = scootui::font::Spec {
        given,
        file: look.font_file.as_deref(),
        family: &look.font_family,
        fallbacks: &[],
        bold: true,
        medium: true,
    };
    let (text, note) = scootui::font::text_with(&spec)
        .map_err(|error| format!("notification center: no font ({error})"))?;
    if let Some(note) = note {
        warn(format_args!("scootnotify: {note}"));
    }
    Ok(text)
}

/// The room the look's shadow takes around the panel, logical pixels.
fn shadow_room(look: &Look) -> Pad {
    look.shadow
        .spec()
        .map_or(Pad::ZERO, |spec| Shadow::new(spec).pad())
}

#[cfg(test)]
mod tests;
