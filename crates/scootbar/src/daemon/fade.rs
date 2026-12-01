//! The bar's palette cross-fade on a look change.
//!
//! `scoot look apply` hands the compositor's look-change timing (the look's
//! `[wallpaper]` transition: its duration and curve) to the bar's
//! `reload-look`. The reload applies the new look as before, then steps
//! the theme from what the bars showed to the new look's over that timing
//! ([`scootui::theme_fade`], each color mixed in OKLab), so the bar fades
//! beside the wallpaper and the window chrome instead of snapping.
//!
//! A step changes colors and nothing else, so it repaints every bar whole,
//! in its existing buffers ([`Canvas::repaint`](super::canvas::Canvas::repaint)):
//! no module is asked for a new view, no surface is remade. Steps come
//! about every [`STEP`] on the loop's poll timeout (the bar has no frame
//! callbacks), from the clock, so a late turn renders a later step rather
//! than falling behind; a bar whose buffers are all held waits for a
//! release like any draw. The last step is exactly the new theme, and then
//! the timeout goes away: an idle bar sleeps with none.
//!
//! The style's other keys (radius, opacity, depth, font) land at once with
//! the reload, as before, and so do the open popups and tooltips, which
//! `restyle` redraws once at the new look; only the bar's palette fades. A
//! popup or tooltip drawn while the fade runs (opened, or redrawn for a
//! hover) reads the style as it stands, a step's palette, so the landing
//! step restyles whatever is open once more, onto exactly the new look. A
//! plain reload lands at once and stops a running fade (its file holds the
//! colors that apply now), and a reload mid-fade starts the next fade from
//! what shows.

use std::time::{Duration, Instant};

use scoot_rt::fade::Fade;
use scootui::theme::Theme;
use scootui::theme_fade::ThemeFade;

use super::wayland::State;

#[cfg(test)]
mod tests;

/// How often a running fade steps: about 60 Hz, the cadence scootbg's
/// transition frames run at.
pub const STEP: Duration = Duration::from_millis(16);

/// A running palette fade and when its next step is due, or neither.
#[derive(Debug, Default)]
pub struct Fading {
    running: Option<ThemeFade>,
    next: Option<Instant>,
}

impl Fading {
    /// Starts a fade from `shown` to `target` over `fade` at `now`, and
    /// returns the theme to show first: `shown` while a fade runs, else
    /// `target` (no timing, or nothing to fade), which also stops any
    /// fade running.
    pub fn start(
        &mut self,
        shown: Theme,
        target: Theme,
        fade: Option<Fade>,
        now: Instant,
    ) -> Theme {
        self.running = fade.and_then(|fade| ThemeFade::new(shown, target, fade, now));
        match self.running {
            Some(_) => {
                self.next = Some(now);
                shown
            }
            None => {
                self.next = None;
                target
            }
        }
    }

    /// The theme to show at `now` when a step is due (`None`: no fade, or
    /// not due yet). The last step drops the fade.
    pub fn step(&mut self, now: Instant) -> Option<Theme> {
        let running = self.running.as_ref()?;
        if self.next.is_some_and(|next| now < next) {
            return None;
        }
        let (theme, landed) = running.at(now);
        if landed {
            *self = Self::default();
        } else {
            // Never past the end: the landing step is due on time.
            self.next = Some((now + STEP).min(running.end()));
        }
        Some(theme)
    }

    /// How long the loop may sleep before the next step: `None` at idle.
    pub fn timeout(&self, now: Instant) -> Option<Duration> {
        self.next.map(|next| next.saturating_duration_since(now))
    }

    /// Whether a fade runs.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }
}

impl State {
    /// Takes in a reload's palette: `shown` is what the bars showed before
    /// it (mid-fade included), the reload has set the new look's in the
    /// style, and `fade` is the look change's timing (`None`: land at once,
    /// which also stops a running fade).
    pub fn retheme(&mut self, shown: Theme, fade: Option<Fade>, now: Instant) {
        let target = self.content.style.theme;
        let first = self.fade.start(shown, target, fade, now);
        if first != target {
            self.content.style.theme = first;
            self.repaint_bars();
        }
    }

    /// Steps a running palette fade, if a step is due: the new colors go
    /// into the style, and every bar owes a whole repaint, which the turn's
    /// draw carries out. Idle, one `Option` test and no clock read.
    ///
    /// `true` when this step landed the fade: the caller then restyles an
    /// open popup or tooltip, which draws from the same style and may have
    /// been opened, or redrawn, at a step's palette mid-fade.
    pub fn pump_fade(&mut self, now: &mut Option<Instant>) -> bool {
        if !self.fade.running() {
            return false;
        }
        let now = *now.get_or_insert_with(Instant::now);
        if let Some(theme) = self.fade.step(now)
            && theme != self.content.style.theme
        {
            self.content.style.theme = theme;
            self.repaint_bars();
        }
        !self.fade.running()
    }

    /// How long the loop may sleep for the next palette step.
    pub fn fade_timeout(&self, now: &mut Option<Instant>) -> Option<Duration> {
        if !self.fade.running() {
            return None;
        }
        self.fade.timeout(*now.get_or_insert_with(Instant::now))
    }

    fn repaint_bars(&mut self) {
        for entry in self.outputs.iter_mut() {
            entry.objects.canvas.repaint();
        }
    }
}
