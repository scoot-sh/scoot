//! The timing of a look change: how long the wallpaper transition takes
//! and which curve it follows, shared by everything that changes with it.
//!
//! scootbg runs the wallpaper transition (`scootbg::transition`, whose
//! [`ease`] is this one), the compositor cross-fades the window chrome and
//! the bar cross-fades its palette, all from one [`Fade`] read off the
//! look's `[wallpaper]` table ([`Fade::from_wallpaper`]). One curve and one
//! duration in one place, so the desktop changes as one rather than the
//! wallpaper easing out while the chrome runs another curve.
//!
//! Pure arithmetic: no clock is read (callers pass the elapsed time),
//! nothing allocates, and every curve lands exactly on `1.0`, so a late
//! frame still lands the change and the caller goes idle.

use std::time::Duration;

#[cfg(test)]
mod tests;

/// The duration a transition gets when it names none, in milliseconds
/// (scootbg's default for `duration-ms`).
pub const DEFAULT_DURATION_MS: u32 = 500;

/// The longest transition taken, in milliseconds (scootbg refuses past it).
pub const MAX_DURATION_MS: u32 = 60_000;

/// How the eased progress moves through a transition: the wallpaper's
/// `easing` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Easing {
    /// Straight through.
    Linear,
    /// Slow start: `t³`.
    EaseIn,
    /// Fast start, settling in: `1 - (1 - t)³` (the default).
    #[default]
    EaseOut,
    /// Slow at both ends: cubic in, then cubic out.
    EaseInOut,
    /// Smoothstep: `t²(3 - 2t)`.
    Smooth,
}

impl Easing {
    /// Every curve, for parsing and for help text.
    pub const ALL: [Self; 5] = [
        Self::Linear,
        Self::EaseIn,
        Self::EaseOut,
        Self::EaseInOut,
        Self::Smooth,
    ];

    /// The name a section, a request or a reply uses.
    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::EaseIn => "ease-in",
            Self::EaseOut => "ease-out",
            Self::EaseInOut => "ease-in-out",
            Self::Smooth => "smooth",
        }
    }

    /// The curve named `name`, if it is one.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|easing| easing.name() == name)
    }
}

/// The eased progress for a linear progress `t`, clamped to `0..=1` first
/// (NaN is `0`). Exactly `0` at `0` and `1` at `1` for every curve.
pub fn ease(easing: Easing, t: f64) -> f64 {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    match easing {
        Easing::Linear => t,
        Easing::EaseIn => t * t * t,
        Easing::EaseOut => 1.0 - (1.0 - t).powi(3),
        Easing::EaseInOut => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        Easing::Smooth => t * t * (3.0 - 2.0 * t),
    }
}

/// A look change's timing: how long it takes and how it moves. Only ever a
/// change that animates: an instant one is `None` wherever a `Fade` is
/// optional, never a zero-length `Fade`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fade {
    /// `1..=`[`MAX_DURATION_MS`].
    duration_ms: u32,
    pub easing: Easing,
}

impl Fade {
    /// A fade of `duration_ms` (clamped to [`MAX_DURATION_MS`]), or `None`
    /// for zero: a change that lands at once.
    pub fn new(duration_ms: u32, easing: Easing) -> Option<Self> {
        (duration_ms > 0).then(|| Self {
            duration_ms: duration_ms.min(MAX_DURATION_MS),
            easing,
        })
    }

    /// The fade a `[wallpaper]` table's transition keys describe, as their
    /// strings are written: `None` when the change lands at once (no
    /// `transition`, `none`, or a zero `duration-ms`).
    ///
    /// Every other kind cross-fades, whatever its shape on the wallpaper
    /// (a wipe, a grow, a kind added later): the chrome has no edge to
    /// sweep, so it fades over the same time on the same curve. A duration
    /// that is not digits within range, or an easing this build does not
    /// know, falls back to the default ([`DEFAULT_DURATION_MS`],
    /// [`Easing::EaseOut`]) rather than refusing: scootbg is the strict
    /// reader of these keys, and a newer one may know a curve this one
    /// does not.
    pub fn from_wallpaper(
        transition: Option<&str>,
        duration_ms: Option<&str>,
        easing: Option<&str>,
    ) -> Option<Self> {
        match transition.map(str::trim) {
            None | Some("none") | Some("") => return None,
            Some(_) => {}
        }
        let duration_ms = duration_ms
            .filter(|text| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|text| text.parse::<u32>().ok())
            .filter(|&ms| ms <= MAX_DURATION_MS)
            .unwrap_or(DEFAULT_DURATION_MS);
        let easing = easing.and_then(Easing::from_name).unwrap_or_default();
        Self::new(duration_ms, easing)
    }

    /// How long the fade takes, in milliseconds: never zero.
    pub fn duration_ms(self) -> u32 {
        self.duration_ms
    }

    /// How long the fade takes.
    pub fn duration(self) -> Duration {
        Duration::from_millis(u64::from(self.duration_ms))
    }

    /// The eased progress `elapsed` into the fade: `0` at the start, `1` at
    /// and past the end.
    pub fn progress(self, elapsed: Duration) -> f64 {
        ease(
            self.easing,
            elapsed.as_secs_f64() / (f64::from(self.duration_ms) / 1000.0),
        )
    }

    /// Whether the fade is over `elapsed` into it.
    pub fn is_done(self, elapsed: Duration) -> bool {
        elapsed >= self.duration()
    }
}
