//! Staging a new look off the catalog, then publishing it by rename.
//!
//! `new` builds a look in `<dir>/.user-looks-staging/<pid>-<nanos>/NAME`,
//! where `<dir>` holds the user-looks directory (resolved through any
//! symlink). No catalog directory is ever scanned there, so a run that is
//! killed part way (Ctrl-C during a slow decode) leaves nothing
//! `scoot look list` notes and nothing that blocks the name.
//!
//! When `user-looks` is its own mount (a separate volume or a bind mount),
//! a rename from beside it fails with `EXDEV`. A different device number
//! picks the second place up front: `user-looks/.staging-<pid>-<nanos>/NAME`,
//! a dot-entry, which the catalog skips silently (no look name starts with
//! `.`). A bind mount of the same filesystem keeps the device number, so
//! an `EXDEV` at publish copies the staged files there and publishes from
//! it instead.
//!
//! Publishing is one `rename` that refuses an existing name; a dropped
//! [`Stage`] removes its directory. A stage a killed run left in either
//! place is swept by the next `new` once it is [`STALE_AFTER`] old.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use scoot_look::catalog::Catalog;

/// The staging directory's name, beside the user-looks directory.
pub const STAGING: &str = ".user-looks-staging";

/// The prefix of a stage inside the user-looks directory itself.
pub const INSIDE_PREFIX: &str = ".staging-";

/// A stage older than this belongs to a run that is gone: a `new` reads
/// at most 32 MiB, waits at most 30 s for scootbg and validates with
/// bounded helpers, so no live run is anywhere near it.
pub const STALE_AFTER: Duration = Duration::from_secs(60 * 60);

/// Where a stage is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// `.user-looks-staging/<pid>-<nanos>` beside `user-looks`.
    Beside,
    /// `user-looks/.staging-<pid>-<nanos>`: `user-looks` is its own mount.
    Inside,
}

/// A look being built off the catalog.
#[derive(Debug)]
pub struct Stage {
    /// This run's own directory (see [`Placement`]).
    root: PathBuf,
    /// `root/NAME`: where the look is built and validated.
    dir: PathBuf,
    /// `user-looks/NAME`: where [`Stage::publish`] moves it.
    target: PathBuf,
    /// The user-looks directory, resolved: where an `EXDEV` restages.
    looks: PathBuf,
}

impl Stage {
    /// Refuses a name the catalog or `parent` already holds, then creates
    /// `parent` (the user-looks directory) and this run's stage, sweeping
    /// stale stages first. The place follows [`placement`].
    pub fn new(name: &str, catalog: &Catalog, parent: &Path) -> Result<Self, String> {
        Self::new_with(name, catalog, parent, None)
    }

    /// [`Stage::new`] with the placement forced, so tests reach the
    /// inside branch without a mount.
    pub fn new_with(
        name: &str,
        catalog: &Catalog,
        parent: &Path,
        force: Option<Placement>,
    ) -> Result<Self, String> {
        if catalog.find(name).is_some() {
            return Err(format!(
                "`{name}` is already a look: pick another name (nothing was written)"
            ));
        }
        let target = parent.join(name);
        if target.symlink_metadata().is_ok() {
            return Err(taken(&target));
        }
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        let looks = std::fs::canonicalize(parent)
            .map_err(|error| format!("cannot resolve {}: {error}", parent.display()))?;
        let now = SystemTime::now();
        let beside = looks.parent().map(|up| up.join(STAGING));
        if let Some(beside) = &beside {
            sweep(beside, "", now);
        }
        sweep(&looks, INSIDE_PREFIX, now);
        let placement = match (force, &beside) {
            (Some(placement), _) => placement,
            (None, None) => Placement::Inside,
            (None, Some(_)) => placement(&looks),
        };
        let root = match (placement, beside) {
            (Placement::Beside, Some(beside)) => {
                std::fs::create_dir_all(&beside)
                    .map_err(|error| format!("cannot create {}: {error}", beside.display()))?;
                beside.join(run_id())
            }
            _ => looks.join(format!("{INSIDE_PREFIX}{}", run_id())),
        };
        Self::make(root, name, target, looks)
    }

    /// Creates `root/name` and owns `root` from here on.
    fn make(root: PathBuf, name: &str, target: PathBuf, looks: PathBuf) -> Result<Self, String> {
        // `create_dir`: a clash (two runs in one nanosecond under one pid
        // cannot happen) refuses instead of sharing a stage.
        std::fs::create_dir(&root)
            .map_err(|error| format!("cannot create {}: {error}", root.display()))?;
        let stage = Self {
            dir: root.join(name),
            root,
            target,
            looks,
        };
        std::fs::create_dir(&stage.dir)
            .map_err(|error| format!("cannot create {}: {error}", stage.dir.display()))?;
        Ok(stage)
    }

    /// Where the look is built and validated (named NAME, so
    /// `validate_dir`'s name check holds).
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where the look will be once published.
    pub fn target(&self) -> &Path {
        &self.target
    }

    /// Moves the look into the catalog, refusing a name that appeared
    /// since [`Stage::new`]. A stage on another mount than `user-looks`
    /// (`EXDEV`) is copied into an inside stage and published from there.
    /// Returns the published directory. Dropping the stage afterwards
    /// removes only its now-empty root.
    pub fn publish(self) -> Result<PathBuf, String> {
        match rename_noreplace(&self.dir, &self.target) {
            Ok(()) => Ok(self.target.clone()),
            Err(Refused::CrossDevice) => self.restage_inside()?.publish_here(),
            Err(Refused::Other(error)) => Err(error),
        }
    }

    /// The `EXDEV` fallback's own publish: within one directory, so a
    /// second `EXDEV` cannot happen and is only an error.
    fn publish_here(self) -> Result<PathBuf, String> {
        match rename_noreplace(&self.dir, &self.target) {
            Ok(()) => Ok(self.target.clone()),
            Err(Refused::CrossDevice) => Err(format!(
                "cannot move {} to {}: crosses a mount",
                self.dir.display(),
                self.target.display()
            )),
            Err(Refused::Other(error)) => Err(error),
        }
    }

    /// Copies the staged look (the flat set of regular files `new` writes)
    /// into a fresh stage inside `user-looks`.
    fn restage_inside(&self) -> Result<Self, String> {
        let name = self
            .dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let root = self.looks.join(format!("{INSIDE_PREFIX}{}", run_id()));
        let inside = Self::make(root, name, self.target.clone(), self.looks.clone())?;
        let entries = std::fs::read_dir(&self.dir)
            .map_err(|error| format!("cannot list {}: {error}", self.dir.display()))?;
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("cannot list {}: {error}", self.dir.display()))?;
            let from = entry.path();
            let meta = from
                .symlink_metadata()
                .map_err(|error| format!("cannot stat {}: {error}", from.display()))?;
            if !meta.is_file() {
                return Err(format!(
                    "{} is not a file `new` wrote: nothing was kept",
                    from.display()
                ));
            }
            let to = inside.dir.join(entry.file_name());
            std::fs::copy(&from, &to).map_err(|error| {
                format!(
                    "cannot copy {} to {}: {error}",
                    from.display(),
                    to.display()
                )
            })?;
        }
        Ok(inside)
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        // After a publish the look has moved out: only the empty root goes.
        std::fs::remove_dir_all(&self.root).ok();
    }
}

/// [`Placement::Inside`] when `looks` sits on another device than its
/// parent (its own mount), else [`Placement::Beside`]. A device that
/// cannot be read stages inside: always on the right filesystem.
pub fn placement(looks: &Path) -> Placement {
    use std::os::unix::fs::MetadataExt as _;
    let dev = |path: &Path| std::fs::metadata(path).map(|meta| meta.dev()).ok();
    match (dev(looks), looks.parent().and_then(dev)) {
        (Some(a), Some(b)) if a == b => Placement::Beside,
        _ => Placement::Inside,
    }
}

/// `<pid>-<nanos>`: this run's alone.
fn run_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or_default();
    format!("{}-{nanos}", std::process::id())
}

fn taken(target: &Path) -> String {
    format!(
        "`{}` already exists: pick another name (nothing was written)",
        target.display()
    )
}

/// Removes every stage under `dir` named `<prefix><pid>-<nanos>` and last
/// modified [`STALE_AFTER`] before `now`. Best effort: a stage that cannot
/// be read or removed stays, and is invisible either way.
pub fn sweep(dir: &Path, prefix: &str, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some((pid, nanos)) = name
            .to_str()
            .and_then(|name| name.strip_prefix(prefix))
            .and_then(|name| name.split_once('-'))
        else {
            continue;
        };
        if pid.parse::<u32>().is_err() || nanos.parse::<u128>().is_err() {
            continue;
        }
        // `symlink_metadata`: a symlink planted here is never followed.
        let Ok(meta) = entry.path().symlink_metadata() else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let stale = meta
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age >= STALE_AFTER);
        if stale {
            std::fs::remove_dir_all(entry.path()).ok();
        }
    }
}

/// Why a rename did not happen.
enum Refused {
    /// `EXDEV`: the two paths are on different mounts.
    CrossDevice,
    Other(String),
}

/// `rename(from, to)`, refusing an existing `to` atomically where the
/// filesystem can (`RENAME_NOREPLACE`, `RENAME_EXCL` on macOS). One that
/// cannot (some network filesystems) gets a check-then-rename.
fn rename_noreplace(from: &Path, to: &Path) -> Result<(), Refused> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;
    let failed = |error: &dyn std::fmt::Display| {
        Refused::Other(format!(
            "cannot move {} to {}: {error}",
            from.display(),
            to.display()
        ))
    };
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        Err(Errno::EXIST) => Err(Refused::Other(taken(to))),
        Err(Errno::XDEV) => Err(Refused::CrossDevice),
        Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP) => {
            if to.symlink_metadata().is_ok() {
                return Err(Refused::Other(taken(to)));
            }
            match std::fs::rename(from, to) {
                Ok(()) => Ok(()),
                Err(error) if error.raw_os_error() == Some(Errno::XDEV.raw_os_error()) => {
                    Err(Refused::CrossDevice)
                }
                Err(error) => Err(failed(&error)),
            }
        }
        Err(error) => Err(failed(&error)),
    }
}
