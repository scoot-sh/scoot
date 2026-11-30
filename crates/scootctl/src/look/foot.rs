//! The foot leaf after a swap: notes only, never a signal or a refusal.
//!
//! Split out of `apply.rs` so that file shrinks instead of growing:
//! the one-time-setup note and the include scan live here.

use std::path::Path;

use scoot_look::catalog::config_home;

#[cfg(test)]
mod tests;

/// The foot leaf after a swap: new terminals read the rendered `foot.ini`
/// through the state link, so the reply names the one-time setup until the
/// user's `foot.ini` includes it, and says running terminals keep their
/// palette either way.
///
/// No signal is ever sent: foot never re-reads its config, and `SIGUSR1` /
/// `SIGUSR2` only switch between the two palettes loaded at foot start —
/// after a swap those are the old colors, so signaling would flip running
/// terminals stale instead of applying the new look. A live OSC push into
/// running ptys stays research-only: it can interleave with a program's own
/// output. Best-effort notes only, never a refusal.
pub(crate) fn foot_notes(
    merged: &scoot_look::ResolvedLook,
    state_dir: &Path,
    config: Option<&Path>,
) -> Vec<String> {
    if merged.terminal.is_none() {
        return Vec::new();
    }
    if foot_include_present(config) {
        return vec![
            "foot: new terminals read the look's colors; running terminals keep their palette until restart".to_owned(),
        ];
    }
    // No foot.ini of the user's: a scoot session's own default (through
    // XDG_CONFIG_DIRS) already carries the look.
    if !user_foot_ini(config).is_some_and(|path| path.exists()) {
        return vec![format!(
            "foot: new terminals in a scoot session take the look's colors, font and padding (you have no foot.ini; a foot.ini of your own that includes `{}` keeps the colors); running terminals keep their palette until restart",
            state_dir.join("look/foot.ini").display()
        )];
    }
    vec![format!(
        "foot: new terminals follow the look once foot.ini includes `{}`; running terminals keep their palette until restart",
        state_dir.join("look/foot.ini").display()
    )]
}

/// The user's own `foot.ini`: under `config` when given, else the config
/// home. `None` when no home resolves.
fn user_foot_ini(config: Option<&Path>) -> Option<std::path::PathBuf> {
    let base = match config {
        Some(dir) => dir.to_owned(),
        None => {
            let xdg = std::env::var_os("XDG_CONFIG_HOME");
            let home = std::env::var_os("HOME");
            config_home(xdg.as_deref(), home.as_deref())?
        }
    };
    Some(base.join("foot/foot.ini"))
}

/// Whether the user's `foot.ini` already includes a look fragment: any
/// uncommented `include` line naming `look/foot.ini`. A missing or
/// unreadable file counts as absent: the setup hint covers creating it.
fn foot_include_present(config: Option<&Path>) -> bool {
    let Some(path) = user_foot_ini(config) else {
        return false;
    };
    // The user's own file: home-manager links it into the store, so
    // symlinks are followed here, like the shadowed-keys read. The
    // line scan itself is shared with `scoot look wiring`.
    super::wiring::foot_include_present(&path)
}
