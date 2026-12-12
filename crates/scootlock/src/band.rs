//! The bands: the only parts of a lock screen that ever change after its
//! first frame, painted on their own.
//!
//! A lock surface's own buffer is the **frame**: the baked backdrop, the
//! whole output, drawn once and never written again once the compositor
//! has it. Over it sit two bands, one subsurface each: the clock's box
//! and the card's box (from [`Layout`], rounded out to the scale), each
//! with two buffers of its own size only. A repaint restores a region of
//! a band from the frame's pristine pixels (read, never written: the
//! compositor may be reading them too) and paints it again. Where the two
//! boxes would meet, one band holds both ([`split`]).
//!
//! The compositor may still hold the band buffer drawn last, so each band
//! buffer keeps a [`Ledger`] entry of what it has missed since it was
//! last drawn into: a keystroke paints the card into the buffer it is
//! given, and the other buffer owes the card until its own next turn.
//!
//! Everything here is plain memory, no Wayland: `lock/output.rs` owns the
//! surfaces and buffers and calls [`paint`] with them. Nothing here
//! allocates.

#[cfg(test)]
mod tests;

use scootui::entry::{Avatar, SecretBuf, SecretStore};
use scootui::paint::Canvas;
use scootui::text::Text;

use crate::clock::ClockText;
use crate::layout::{Layout, Rect};
use crate::look::Look;
use crate::view::{self, CardContent, Inks, Kit};

/// What a band buffer must repaint: the clock's region, the card's
/// region, or (`full`) the whole band from the frame first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Repaint {
    pub clock: bool,
    pub card: bool,
}

impl Repaint {
    pub fn union(self, other: Repaint) -> Repaint {
        Repaint {
            clock: self.clock || other.clock,
            card: self.card || other.card,
        }
    }
}

/// What one band buffer owes when it is next drawn into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owed {
    /// A buffer never drawn into at this band (new, or the band was
    /// rebuilt): restore all of it, paint everything.
    Everything,
    /// Only these regions changed since this buffer was last drawn.
    Regions(Repaint),
}

impl Owed {
    /// Whether a band holding the card repaints it: the field's motion
    /// moves on only for a frame that does.
    pub fn paints_card(self) -> bool {
        match self {
            Self::Everything => true,
            Self::Regions(repaint) => repaint.card,
        }
    }
}

/// What each band buffer has missed, by its `wl_buffer` protocol id. The
/// band has two buffers; a buffer not in here owes everything.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ledger {
    entries: [(u32, Repaint); 2],
}

impl Ledger {
    /// Forget every buffer: each owes everything (the band was rebuilt).
    pub fn reset(&mut self) {
        *self = Ledger::default();
    }

    /// Buffer `id` is about to be drawn with this frame's `repaint`:
    /// every other buffer now misses `repaint` too, and this one owes
    /// `repaint` plus what it had missed (everything, if it is new).
    pub fn owed_by(&mut self, id: u32, repaint: Repaint) -> Owed {
        for (known, missed) in &mut self.entries {
            if *known != 0 && *known != id {
                *missed = missed.union(repaint);
            }
        }
        if id == 0 {
            return Owed::Everything;
        }
        if let Some((_, missed)) = self.entries.iter_mut().find(|(known, _)| *known == id) {
            return Owed::Regions(std::mem::take(missed).union(repaint));
        }
        // New: it takes the place of an entry no live buffer has (the
        // band holds two; a rebuild resets the table, so both entries
        // name live buffers only within one band).
        let at = self
            .entries
            .iter()
            .position(|(known, _)| *known == 0)
            .unwrap_or(0);
        if let Some(entry) = self.entries.get_mut(at) {
            *entry = (id, Repaint::default());
        }
        Owed::Everything
    }
}

/// One band: where it sits on the frame (device px) and which regions
/// it holds. An empty `rect` is no band.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Band {
    pub rect: Rect,
    pub holds: Repaint,
}

impl Band {
    /// What of `repaint` this band must draw.
    pub fn owes(self, repaint: Repaint) -> Repaint {
        Repaint {
            clock: repaint.clock && self.holds.clock,
            card: repaint.card && self.holds.card,
        }
    }
}

/// The bands of an output `width` x `height` device px at `scale`: the
/// clock's and the card's, each its region rounded out to whole logical
/// px (a subsurface sits at a logical position); or, where those two
/// boxes would meet, one band holding both and an empty second. A region
/// with nothing in it gets no band.
pub fn split(layout: &Layout, scale: u32, width: u32, height: u32) -> [Band; 2] {
    let clock = layout.clock.align_out(scale, width, height);
    let card = layout
        .card
        .map(|c| c.rect)
        .unwrap_or_default()
        .align_out(scale, width, height);
    if !clock.is_empty() && !card.is_empty() && !view::intersect(clock, card).is_empty() {
        return [
            Band {
                rect: clock.union(card),
                holds: Repaint {
                    clock: true,
                    card: true,
                },
            },
            Band::default(),
        ];
    }
    let band = |rect: Rect, holds: Repaint| Band {
        rect,
        holds: if rect.is_empty() {
            Repaint::default()
        } else {
            holds
        },
    };
    [
        band(
            clock,
            Repaint {
                clock: true,
                card: false,
            },
        ),
        band(
            card,
            Repaint {
                clock: false,
                card: true,
            },
        ),
    ]
}

/// Copy `region` (band-local) of the band from the frame: `frame` is the
/// whole output, `frame_width` px wide; `band` is where the band sits in
/// it; `pixels` the band's buffer, `band.w` px wide. Clipped to both;
/// allocates nothing.
pub fn restore(pixels: &mut [u8], band: Rect, frame: &[u8], frame_width: u32, region: Rect) {
    let region = view::intersect(
        region,
        Rect {
            x: 0,
            y: 0,
            w: band.w,
            h: band.h,
        },
    );
    if region.is_empty() {
        return;
    }
    let frame_stride = frame_width as usize * 4;
    let band_stride = band.w as usize * 4;
    let run = region.w as usize * 4;
    for y in region.y..region.bottom() {
        let src = (band.y + y) as usize * frame_stride + (band.x + region.x) as usize * 4;
        let dst = y as usize * band_stride + region.x as usize * 4;
        if let (Some(s), Some(d)) = (frame.get(src..src + run), pixels.get_mut(dst..dst + run)) {
            d.copy_from_slice(s);
        }
    }
}

/// What a band paint draws from.
pub struct Scene<'a, 'c, S: SecretStore = SecretBuf> {
    pub look: &'a Look,
    /// The layout in this band's coordinates ([`Layout::within`]).
    pub layout: &'a Layout,
    pub clock: &'a ClockText,
    pub inks: Inks,
    /// The card, its painters and the user's avatar (prepared for the
    /// kit's diameter), on the output that shows it.
    pub card: Option<(&'a CardContent<'c, S>, &'a Kit, &'a Avatar)>,
}

/// Bring a band buffer up to date: restore what it owes from the frame
/// and paint it again (the clock, then the card where it is shown), only
/// the regions `band` holds. Returns the band-local box it changed, for
/// the buffer's damage.
pub fn paint<S: SecretStore>(
    pixels: &mut [u8],
    band: Band,
    frame: &[u8],
    frame_width: u32,
    owed: Owed,
    text: Option<&mut Text>,
    scene: &Scene<'_, '_, S>,
) -> Rect {
    let rect = band.rect;
    let whole = Rect {
        x: 0,
        y: 0,
        w: rect.w,
        h: rect.h,
    };
    let layout = scene.layout;
    let card_rect = layout.card.map(|c| c.rect).unwrap_or_default();
    let mut todo = band.owes(match owed {
        Owed::Everything => Repaint {
            clock: true,
            card: true,
        },
        Owed::Regions(r) => r,
    });
    // Restoring either region wipes whatever of the other it overlaps,
    // so where one band holds both and they meet (no look does so today)
    // both are repainted.
    if band.holds.clock
        && band.holds.card
        && (todo.clock || todo.card)
        && !view::intersect(layout.clock, card_rect).is_empty()
    {
        todo = band.holds;
    }
    let mut damage = Rect::default();
    if owed == Owed::Everything {
        restore(pixels, rect, frame, frame_width, whole);
        damage = whole;
    } else {
        if todo.clock {
            restore(pixels, rect, frame, frame_width, layout.clock);
        }
        if todo.card {
            restore(pixels, rect, frame, frame_width, card_rect);
        }
    }
    let Some(mut canvas) = Canvas::new(pixels, rect.w, rect.h) else {
        return Rect::default();
    };
    let mut text = text;
    if todo.clock {
        view::paint_clock(
            &mut canvas,
            text.as_deref_mut(),
            scene.look,
            layout,
            scene.clock,
            scene.inks,
        );
        damage = damage.union(layout.clock);
    }
    if todo.card {
        if let (Some(placed), Some((content, kit, avatar))) = (layout.card, scene.card) {
            view::paint_card(&mut canvas, text, scene.look, &placed, content, kit, avatar);
        }
        damage = damage.union(card_rect);
    }
    damage.clip(rect.w, rect.h)
}
