//! Staging a new look off the catalog, then publishing it by rename.
//!
//! `new` builds a look in `<dir>/.user-looks-staging/<pid>-<nanos>/NAME`,
//! where `<dir>` holds the user-looks directory (resolved through any
//! symlink, so the staging directory and the look land on the same
//! filesystem). No catalog directory is ever scanned there, so a run that
//! is killed part way (Ctrl-C during a slow decode) leaves nothing
//! `scoot look list` notes and nothing that blocks the name. Publishing
//! is one `rename` that refuses an existing name; a dropped [`Stage`]
//! removes its directory. A stage a killed run left behind is swept by
//! the next `new` once it is [`STALE_AFTER`] old.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use scoot_look::catalog::Catalog;

/// The staging directory's name, beside the user-looks directory.
pub const STAGING: &str = ".user-looks-staging";

/// A stage older than this belongs to a run that is gone: a `new` reads
/// at most 32 MiB, waits at most 30 s for scootbg and validates with
/// bounded helpers, so no live run is anywhere near it.
pub const STALE_AFTER: Duration = Duration::from_secs(60 * 60);

/// A look being built off the catalog.
#[derive(Debug)]
pub struct Stage {
    /// `.user-looks-staging/<pid>-<nanos>`: this run's alone.
    root: PathBuf,
    /// `root/NAME`: where the look is built and validated.
    dir: PathBuf,
    /// `user-looks/NAME`: where [`Stage::publish`] moves it.
    target: PathBuf,
}

impl Stage {
    /// Refuses a name the catalog or `parent` already holds, then creates
    /// `parent` (the user-looks directory) and this run's stage, sweeping
    /// stale stages first.
    pub fn new(name: &str, catalog: &Catalog, parent: &Path) -> Result<Self, String> {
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
        let staging = staging_dir(parent)?;
        std::fs::create_dir_all(&staging)
            .map_err(|error| format!("cannot create {}: {error}", staging.display()))?;
        sweep(&staging, SystemTime::now());
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or_default();
        let root = staging.join(format!("{}-{nanos}", std::process::id()));
        // `create_dir`: a clash (two runs in one nanosecond under one pid
        // cannot happen) refuses instead of sharing a stage.
        std::fs::create_dir(&root)
            .map_err(|error| format!("cannot create {}: {error}", root.display()))?;
        let stage = Self {
            dir: root.join(name),
            root,
            target,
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
    /// since [`Stage::new`]. Returns the published directory. Dropping the
    /// stage afterwards removes only its now-empty root.
    pub fn publish(self) -> Result<PathBuf, String> {
        rename_noreplace(&self.dir, &self.target)?;
        Ok(self.target.clone())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        // After a publish the look has moved out: only the empty root goes.
        std::fs::remove_dir_all(&self.root).ok();
    }
}

fn taken(target: &Path) -> String {
    format!(
        "`{}` already exists: pick another name (nothing was written)",
        target.display()
    )
}

/// `.user-looks-staging` beside the user-looks directory, after resolving
/// it, so a symlinked user-looks still renames within one filesystem.
fn staging_dir(parent: &Path) -> Result<PathBuf, String> {
    let canonical = std::fs::canonicalize(parent)
        .map_err(|error| format!("cannot resolve {}: {error}", parent.display()))?;
    let up = canonical
        .parent()
        .ok_or_else(|| format!("{} has no parent to stage in", canonical.display()))?;
    Ok(up.join(STAGING))
}

/// Removes every stage under `staging` named like one (`<pid>-<nanos>`)
/// and last modified [`STALE_AFTER`] before `now`. Best effort: a stage
/// that cannot be read or removed stays, and is invisible either way.
pub fn sweep(staging: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(staging) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some((pid, nanos)) = name.to_str().and_then(|name| name.split_once('-')) else {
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

/// `rename(from, to)`, refusing an existing `to` atomically where the
/// filesystem can (`RENAME_NOREPLACE`, `RENAME_EXCL` on macOS). One that
/// cannot (some network filesystems) gets a check-then-rename.
fn rename_noreplace(from: &Path, to: &Path) -> Result<(), String> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;
    let failed = |error: &dyn std::fmt::Display| {
        format!(
            "cannot move {} to {}: {error}",
            from.display(),
            to.display()
        )
    };
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        Err(Errno::EXIST) => Err(taken(to)),
        Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP) => {
            if to.symlink_metadata().is_ok() {
                return Err(taken(to));
            }
            std::fs::rename(from, to).map_err(|error| failed(&error))
        }
        Err(error) => Err(failed(&error)),
    }
}
