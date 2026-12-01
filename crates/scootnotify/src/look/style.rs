//! Card styles and typography: the accent marker, the pill outline and the
//! summary's weight and spacing. The per-app accent color is the desktop's
//! shared one, [`scootui::app_color`].
//!
//! Sizes are logical pixels, like every other length in the stack. The popup
//! draws them at the compositor's scale (`view::dev`): a 3 px stripe is 3
//! device pixels at 1x and 6 at 2x.
//!
//! Everything here is read once with the look and applied at layout, never
//! per frame.

/// The pill's corner radius, in logical pixels, before the card cuts it
/// back to half its own height (`effective_radius`). A card at most
/// twice this tall is a true pill; a taller one keeps these round ends
/// rather than growing a corner so wide the text runs out of the shape.
pub const PILL_RADIUS: u32 = 36;
/// The extra room, in logical pixels, a pill keeps between its curved
/// ends and the content (text, progress bar, buttons) on each side.
pub const PILL_INSET: u32 = 8;
/// The default summary weight: semibold (600), drawn in the family's
/// semibold face (a `SemiBold` file, or a variable font instanced there),
/// else the nearest heavier one. 600 rather than a weight between: a
/// family's static files and the design lab's web fonts all have it, so
/// every install draws the same face.
pub const DEFAULT_TITLE_WEIGHT: u16 = 600;
/// The accent marker's stripe, in logical pixels.
pub const STRIPE_PX: u32 = 3;
/// The dot's diameter, in logical pixels.
pub const DOT_PX: u32 = 8;
/// The gap between the dot and the app name, in logical pixels.
pub const DOT_GAP: u32 = 6;
/// The contrast text on an app accent reaches (WCAG AA, normal text): the
/// shared app color's bar, re-exported for the card's own ink checks.
pub use scootui::app_color::ACCENT_CONTRAST;

/// The accent marker on a card (`card.mark`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardMark {
    /// No marker: the default.
    #[default]
    None,
    /// A [`STRIPE_PX`] bar down the leading edge, inside the border.
    Stripe,
    /// A dot before the app name on the meta line.
    Dot,
    /// The tile every card's header already has: accepted so older looks
    /// keep validating, and draws nothing more.
    Badge,
}

impl CardMark {
    /// The marker a `card.mark` value names, if it names one.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "stripe" => Some(Self::Stripe),
            "dot" => Some(Self::Dot),
            "badge" => Some(Self::Badge),
            _ => None,
        }
    }
}

/// The card's outline (`card.shape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardShape {
    /// The config file's `radius`, else the look's: the default.
    #[default]
    Rounded,
    /// Ends rounded to half the card's height ([`PILL_RADIUS`] at most).
    Pill,
}

impl CardShape {
    /// The shape a `card.shape` value names, if it names one.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "rounded" => Some(Self::Rounded),
            "pill" => Some(Self::Pill),
            _ => None,
        }
    }
}

/// The face the summary draws in at `title.weight`: that weight, which the
/// text draws in the family's nearest face (CSS's rule: a missing 550 is
/// the semibold, else the bold; a missing 300 is the regular).
pub fn title_face(weight: u16) -> scootui::text::Face {
    scootui::text::Face::weight(weight)
}

/// How many times the summary is struck, 1 px apart, when the family has
/// no face heavier than regular: `title.weight` 100 to 500 is one, 501 to
/// 700 two (a synthetic bold), 701 to 900 three. A real face heavier than
/// regular is the first strikes' worth: as heavy as asked, it is struck
/// once; lighter than asked (a 900 drawn in the bold face), once less
/// than this. See `view::render::strikes`.
pub fn title_strikes(weight: u16) -> u8 {
    match weight {
        0..=500 => 1,
        501..=700 => 2,
        _ => 3,
    }
}

#[cfg(test)]
mod tests;
