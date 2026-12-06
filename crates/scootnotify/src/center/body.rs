//! The body layer: the groups' blocks (fill, wash, lit edge; not the tile
//! halos) for a band of the body's content, painted once and copied from
//! on every frame that shows the body at another scroll.
//!
//! A scroll moves the blocks under a still chrome. Painting them again at
//! each scroll is most of a scroll frame (the wash's rounded rows above
//! all); copying their rows out of a layer painted once is a row copy.
//! Each frame is then the chrome above and below the body, and in each
//! body row the chrome left and right of the blocks' columns with the
//! layer's row between: one buffer's worth of copying, as a repaint at
//! rest already costs. The halos are painted per frame
//! ([`super::render::paint_halos`]), so the rule that hides a halo the
//! body's window would cut still holds.
//!
//! **When it is exact.** Only where the chrome under the blocks' columns
//! is the same on every body row (a solid fill: the shipped looks), so a
//! block painted at one row is the block painted at any other; a gradient,
//! a ring or a shadow corner reaching the blocks' columns makes the center
//! paint the blocks per frame instead. And only at an integer scale, where
//! a logical scroll is a whole number of device rows (at a fractional
//! scale the rounding moves a block a pixel against its rows).
//!
//! **Bounds.** The layer holds at most three bodies' worth of content and
//! at most [`BUDGET`] bytes (a memfd mapping, like the center's other
//! layers, handed back when the panel closes); a longer history keeps a
//! band around the scroll, painted again when the body leaves it.

use scootbg_mem::ShmBuffer;
use scootui::density::Scale;
use scootui::paint::Canvas;

use super::layout::{Panel, RowKind};

/// The most the layer may hold, in bytes.
pub const BUDGET: usize = 16 << 20;

/// Where the layer is copied from and to, for one chrome and one layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// Device rows per logical row.
    k: u32,
    /// The buffer's width, device pixels.
    width: u32,
    /// The body's first device row, and how many it has.
    top: u32,
    rows: u32,
    /// The blocks' columns, device pixels.
    x0: u32,
    x1: u32,
    /// The body's height and its content's (at least the body's),
    /// logical rows.
    body_h: u32,
    content_h: u32,
    /// How many logical rows the layer holds.
    band_h: u32,
}

/// The layer, kept across frames: built for a key (the chrome's and the
/// layout's), its band painted again only when the scroll leaves it.
pub struct Body<K> {
    key: Option<K>,
    geometry: Option<Geometry>,
    buffer: Option<ShmBuffer>,
    /// The logical content row the layer's first row shows.
    band: Option<u32>,
}

impl<K> Default for Body<K> {
    fn default() -> Self {
        Self {
            key: None,
            geometry: None,
            buffer: None,
            band: None,
        }
    }
}

impl<K: Copy + PartialEq> Body<K> {
    /// Whether the layer already holds `scroll` for `key`: [`Body::prepare`]
    /// would paint nothing, and [`Body::splice`] will take it.
    pub fn ready(&self, key: K, scroll: u32) -> bool {
        self.key == Some(key)
            && self
                .geometry
                .is_some_and(|g| self.band.is_some_and(|band| covers(&g, band, scroll)))
    }

    /// Readies the layer to show `scroll`: works its geometry out again
    /// for a new `key`, and paints a band around `scroll` (through
    /// `paint`, given the layer's canvas, already holding the chrome's
    /// body row, and the band's first logical row) when the layer does
    /// not hold it. Whether [`Body::splice`] can then put it under a
    /// frame at `scroll`; false where the layer is not exact (see the
    /// module docs) or cannot be had.
    #[allow(clippy::too_many_arguments)] // The layer's inputs, each once.
    pub fn prepare(
        &mut self,
        key: K,
        chrome: &[u8],
        dims: (u32, u32),
        scale: Scale,
        panel: &Panel,
        flat: bool,
        scroll: u32,
        paint: impl FnOnce(&mut Canvas<'_>, u32),
    ) -> bool {
        if self.key != Some(key) {
            self.key = Some(key);
            self.band = None;
            self.geometry = geometry(chrome, dims, scale, panel, flat);
        }
        let Some(g) = self.geometry else {
            return false;
        };
        if self.band.is_some_and(|band| covers(&g, band, scroll)) {
            return true;
        }
        self.band = None;
        let band = band_for(&g, scroll);
        let device_rows = g.band_h * g.k;
        let len = g.width as usize * device_rows as usize * 4;
        if self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.pixels().len() != len)
        {
            self.buffer = ShmBuffer::with_name(g.width, device_rows, c"scootnotify-body")
                .ok()
                .map(|mut buffer| {
                    buffer.close_fd();
                    buffer
                });
        }
        let Some(buffer) = self.buffer.as_mut() else {
            return false;
        };
        let stride = g.width as usize * 4;
        let start = g.top as usize * stride;
        let Some(row) = chrome.get(start..start + stride) else {
            return false;
        };
        for to in buffer.pixels_mut().chunks_exact_mut(stride) {
            to.copy_from_slice(row);
        }
        let Some(mut canvas) = Canvas::new(buffer.pixels_mut(), g.width, device_rows) else {
            return false;
        };
        paint(&mut canvas, band);
        self.band = Some(band);
        covers(&g, band, scroll)
    }

    /// Writes the frame's base at `scroll` into `to`: `chrome` everywhere
    /// but the blocks' columns of the body's rows, which come from the
    /// layer, except the body rows in `holes` (window rows, first and end:
    /// [`super::render::cut_rows`]), which are the chrome's too. False (and `to` untouched) unless [`Body::prepare`] readied
    /// the layer for `scroll` and `chrome` and `to` are the buffer's size.
    pub fn splice(
        &self,
        scroll: u32,
        chrome: &[u8],
        to: &mut [u8],
        holes: &[Option<(u32, u32)>; 2],
    ) -> bool {
        let (Some(g), Some(band), Some(buffer)) = (self.geometry, self.band, self.buffer.as_ref())
        else {
            return false;
        };
        let stride = g.width as usize * 4;
        if !covers(&g, band, scroll)
            || chrome.len() != to.len()
            || !chrome.len().is_multiple_of(stride)
        {
            return false;
        }
        let (top, rows) = (g.top as usize, g.rows as usize);
        let (x0, x1) = (g.x0 as usize * 4, g.x1 as usize * 4);
        let first = ((scroll - band) * g.k) as usize;
        let layer = buffer.pixels();
        if chrome.len() < (top + rows) * stride || layer.len() < (first + rows) * stride {
            return false;
        }
        to[..top * stride].copy_from_slice(&chrome[..top * stride]);
        for row in 0..rows {
            let at = (top + row) * stride;
            let from = (first + row) * stride;
            let (to, chrome) = (&mut to[at..at + stride], &chrome[at..at + stride]);
            let hole = holes
                .iter()
                .flatten()
                .any(|(first, end)| (*first..*end).contains(&(row as u32)));
            if hole {
                to.copy_from_slice(chrome);
                continue;
            }
            to[..x0].copy_from_slice(&chrome[..x0]);
            to[x0..x1].copy_from_slice(&layer[from + x0..from + x1]);
            to[x1..].copy_from_slice(&chrome[x1..]);
        }
        let end = (top + rows) * stride;
        to[end..].copy_from_slice(&chrome[end..]);
        true
    }
}

/// Whether `look`'s panel fill is the same color on every row (or blends,
/// translucent, over what is under it): what keeps a block's colors the
/// same at every scroll. A gradient's rows are not.
pub fn flat(look: &crate::look::Look) -> bool {
    let (top, bottom) = look.fill_stops();
    look.opacity < 1.0 || top == bottom
}

/// Device rows per logical row at `scale`, when that is a whole number.
fn whole_scale(scale: Scale) -> Option<u32> {
    match scale {
        Scale::Integer(k) => Some(k),
        Scale::Fractional(n) if n % 120 == 0 => Some(n / 120),
        Scale::Fractional(_) => None,
    }
    .filter(|k| *k > 0)
}

/// The layer's geometry for `panel` over `chrome`, or none where it would
/// not be exact or does not fit (see the module docs).
pub(crate) fn geometry(
    chrome: &[u8],
    (width, height): (u32, u32),
    scale: Scale,
    panel: &Panel,
    flat: bool,
) -> Option<Geometry> {
    if !flat {
        return None;
    }
    let k = whole_scale(scale)?;
    let block = panel.rows.iter().find_map(|row| match &row.kind {
        RowKind::Group(group) => Some(group.block),
        _ => None,
    })?;
    let x0 = block.x.checked_mul(k)?.min(width);
    let x1 = block.x.checked_add(block.width)?.checked_mul(k)?.min(width);
    let top = panel.body.y.checked_mul(k)?;
    let rows = panel.body.height.checked_mul(k)?;
    if x0 >= x1 || rows == 0 || top.checked_add(rows)? > height {
        return None;
    }
    let stride = width as usize * 4;
    if chrome.len() != stride * height as usize {
        return None;
    }
    // The chrome under the blocks' columns, the same on every body row.
    let span = |row: u32| {
        let at = row as usize * stride;
        &chrome[at + x0 as usize * 4..at + x1 as usize * 4]
    };
    let first = span(top);
    if !(top + 1..top + rows).all(|row| span(row) == first) {
        return None;
    }
    let body_h = panel.body.height;
    let content_h = panel.content_h.max(body_h);
    let budget = u32::try_from(BUDGET / stride / k as usize).unwrap_or(u32::MAX);
    let band_h = content_h.min(body_h.saturating_mul(3)).min(budget);
    if band_h < body_h {
        return None;
    }
    Some(Geometry {
        k,
        width,
        top,
        rows,
        x0,
        x1,
        body_h,
        content_h,
        band_h,
    })
}

/// Whether a band from logical row `band` holds the body at `scroll`.
fn covers(g: &Geometry, band: u32, scroll: u32) -> bool {
    scroll >= band
        && u64::from(scroll) + u64::from(g.body_h) <= u64::from(band) + u64::from(g.band_h)
}

/// The band to paint for `scroll`: centered on the body, inside the
/// content.
fn band_for(g: &Geometry, scroll: u32) -> u32 {
    let spare = g.band_h - g.body_h;
    let last = g.content_h - g.band_h;
    scroll.saturating_sub(spare / 2).min(last)
}

#[cfg(test)]
mod tests;
