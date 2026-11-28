//! The state ladder (`[state]`): every interactive state, the hairline and
//! the lit top edge are a color role at an alpha, never a new hand-picked
//! color.
//!
//! A look opts in by writing a `[state]` table (an empty one takes every
//! default). Each key is `{ role, alpha }`: `role` is `foreground`,
//! `accent`, `white` or `black` (default `foreground`; `white` for
//! `highlight`), `alpha` 0.0 to 1.0. The ladder resolves to plain
//! `#rrggbb` once, here, against the surface each element sits on, so an
//! app paints the same plain fills it always did and computes nothing per
//! frame. A look without `[state]` resolves to `None` and renders exactly
//! the fragments it did before the table existed.

use serde::Deserialize;

use crate::grammar::GrammarError;
use crate::resolved::Palette;

/// The defaults: Omarchy's control ladder (hover 0.08, selected 0.18,
/// pressed 0.22), a hairline at 10 % (Linear and Cursor draw theirs at 5 to
/// 15 %) and a lit edge of white at 6 %.
pub const DEFAULT_HOVER: f64 = 0.08;
pub const DEFAULT_PRESSED: f64 = 0.22;
pub const DEFAULT_SELECTED: f64 = 0.18;
pub const DEFAULT_HAIRLINE: f64 = 0.10;
pub const DEFAULT_HIGHLIGHT: f64 = 0.06;

/// The color a ladder step tints toward.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Foreground,
    Accent,
    White,
    Black,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Foreground => "foreground",
            Role::Accent => "accent",
            Role::White => "white",
            Role::Black => "black",
        }
    }

    /// The role's `#rrggbb` in `palette`.
    fn hex(self, palette: &Palette) -> &str {
        match self {
            Role::Foreground => &palette.foreground,
            Role::Accent => &palette.accent,
            Role::White => "#ffffff",
            Role::Black => "#000000",
        }
    }
}

/// One `[state]` key as written: `{ role = "...", alpha = 0.08 }`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(
    deny_unknown_fields,
    expecting = "an inline table such as { role = \"foreground\", alpha = 0.08 }"
)]
pub struct RawStep {
    #[serde(default)]
    pub role: Option<Role>,
    pub alpha: f64,
}

/// The `[state]` table as one `look.toml` writes it: every key optional,
/// so a child under `extends` writes only what it changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawState {
    #[serde(default)]
    pub hover: Option<RawStep>,
    #[serde(default)]
    pub pressed: Option<RawStep>,
    #[serde(default)]
    pub selected: Option<RawStep>,
    #[serde(default)]
    pub hairline: Option<RawStep>,
    #[serde(default)]
    pub highlight: Option<RawStep>,
}

impl RawState {
    /// The keys by name, in the order they are documented and rendered.
    fn steps(&self) -> [(&'static str, Option<RawStep>); 5] {
        [
            ("hover", self.hover),
            ("pressed", self.pressed),
            ("selected", self.selected),
            ("hairline", self.hairline),
            ("highlight", self.highlight),
        ]
    }

    /// Layers `child` over this table, key by key: a key the child sets
    /// replaces the base's whole `{ role, alpha }`.
    pub(crate) fn layer(&mut self, child: &RawState) {
        let pick = |base: &mut Option<RawStep>, over: Option<RawStep>| {
            if over.is_some() {
                *base = over;
            }
        };
        pick(&mut self.hover, child.hover);
        pick(&mut self.pressed, child.pressed);
        pick(&mut self.selected, child.selected);
        pick(&mut self.hairline, child.hairline);
        pick(&mut self.highlight, child.highlight);
    }

    /// Every default applied.
    pub(crate) fn finish(&self) -> State {
        let step = |raw: Option<RawStep>, role: Role, alpha: f64| match raw {
            Some(raw) => Step {
                role: raw.role.unwrap_or(role),
                alpha: raw.alpha,
            },
            None => Step { role, alpha },
        };
        State {
            hover: step(self.hover, Role::Foreground, DEFAULT_HOVER),
            pressed: step(self.pressed, Role::Foreground, DEFAULT_PRESSED),
            selected: step(self.selected, Role::Foreground, DEFAULT_SELECTED),
            hairline: step(self.hairline, Role::Foreground, DEFAULT_HAIRLINE),
            highlight: step(self.highlight, Role::White, DEFAULT_HIGHLIGHT),
        }
    }
}

/// `[state]` values the grammar refuses: an alpha outside 0.0 to 1.0
/// (NaN included).
pub(crate) fn validate(state: &RawState, errors: &mut Vec<GrammarError>) {
    for (key, step) in state.steps() {
        if let Some(step) = step
            && !(0.0..=1.0).contains(&step.alpha)
        {
            errors.push(GrammarError::new(
                format!("state.{key}.alpha"),
                "must be 0.0 to 1.0",
            ));
        }
    }
}

/// One resolved step: a role at an alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub role: Role,
    pub alpha: f64,
}

impl Step {
    /// The step over `surface` (`#rrggbb`): the role's color moved
    /// `alpha` of the way from the surface, as `scootui::color::Color::mix`
    /// does with `(alpha × 255).round()` out of 255. `None` if a color is
    /// not `#rrggbb` (a hand-built look; the schema refuses it before).
    pub fn over(self, palette: &Palette, surface: &str) -> Option<String> {
        let toward = alpha_byte(self.alpha)?;
        mix(surface, self.role.hex(palette), toward)
    }
}

/// A look's whole ladder, defaults applied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    pub hover: Step,
    pub pressed: Step,
    pub selected: Step,
    pub hairline: Step,
    pub highlight: Step,
}

/// The ladder as colors, for one surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateColors {
    pub hover: String,
    pub pressed: String,
    pub selected: String,
    pub hairline: String,
    pub highlight: String,
}

impl State {
    /// Every step over `surface`, except `highlight`, over `top`: the
    /// first row of the fill the lit edge is drawn on, which a gradient
    /// fill lightens. `None` for a color that is not `#rrggbb` or an alpha
    /// outside 0.0 to 1.0 (a hand-built look; the schema refuses both).
    pub fn colors(&self, palette: &Palette, surface: &str, top: &str) -> Option<StateColors> {
        Some(StateColors {
            hover: self.hover.over(palette, surface)?,
            pressed: self.pressed.over(palette, surface)?,
            selected: self.selected.over(palette, surface)?,
            hairline: self.hairline.over(palette, surface)?,
            highlight: self.highlight.over(palette, top)?,
        })
    }
}

/// An alpha (0.0 to 1.0) out of 255, rounded half away from zero.
fn alpha_byte(alpha: f64) -> Option<u8> {
    (0.0..=1.0)
        .contains(&alpha)
        .then(|| (alpha * 255.0).round() as u8)
}

/// `#rrggbb` as its three bytes.
pub(crate) fn rgb(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// `from` moved `toward` out of 255 of the way to `to`, rounded: the
/// formula of `scootui::color::Color::mix`, byte for byte (kept in step by
/// hand, as [`crate::contrast`]'s gradient stops are: this crate is pure
/// and cannot depend on `scootui`).
pub(crate) fn mix(from: &str, to: &str, toward: u8) -> Option<String> {
    let (from, to) = (rgb(from)?, rgb(to)?);
    let t = u32::from(toward);
    let channel = |i: usize| (u32::from(from[i]) * (255 - t) + u32::from(to[i]) * t + 127) / 255;
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        channel(0),
        channel(1),
        channel(2)
    ))
}

/// The first row of a popup fill over `surface` for the look's
/// `effects.fill`: a gradient puts the light at the top of a dark surface
/// (26/255 toward white, `scootui::effects::FillStyle::stops`), and a
/// light surface keeps its own color there. Solid (or unset): `surface`.
pub fn fill_top(surface: &str, fill: Option<&str>) -> Option<String> {
    if fill == Some("gradient") && crate::contrast::luminance(surface) < 0.5 {
        mix(surface, "#ffffff", 26)
    } else {
        rgb(surface).map(|_| surface.to_string())
    }
}

#[cfg(test)]
mod tests;
