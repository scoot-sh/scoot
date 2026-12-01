//! The state ladder (`[state]`): every interactive state, the hairline and
//! the lit top edge are a color role at an alpha, never a new hand-picked
//! color.
//!
//! A look opts in by writing a `[state]` table (an empty one takes every
//! default). Each key is `{ role, alpha }`: `role` is `foreground`,
//! `accent`, `white` or `black` (default `foreground`; `white` for
//! `highlight`), `alpha` 0.0 to 1.0. Each step renders as a tint,
//! `#rrggbbaa` (the role's color and the alpha as a byte), resolved once
//! here; the bar blends it over whatever its popup drew (a solid fill, a
//! gradient's rows, a translucent surface), so the step lifts the pixels
//! it actually sits on and nothing has to predict the surface. A look
//! without `[state]` resolves to `None` and renders exactly the fragments
//! it did before the table existed.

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

/// The `[state]` table's keys, in the order they are documented and
/// rendered: the one list every consumer reads (the lab's ladder in
/// `lab/src/tokens/notify.ts` is checked against it by a lab test).
pub const STATE_KEYS: [&str; 5] = ["hover", "pressed", "selected", "hairline", "highlight"];

/// The `bar.toml` `[colors]` key each step renders to, in [`STATE_KEYS`]
/// order. scootbar reads its fragment's state keys through this list, and
/// `allowlist::BAR_STATE_KEYS` is the same keys dotted (a test holds the
/// two equal).
pub const BAR_KEYS: [&str; 5] = [
    "state-hover",
    "state-pressed",
    "state-selected",
    "hairline",
    "highlight",
];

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
        let [hover, pressed, selected, hairline, highlight] = STATE_KEYS;
        [
            (hover, self.hover),
            (pressed, self.pressed),
            (selected, self.selected),
            (hairline, self.hairline),
            (highlight, self.highlight),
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
    /// The step as the tint the bar paints: the role's `#rrggbb` with the
    /// alpha appended as a byte, `#rrggbbaa` (`(alpha × 255).round()`),
    /// blended over whatever the popup drew at paint time. `None` if the
    /// role's color is not `#rrggbb` or the alpha is outside 0.0 to 1.0 (a
    /// hand-built look; the schema refuses both before).
    pub fn tint(self, palette: &Palette) -> Option<String> {
        let alpha = alpha_byte(self.alpha)?;
        let [r, g, b] = rgb(self.role.hex(palette))?;
        Some(format!("#{r:02x}{g:02x}{b:02x}{alpha:02x}"))
    }

    /// The step as it reads over the opaque `surface` (`#rrggbb`): the
    /// role's color moved `alpha` of the way from it, as the blend paints
    /// it. What contrast measures.
    pub fn over(self, palette: &Palette, surface: &str) -> Option<String> {
        mix(surface, self.role.hex(palette), alpha_byte(self.alpha)?)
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

impl State {
    /// The five tints by their `bar.toml` `[colors]` key, in that file's
    /// order of documentation. `None` as [`Step::tint`].
    pub fn tints(&self, palette: &Palette) -> Option<[(&'static str, String); 5]> {
        let [hover, pressed, selected, hairline, highlight] = BAR_KEYS;
        Some([
            (hover, self.hover.tint(palette)?),
            (pressed, self.pressed.tint(palette)?),
            (selected, self.selected.tint(palette)?),
            (hairline, self.hairline.tint(palette)?),
            (highlight, self.highlight.tint(palette)?),
        ])
    }
}

/// The palette and fill style the bar ends up drawing popups with: the
/// look's, with an `[apps.scootbar]` override of `colors.background`,
/// `colors.foreground`, `colors.accent` or `bar.fill` in their place. The
/// tints take their role colors from it and contrast measures over it, so
/// the two never disagree about which colors are on screen.
pub(crate) fn bar_colors(look: &crate::ResolvedLook) -> (Palette, Option<String>) {
    let mut palette = look.palette.clone();
    let mut fill = look.effects.fill.clone();
    if let Some(overrides) = look.apps.get("scootbar") {
        if let Some(toml::Value::String(style)) = overrides.get("bar.fill") {
            fill = Some(style.clone());
        }
        for (key, role) in [
            ("colors.background", &mut palette.background),
            ("colors.foreground", &mut palette.foreground),
            ("colors.accent", &mut palette.accent),
        ] {
            if let Some(toml::Value::String(color)) = overrides.get(key) {
                color.clone_into(role);
            }
        }
    }
    (palette, fill)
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

#[cfg(test)]
mod tests;
