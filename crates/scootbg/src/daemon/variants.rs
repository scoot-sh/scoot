//! The section's wallpaper variants in the daemon (`crate::variant`):
//! which one shows now, and the switch at the next time of day.
//!
//! An `apply-config` whose section has variants shows the one that
//! matches now in place of the top-level image (the base). When a variant
//! names a time of day, one `CLOCK_REALTIME` timerfd is armed for the
//! instant the next time of day starts (absolute, so a suspend or a clock
//! set across it still wakes the daemon then, and `TFD_TIMER_CANCEL_ON_SET`
//! wakes it on a clock change to look again). At most four wakeups a day;
//! none at all, and no fd, without a timed variant. It shares the loop's
//! one timer slot with the transition timer (`daemon::Timer`), so the poll
//! set is no larger than it was.
//!
//! **A `set` since wins.** A switch happens only while the every-output
//! choice saved is still the section's own: a local image of the plan's
//! (the base or a variant) with the plan's look. A `scootbg set`, a `clear`
//! or a slideshow since leaves it alone, as a changed section would not.
//!
//! **A missing variant file** shows the base instead, with a warning on
//! stderr; never an error and never a crash. The check is one `stat` per
//! evaluation, and evaluations happen only at an `apply-config`, a start
//! and a time of day's start.
//!
//! **The zone** is read at each evaluation (`TZ`, else `/etc/localtime`),
//! so a zone change on a running system takes effect at the next one.

use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::Arc;
use std::time::Instant;

use rustix::io::Errno;
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
    timerfd_settime,
};
use wayland_client::QueueHandle;

use super::change::{reconcile, sweep};
use super::wayland::State;
use crate::choices::Choice;
use crate::print::warn;
use crate::section::{Section, VariantPlan};
use crate::transition::Spec;
use crate::wallpaper::{Image, Wallpaper};

#[cfg(test)]
mod tests;

/// The section's variants while it is the one applied (`State::variants`).
pub struct Variants {
    plan: VariantPlan,
    /// The top level's transition: a switch arrives through it.
    transition: Spec,
    /// Armed for the next time of day while a variant names one.
    timer: Option<OwnedFd>,
    /// The timer fired (or the clock was set): evaluate on the next turn.
    due: bool,
}

impl std::fmt::Debug for Variants {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Variants")
            .field("variants", &self.plan.list().len())
            .field("timer", &self.timer.is_some())
            .finish()
    }
}

impl Variants {
    /// The section's variants, or `None` when it has none.
    pub fn new(section: &Section) -> Option<Self> {
        let plan = section.variants()?.clone();
        Some(Self {
            plan,
            transition: section.transition(None),
            timer: None,
            due: false,
        })
    }

    /// The timer, for the loop's poll set, while one is armed.
    pub fn timer_fd(&self) -> Option<BorrowedFd<'_>> {
        self.timer.as_ref().map(AsFd::as_fd)
    }

    /// The timer woke the loop: clears it, and evaluates on the next turn.
    /// A clock set (`ECANCELED`) is a wake-up too.
    pub fn fired(&mut self) {
        let Some(timer) = &self.timer else {
            return;
        };
        let mut expirations = [0u8; 8];
        match rustix::io::read(timer, &mut expirations) {
            Ok(_) | Err(Errno::CANCELED) => self.due = true,
            // Spurious: nothing to read yet.
            Err(_) => {}
        }
    }

    /// Whether a variant names a time of day.
    #[cfg(test)]
    pub fn timed(&self) -> bool {
        self.plan.timed()
    }

    /// The image that shows now: a variant's, or the base. Arms the timer
    /// for the next time of day when one matters.
    fn choose(&mut self) -> String {
        let time = if self.plan.timed() {
            let now = now_unix();
            let tz = scoot_rt::tz::zone::load(&scoot_rt::tz::zone::Spec::from_env());
            if let Some(problem) = &tz.problem {
                warn(format_args!("scootbg: wallpaper variants: {problem}"));
            }
            let (time, next) = self.plan.times().at(&tz.tz, now);
            self.arm(next - clock_offset());
            Some(time)
        } else {
            None
        };
        let Some(variant) = self.plan.select(time) else {
            return self.plan.base().to_owned();
        };
        match std::fs::metadata(variant.image()) {
            Ok(meta) if meta.is_file() => variant.image().to_owned(),
            Ok(_) | Err(_) => {
                warn(format_args!(
                    "scootbg: the wallpaper variant {:?} ({:?}) is not a file; showing the \
                     base image instead",
                    variant.name(),
                    variant.image()
                ));
                self.plan.base().to_owned()
            }
        }
    }

    /// Arms the timer to fire at `at` (Unix seconds, the real clock). A
    /// timer that cannot be made leaves the switch to the next
    /// `apply-config`, said once on stderr.
    fn arm(&mut self, at: i64) {
        let timer = match &self.timer {
            Some(timer) => timer,
            None => match timerfd_create(
                TimerfdClockId::Realtime,
                TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
            ) {
                Ok(timer) => self.timer.insert(timer),
                Err(error) => {
                    warn(format_args!(
                        "scootbg: cannot arm the wallpaper variants' timer ({error}); the \
                         wallpaper changes with the time of day only at the next apply-config"
                    ));
                    return;
                }
            },
        };
        let spec = Itimerspec {
            it_interval: Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            },
            // Never 0, which would disarm it.
            it_value: Timespec {
                tv_sec: at.max(1),
                tv_nsec: 0,
            },
        };
        if let Err(error) = timerfd_settime(
            timer,
            TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET,
            &spec,
        ) {
            warn(format_args!(
                "scootbg: cannot arm the wallpaper variants' timer ({error})"
            ));
        }
    }
}

/// Takes `section`'s variants (none when it has none) as
/// `State::variants`, replacing the last section's and its timer.
pub fn adopt(state: &mut State, section: &Section) {
    state.variants = Variants::new(section);
}

/// The image that shows at the top level now, a variant's or the base,
/// when the section has variants; arms the timer for the next time of day.
pub fn chosen(state: &mut State) -> Option<String> {
    let variants = state.variants.as_mut()?;
    variants.due = false;
    Some(variants.choose())
}

/// Shows `image` (from [`chosen`]) at the top level if it is not what
/// shows and the saved every-output choice is still the section's own,
/// through the section's transition (see the module docs). `qh` is `None`
/// before the loop runs, when no output is configured yet. Returns whether
/// it switched, so the loop pumps the new image's job before it sleeps.
pub fn switch(state: &mut State, qh: Option<&QueueHandle<State>>, image: String) -> bool {
    let Some(variants) = state.variants.as_ref() else {
        return false;
    };
    let (look, transition) = (variants.plan.look(), variants.transition);
    let (owned, showing) = match state.saved.choices.exact(None) {
        Some(Some(Wallpaper::Image(saved))) => (
            saved.fetch.is_none() && saved.look == look && variants.plan.owns(&saved.path),
            saved.path == image,
        ),
        _ => (false, false),
    };
    if !owned || showing {
        return false;
    }
    let generation = state.waiters.next_generation();
    let choice: Choice = Some(Wallpaper::Image(Arc::new(Image {
        path: image,
        look,
        animate: true,
        serial: generation,
        fetch: None,
    })));
    // Saved only once chosen: a newer choice that supersedes this one
    // keeps both what shows and what a restart brings back.
    if !state.choices.set(None, choice.clone(), generation) {
        return false;
    }
    state.saved.record(None, &choice, generation);
    let Some(qh) = qh else {
        return true;
    };
    let State {
        globals,
        outputs,
        choices,
        waiters,
        images,
        transitions,
        ..
    } = state;
    sweep(&mut images.jobs, choices, waiters);
    let now = Instant::now();
    for entry in outputs.iter_mut() {
        // Stamped like a `set`, so the transition is not dropped unread
        // (`daemon::rotation` says why).
        entry.output.want(generation);
        entry.output.request_transition(transition, generation);
        reconcile(
            globals,
            choices,
            &mut images.jobs,
            transitions,
            entry,
            qh,
            now,
        );
    }
    true
}

/// A time of day started (the timer fired, or the clock was set): switch
/// if another image is due. Cheap when idle: one flag read, or none
/// without variants. Returns whether it switched: the new image's job is
/// queued, and the loop must pump it before it sleeps.
pub fn drive_due(state: &mut State, qh: &QueueHandle<State>) -> bool {
    if !state.variants.as_ref().is_some_and(|variants| variants.due) {
        return false;
    }
    chosen(state).is_some_and(|image| switch(state, Some(qh), image))
}

/// Now on the real clock, in Unix seconds, moved by the debug offset.
fn now_unix() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |age| i64::try_from(age.as_secs()).unwrap_or(i64::MAX));
    now.saturating_add(clock_offset())
}

/// How far the daemon's idea of now is moved from the real clock, in
/// seconds: `SCOOTBG_DEBUG_CLOCK_OFFSET` in a debug build, so the
/// integration tests can stand at night, or a few seconds before a time of
/// day, without waiting for one. A release build has no knob: it is
/// compiled out.
fn clock_offset() -> i64 {
    #[cfg(debug_assertions)]
    {
        if let Some(offset) = std::env::var("SCOOTBG_DEBUG_CLOCK_OFFSET")
            .ok()
            .and_then(|value| value.parse::<i64>().ok())
        {
            return offset;
        }
    }
    0
}
