//! The live preview: the focused look and wallpaper applied to the desktop
//! behind the picker as the focus settles, one apply at a time.
//!
//! **Debounced.** A preview starts [`SETTLE`] after the focus last moved:
//! holding an arrow sweeps the columns without applying every look on the
//! way. **Serialized.** At most one `scoot look apply` runs; a focus that
//! moves while one runs is applied after it, the newest only.
//!
//! **What a preview writes.** A preview is `scoot look apply NAME
//! --wallpaper W|own --no-toolkit --no-helix --no-btop`: the record and
//! the look layer move (that is what the compositor, the bar and scootbg
//! read), the toolkit settings, Helix and btop do not. Enter runs the full
//! apply of the kept choice; Esc runs the same preview apply of what the
//! picker opened on, so the desktop is exactly as it was.
//!
//! The pure half ([`Debounce`]) decides when; [`Runner`] runs the
//! process and reports its end through a pidfd the loop polls, so a
//! running preview costs no wakeups either.

use std::os::fd::{AsFd as _, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// How long the focus rests before it is previewed.
pub const SETTLE: Duration = Duration::from_millis(150);
/// How long one apply may run before it is given up (killed).
pub const APPLY_TIMEOUT: Duration = Duration::from_secs(60);
/// How much of an apply's error output is kept for the reply.
const ERROR_MAX: usize = 512;

/// A look and the look whose wallpaper it wears (`None`: its own).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Want {
    pub look: String,
    pub wallpaper: Option<String>,
}

/// When to preview what. Pure: the clock is passed in.
///
/// The newest focus lives in buffers kept across moves, so a key that moves
/// the focus allocates nothing; only a settled preview copies it out.
#[derive(Debug, Default)]
pub struct Debounce {
    /// What the desktop shows now (what the last finished apply applied).
    pub applied: Option<Want>,
    /// The newest focus: its look, and the look whose wallpaper it wears
    /// (`wears`, meaningful only when `wears_other`).
    look: String,
    wears: String,
    wears_other: bool,
    /// When the newest focus last moved; `None` when nothing waits.
    at: Option<Instant>,
}

impl Debounce {
    pub fn new(applied: Option<Want>) -> Self {
        Self {
            applied,
            look: String::with_capacity(64),
            wears: String::with_capacity(64),
            wears_other: false,
            at: None,
        }
    }

    /// The focus moved to `look` wearing `wallpaper` at `now`.
    pub fn focus(&mut self, look: &str, wallpaper: Option<&str>, now: Instant) {
        let same = self.look == look
            && match wallpaper {
                Some(w) => self.wears_other && self.wears == w,
                None => !self.wears_other,
            };
        if same && self.at.is_some() {
            return;
        }
        self.look.clear();
        self.look.push_str(look);
        self.wears.clear();
        if let Some(w) = wallpaper {
            self.wears.push_str(w);
        }
        self.wears_other = wallpaper.is_some();
        self.at = Some(now);
    }

    /// The choice to apply now, if the newest focus has settled, no apply
    /// is running (`busy`) and it differs from what the desktop shows.
    pub fn due(&mut self, now: Instant, busy: bool) -> Option<Want> {
        if busy {
            return None;
        }
        let at = self.at?;
        if now.duration_since(at) < SETTLE {
            return None;
        }
        self.at = None;
        let want = Want {
            look: self.look.clone(),
            wallpaper: self.wears_other.then(|| self.wears.clone()),
        };
        (self.applied.as_ref() != Some(&want)).then_some(want)
    }

    /// When the loop must wake for [`Debounce::due`], if a choice waits.
    /// None while an apply runs (`busy`): `due` refuses then anyway, and
    /// the apply's exit (its pidfd) wakes the loop, which asks again. A
    /// deadline already past would otherwise poll with no wait and spin.
    pub fn deadline(&self, busy: bool) -> Option<Instant> {
        if busy {
            return None;
        }
        self.at.map(|at| at + SETTLE)
    }

    /// Whether a choice is waiting to be applied.
    pub fn pending(&self) -> bool {
        self.at.is_some()
    }
}

/// The `scoot look apply` arguments for `want`, as a preview (`full`:
/// false) or the kept choice.
///
/// A preview carries `--only-if-generation` with the record generation the
/// picker saw last (`only_if`): an apply or a `look auto` fire from
/// elsewhere moves the generation, and the picker's previews and its
/// Escape then refuse instead of overwriting that choice with a stale one.
/// Enter is the user's explicit choice and is not guarded.
pub fn apply_args(want: &Want, full: bool, only_if: Option<u64>) -> Vec<String> {
    let mut args = vec![
        "look".to_owned(),
        "apply".to_owned(),
        want.look.clone(),
        "--wallpaper".to_owned(),
        want.wallpaper.clone().unwrap_or_else(|| "own".to_owned()),
    ];
    if !full {
        args.extend(["--no-toolkit", "--no-helix", "--no-btop", "--no-leaves"].map(str::to_owned));
        if let Some(generation) = only_if {
            args.push("--only-if-generation".to_owned());
            args.push(generation.to_string());
        }
    }
    args
}

/// One running apply.
pub struct Running {
    pub want: Want,
    child: Child,
    pidfd: Option<OwnedFd>,
    errors: OwnedFd,
    started: Instant,
}

/// How an apply ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Applied(Want),
    Failed { want: Want, error: String },
}

/// Runs applies through `scoot` on `PATH`.
pub struct Runner {
    scoot: Option<PathBuf>,
    pub running: Option<Running>,
    /// The record generation the picker saw last: at open, then after
    /// each apply of its own. Previews and Escape's restore run only while
    /// the record still stands there ([`apply_args`]).
    pub generation: Option<u64>,
}

impl Runner {
    pub fn new(scoot: Option<PathBuf>, generation: Option<u64>) -> Self {
        Self {
            scoot,
            running: None,
            generation,
        }
    }

    pub fn available(&self) -> bool {
        self.scoot.is_some()
    }

    /// Starts `want` (a preview, or the full apply with `full`). An error
    /// when there is no `scoot` or it cannot start.
    pub fn start(&mut self, want: Want, full: bool) -> Result<(), String> {
        let scoot = self
            .scoot
            .as_deref()
            .ok_or_else(|| "no `scoot` on PATH to apply a look with".to_owned())?;
        let errors =
            rustix::fs::memfd_create(c"scootlaunch-apply", rustix::fs::MemfdFlags::CLOEXEC)
                .map_err(|error| format!("cannot start an apply: {error}"))?;
        let stderr = errors
            .try_clone()
            .map_err(|error| format!("cannot start an apply: {error}"))?;
        let child = Command::new(scoot)
            .args(apply_args(&want, full, self.generation))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::from(stderr))
            .spawn()
            .map_err(|error| format!("cannot run {}: {error}", scoot.display()))?;
        let pidfd = rustix::process::Pid::from_raw(child.id() as i32).and_then(|pid| {
            rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty()).ok()
        });
        self.running = Some(Running {
            want,
            child,
            pidfd,
            errors,
            started: Instant::now(),
        });
        Ok(())
    }

    /// The fd that turns readable when the running apply ends.
    pub fn fd(&self) -> Option<BorrowedFd<'_>> {
        self.running.as_ref()?.pidfd.as_ref().map(|fd| fd.as_fd())
    }

    /// Whether the loop must poll on a clock (no pidfd: an old kernel).
    pub fn needs_ticks(&self) -> bool {
        self.running.as_ref().is_some_and(|run| run.pidfd.is_none())
    }

    /// Collects a finished (or timed-out) apply.
    pub fn reap(&mut self) -> Option<Ended> {
        let run = self.running.as_mut()?;
        let status = match run.child.try_wait() {
            Ok(Some(status)) => Some(status),
            Ok(None) if run.started.elapsed() >= APPLY_TIMEOUT => {
                let _ = run.child.kill();
                run.child.wait().ok()
            }
            Ok(None) => return None,
            Err(_) => None,
        };
        let run = self.running.take()?;
        if status.is_some_and(|status| status.success()) {
            // Our own write: the generation the next preview builds on.
            self.generation = record_generation();
            return Some(Ended::Applied(run.want));
        }
        Some(Ended::Failed {
            error: read_error(&run.errors).unwrap_or_else(|| "the look apply failed".to_owned()),
            want: run.want,
        })
    }

    /// Waits for the running apply to end (Enter and Esc: the last one
    /// must land before the next starts), bounded by [`APPLY_TIMEOUT`].
    pub fn wait(&mut self) -> Option<Ended> {
        loop {
            if let Some(ended) = self.reap() {
                return Some(ended);
            }
            self.running.as_ref()?;
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Runs `want` to its end.
    pub fn run(&mut self, want: Want, full: bool) -> Result<(), String> {
        if self.running.is_some() {
            self.wait();
        }
        self.start(want, full)?;
        match self.wait() {
            Some(Ended::Applied(_)) => Ok(()),
            Some(Ended::Failed { error, .. }) => Err(error),
            None => Err("the look apply vanished".to_owned()),
        }
    }
}

/// The apply's last error line, from its stderr file: `error:` lines
/// first, else the last non-empty line, at most [`ERROR_MAX`] bytes.
fn read_error(fd: &OwnedFd) -> Option<String> {
    let mut buf = [0u8; 8192];
    let n = rustix::io::pread(fd, &mut buf, 0).ok()?;
    let text = String::from_utf8_lossy(&buf[..n]);
    let line = text
        .lines()
        .rev()
        .find(|line| line.contains("error"))
        .or_else(|| text.lines().rev().find(|line| !line.trim().is_empty()))?;
    let mut line = line.trim().to_owned();
    if line.len() > ERROR_MAX {
        let mut cut = ERROR_MAX;
        while !line.is_char_boundary(cut) {
            cut -= 1;
        }
        line.truncate(cut);
    }
    Some(line)
}

/// The first executable named `name` on `PATH`.
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// The look record's generation now, if there is a record.
pub fn record_generation() -> Option<u64> {
    let dir = scoot_look::state::state_dir_from_env(None)?;
    match scoot_look::state::read_record(&dir) {
        scoot_look::state::RecordRead::Present(record) => Some(record.generation),
        _ => None,
    }
}
