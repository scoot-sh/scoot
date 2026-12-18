//! `TryExec`: whether an entry's program is there to run (Desktop Entry
//! Specification, "Recognized desktop entry keys").
//!
//! The value's first word is the program: a path when it holds a `/`,
//! else a name looked up on `$PATH`. It counts only when it is a regular
//! file this process may execute: `access(X_OK)` answers for the real uid
//! and gid, with ACLs and capabilities, where a mode-bits read would lie,
//! and a directory (whose execute bit means search) never counts.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

/// Whether `try_exec` (the key's raw value) names a program that can be
/// run, looked up on `path_dirs` (`$PATH`, in order) when it has no `/`.
/// An empty value, or one of only spaces, names nothing and counts as
/// there: the key means nothing then, and the entry shows.
pub fn found(try_exec: &str, path_dirs: &[PathBuf]) -> bool {
    let target = try_exec.split([' ', '\t']).next().unwrap_or("");
    if target.is_empty() {
        return true;
    }
    if target.contains('/') {
        return is_executable(Path::new(target));
    }
    path_dirs.iter().any(|dir| is_executable(&dir.join(target)))
}

/// A regular file the kernel would let this process execute.
pub fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file())
        .unwrap_or(false)
        && rustix::fs::access(path, rustix::fs::Access::EXEC_OK).is_ok()
}
