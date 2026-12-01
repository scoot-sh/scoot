//! A theme's cross-fade on a look change: every color token moving from
//! what the surface shows to the new look's, over the look's own timing.
//!
//! A look change moves the wallpaper through its transition
//! (`scoot_rt::fade`: the duration and curve scootbg runs it on); a shell
//! surface that snapped to its new palette meanwhile would read as a
//! second, separate change. [`ThemeFade`] steps a [`Theme`] along the same
//! curve instead, each color mixed in OKLab ([`scoot_look::mix`], the mix
//! the compositor's window chrome uses), so the bar, the chrome and the
//! wallpaper change as one.
//!
//! Pure: no clock is read (callers pass `now`), and a step allocates
//! nothing: every color is converted to OKLab once, when the fade starts,
//! and held inline. The fade lands on exactly its target theme, so after
//! it nothing differs from a snap.
//!
//! The background is the paper every other token is drawn on: a token that
//! moves against it as ink (text going light to dark while the bar goes
//! dark to light) is never mixed through the gray where the two meet, but
//! takes whichever end reads better on the background mixed so far
//! ([`scoot_look::mix::mix_on`], the design lab's rule), so text never
//! drops below about 3:1 on its bar mid-fade.
//!
//! The state ladder ([`Theme::state`]) fades tint by tint when both themes
//! have one; when only one does (a look that opts into the ladder replacing
//! one that does not), there is nothing to mix it from, and the target's
//! stands from the first step.

use std::time::Instant;

use scoot_look::mix::{Mixable, is_ink, mix, mix_on};
use scoot_rt::fade::Fade;

use crate::color::Color;
use crate::theme::{StateColors, Theme, Tint};

#[cfg(test)]
mod tests;

/// How many color tokens a [`Theme`] has outside its state ladder.
const BASE: usize = 6;

/// How many tints the state ladder has.
const LADDER: usize = 5;

/// One running theme cross-fade.
#[derive(Debug, Clone)]
pub struct ThemeFade {
    start: Instant,
    fade: Fade,
    to: Theme,
    base: [[Mixable; 2]; BASE],
    /// Which of `base` are ink on the background (`base[0]`, never ink).
    ink: [bool; BASE],
    /// Both ends' ladders, when both have one, and which tints are ink.
    ladder: Option<([[Mixable; 2]; LADDER], [bool; LADDER])>,
}

impl ThemeFade {
    /// A fade from `from` (what shows) to `to` (the new look's theme) over
    /// `fade`, starting at `now`; `None` when the two are the same.
    pub fn new(from: Theme, to: Theme, fade: Fade, now: Instant) -> Option<Self> {
        if from == to {
            return None;
        }
        let pair = |a: Color, b: Color| [opaque(a), opaque(b)];
        let (f, t) = (base(&from), base(&to));
        let base: [[Mixable; 2]; BASE] = std::array::from_fn(|index| pair(f[index], t[index]));
        let [paper_from, paper_to] = &base[0];
        let inked = |[a, b]: &[Mixable; 2]| is_ink(a, b, paper_from, paper_to);
        let mut ink = base.each_ref().map(inked);
        ink[0] = false;
        let ladder = match (from.state, to.state) {
            (Some(f), Some(t)) => {
                let (f, t) = (tints(&f), tints(&t));
                let tints: [[Mixable; 2]; LADDER] =
                    std::array::from_fn(|index| [tinted(f[index]), tinted(t[index])]);
                let ink = tints.each_ref().map(inked);
                Some((tints, ink))
            }
            _ => None,
        };
        Some(Self {
            start: now,
            fade,
            to,
            base,
            ink,
            ladder,
        })
    }

    /// The theme the fade lands on.
    pub fn target(&self) -> Theme {
        self.to
    }

    /// The theme at `now`, and whether the fade has landed (then exactly
    /// [`Self::target`]).
    pub fn at(&self, now: Instant) -> (Theme, bool) {
        let elapsed = now.saturating_duration_since(self.start);
        if self.fade.is_done(elapsed) {
            return (self.to, true);
        }
        let t = self.fade.progress(elapsed);
        let [paper_from, paper_to] = &self.base[0];
        let [pr, pg, pb, _] = mix(paper_from, paper_to, t);
        let paper = [pr, pg, pb];
        let step = |[from, to]: &[Mixable; 2], ink: bool| byte(mix_on(from, to, t, ink, paper));
        let mut index = 0;
        let [background, foreground, accent, hover, dim, urgent] =
            self.base.each_ref().map(|pair| {
                let [r, g, b, _] = step(pair, self.ink[index]);
                index += 1;
                Color { r, g, b }
            });
        let state = match &self.ladder {
            Some((ladder, ink)) => {
                let mut index = 0;
                let [hover, pressed, selected, hairline, highlight] =
                    ladder.each_ref().map(|pair| {
                        let [r, g, b, alpha] = step(pair, ink[index]);
                        index += 1;
                        Tint {
                            color: Color { r, g, b },
                            alpha,
                        }
                    });
                Some(StateColors {
                    hover,
                    pressed,
                    selected,
                    hairline,
                    highlight,
                })
            }
            None => self.to.state,
        };
        let theme = Theme {
            background,
            foreground,
            accent,
            hover,
            dim,
            urgent,
            state,
        };
        (theme, false)
    }

    /// When the fade lands, for a caller that paces its frames.
    pub fn end(&self) -> Instant {
        self.start + self.fade.duration()
    }
}

fn byte(mixed: [f64; 4]) -> [u8; 4] {
    mixed.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
}

fn base(theme: &Theme) -> [Color; BASE] {
    [
        theme.background,
        theme.foreground,
        theme.accent,
        theme.hover,
        theme.dim,
        theme.urgent,
    ]
}

fn tints(state: &StateColors) -> [Tint; LADDER] {
    [
        state.hover,
        state.pressed,
        state.selected,
        state.hairline,
        state.highlight,
    ]
}

fn opaque(color: Color) -> Mixable {
    Mixable::from_srgb8([color.r, color.g, color.b], u8::MAX)
}

fn tinted(tint: Tint) -> Mixable {
    Mixable::from_srgb8([tint.color.r, tint.color.g, tint.color.b], tint.alpha)
}
