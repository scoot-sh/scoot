//! The `bell` module: the notification center's place on the bar. A bell
//! with an unread badge, and a crescent while do-not-disturb holds
//! notifications; a click opens the notification center, a right click
//! flips do-not-disturb.
//!
//! ```toml
//! right = ["notifications", "clock"]
//! [bell.notifications]            # the name scootnotify's feed writes to
//! ```
//!
//! It is fed like a `push` module (`scootbar msg set ID VALUE`, the
//! [update payload](super::payload)), and scootnotify's feed already sends
//! `set notifications …`, so a `[bell.notifications]` table takes the place
//! of a `[push.notifications]` one with nothing else to change. Besides the
//! payload's own keys it reads two scootnotify adds and a `push` module
//! ignores: `count` (the unread count, a whole number), `dnd` (a boolean),
//! and the two flash keys `latest-hue` (the newest arrival's app) and
//! `received`/`received-hue` (a landing). An update without `count`/`dnd`
//! (an older scootnotify) is read from its text the way scootnotify writes
//! it: `"3"`, `"DND 3"`, `"DND"`, `""`.
//!
//! **Drawn, not typed.** The bell and the crescent are built-in paths (no
//! symbol font needed), tinted like any icon: the foreground, `dim` while
//! do-not-disturb is on, the hover tint under the pointer. The badge is a
//! pill on the bell's top right, cut out of it by a ring of the bar's own
//! background: the count (99+ past 99) in the better of the foreground and
//! the background on the accent, or on `urgent` while a counted
//! notification is critical, or on `dim` while do-not-disturb holds them.
//! No badge at 0. Nothing here allocates per frame: the badge's digits are
//! written into a stack buffer.
//!
//! **The arrival flash.** When the count rises and the update carries
//! `latest-hue` (scootnotify's newest card's app hue), the badge takes that
//! app's color for [`FLASH`], the same color the card's wash and the
//! launcher give the app, then settles back to the accent. Not while
//! do-not-disturb holds notifications, and a critical count keeps `urgent`.
//! The flash timer is a timerfd polled only while a flash is on.
//!
//! **The landing receipt.** An expired card is put away in the center, so
//! its count was already on the badge while it flew; the flash that says
//! it arrived is driven by `received` (a sequence scootnotify bumps when
//! the card lands) and `received-hue` (its app). The badge flashes on a
//! sequence it has not seen, once per landing; the first update a bar ever
//! reads only seeds the sequence, so a bar started after the landing does
//! not flash a stale one. Not under do-not-disturb and not at zero, as the
//! arrival flash.
//!
//! **Its defaults.** Without bindings, a click runs
//! `scootnotify msg center toggle --edge EDGE --output NAME` with
//! `SCOOTNOTIFY_BELL=CENTER,WIDTH` in its environment (the bar's own edge,
//! the output clicked and where the bell is on it, so the panel slides out
//! from under this bell), and a right click `scootnotify msg dnd toggle`. Any binding the
//! table sets wins, as for every module.

use std::cell::Cell;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::Arc;
use std::time::Duration;

use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
    timerfd_settime,
};
use scootui::app_color::Palette;

use rustix::event::PollFlags;
use scootui::bar::Edge;
use scootui::paint::Span;
use serde_json::Value;

use super::payload::{self, Shown};
use super::{
    Class, ClickCtx, CustomDraw, Input, Measure, Module, OutputView, SetError, Sources, Update,
    View,
};
use crate::action::{Action, Trigger};
use crate::color::Color;
use crate::icon::{Art, Icon};

#[cfg(test)]
mod tests;

/// The bell: a body and its clapper, fill only (only `M`, `L`, `C` and
/// `Z`, as the volume module's paths).
pub const BELL: &str = "M12 3C8.9 3 6.5 5.4 6.5 8.6L6.5 13.5 4.6 16.4C4.3 16.9 4.6 17.5 5.2 17.5L18.8 17.5C19.4 17.5 19.7 16.9 19.4 16.4L17.5 13.5 17.5 8.6C17.5 5.4 15.1 3 12 3ZM9.8 18.8L14.2 18.8C14 20 13.1 20.9 12 20.9 10.9 20.9 10 20 9.8 18.8Z";
/// The crescent shown while do-not-disturb holds notifications (the
/// notification center's switch draws the same one).
pub const MOON: &str = "M13.5 2.6C8.4 2.9 4.5 7 4.5 12C4.5 17.2 8.8 21.5 14 21.5C16.9 21.5 19.5 20.1 21.2 18C15.9 18.4 11.5 14.4 11.5 9C11.5 6.5 12.2 4.3 13.5 2.6Z";

/// How long the badge holds an arriving app's color.
pub const FLASH: Duration = Duration::from_secs(2);

/// The badge's count past which it reads "99+".
pub const MAX_SHOWN: u64 = 99;

/// The module's options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The bar's edge: the default click opens the panel from it.
    pub edge: Edge,
    /// The click is the default (open the center), not an `on-click`:
    /// the tooltip says what it does only then.
    pub click_opens: bool,
    /// The right-click is the default (toggle do-not-disturb), not an
    /// `on-right-click`.
    pub right_click_dnd: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            edge: Edge::default(),
            click_opens: true,
            right_click_dnd: true,
        }
    }
}

/// What the module shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct State {
    count: u64,
    dnd: bool,
    critical: bool,
}

pub struct Bell {
    settings: Settings,
    state: State,
    /// The payload's tooltip (and its class, for `urgent`), as set.
    shown: Shown,
    bell: Option<Icon>,
    moon: Option<Icon>,
    /// The arriving app's hue while its flash is on.
    flash: Option<u32>,
    /// The last landing receipt read: its sequence and hue.
    received: Option<(u64, u32)>,
    /// Whether any update has been read yet: the first one only seeds the
    /// receipt sequence (a bar that started after a landing must not flash
    /// a stale one).
    seeded: bool,
    /// The flash's one-shot timer; `None` if the timerfd could not be
    /// made, which leaves the badge unflashed rather than stuck.
    timer: Option<OwnedFd>,
    /// The app palette, rebuilt only when the bar's colors change.
    palette: Cell<Option<(Color, Color, Palette)>>,
}

/// Starts a bell as its table defines it.
pub fn start(settings: &Settings) -> Box<dyn Module> {
    let icon = |path: &str| {
        crate::icon::path::Vector::parse(path, crate::icon::path::ViewBox::default())
            .ok()
            .map(|vector| Icon::Art(Art::Vector(Arc::new(vector))))
    };
    Box::new(Bell {
        settings: settings.clone(),
        state: State::default(),
        shown: Shown::default(),
        bell: icon(BELL),
        moon: icon(MOON),
        flash: None,
        received: None,
        seeded: false,
        timer: timerfd_create(
            TimerfdClockId::Monotonic,
            TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
        )
        .ok(),
        palette: Cell::new(None),
    })
}

/// The unread count and do-not-disturb an update says: its `count` and
/// `dnd` keys, else its text as scootnotify writes it.
fn read_state(value: &Value, shown: &Shown) -> State {
    let critical = shown.class == Class::Urgent;
    let object = value.as_object();
    let count = object
        .and_then(|map| map.get("count"))
        .and_then(Value::as_u64);
    let dnd = object
        .and_then(|map| map.get("dnd"))
        .and_then(Value::as_bool);
    let text = shown.text.as_str();
    let (text_dnd, rest) = match text.strip_prefix("DND") {
        Some(rest) => (true, rest.trim()),
        None => (false, text.trim()),
    };
    State {
        count: count.unwrap_or_else(|| rest.parse().unwrap_or(0)),
        dnd: dnd.unwrap_or(text_dnd),
        critical,
    }
}

/// The tooltip for `state`, naming the clicks only where they are the
/// defaults. Written in place (no allocation).
fn write_tooltip(
    out: &mut impl std::fmt::Write,
    state: State,
    settings: &Settings,
) -> std::fmt::Result {
    let plural = if state.count == 1 { "" } else { "s" };
    match (state.dnd, state.count) {
        (true, 0) => out.write_str("Do not disturb is on")?,
        (true, n) => write!(out, "Do not disturb is on: {n} notification{plural} held")?,
        (false, 0) => out.write_str("No unread notifications")?,
        (false, n) => write!(out, "{n} unread notification{plural}")?,
    }
    if settings.click_opens {
        out.write_str("\nClick: open the notification center")?;
    }
    if settings.right_click_dnd {
        out.write_str(if state.dnd {
            "\nRight-click: turn do not disturb off"
        } else {
            "\nRight-click: turn do not disturb on"
        })?;
    }
    Ok(())
}

/// The badge's text for `count`, into `buf`: digits, or "99+".
fn badge_text(count: u64, buf: &mut [u8; 4]) -> &str {
    if count > MAX_SHOWN {
        return "99+";
    }
    let mut at = buf.len();
    let mut left = count;
    loop {
        at -= 1;
        buf[at] = b'0' + (left % 10) as u8;
        left /= 10;
        if left == 0 || at == 0 {
            break;
        }
    }
    std::str::from_utf8(&buf[at..]).unwrap_or("")
}

/// The badge's geometry for an icon of `side` device pixels at `x` and
/// vertical `top`: its height, and the room it takes past the icon's
/// right edge.
/// The cutout rows read back before the bell is drawn: a badge is 0.7 of
/// the icon's side and its ring an eighth more, and an icon past
/// `icon::MAX_SIDE` (512) is not drawn, so every cutout (at most 448 rows)
/// fits. 2 KiB on the stack, read only while a count shows.
const GROUND_ROWS: usize = 512;

fn badge_height(side: u32) -> u32 {
    (side * 7 / 10).max(9)
}

/// How far into the icon the badge's left edge sits: over the bell's
/// shoulder only, so the bell keeps its shape beside the count.
fn badge_left(side: u32) -> u32 {
    side * 3 / 4
}

/// The flash's hue in an update: `latest-hue`, a whole number of degrees.
fn read_hue(value: &Value) -> Option<u32> {
    let hue = value.as_object()?.get("latest-hue")?.as_u64()?;
    u32::try_from(hue % 360).ok()
}

/// The landing receipt in an update: its `received` sequence and
/// `received-hue`, a whole number of degrees. Both are needed: a sequence
/// alone has no color to paint, a hue alone no newness.
fn read_receipt(value: &Value) -> Option<(u64, u32)> {
    let object = value.as_object()?;
    let seq = object.get("received")?.as_u64()?;
    let hue = u32::try_from(object.get("received-hue")?.as_u64()? % 360).ok()?;
    Some((seq, hue))
}

impl Bell {
    /// Starts (or restarts) the flash in `hue`'s color. With no timer it
    /// does not start: a flash nothing would end must not stick.
    fn start_flash(&mut self, hue: u32) {
        let Some(timer) = &self.timer else {
            return;
        };
        let spec = Itimerspec {
            it_interval: Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            },
            it_value: Timespec {
                tv_sec: FLASH.as_secs() as i64,
                tv_nsec: i64::from(FLASH.subsec_nanos()),
            },
        };
        if timerfd_settime(timer, TimerfdTimerFlags::empty(), &spec).is_ok() {
            self.flash = Some(hue);
        }
    }

    fn palette_for(&self, background: Color, foreground: Color) -> Palette {
        if let Some((bg, fg, palette)) = self.palette.get()
            && bg == background
            && fg == foreground
        {
            return palette;
        }
        let palette = Palette::new(background, foreground);
        self.palette.set(Some((background, foreground, palette)));
        palette
    }

    fn icon(&self) -> Option<&Icon> {
        if self.state.dnd {
            self.moon.as_ref()
        } else {
            self.bell.as_ref()
        }
    }
}

impl Module for Bell {
    fn sources<'fd>(&'fd self, sources: &mut Sources<'_, 'fd>) {
        if self.flash.is_some()
            && let Some(timer) = &self.timer
        {
            sources.add(timer.as_fd(), PollFlags::IN);
        }
    }

    /// The flash timer fired: back to the accent.
    fn on_ready(&mut self, _: usize, _: PollFlags) -> Update {
        if let Some(timer) = &self.timer {
            let mut expirations = [0u8; 8];
            let _ = rustix::io::read(timer, &mut expirations);
        }
        if self.flash.take().is_some() {
            Update::Changed
        } else {
            Update::Unchanged
        }
    }

    #[cfg(feature = "popup")]
    fn tooltips(&self) -> bool {
        true
    }

    fn view(&self, _: &OutputView<'_>, view: &mut View) {
        if let Some(icon) = self.icon() {
            view.show_icon(icon);
        }
        view.set_class(if self.state.dnd {
            Class::Muted
        } else {
            Class::Normal
        });
        // The bell's own tooltip, not the feed's: the feed's is worded
        // for the push module, whose click toggles do-not-disturb.
        let _ = write_tooltip(view.tooltip_mut(), self.state, &self.settings);
    }

    fn on_set(&mut self, value: &Value) -> Result<Update, SetError> {
        let mut next = self.shown.clone();
        payload::from_value(value, &mut next).map_err(SetError::Invalid)?;
        let state = read_state(value, &next);
        let receipt = read_receipt(value);
        let arrived = state.count > self.state.count && !state.dnd;
        // A new sequence is a card that landed in the bell. The first
        // update only seeds it: a bar that started after the landing was
        // never owed that flash. An update without a receipt leaves the
        // last one standing, so a sequence cannot come back as "new".
        let first = !self.seeded;
        let moved = receipt.is_some_and(|receipt| Some(receipt) != self.received);
        let same_receipt = receipt.is_none_or(|receipt| Some(receipt) == self.received);
        if self.seeded && next == self.shown && state == self.state && same_receipt {
            return Ok(Update::Unchanged);
        }
        self.seeded = true;
        self.shown = next;
        self.state = state;
        if state.count == 0 || state.dnd {
            self.flash = None;
        } else if arrived && let Some(hue) = read_hue(value) {
            // A new arrival outranks a landing in the same update: the
            // card the user just got is the one to name.
            self.start_flash(hue);
        } else if moved
            && !first
            && let Some((_, hue)) = receipt
        {
            self.start_flash(hue);
        }
        if receipt.is_some() {
            self.received = receipt;
        }
        Ok(Update::Changed)
    }

    fn value(&self, _: &OutputView<'_>) -> Option<Value> {
        Some(serde_json::json!({
            "count": self.state.count,
            "dnd": self.state.dnd,
            "critical": self.state.critical,
        }))
    }

    fn handles_input(&self) -> bool {
        true
    }

    fn on_input(&self, input: &Input<'_>) -> Option<Action> {
        match input.trigger {
            Trigger::Click => Some(center_toggle(self.settings.edge, input.at)),
            Trigger::RightClick => Some(Action::Exec(
                ["scootnotify", "msg", "dnd", "toggle"]
                    .map(str::to_owned)
                    .to_vec(),
            )),
            _ => None,
        }
    }

    fn span_extra(&self, measure: &Measure<'_>) -> u32 {
        if self.state.count == 0 {
            return 0;
        }
        // The badge reaches past the icon's right edge by half its width.
        let side = crate::text::Text::art_side(measure.em);
        let height = badge_height(side);
        let mut buf = [0u8; 4];
        let label = badge_text(self.state.count, &mut buf);
        let width = measure
            .text
            .measure(None, label, height as f32 * 0.8)
            .saturating_add(height / 2)
            .max(height);
        (badge_left(side) + width).saturating_sub(side)
    }

    fn custom_draw(&self, ctx: &mut CustomDraw<'_, '_>) -> bool {
        let Some(Icon::Art(art)) = self.icon() else {
            return false;
        };
        let theme = ctx.theme;
        let ink = if ctx.hovered {
            theme.hover
        } else {
            theme.class(ctx.view.class())
        };
        let x = i64::from(ctx.span.x) + i64::from(ctx.padding);
        if self.state.count == 0 {
            ctx.text.draw_art(ctx.canvas, art, ctx.em, x, ink, ctx.span);
            return true;
        }
        let side = crate::text::Text::art_side(ctx.em);
        let height = badge_height(side);
        let label_em = height as f32 * 0.8;
        let mut buf = [0u8; 4];
        let label = badge_text(self.state.count, &mut buf);
        let label_w = ctx.text.measure(None, label, label_em);
        let width = label_w.saturating_add(height / 2).max(height);
        let icon_top = (i64::from(ctx.canvas.height()) - i64::from(side)) / 2;
        let left = (x + i64::from(badge_left(side))).max(0);
        let top = (icon_top - i64::from(height) / 3).max(0);
        // The cutout: a ring around the pill, so the badge reads apart from
        // the bell under it, in whatever is under the module there (the
        // bar's fill at its opacity, a chip, a gradient's rows): each row
        // read at the cutout's middle before the bell is drawn over it.
        let ring = (height / 8).max(1);
        let cut = Span {
            x: (left as u32).saturating_sub(ring),
            width: width + 2 * ring,
        };
        let (y0, y1) = (
            (top as u32).saturating_sub(ring),
            top as u32 + height + ring,
        );
        let middle = cut.x.saturating_add(cut.width / 2);
        let fallback = theme.background.argb8888(u8::MAX).to_le_bytes();
        let mut ground = [fallback; GROUND_ROWS];
        for (row, sample) in (y0..y1).zip(ground.iter_mut()) {
            *sample = ctx.canvas.pixel(middle, row).unwrap_or(fallback);
        }
        ctx.text.draw_art(ctx.canvas, art, ctx.em, x, ink, ctx.span);
        let fill = if self.state.dnd {
            theme.dim
        } else if self.state.critical {
            theme.urgent
        } else if let Some(hue) = self.flash {
            self.palette_for(theme.background, theme.foreground)
                .of_hue(hue)
                .fill
        } else {
            theme.accent
        };
        let on = if theme.foreground.contrast_ratio(fill) >= theme.background.contrast_ratio(fill) {
            theme.foreground
        } else {
            theme.background
        };
        ctx.canvas
            .fill_pill_from(cut, y0, y1, (height + 2 * ring) / 2, |row| {
                // Rows past the samples (a badge taller than any bar
                // draws one) take the last sample.
                let index = (row.saturating_sub(y0) as usize).min(GROUND_ROWS - 1);
                ground[index]
            });
        let pill = Span {
            x: left as u32,
            width,
        };
        ctx.canvas
            .fill_pill(pill, top as u32, top as u32 + height, height / 2, fill);
        let baseline = top + ctx.text.metrics(label_em).baseline(height);
        ctx.text.draw(
            ctx.canvas,
            None,
            label,
            label_em,
            left + (i64::from(width) - i64::from(label_w)) / 2,
            baseline,
            on,
            Span {
                x: 0,
                width: ctx.canvas.width(),
            },
        );
        true
    }
}

/// The variable that tells `scootnotify msg center` where the clicked
/// bell is: `CENTER,WIDTH`, the bell's center from its output's left edge
/// and the output's width. An environment variable rather than a flag so
/// a `scootnotify` older than it ignores it instead of refusing the click.
pub const BELL_ENV: &str = "SCOOTNOTIFY_BELL";

/// `scootnotify msg center toggle` for a click on `at`'s output, from the
/// bar's `edge`, under the bell where it was clicked ([`BELL_ENV`]).
fn center_toggle(edge: Edge, at: &ClickCtx<'_>) -> Action {
    let mut argv: Vec<String> = ["scootnotify", "msg", "center", "toggle", "--edge"]
        .map(str::to_owned)
        .to_vec();
    argv.push(
        match edge {
            Edge::Top => "top",
            Edge::Bottom => "bottom",
        }
        .to_owned(),
    );
    if let Some(name) = at.output.name {
        argv.push(String::from("--output"));
        argv.push(name.to_owned());
    }
    match at.spot {
        Some(spot) => Action::ExecEnv {
            argv,
            env: vec![(BELL_ENV, format!("{},{}", spot.center, spot.output_width))],
        },
        None => Action::Exec(argv),
    }
}
