//! Semantic color tokens, and how a module's state [`Class`] maps onto
//! them. A module names a class, never a color, so a theme source (the
//! config file's `[colors]`, a Stylix one) stays in control of every color
//! the bar draws.
//!
//! `--background` and `--foreground` are flags too; the other tokens are
//! the file's alone. The defaults are Catppuccin Mocha's base, text,
//! yellow, overlay and red.

use crate::class::Class;
use crate::color::Color;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// The bar.
    pub background: Color,
    /// Text in the `normal` class.
    pub foreground: Color,
    /// The `warn` class, and a highlight (the active workspace, later).
    pub accent: Color,
    /// A module with a binding, while the pointer is over it (and the
    /// workspaces pill then): the `accent` value unless the config sets
    /// its own, so the tint is the old one by default.
    pub hover: Color,
    /// The `muted` class.
    pub dim: Color,
    /// The `urgent` class.
    pub urgent: Color,
    /// The state ladder a look opted into (`[state]`): the tints of a
    /// hovered, pressed and selected row, the frame's hairline and the
    /// lit top edge, each a color at an alpha blended over what the popup
    /// drew. `None` (every look that does not opt in, and every flag-only
    /// configuration) paints exactly as before: a `dim` frame and a `dim`
    /// hover fill, no lit edge.
    pub state: Option<StateColors>,
}

/// One step of the state ladder: a color at an alpha, blended over
/// whatever the popup already drew there (its fill, a gradient's row, a
/// translucent surface) at paint time. Alpha 255 is a plain opaque paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tint {
    pub color: Color,
    pub alpha: u8,
}

impl Tint {
    /// An opaque tint: `color` itself.
    pub const fn opaque(color: Color) -> Self {
        Self { color, alpha: 255 }
    }

    /// Parses `#rrggbb` (opaque) or `#rrggbbaa` (the last pair the alpha,
    /// `00` transparent to `ff` opaque), hex digits in either case,
    /// strictly: nothing else, no surrounding whitespace.
    pub fn parse(text: &str) -> Result<Self, TintError> {
        if text.len() == 9 && text.is_char_boundary(7) {
            let color = Color::parse(&text[..7]).map_err(|_| TintError)?;
            let alpha = Color::parse(&format!("#{}0000", &text[7..])).map_err(|_| TintError)?;
            return Ok(Self {
                color,
                alpha: alpha.r,
            });
        }
        Color::parse(text).map(Self::opaque).map_err(|_| TintError)
    }
}

/// Why a string is not a tint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TintError;

impl std::fmt::Display for TintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "a state color is '#' and six hex digits, or eight with an alpha last, \"#rrggbb\" or \"#rrggbbaa\" (such as \"#cdd6f414\")"
        )
    }
}

/// `#rrggbbaa`, lowercase (`#rrggbb` when opaque).
impl std::fmt::Display for Tint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.alpha == 255 {
            write!(f, "{}", self.color)
        } else {
            write!(f, "{}{:02x}", self.color, self.alpha)
        }
    }
}

/// The fills and edges of the state ladder: every state is a color at an
/// alpha, blended over the pixels the popup drew, so a hovered row lifts
/// whatever it sits on (a solid fill, a gradient row, a translucent
/// surface) and nothing has to know the surface in advance. The defaults
/// ([`StateColors::ladder`]) are the foreground at 8 % (hover), 22 %
/// (pressed) and 18 % (selected), a hairline of the foreground at 10 %,
/// and a lit edge of white at 6 %.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateColors {
    /// A hovered (or keyboard-cursor) row.
    pub hover: Tint,
    /// A row with a press armed on it, pointer still over it.
    pub pressed: Tint,
    /// The current choice of a list.
    pub selected: Tint,
    /// The one-pixel frame around a popup or tooltip.
    pub hairline: Tint,
    /// The one-pixel lit edge inside the frame's top.
    pub highlight: Tint,
}

impl StateColors {
    /// The default ladder steps, out of 255: the look format's
    /// `0.08`, `0.22`, `0.18`, `0.10` and `0.06`, rounded the way
    /// `scoot-look` rounds them (`(alpha × 255).round()`).
    pub const HOVER: u8 = 20;
    pub const PRESSED: u8 = 56;
    pub const SELECTED: u8 = 46;
    pub const HAIRLINE: u8 = 26;
    pub const HIGHLIGHT: u8 = 15;

    /// The default ladder: `foreground` at each state step, and white at
    /// the highlight step. What a configuration that sets only some state
    /// colors gets for the others.
    pub fn ladder(foreground: Color) -> Self {
        const WHITE: Color = Color {
            r: 255,
            g: 255,
            b: 255,
        };
        let at = |color, alpha| Tint { color, alpha };
        Self {
            hover: at(foreground, Self::HOVER),
            pressed: at(foreground, Self::PRESSED),
            selected: at(foreground, Self::SELECTED),
            hairline: at(foreground, Self::HAIRLINE),
            highlight: at(WHITE, Self::HIGHLIGHT),
        }
    }
}

pub const DEFAULT_BACKGROUND: Color = Color {
    r: 0x1e,
    g: 0x1e,
    b: 0x2e,
};
pub const DEFAULT_FOREGROUND: Color = Color {
    r: 0xcd,
    g: 0xd6,
    b: 0xf4,
};

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: DEFAULT_BACKGROUND,
            foreground: DEFAULT_FOREGROUND,
            accent: Color {
                r: 0xf9,
                g: 0xe2,
                b: 0xaf,
            },
            hover: Color {
                r: 0xf9,
                g: 0xe2,
                b: 0xaf,
            },
            dim: Color {
                r: 0x6c,
                g: 0x70,
                b: 0x86,
            },
            urgent: Color {
                r: 0xf3,
                g: 0x8b,
                b: 0xa8,
            },
            state: None,
        }
    }
}

impl Theme {
    /// The color a view in `class` is drawn in.
    pub fn class(&self, class: Class) -> Color {
        match class {
            Class::Normal => self.foreground,
            Class::Warn => self.accent,
            Class::Urgent => self.urgent,
            Class::Muted => self.dim,
        }
    }

    /// How a match highlight reads on the selected row (the `accent`
    /// fill): `hover` ink is only legible on some looks (ginger-night's
    /// `#FFB14B` on `#E57F29` is 1.6:1), so the row resolves its own ink
    /// from the measured contrast, always at least 3:1:
    ///
    /// - `hover` itself when it contrasts with the fill (a readable
    ///   `--match-color` or look keeps meaning what its name says on
    ///   both rows);
    /// - else the inverted chip (the row's own text ink as the chip,
    ///   `accent` as its text: the same pair the selected row already
    ///   draws, whose ratio the look pipeline gates);
    /// - else plain black or white ink, whichever contrasts (one always
    ///   reaches 4.6:1, so a hostile look degrades to legible, never to
    ///   a smear).
    pub fn match_on_selection(&self) -> SelectedMatch {
        const MIN: f64 = 3.0;
        if self.hover.contrast_ratio(self.accent) >= MIN {
            return SelectedMatch::Ink(self.hover);
        }
        if self.background.contrast_ratio(self.accent) >= MIN {
            return SelectedMatch::Inverted;
        }
        const BLACK: Color = Color { r: 0, g: 0, b: 0 };
        const WHITE: Color = Color {
            r: 255,
            g: 255,
            b: 255,
        };
        if WHITE.contrast_ratio(self.accent) >= BLACK.contrast_ratio(self.accent) {
            SelectedMatch::Ink(WHITE)
        } else {
            SelectedMatch::Ink(BLACK)
        }
    }
}

/// How [`Theme::match_on_selection`] draws one matched span on the
/// selected row: `Ink` overdraws the span in that color on the `accent`
/// fill; `Inverted` fills the span's box with the row's text ink
/// (`background`) and draws the span in `accent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectedMatch {
    Ink(Color),
    Inverted,
}
