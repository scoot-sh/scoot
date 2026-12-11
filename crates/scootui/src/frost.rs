//! A floating surface's frosted fill, in a few lines of the app's: the
//! backdrop ([`crate::backdrop`]) under the surface's own fill at the
//! look's tint, or the flat fill when there is no backdrop, or an opaque
//! fill when the session asks for reduced transparency.
//!
//! An app keeps one [`Frost`] for all its surfaces and does four things:
//!
//! 1. builds it from its look's [`Settings`] (`Frost::new`, and
//!    [`Frost::set_settings`] on a reload);
//! 2. polls [`Frost::fds`] beside its other fds and calls
//!    [`Frost::service`] after each poll, repainting when it says so;
//! 3. before a surface's first paint after it appears, and on a reload,
//!    calls [`Frost::refresh_area`] so a layer surface knows where on its
//!    output it sits ([`layer_place`]);
//! 4. paints each surface's fill with it, in place of its own fill call:
//!
//!    ```ignore
//!    let fill = frost.fill(&mut canvas, rect, radius, output, place, flat_alpha, (top, bottom));
//!    ```
//!
//!    and, where `fill.opaque`, may commit an opaque region.
//!
//! **Reduced transparency** is scoot's `[accessibility]
//! reduce-transparency` setting, read over scoot's IPC: one connection
//! subscribed to the `accessibility` event kind, which answers with the
//! current value at once and again on every change, so turning it on makes
//! every frosted or translucent surface opaque at the next paint. No
//! scoot (another compositor, an older scoot that does not know the kind)
//! is the setting off. The connection is silent at idle: zero wakeups.
//!
//! **Where a layer surface is.** Wayland tells a client nothing about
//! where its surface sits on the output. A layer surface is placed inside
//! the output's usable area (the output less the bar's exclusive zone), by
//! its anchor and margins, so the app works it out from that area, which
//! scoot reports in its `outputs` reply ([`Frost::refresh_area`], a short
//! blocking request, made when a surface appears and on a reload, never on
//! a frame). Without scoot the area is the whole output.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with};

use crate::backdrop::{Backdrops, Place, Scratch, Tint};
use crate::color::Color;
use crate::paint::Canvas;
use crate::region::Rect;

#[cfg(test)]
mod tests;

/// A surface's frosted backdrop, as the look and the user's config set
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// `backdrop = "frosted"`: paint the blurred wallpaper under the fill.
    pub frosted: bool,
    /// The fill's alpha over the backdrop, out of 255
    /// (`backdrop-tint`).
    pub tint: u8,
    /// The blur's deviation, in logical pixels (`backdrop-blur`).
    pub blur: u32,
}

impl Settings {
    /// Off: the flat fill, as before frosted backdrops.
    pub const OFF: Self = Self {
        frosted: false,
        tint: crate::surface::FROSTED.tint,
        blur: crate::surface::FROSTED.blur,
    };
}

impl Default for Settings {
    fn default() -> Self {
        Self::OFF
    }
}

/// How a surface's fill was laid down by [`Frost::fill`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    /// The alpha the surface's fill went on at (the tint over a backdrop).
    pub alpha: u8,
    /// Whether the fill comes out opaque (a backdrop under it, or an
    /// opaque fill): the app may commit an opaque region there.
    pub opaque: bool,
    /// Whether a backdrop was painted.
    pub frosted: bool,
}

/// The usable area of one output, relative to the output's top-left, in
/// logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The shared frosted-fill state of one app.
pub struct Frost {
    settings: Settings,
    /// Read only while frosting is on.
    backdrops: Option<Backdrops>,
    scratch: Scratch,
    link: Option<Link>,
    reduce: bool,
    /// Each output's usable area as scoot last reported it.
    areas: Vec<(String, Area)>,
    socket: Option<PathBuf>,
    /// Reads the session's backdrops (false: a detached frost, which
    /// paints only what it was handed).
    live: bool,
}

impl std::fmt::Debug for Frost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Frost")
            .field("settings", &self.settings)
            .field("backdrops", &self.backdrops)
            .field("subscribed", &self.link.is_some())
            .field("reduce", &self.reduce)
            .finish_non_exhaustive()
    }
}

/// Where scoot's socket is: `SCOOT_SOCKET`, else `scoot.sock` in
/// `XDG_RUNTIME_DIR`; an empty value is unset (as `scoot-ipc` reads them).
pub fn socket_path(explicit: Option<OsString>, runtime_dir: Option<OsString>) -> Option<PathBuf> {
    let non_empty = |value: &OsString| !value.is_empty();
    explicit.filter(non_empty).map(PathBuf::from).or_else(|| {
        runtime_dir
            .filter(non_empty)
            .map(|dir| PathBuf::from(dir).join("scoot.sock"))
    })
}

/// This session's scoot socket, from the environment.
fn env_socket() -> Option<PathBuf> {
    socket_path(
        std::env::var_os("SCOOT_SOCKET"),
        std::env::var_os("XDG_RUNTIME_DIR"),
    )
}

impl Frost {
    /// The app's frost, for this session's scoot and scootbg (from the
    /// environment). Subscribes to scoot's reduced-transparency setting
    /// whatever `settings` say: an app with frosting off still turns its
    /// translucent fills opaque when asked.
    pub fn new(settings: Settings) -> Self {
        Self::live(settings, env_socket(), true)
    }

    /// [`Frost::new`] without its own subscription: an app that already
    /// holds a scoot subscription asks for `accessibility` on it and hands
    /// the value over with [`Frost::set_reduce_transparency`], so the two
    /// share one connection (one fd, where two would do the same work).
    /// The backdrops and the usable areas are read as `new` reads them.
    pub fn unlinked(settings: Settings) -> Self {
        Self::live(settings, env_socket(), false)
    }

    /// A frost for the scoot at `socket`, with its own subscription when
    /// `link`.
    fn live(settings: Settings, socket: Option<PathBuf>, link: bool) -> Self {
        let mut frost = Self::detached(settings);
        if link {
            frost.link = socket.as_deref().and_then(Link::open);
        }
        frost.socket = socket;
        frost.live = true;
        frost.set_settings(settings);
        frost
    }

    /// A frost that talks to nothing: frosting reads no backdrop and the
    /// setting is off. For tests, and an app that wants no I/O.
    pub fn detached(settings: Settings) -> Self {
        Self {
            settings,
            backdrops: None,
            scratch: Scratch::default(),
            link: None,
            reduce: false,
            areas: Vec::new(),
            socket: None,
            live: false,
        }
    }

    /// A frost that paints `backdrops` (tests and the benchmarks).
    pub fn with_backdrops(settings: Settings, backdrops: Backdrops) -> Self {
        let mut frost = Self::detached(settings);
        frost.backdrops = Some(backdrops);
        frost
    }

    /// The settings now.
    pub fn settings(&self) -> Settings {
        self.settings
    }

    /// New settings (a reload): opens the backdrops when frosting turns
    /// on, drops them (and their memory) when it turns off, and re-blurs
    /// on a new radius.
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
        if !settings.frosted {
            self.backdrops = None;
            return;
        }
        match self.backdrops.as_mut() {
            Some(backdrops) => backdrops.set_sigma(settings.blur),
            None if self.live => self.backdrops = Backdrops::from_env(settings.blur),
            None => {}
        }
    }

    /// Whether the session asks for reduced transparency now.
    pub fn reduce_transparency(&self) -> bool {
        self.reduce
    }

    /// Sets the reduced-transparency state by hand (tests, and an app
    /// told another way).
    pub fn set_reduce_transparency(&mut self, reduce: bool) {
        self.reduce = reduce;
    }

    /// Whether a surface would be frosted now (on, and not reduced).
    pub fn frosting(&self) -> bool {
        self.settings.frosted && !self.reduce && self.backdrops.is_some()
    }

    /// The fds to poll for readability: the backdrop watch and the scoot
    /// subscription, each while there is one.
    pub fn fds(&self) -> impl Iterator<Item = BorrowedFd<'_>> {
        self.backdrops
            .as_ref()
            .and_then(Backdrops::fd)
            .into_iter()
            .chain(self.link.as_ref().map(|link| link.stream.as_fd()))
    }

    /// Takes what the fds have, without blocking: whether anything a
    /// surface shows changed (a backdrop, or the reduced-transparency
    /// setting), so the app repaints its surfaces.
    pub fn service(&mut self) -> bool {
        let mut changed = self.backdrops.as_mut().is_some_and(Backdrops::service);
        if let Some(link) = self.link.as_mut() {
            match link.read() {
                Ok(Some(reduce)) if reduce != self.reduce => {
                    self.reduce = reduce;
                    changed = true;
                }
                Ok(_) => {}
                // Scoot went, or refused the kind (an older scoot): the
                // setting is off from here, as it is without scoot.
                Err(Refused) => {
                    self.link = None;
                    changed |= std::mem::take(&mut self.reduce);
                }
            }
        }
        changed
    }

    /// Drops the backdrops read so far (every surface hid): the next
    /// frosted paint reads them again. The watch and the link stay.
    pub fn release(&mut self) {
        if let Some(backdrops) = self.backdrops.as_mut() {
            backdrops.release();
        }
    }

    /// Asks scoot for every output's usable area (blocking, at most
    /// [`AREA_TIMEOUT`] each way): when a surface appears and on a
    /// reload, never per frame. Without an answer the areas already known
    /// stay. Nothing is asked while frosting is off.
    pub fn refresh_area(&mut self) {
        if !self.frosting() {
            return;
        }
        if let Some(areas) = self.socket.as_deref().and_then(ask_areas) {
            self.areas = areas;
        }
    }

    /// `output`'s usable area: as scoot reported it, else the whole output
    /// as its backdrop covers it, else `None` (no backdrop to place).
    pub fn area(&mut self, output: &str) -> Option<Area> {
        if let Some((_, area)) = self.areas.iter().find(|(name, _)| name == output) {
            return Some(*area);
        }
        let picture = self.backdrops.as_mut()?.picture(output)?;
        let (width, height) = picture.logical();
        Some(Area {
            x: 0,
            y: 0,
            width,
            height,
        })
    }

    /// Lays a surface's fill down, a vertical gradient from `top` to
    /// `bottom` (equal for a solid fill) over `rect` (device pixels,
    /// corners of `radius`, anti-aliased): under reduced transparency, at
    /// full alpha; frosted, with a backdrop for `output` and the canvas's
    /// `place` on it known, over the blurred wallpaper at the tint (one
    /// pass: the tint is mixed in as the backdrop is sampled); otherwise at
    /// `flat`, the surface's own opacity, byte for byte the fill an
    /// unfrosted surface always painted. Allocates nothing after the first
    /// paint of a rectangle as wide.
    #[allow(clippy::too_many_arguments)] // One call that replaces a surface's fill.
    pub fn fill(
        &mut self,
        canvas: &mut Canvas<'_>,
        rect: Rect,
        radius: u32,
        output: Option<&str>,
        place: Option<Place>,
        flat: u8,
        (top, bottom): (Color, Color),
    ) -> Fill {
        if !self.reduce
            && self.settings.frosted
            && let (Some(output), Some(place), Some(backdrops)) =
                (output, place, self.backdrops.as_mut())
            && let Some(picture) = backdrops.picture(output)
        {
            let tint = Tint {
                top,
                bottom,
                alpha: self.settings.tint,
            };
            picture.paint_rounded(canvas, rect, radius, place, Some(tint), &mut self.scratch);
            return Fill {
                alpha: self.settings.tint,
                opaque: true,
                frosted: true,
            };
        }
        let alpha = if self.reduce { 255 } else { flat };
        canvas.fill_rounded_gradient(rect, radius, top, bottom, alpha);
        Fill {
            alpha,
            opaque: alpha == 255,
            frosted: false,
        }
    }
}

/// Which edges a layer surface is anchored to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Edges {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

/// Where a layer surface `size` logical pixels big, anchored to `edges`
/// with `margin` (top, right, bottom, left) and reserving no space, sits
/// on an output whose usable area is `area`, as `zwlr_layer_shell_v1`
/// places it: against each anchored edge less its margin, centered on an
/// axis anchored to neither or both edges of it. `scale` is the surface's
/// device pixels per logical pixel.
pub fn layer_place(
    edges: Edges,
    margin: [u32; 4],
    size: (u32, u32),
    area: Area,
    scale: f32,
) -> Place {
    let axis = |start: i32,
                extent: u32,
                near: bool,
                far: bool,
                near_margin: u32,
                far_margin: u32,
                len: u32| {
        let (start, extent, len) = (i64::from(start), i64::from(extent), i64::from(len));
        let at = match (near, far) {
            (true, false) => start + i64::from(near_margin),
            (false, true) => start + extent - len - i64::from(far_margin),
            // Centered, as the protocol places a surface stretched or
            // anchored to neither edge.
            _ => start + (extent - len) / 2,
        };
        at as f32
    };
    Place {
        x: axis(
            area.x,
            area.width,
            edges.left,
            edges.right,
            margin[3],
            margin[1],
            size.0,
        ),
        y: axis(
            area.y,
            area.height,
            edges.top,
            edges.bottom,
            margin[0],
            margin[2],
            size.1,
        ),
        scale,
    }
}

/// The longest [`Frost::refresh_area`] waits on scoot, each way.
pub const AREA_TIMEOUT: Duration = Duration::from_millis(100);
/// The longest `outputs` reply read.
const MAX_REPLY: u64 = 64 * 1024;
/// The subscription line: what `scoot-ipc` encodes a `Subscribe` to the
/// `accessibility` kind as (scoot-ipc's tests pin it).
pub const SUBSCRIBE: &str = "{\"type\":\"subscribe\",\"events\":[\"accessibility\"]}\n";
/// The longest line taken on the subscription: an event is a few dozen
/// bytes.
const MAX_LINE: usize = 4096;

/// A non-blocking connection to the scoot at `path`.
fn connect_to(path: &Path) -> Option<UnixStream> {
    let address = SocketAddrUnix::new(path).ok()?;
    let fd = socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )
    .ok()?;
    connect(&fd, &address).ok()?;
    Some(UnixStream::from(fd))
}

/// Every output's usable area from scoot's `outputs` reply.
fn ask_areas(path: &Path) -> Option<Vec<(String, Area)>> {
    let stream = connect_to(path)?;
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(AREA_TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(AREA_TIMEOUT)).ok()?;
    (&stream).write_all(b"{\"type\":\"outputs\"}\n").ok()?;
    let mut reply = String::new();
    BufReader::new((&stream).take(MAX_REPLY))
        .read_line(&mut reply)
        .ok()?;
    areas_of(&reply)
}

/// The usable areas in one `outputs` reply, relative to each output. An
/// output whose `usable` is the older scoot's all-zero sentinel is its
/// whole `rect`.
pub fn areas_of(reply: &str) -> Option<Vec<(String, Area)>> {
    let value: serde_json::Value = serde_json::from_str(reply).ok()?;
    if value["type"] != "outputs" {
        return None;
    }
    let rect = |v: &serde_json::Value| -> Option<(i64, i64, i64, i64)> {
        Some((
            v["x"].as_i64()?,
            v["y"].as_i64()?,
            v["width"].as_i64()?,
            v["height"].as_i64()?,
        ))
    };
    let mut out = Vec::new();
    for output in value["outputs"].as_array()?.iter().take(64) {
        let Some(name) = output["name"].as_str() else {
            continue;
        };
        let Some(whole) = rect(&output["rect"]) else {
            continue;
        };
        let usable = rect(&output["usable"])
            .filter(|u| u.2 > 0 && u.3 > 0)
            .unwrap_or(whole);
        let fit = |v: i64| i32::try_from(v).ok();
        let size = |v: i64| u32::try_from(v).ok().filter(|v| *v > 0);
        let (Some(x), Some(y), Some(width), Some(height)) = (
            fit(usable.0 - whole.0),
            fit(usable.1 - whole.1),
            size(usable.2),
            size(usable.3),
        ) else {
            continue;
        };
        out.push((
            name.to_owned(),
            Area {
                x,
                y,
                width,
                height,
            },
        ));
    }
    Some(out)
}

/// The subscription to scoot's `accessibility` events.
struct Link {
    stream: UnixStream,
    /// Bytes of a line not yet complete.
    pending: Vec<u8>,
}

impl Link {
    /// Connects and subscribes, without blocking: `None` without a scoot
    /// listening.
    fn open(path: &Path) -> Option<Self> {
        let stream = connect_to(path)?;
        // A few dozen bytes on a fresh socket: the buffer takes them whole.
        (&stream).write_all(SUBSCRIBE.as_bytes()).ok()?;
        Some(Self {
            stream,
            pending: Vec::with_capacity(256),
        })
    }

    /// Reads what is waiting: the last `reduce_transparency` value among
    /// the complete lines, if any. `Err` when scoot closed the connection,
    /// refused the subscription, or sent a line too long to be an event:
    /// the link is done either way.
    fn read(&mut self) -> Result<Option<bool>, Refused> {
        let mut latest = None;
        let mut chunk = [0_u8; 1024];
        loop {
            match (&self.stream).read(&mut chunk) {
                Ok(0) => return Err(Refused),
                Ok(read) => self.pending.extend_from_slice(&chunk[..read]),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return Err(Refused),
            }
            if self.pending.len() > MAX_LINE * 4 {
                return Err(Refused);
            }
        }
        while let Some(end) = self.pending.iter().position(|&b| b == b'\n') {
            let event = event_of(&self.pending[..end]);
            self.pending.drain(..=end);
            if let Some(reduce) = event? {
                latest = Some(reduce);
            }
        }
        if self.pending.len() > MAX_LINE {
            return Err(Refused);
        }
        Ok(latest)
    }
}

/// Scoot refused the subscription (an older scoot that does not know the
/// kind): the link is dropped, and the setting reads as off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused;

/// One subscription line: `Ok(Some(reduce))` for an `accessibility` event,
/// `Ok(None)` for anything else scoot may send there (the `subscribed`
/// reply), `Err` for a refusal.
pub fn event_of(line: &[u8]) -> Result<Option<bool>, Refused> {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(line) else {
        return Ok(None);
    };
    match value["type"].as_str() {
        Some("error") => Err(Refused),
        Some("accessibility") => Ok(value["reduce_transparency"].as_bool()),
        _ => Ok(None),
    }
}
