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
//! ring, do-not-disturb, a key, the pointer, a relative time turning over)
//! and while something moves (the entrance, a dismissed row leaving), one
//! frame per frame callback.
//!
//! **Its pieces.** [`groups`] groups the ring, [`nav`] is the keyboard,
//! [`layout`] the geometry, [`motion`] the rows that move after a
//! dismissal, [`render`] the paint, [`surface`] the Wayland half and
//! [`view`] what `msg center` reports. This module ties
//! them together and turns input into [`Action`]s the daemon carries out
//! on the store (so the bus signals go out exactly as for `msg`).

pub mod anchor;
pub mod body;
pub mod groups;
pub mod layout;
pub mod motion;
pub mod nav;
pub mod render;
pub mod surface;
pub mod tiles;
pub mod view;

#[cfg(test)]
mod test_support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use scoot_rt::print::warn;
use scootui::density::Scale;
use scootui::frost::{Frost, layer_place};
use scootui::output::Size;
use scootui::paint::{Pad, Shadow};
use scootui::text::Text;

use self::layout::{Input as LayoutInput, Panel, RowKey, RowKind};
use self::motion::Motion;
use self::nav::{Command, Nav, Target};
use self::render::{Base, Glow, Marks, Moon, Moving, Scene, Tile};
use self::surface::{Input, Spec, Surface};
use self::view::{CenterView, TargetView};
use crate::config::{Config, Edge, Side};
use crate::look::Look;
use crate::model::dnd::Status;
use crate::model::history::History;
use crate::model::schedule::Schedule;
use crate::popup::art::Sources;
use crate::view::clock::Wall;
use crate::view::dev::Dev;
use crate::view::render::icon_side;
use crate::view::under::{Flat, Under};

/// How far the panel slides in from the bar's edge, logical pixels.
pub const SLIDE: f32 = 12.0;

/// A toggle this soon after the compositor closed the panel (a press
/// outside it) leaves it closed: the press on the bell that closed it
/// arrives as a toggle right behind the close.
pub const TOGGLE_GRACE: Duration = Duration::from_millis(400);

/// How far past a relative time's turnover the panel's relabel wakes, and
/// the shortest wait for one (as the cards').
const RELABEL_SLACK_MS: u64 = 100;
const RELABEL_FLOOR: Duration = Duration::from_millis(250);

/// The open panel relabels at most once in this long: every layout
/// rewrites every label, so the next relabel waits for the earliest
/// turnover and for this much past the last layout, whichever is later.
/// Entries that arrived at different seconds then cost one wake a minute
/// together, not one each; a label lags its turnover by under this.
pub const RELABEL_WINDOW_MS: u64 = 60_000;

/// When the open panel next relabels: its earliest turnover
/// (`relabel_ms`, wall-clock ms), held to [`RELABEL_WINDOW_MS`] past the
/// layout at `laid_out_ms`. None when nothing on it turns.
pub fn relabel_due(relabel_ms: Option<u64>, laid_out_ms: u64) -> Option<u64> {
    Some(relabel_ms?.max(laid_out_ms.saturating_add(RELABEL_WINDOW_MS)))
}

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
    /// "Go" to an entry (a click on its body, Enter on it): focus the
    /// window it came from, then invoke an open entry's `default` action
    /// (with its token, if one was minted); neither possible, re-show it
    /// as a card.
    Go {
        key: u64,
        token: Option<String>,
    },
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
    /// The panel opened without a click's word on where the bell is (a
    /// keybinding, a script): ask the bar now, so it opens under where
    /// the bell is rather than where it was at the last push.
    LocateBell,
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
    /// The height held while rows close a gap ([`layout::Input::min_height`]).
    hold: u32,
    /// How many reads of the icon themes had landed, and the side the tile
    /// icons decode at: a landing, or a scale that needs another decode,
    /// loads the tiles again.
    icons: (u64, u32),
}

/// What the kept chrome was painted for: the buffer's size, the shadow's
/// key (scale, frame size, radius), the look's revision, the frost's (a
/// new backdrop, or reduced transparency turned on or off) and the paint's
/// generation ([`Open::chrome_gen`]). The output the backdrop was placed
/// on is kept beside it ([`Open::chrome_on`]).
type ChromeKey = ((u32, u32), (Scale, u32, u32, u32), u64, u64, u64);

/// The notification center (see the module docs).
pub struct Center {
    config: Config,
    look: Look,
    /// Bumped by a re-theme or a reload: the layout reads both.
    look_revision: u64,
    /// Bumped when the frost changed under the panel ([`Center::frost_changed`]):
    /// the kept chrome, which holds the backdrop, is painted again.
    frost_revision: u64,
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
    /// Where the bar's bell is on each output (the feed's), and the
    /// feed's generation of them: the panel opens under the bell.
    bells: Vec<crate::feed::BellSpot>,
    bells_gen: Option<u64>,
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
    /// The chrome with the groups' blocks at rest painted over it
    /// ([`render::paint_blocks`]), kept the same way: a hover or a focus
    /// repaint is a copy of it plus the rows. Its key is the chrome's, the
    /// layout's generation and the scroll; it is built on the second frame
    /// at a scroll, so a frame that scrolls paints its blocks over the
    /// chrome instead of paying for a layer the next scroll throws away.
    blocks: Option<scootbg_mem::ShmBuffer>,
    blocks_key: Option<(ChromeKey, u64, u32)>,
    /// The blocks for a band of the body's content, which a frame at
    /// another scroll splices its rows from ([`body`]).
    body: body::Body<(ChromeKey, u64)>,
    /// Bumped with every new layout (the blocks' key).
    panel_gen: u64,
    /// The wall-clock ms the panel was last laid out at: every label was
    /// written then ([`relabel_due`]).
    laid_out_ms: u64,
    /// The scroll the last frame was drawn at.
    drawn_scroll: Option<u32>,
    /// The layout generation the last frame was drawn for: the first frame
    /// after a layout defers the body layer (it paints the blocks into the
    /// frame instead of paying to build a band the frame would not need).
    drawn_gen: Option<u64>,
    /// Whether the kept chrome's fill came out opaque (frosted, or an
    /// opaque fill): the settled panel then says so to the compositor.
    chrome_opaque: bool,
    /// Whether scoot was asked where the usable area is since the panel
    /// opened (`Frost::refresh_area`): once per opening.
    area_asked: bool,
    /// The output the kept chrome's backdrop was placed on (part of its
    /// key, held apart so the key stays `Copy`).
    chrome_on: Option<String>,
    /// Bumped with every chrome painted: the kept layers made from it
    /// ([`Open::blocks`], [`Open::body`]) are keyed by it.
    chrome_gen: u64,
    /// The entrance's start, from the first frame; none once settled.
    entrance: Option<Instant>,
    /// A frame is out and not yet shown.
    frame_pending: bool,
    /// The pointer's place, for hover.
    pointer: Option<(f64, f64)>,
    /// The first frame was shown (and the `center` event sent).
    announced: bool,
    /// The rows in motion (a dismissal); empty at rest.
    motion: Motion,
    /// The panel's height, held while rows close the gap a dismissal
    /// left, so they are never cut by a panel that shrank first; 0 holds
    /// nothing. Released when the motion lands.
    hold: u32,
    /// The groups in the order this open shows them (see
    /// [`groups::keep_order`]): a dismissal never moves a group.
    order: Vec<String>,
    /// The groups' tile halos at the scale drawn, one per color: built
    /// when a color first shows (or the scale moves), never per frame.
    glows: Vec<Glow>,
    glow_scale: Option<Scale>,
    /// A new layout or scale may show a color no halo is built for yet:
    /// the next draw looks (and only then, never per frame).
    glows_due: bool,
    /// The groups' tile icons ([`tiles`]), one per group: loaded with the
    /// layout, so a repaint blits and looks nothing up.
    tiles: Vec<Tile>,
    /// Where the click that opened the panel said the bell is, and the
    /// bells' generation then: it places the panel until the bar reports
    /// again.
    clicked: Option<(anchor::BellAt, Option<u64>)>,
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
            frost_revision: 0,
            font: font.cloned(),
            open: None,
            collapsed: Vec::new(),
            collapsed_revision: 0,
            dismissed_at: None,
            actions: Vec::new(),
            inputs: Vec::new(),
            bells: Vec::new(),
            bells_gen: None,
        }
    }

    /// The bar's bells, as the feed last heard them (`generation` moves
    /// when they do): copied only on a change, never per turn. An open
    /// panel moves to follow its bell, or back to its corner when the bell
    /// is gone, at the next refresh.
    pub fn set_bells(&mut self, (bells, generation): (&[crate::feed::BellSpot], u64)) {
        if self.bells_gen == Some(generation) {
            return;
        }
        self.bells_gen = Some(generation);
        self.bells.clear();
        self.bells.extend_from_slice(bells);
    }

    /// Puts the open panel under its output's bell, or in its configured
    /// corner without one: where the click that opened it says the bell
    /// is ([`anchor::side_margin_at`]) until the bar reports again, then
    /// where the bar reports it ([`anchor::side_margin`]). Arithmetic
    /// only; a change re-commits the margins with the next frame.
    fn place(&mut self) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let output = open
            .spec
            .output
            .as_deref()
            .or_else(|| open.surface.output_name());
        let width = open
            .panel
            .as_ref()
            .map_or(self.config.center.width_px, |panel| panel.frame.width);
        let at = anchor::Place {
            output,
            one_output: open.surface.output_count() == 1,
            edge: open.spec.edge,
            side: open.spec.side,
            margin: open.spec.margin,
            width,
        };
        let margin = match open.clicked {
            Some((bell, seen)) if seen == self.bells_gen => anchor::side_margin_at(bell, &at),
            _ => anchor::side_margin(&self.bells, &at),
        };
        if open.surface.set_side_margin(margin) {
            open.dirty = true;
        }
    }

    /// Whether the panel is open.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Opens the panel on `edge` (the config's when `None`) and `output`
    /// (the compositor's choice when `None`), under `bell` when a click on
    /// it says where it is (else the bar is asked: [`Action::LocateBell`]).
    /// Already open: nothing changes (`Ok(false)`). `Err` is the reason it
    /// cannot open (no compositor, no layer shell, no font), for the
    /// reply.
    pub fn open(
        &mut self,
        edge: Option<Edge>,
        output: Option<&str>,
        bell: Option<anchor::BellAt>,
    ) -> Result<bool, String> {
        if self.open.is_some() {
            return Ok(false);
        }
        let text = build_text(self.font.as_deref(), &self.look)?;
        let room = shadow_room(&self.look);
        let spec = Spec {
            width: self.config.center.width_px,
            edge: edge.unwrap_or(self.config.center.edge),
            side: self.config.center.side,
            margin: self.config.margin(),
            output: output.map(str::to_owned),
            pad: room,
            side_margin: None,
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
            blocks: None,
            blocks_key: None,
            body: body::Body::default(),
            panel_gen: 0,
            laid_out_ms: 0,
            drawn_scroll: None,
            drawn_gen: None,
            chrome_opaque: false,
            area_asked: false,
            chrome_on: None,
            chrome_gen: 0,
            entrance: None,
            frame_pending: false,
            pointer: None,
            announced: false,
            fresh: Vec::new(),
            motion: Motion::default(),
            hold: 0,
            order: Vec::new(),
            glows: Vec::new(),
            glow_scale: None,
            glows_due: true,
            tiles: Vec::new(),
            clicked: bell.map(|bell| (bell, self.bells_gen)),
        });
        if bell.is_none() {
            self.actions.push(Action::LocateBell);
        }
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
    pub fn toggle(
        &mut self,
        edge: Option<Edge>,
        output: Option<&str>,
        bell: Option<anchor::BellAt>,
    ) -> Result<bool, String> {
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
        self.open(edge, output, bell)?;
        Ok(true)
    }

    /// A reloaded config: the next open uses all of it; the open panel
    /// takes its margin and lays out again now, and keeps the edge and
    /// side it is anchored to until it closes.
    pub fn reconfigure(&mut self, config: &Config) {
        self.config = config.clone();
        self.look_revision = self.look_revision.wrapping_add(1);
        if let Some(open) = self.open.as_mut() {
            // The margin moves the open panel too (the side margin under
            // the bell follows at the next refresh's `place`).
            open.spec.margin = config.margin();
            open.surface.set_margin(open.spec.margin);
            open.built = None;
            open.dirty = true;
            open.motion.clear();
            open.hold = 0;
        }
    }

    /// The backdrop or the reduced-transparency setting changed: the open
    /// panel's chrome is painted again over the new one.
    pub fn frost_changed(&mut self) {
        self.frost_revision = self.frost_revision.wrapping_add(1);
        if let Some(open) = self.open.as_mut() {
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
            open.spec.pad = open.shadow_room;
            open.surface.set_pad(open.shadow_room);
            open.shadow_key = None;
            open.built = None;
            open.dirty = true;
            open.motion.clear();
            open.hold = 0;
            open.glows.clear();
        }
    }

    /// The history entry whose row the panel's focus is on, if any: the
    /// daemon marks its source column on the bar's minimap while the
    /// center is open. `None` when the panel is closed or the title or a
    /// group header holds the focus.
    pub fn focused_entry(&self) -> Option<u64> {
        self.open.as_ref()?.nav.focus().and_then(Target::entry_key)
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
                if open.entrance.is_some() || open.motion.moving() {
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
    /// entry's body goes to it ([`Action::Go`]: its window, then its
    /// `default` action); an action button invokes its action; the dismiss
    /// button clears the entry. A token is minted from `serial` for a go
    /// or an invoke.
    pub fn activate(&mut self, target: Target, serial: Option<u32>) {
        match target {
            Target::ClearAll => self.actions.push(Action::ClearAll),
            Target::Dnd => self.actions.push(Action::ToggleDnd),
            Target::Group(app) => self.toggle_group(&app),
            Target::GroupClear(app) => self.actions.push(Action::ClearApp(app)),
            Target::Entry(key) => {
                let token = self.token(serial);
                self.actions.push(Action::Go { key, token });
            }
            Target::Dismiss(key) => self.actions.push(Action::ClearEntry(key)),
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
            Target::Entry(key) | Target::Action(key, _) | Target::Dismiss(key) => {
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
    /// the local day, a relative time turning over, the held height).
    /// Cheap otherwise: a comparison. A new layout while the look moves
    /// starts the rows' motion: the rows that stay glide to their new place
    /// and the ones that left the ring slide out.
    pub(crate) fn refresh(
        &mut self,
        history: &History,
        dnd: Status,
        schedule: Option<Schedule>,
        wall: impl FnOnce() -> Wall,
        now_ms: u64,
        sources: Option<&mut Sources>,
    ) {
        self.place();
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
            hold: open.hold,
            icons: (
                sources.as_deref().map_or(0, Sources::reads),
                icon_side(open.surface.scale()),
            ),
        };
        let relabel = open
            .panel
            .as_ref()
            .and_then(|panel| relabel_due(panel.relabel_ms, open.laid_out_ms))
            .is_some_and(|at| at <= now_ms);
        if open.built.as_ref() == Some(&built) && open.panel.is_some() && !relabel {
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
        let mut grouped = groups::group(history);
        groups::keep_order(&mut grouped, &mut open.order);
        let pad = open.shadow_room;
        let mut input = LayoutInput {
            groups: &grouped,
            collapsed: &self.collapsed,
            fresh: &open.fresh,
            dnd,
            schedule,
            width: self.config.center.width_px,
            border: self.config.border_px,
            radius: self.look.card_radius(self.config.radius),
            max_height: available,
            min_height: open.hold,
            pad,
            now_ms,
            time_style: self.config.time_style,
        };
        let wall = wall();
        let mut panel = layout::layout(&input, &open.text, &self.look, &wall);
        // The rows move only between two layouts of the same look, once the
        // panel is on screen, and only when the look moves at all (reduced
        // motion: they are simply at their new place).
        let timing = self.look.motion.timing();
        let same_look = open
            .built
            .as_ref()
            .is_some_and(|was| was.look == built.look);
        if let Some(mut old) = open.panel.take()
            && open.announced
            && same_look
            && timing.active()
        {
            let gone = |key: RowKey<'_>| match key {
                RowKey::Entry(key) => history.get(key).is_none(),
                RowKey::Group(app) => !history.iter().any(|entry| entry.app_name == app),
            };
            let held = old.height;
            open.motion
                .retarget(&mut old, &panel, &timing, Instant::now(), gone);
            // Rows closing a gap keep the panel's height until they land.
            if open.motion.moving() && panel.height < held {
                open.hold = held;
                input.min_height = held;
                panel = layout::layout(&input, &open.text, &self.look, &wall);
            }
        }
        if !open.motion.moving() {
            open.hold = 0;
        }
        // The tiles' icons: a group's lookup is asked again only when what
        // names it changed. Pictures of groups that left stay while their
        // rows slide out.
        if let Some(sources) = sources {
            tiles::load(
                &mut open.tiles,
                &grouped,
                sources,
                &self.look.icon_theme,
                built.icons.1,
            );
        }
        if !open.motion.moving() {
            tiles::keep(&mut open.tiles, &grouped);
        }
        open.scroll = open.scroll.min(panel.max_scroll());
        open.nav.retain(&panel.target_rows());
        open.hover = open
            .pointer
            .and_then(|(x, y)| panel.hit(x as i64, y as i64, open.scroll));
        open.glows_due = true;
        open.glows.retain(|glow| {
            panel.rows.iter().any(
                |row| matches!(&row.kind, RowKind::Group(group) if group.accent.fill == glow.color),
            )
        });
        open.surface.ask(Size {
            width: panel.width,
            height: panel.height,
        });
        open.panel = Some(panel);
        open.panel_gen = open.panel_gen.wrapping_add(1);
        open.laid_out_ms = now_ms;
        open.built = Some(Built {
            hold: open.hold,
            ..built
        });
        open.dirty = true;
    }

    /// When the open panel next relabels ([`relabel_due`]): the daemon's
    /// one timer wakes for it (and only then), so the panel's "now"
    /// becomes "1m" while it is open, at most once a minute. None when
    /// nothing on it is relative, or it is closed.
    pub fn relabel_at(&self, now_ms: u64) -> Option<Instant> {
        let open = self.open.as_ref()?;
        let at = relabel_due(open.panel.as_ref()?.relabel_ms, open.laid_out_ms)?;
        let wait =
            Duration::from_millis(at.saturating_sub(now_ms).saturating_add(RELABEL_SLACK_MS))
                .max(RELABEL_FLOOR);
        Instant::now().checked_add(wait)
    }

    /// Draws when something changed: the panel at its configured size,
    /// with the entrance while it runs and the rows wherever their motion
    /// has them this frame.
    pub fn draw(&mut self, config: &Config, frost: Option<&mut Frost>) {
        let look = &self.look;
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let moving = open.entrance.is_some() || open.motion.moving();
        if !open.dirty || open.frame_pending && moving {
            open.surface.flush();
            return;
        }
        if open.panel.is_none() || open.surface.size().is_none() {
            return;
        }
        let timing = look.motion.timing();
        let exit = timing.without_overshoot();
        let now = Instant::now();
        // The rows' motion, moved on to this frame; landing releases the
        // held height (the next refresh lays out without it).
        if open.motion.moving() && !open.motion.step(&timing, &exit, now) && open.hold > 0 {
            open.hold = 0;
        }
        let Some(panel) = open.panel.as_ref() else {
            return;
        };
        let scale = open.surface.scale();
        let dev = Dev::new(scale);
        if open.moon_scale != Some(scale) {
            open.moon_scale = Some(scale);
            open.moon = Moon::at(dev.len(layout::MOON_PX));
        }
        // The tiles' halos, once per color and scale.
        if open.glow_scale != Some(scale) {
            open.glow_scale = Some(scale);
            open.glows.clear();
            open.glows_due = true;
        }
        let light = look.surface.luminance() >= crate::view::layout::EDGE_LIGHT_MAX_LUMINANCE;
        let rows = if open.glows_due { &panel.rows[..] } else { &[] };
        open.glows_due = false;
        for row in rows {
            if let RowKind::Group(group) = &row.kind
                && !open
                    .glows
                    .iter()
                    .any(|glow| glow.color == group.accent.fill)
            {
                open.glows.push(Glow {
                    color: group.accent.fill,
                    bits: crate::view::render::tile_glow(
                        group.accent.fill,
                        light,
                        panel.radius,
                        dev,
                    ),
                });
            }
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
        let (offset, alpha) = entrance_pose(&mut open.entrance, open.announced, &timing, now);
        let offset = match open.spec.edge {
            Edge::Top => offset,
            Edge::Bottom => -offset,
        };
        // The chrome, painted once per size, scale and look and copied
        // under every repaint after.
        if let Some(dims) = open.surface.buffer_dims() {
            // Allocates the name only while the chrome is stale or the
            // output moved: the comparison borrows.
            let on = open.surface.output_name();
            let current = open.chrome_key.is_some_and(|(d, k, l, f, _)| {
                (d, k, l, f) == (dims, key, self.look_revision, self.frost_revision)
            }) && open.chrome_on.as_deref() == on;
            if !current {
                open.chrome_gen = open.chrome_gen.wrapping_add(1);
                let chrome_key = (
                    dims,
                    key,
                    self.look_revision,
                    self.frost_revision,
                    open.chrome_gen,
                );
                if open.chrome_on.as_deref() != on {
                    open.chrome_on = on.map(str::to_owned);
                }
                open.chrome_key = None;
                open.chrome =
                    scootbg_mem::ShmBuffer::with_name(dims.0, dims.1, c"scootnotify-chrome")
                        .ok()
                        .map(|mut buffer| {
                            buffer.close_fd();
                            buffer
                        });
                // Frosted: the backdrop under the panel's rest place,
                // painted once with the chrome (the entrance slides the
                // whole panel, backdrop and all: cheap, and a 12 px
                // travel under a 30 px blur does not show).
                let mut flat = Flat::default();
                let output = open.surface.output_name();
                let mut under = match frost {
                    Some(frost) => {
                        // The bar may have come or gone since the cards
                        // last asked: where the panel sits, once per
                        // opening, never per frame.
                        if !open.area_asked {
                            open.area_asked = true;
                            frost.refresh_area();
                        }
                        let place = output.zip(open.surface.size()).and_then(|(name, size)| {
                            frost.area(name).map(|area| {
                                layer_place(
                                    open.surface.edges(),
                                    open.surface.margins(),
                                    (size.width, size.height),
                                    area,
                                    scale.factor() as f32,
                                )
                            })
                        });
                        Under::new(frost, output, place)
                    }
                    None => flat.under(),
                };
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
                        &mut under,
                    );
                    open.chrome_key = Some(chrome_key);
                    open.chrome_opaque = under.opaque();
                }
                if open.chrome_key.is_none() {
                    open.chrome = None;
                }
            }
        }
        let side = match open.spec.side {
            Side::Right => 1.0,
            Side::Left => -1.0,
        };
        let scene = Scene {
            marks: Marks {
                focus: open.nav.focus(),
                hover: open.hover.as_ref(),
            },
            scroll: open.scroll,
            moving: open.motion.moving().then_some(Moving {
                motion: &open.motion,
                timing,
                exit,
                now,
                side,
            }),
            glows: &open.glows,
            tiles: &open.tiles,
        };
        // Only the body changes while rows move under a settled entrance:
        // the compositor is told so.
        let damage = (open.entrance.is_none() && open.motion.moving()).then(|| {
            let top = dev.y_at(panel.body.y);
            let bottom = dev.y_at(panel.body.y.saturating_add(panel.body.height));
            (top, bottom.saturating_sub(top))
        });
        // The body layer (the blocks for a band of the content, see
        // [`body`]): a scroll splices its rows in instead of painting the
        // blocks again. Not while rows move. The first frame after a layout
        // paints the blocks into the frame instead: building the band
        // (three bodies and the chrome's row) costs more than the one
        // frame it would save, so the layer is built on the next frame at
        // that layout, or on the scroll that needs it.
        let body_key = open
            .chrome_key
            .map(|chrome_key| (chrome_key, open.panel_gen));
        let covers = body_key.is_some_and(|key| open.body.ready(key, open.scroll));
        let stale = open.drawn_gen != Some(open.panel_gen);
        let moved = open.drawn_scroll.is_some_and(|drawn| drawn != open.scroll);
        let spliced = scene.moving.is_none()
            && (covers
                || (body_build_due(stale, moved)
                    && match (open.chrome_key, open.chrome.as_ref()) {
                        (Some(chrome_key), Some(chrome)) => open.body.prepare(
                            (chrome_key, open.panel_gen),
                            chrome.pixels(),
                            chrome_key.0,
                            scale,
                            panel,
                            body::flat(look),
                            open.scroll,
                            |canvas, band| {
                                render::paint_body_band(canvas, panel, config, look, dev, band)
                            },
                        ),
                        _ => false,
                    }));
        // The blocks at rest, kept at this scroll from its second frame.
        let mut kind = if spliced { Base::Body } else { Base::Chrome };
        if scene.moving.is_none()
            && let (Some(chrome_key), Some(chrome)) = (open.chrome_key, open.chrome.as_ref())
        {
            let want = (chrome_key, open.panel_gen, open.scroll);
            if open.blocks_key == Some(want) {
                kind = Base::Blocks;
            } else if !stale && open.drawn_scroll == Some(open.scroll) {
                let dims = chrome_key.0;
                if open.blocks_key.is_none_or(|key| key.0.0 != dims) {
                    open.blocks =
                        scootbg_mem::ShmBuffer::with_name(dims.0, dims.1, c"scootnotify-blocks")
                            .ok()
                            .map(|mut buffer| {
                                buffer.close_fd();
                                buffer
                            });
                }
                open.blocks_key = None;
                if let Some(buffer) = open.blocks.as_mut()
                    && buffer.pixels().len() == chrome.pixels().len()
                {
                    // From the body layer where it is ready (a copy and the
                    // halos), else the blocks painted over the chrome.
                    let from_body = spliced
                        && open.body.splice(
                            open.scroll,
                            chrome.pixels(),
                            buffer.pixels_mut(),
                            &render::cut_rows(panel, open.scroll, dev),
                        );
                    // A spliced base still lacks the cut blocks (see
                    // `render::cut_rows`): painted with the halos.
                    if !from_body {
                        buffer.pixels_mut().copy_from_slice(chrome.pixels());
                    }
                    if let Some(mut canvas) =
                        scootui::paint::Canvas::new(buffer.pixels_mut(), dims.0, dims.1)
                    {
                        if from_body {
                            render::paint_halos(&mut canvas, panel, config, look, &scene, dev);
                        } else {
                            render::paint_blocks(&mut canvas, panel, config, look, &scene, dev);
                        }
                        open.blocks_key = Some(want);
                        kind = Base::Blocks;
                    }
                }
                if open.blocks_key.is_none() {
                    open.blocks = None;
                }
            }
        }
        open.drawn_scroll = Some(open.scroll);
        open.drawn_gen = Some(open.panel_gen);
        let (text, shadow, moon) = (&mut open.text, open.shadow.as_ref(), &open.moon);
        let (blocks, chrome, body, scroll) = (
            open.blocks.as_ref(),
            open.chrome.as_ref(),
            &open.body,
            open.scroll,
        );
        // Opaque only at rest over the kept chrome: the entrance fades the
        // panel in.
        let opaque = (open.chrome_opaque && chrome.is_some() && offset == 0 && alpha == 255)
            .then_some((panel.frame, panel.radius));
        let holes = render::cut_rows(panel, scroll, dev);
        let base = |to: &mut [u8]| {
            let kept = match kind {
                Base::Blocks => blocks,
                Base::Body => {
                    return chrome
                        .is_some_and(|chrome| body.splice(scroll, chrome.pixels(), to, &holes));
                }
                _ => chrome,
            };
            match kept.map(scootbg_mem::ShmBuffer::pixels) {
                Some(kept) if kept.len() == to.len() => {
                    to.copy_from_slice(kept);
                    true
                }
                _ => false,
            }
        };
        let drew = open.surface.draw(
            (offset, alpha),
            base,
            damage,
            opaque,
            |canvas, scale, based| {
                render::paint(
                    canvas,
                    text,
                    panel,
                    config,
                    look,
                    shadow,
                    moon,
                    &scene,
                    Dev::new(scale),
                    if based { kind } else { Base::Nothing },
                );
            },
        );
        if drew {
            open.dirty = false;
            open.frame_pending = true;
        }
    }

    /// The panel as `msg center` reports it.
    pub fn view(&self) -> CenterView {
        // An open panel's edge and side are the ones it opened with (a
        // reload moves them from the next open).
        let (edge, side) = self
            .open
            .as_ref()
            .map_or((self.config.center.edge, self.config.center.side), |open| {
                (open.spec.edge, open.spec.side)
            });
        let mut view = CenterView {
            open: self.open.is_some(),
            shown: false,
            keyboard: false,
            edge: edge.name(),
            side: side.name(),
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

    /// Whether the open panel waits on a frame (the entrance runs, or rows
    /// move after a dismissal).
    pub fn animating(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.entrance.is_some() || open.motion.moving())
    }
}

/// Whether a frame should build the body layer's band: on the first frame
/// after a layout (`stale`) it paints the blocks into the frame instead
/// (the band costs more than the frame it would save), unless the frame is
/// a scroll (`moved`), which the band exists for. A frame at an already
/// drawn layout builds it, so the next scroll is cheap.
pub(crate) fn body_build_due(stale: bool, moved: bool) -> bool {
    !stale || moved
}

/// The entrance's pose this frame (how far up the panel is drawn, logical
/// pixels, and its opacity), moving `entrance` on: the first frame of an
/// open starts it, a frame past its length lands it. Once the first frame
/// was shown (`announced`) a landed entrance never starts again: a later
/// redraw (a hover, a dismissal) draws the panel where it rests. No timing
/// (`motion = "none"`): at rest from the first frame.
pub(crate) fn entrance_pose(
    entrance: &mut Option<Instant>,
    announced: bool,
    timing: &scootui::motion::Timing,
    now: Instant,
) -> (i32, u8) {
    match *entrance {
        _ if !timing.active() => (0, 255),
        None if announced => (0, 255),
        None => {
            *entrance = Some(now);
            (-(SLIDE as i32), 0)
        }
        Some(start) => {
            let left = scootui::motion::Settle::new(SLIDE, start).value(timing, now);
            if timing.settled(start, now) {
                *entrance = None;
                (0, 255)
            } else {
                let fraction = (left / SLIDE).clamp(0.0, 1.0);
                (
                    -(left.round() as i32),
                    ((1.0 - fraction) * 255.0).round() as u8,
                )
            }
        }
    }
}

/// The center's text: `--font`, else the look's resolved file, else its
/// family, with the faces it draws: the summary's weight (`title.weight`,
/// as the cards') and bold for the header and the group tiles.
fn build_text(given: Option<&std::path::Path>, look: &Look) -> Result<Text, String> {
    let spec = scootui::font::Spec {
        given,
        file: look.font_file.as_deref(),
        family: &look.font_family,
        fallbacks: &[],
        // Its bodies are plain text: no italic. A `retheme` builds the text
        // again, so a new `title.weight` loads its face.
        weights: &[look.title_weight, scootui::text::face::BOLD],
        italic: false,
        ..scootui::font::Spec::default()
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
