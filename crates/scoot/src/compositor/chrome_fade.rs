//! The window chrome's cross-fade on a look change.
//!
//! A look change (`scoot look apply`, the day/night switch, a plain reload
//! that finds a new look layer) moves the wallpaper through its transition
//! while the ring colors would otherwise snap. Instead, the colors the ring
//! draws -- `focus_ring_active_color`, `focus_ring_inactive_color`, the
//! app tint turning the active one (`focus_ring_app_tint`) and the focused
//! ring's glow (`focus_ring_glow`) -- move from what the screen shows to
//! the new look's over the look's own
//! `[wallpaper]` transition timing ([`scoot_rt::fade::Fade`]: its duration
//! and its curve, which scootbg runs the wallpaper on), the colors mixed in
//! OKLab ([`scoot_look::mix`]), the tint and the glow's strength
//! linearly. Every ring follows -- the app-tinted one, the CSD corner
//! backdrops, the glow, a window that gains or loses focus mid-fade --
//! because each reads the same live [`Appearance`] it always did.
//!
//! # What `State::appearance` means while a fade runs
//!
//! Those four fields of `State::appearance` hold what is *drawn*: every
//! frame of a fade writes the mix into them before the ring pass, so the
//! readers that draw (the ring pass, screenshots, the cursor capture)
//! change nothing. What the session *runs* -- the look's values -- is the
//! fade's [`ChromeFade::target`] ([`State::session_chrome`]), and two
//! readers want that instead: a reload, which diffs against it so a second
//! reload re-reports nothing (`reload.rs`), and the switcher's `ring` per
//! window (`switcher/wire.rs`), which scootlaunch keeps for the whole
//! cycle while fade frames send it nothing new. A reload
//! mid-fade starts the next fade from what is on screen, never from either
//! end. A fade lands on exactly its target colors, so after it the field
//! means what it always meant.
//!
//! A ring is ink on the background it sits over: between looks of
//! opposite polarity (afterglow's light ring on dark, linen's dark ring on
//! light) a straight mix would pass through the gray the background
//! passes through too, and the ring would vanish mid-fade. So a ring color
//! that moves against the background (`scoot_look::mix::is_ink`, the
//! design lab's rule) takes whichever end reads better on the background
//! mixed so far instead of the mix.
//!
//! Only the ring and its glow fade. `background_color` is the clear color
//! under the wallpaper layer, which covers it whenever a look has a
//! wallpaper to transition (and a look without one has no timing, so
//! nothing fades); fading it would repaint every output in full each frame
//! for pixels no one sees. It lands at once, as before. The cursor's bitmap
//! rebuild runs on a worker (`reload.rs`), far too slow to step per frame;
//! it lands at once too.
//!
//! # Cost
//!
//! A fade costs frames only while it runs: the render tail keeps
//! `needs_render` set until it lands (like a window slide), then the frame
//! timer drops itself and the compositor idles -- no timer, no wakeup. Each
//! frame converts six colors out of OKLab and recolors the rings it draws,
//! in place where the ring is painted (`decorations.rs`): the same buffers
//! and textures, repainted, with each window's corner fringe repainted in
//! its own images rather than cached per step (`rounded/fringe.rs`'s
//! `FringeCache::recolor`), and the glow's eight tiles repainted in one
//! scratch set rather than cached per step (`decorations/glow.rs`). The
//! damage is each ring's straight side bars plus its two painted strips,
//! and a strip spans the window's full width and `radius + ring` rows, so
//! it reaches into the window's top and bottom rows behind the corners;
//! with a glow, also the focused window's glow tiles, at their full reach.
//! Nothing else on screen is damaged. While locked no ring is drawn, so a
//! fade lands at
//! once; while a `--tty` session is switched away no frame runs, and the
//! first frame back lands it (the clock is past its end).

use std::time::Instant;

use scoot_look::mix::{Mixable, is_ink, mix, mix_on};
use scoot_rt::fade::Fade;

use super::State;
use super::decorations::{Appearance, Color};

#[cfg(test)]
mod tests;

/// The chrome colors a look change fades, as [`Appearance`] holds them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Chrome {
    pub(crate) active: Color,
    pub(crate) inactive: Color,
    pub(crate) tint: f32,
    /// `focus_ring_glow`, already clamped (every mix of two clamped values
    /// stays in range).
    pub(crate) glow: f32,
}

impl Chrome {
    /// The four fields as `appearance` has them.
    pub(crate) fn of(appearance: &Appearance) -> Self {
        Self {
            active: appearance.focus_ring_active_color,
            inactive: appearance.focus_ring_inactive_color,
            tint: appearance.focus_ring_app_tint,
            glow: appearance.focus_ring_glow,
        }
    }

    /// Writes the four fields into `appearance`.
    pub(crate) fn write(self, appearance: &mut Appearance) {
        appearance.focus_ring_active_color = self.active;
        appearance.focus_ring_inactive_color = self.inactive;
        appearance.focus_ring_app_tint = self.tint;
        appearance.focus_ring_glow = self.glow;
    }
}

/// One running cross-fade: where it started, where it lands, and each
/// color already in OKLab, so a frame pays only the way back.
#[derive(Debug, Clone)]
pub(crate) struct ChromeFade {
    start: Instant,
    fade: Fade,
    from: Chrome,
    to: Chrome,
    active: [Mixable; 2],
    inactive: [Mixable; 2],
    /// The background under the ring, both ends: the paper the ink rule
    /// measures against (it is not faded itself; see the module doc).
    paper: [Mixable; 2],
    /// Whether the active and inactive colors are ink on that paper.
    ink: [bool; 2],
}

impl ChromeFade {
    /// A fade from `from` (what the screen shows) to `to` (the new look's
    /// colors) over `fade`, starting at `now`, over a background going
    /// `paper[0]` to `paper[1]`; `None` when there is nothing to fade.
    pub(crate) fn new(
        from: Chrome,
        to: Chrome,
        paper: [Color; 2],
        fade: Fade,
        now: Instant,
    ) -> Option<Self> {
        if from == to {
            return None;
        }
        let active = [mixable(from.active), mixable(to.active)];
        let inactive = [mixable(from.inactive), mixable(to.inactive)];
        let paper = paper.map(mixable);
        let inked = |[a, b]: &[Mixable; 2]| is_ink(a, b, &paper[0], &paper[1]);
        let ink = [inked(&active), inked(&inactive)];
        Some(Self {
            start: now,
            fade,
            from,
            to,
            active,
            inactive,
            paper,
            ink,
        })
    }

    /// The colors the fade lands on: what the session runs.
    pub(crate) fn target(&self) -> Chrome {
        self.to
    }

    /// What the chrome shows at `now`, and whether the fade has landed
    /// (then exactly [`Self::target`]).
    pub(crate) fn at(&self, now: Instant) -> (Chrome, bool) {
        let elapsed = now.saturating_duration_since(self.start);
        if self.fade.is_done(elapsed) {
            return (self.to, true);
        }
        let t = self.fade.progress(elapsed);
        let lerp = |from: f32, to: f32| (from + (to - from) * t as f32).clamp(0.0, 1.0);
        let [r, g, b, _] = mix(&self.paper[0], &self.paper[1], t);
        let paper = [r, g, b];
        let chrome = Chrome {
            active: color(mix_on(
                &self.active[0],
                &self.active[1],
                t,
                self.ink[0],
                paper,
            )),
            inactive: color(mix_on(
                &self.inactive[0],
                &self.inactive[1],
                t,
                self.ink[1],
                paper,
            )),
            tint: lerp(self.from.tint, self.to.tint),
            glow: lerp(self.from.glow, self.to.glow),
        };
        (chrome, false)
    }
}

fn mixable(color: Color) -> Mixable {
    Mixable::from_srgb(
        [color.r, color.g, color.b].map(f64::from),
        f64::from(color.a),
    )
}

fn color([r, g, b, a]: [f64; 4]) -> Color {
    Color::new(r as f32, g as f32, b as f32, a as f32)
}

impl State {
    /// Steps the chrome cross-fade to `now`, writing what shows into
    /// `State::appearance` before the frame's ring pass reads it, and drops
    /// the fade once it lands. Idle, one `Option` test.
    pub(super) fn advance_chrome_fade(&mut self, now: Instant) {
        let Some(fade) = &self.chrome_fade else {
            return;
        };
        let (chrome, landed) = fade.at(now);
        chrome.write(&mut self.appearance);
        if landed {
            self.chrome_fade = None;
        }
    }

    /// The ring colors the session runs: a running fade's target, else
    /// what `State::appearance` holds (see the module doc).
    pub(crate) fn session_chrome(&self) -> Chrome {
        self.chrome_fade
            .as_ref()
            .map_or_else(|| Chrome::of(&self.appearance), ChromeFade::target)
    }

    /// Lands a running fade at once on its target: a locked session draws
    /// no ring to fade.
    pub(super) fn land_chrome_fade(&mut self) {
        if let Some(fade) = self.chrome_fade.take() {
            fade.target().write(&mut self.appearance);
        }
    }

    /// Takes in a reload's chrome: `shown` is what the screen showed before
    /// the reload, `target` the colors the session now runs, `retargeted`
    /// whether those moved, `paper` the background before and after it, and
    /// `fade` the look's timing (`None`: land at once). A new target fades
    /// from what is on screen (mid-fade included); a reload that leaves the
    /// chrome alone leaves a running fade running.
    pub(super) fn retarget_chrome(
        &mut self,
        shown: Chrome,
        target: Chrome,
        retargeted: bool,
        paper: [Color; 2],
        fade: Option<Fade>,
    ) {
        if !retargeted {
            return;
        }
        self.chrome_fade =
            fade.and_then(|fade| ChromeFade::new(shown, target, paper, fade, Instant::now()));
        match &self.chrome_fade {
            Some(_) => shown.write(&mut self.appearance),
            None => target.write(&mut self.appearance),
        }
    }
}
