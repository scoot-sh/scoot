//! What a card, the deck's sheets, the pill and the center's panel are
//! filled over: the frosted backdrop where the look asks for it
//! (`scootui::frost`), else the flat fill at the cards' opacity, else,
//! under scoot's reduced transparency, an opaque fill.
//!
//! An [`Under`] carries the app's [`Frost`] with where the surface sits:
//! the output it is on and its top-left corner there. Each fill asks it
//! once ([`Under::fill`]), and paints its own fill at the alpha it answers.
//! A test, or a surface whose output or place is not known yet, passes
//! [`Under::flat`]: nothing behind, the flat fill, exactly what the cards
//! painted before frosted backdrops.

use scootui::backdrop::Place;
use scootui::color::Color;
use scootui::frost::{Frost, Settings};
use scootui::paint::Canvas;

use super::dev::Dev;
use super::layout::Rect;
use super::render::region;

/// The frost, and where the surface being painted sits.
pub struct Under<'a> {
    frost: &'a mut Frost,
    output: Option<&'a str>,
    /// The surface's top-left corner on its output, in logical pixels, and
    /// its scale.
    surface: Option<Place>,
    /// Whether every fill so far came out opaque.
    opaque: bool,
}

impl<'a> Under<'a> {
    /// Fills over `frost`'s backdrop on `output`, for a surface whose
    /// top-left corner sits at `surface` there.
    pub fn new(frost: &'a mut Frost, output: Option<&'a str>, surface: Option<Place>) -> Self {
        Self {
            frost,
            output,
            surface,
            opaque: true,
        }
    }

    /// The same frost for a canvas that starts `rows` device rows down the
    /// surface ([`Canvas::below`]).
    pub fn below(&mut self, rows: u32) -> Under<'_> {
        Under {
            frost: &mut *self.frost,
            output: self.output,
            surface: self.surface.map(|place| Place {
                y: place.y + rows as f32 / place.scale,
                ..place
            }),
            opaque: true,
        }
    }

    /// Whether every fill laid down so far was opaque (a backdrop under
    /// it, or an opaque fill): the surface may then say so.
    pub fn opaque(&self) -> bool {
        self.opaque
    }

    /// Fills `rect` (device pixels in the canvas `dev` maps to, corners of
    /// `radius` device pixels) with the vertical gradient `stops` (equal
    /// for a solid fill): over the frosted backdrop at the tint, or flat at
    /// `opacity` (0 to 1), or opaque under reduced transparency
    /// (`scootui::frost::Frost::fill`). Returns the alpha it went on at.
    pub fn fill(
        &mut self,
        canvas: &mut Canvas<'_>,
        rect: Rect,
        radius: u32,
        dev: Dev,
        opacity: f32,
        stops: (Color, Color),
    ) -> u8 {
        let flat = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        let place = self.surface.map(|surface| {
            let (x, y) = dev.canvas_origin();
            Place {
                x: surface.x + x,
                y: surface.y + y,
                scale: surface.scale,
            }
        });
        let fill = self.frost.fill(
            canvas,
            region(rect),
            radius,
            self.output,
            place,
            flat,
            stops,
        );
        self.opaque &= fill.opaque;
        fill.alpha
    }
}

/// A frost that is off and talks to nothing, for an [`Under`] with nothing
/// behind it: [`Under::flat`].
pub struct Flat(Frost);

impl Default for Flat {
    fn default() -> Self {
        Self(Frost::detached(Settings::OFF))
    }
}

impl Flat {
    /// An [`Under`] that lays nothing down: the flat fill at the opacity.
    pub fn under(&mut self) -> Under<'_> {
        Under::new(&mut self.0, None, None)
    }
}

#[cfg(test)]
mod tests;
