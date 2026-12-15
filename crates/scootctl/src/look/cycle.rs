//! `scoot look next|prev|random` and timed previews (`apply --for`, `--keep`).
//!
//! Cycling walks the catalog in search order (user, installed,
//! home-manager, system, shipped), wrapping at either end. A timed preview
//! applies a look and reverts it after a delay: the revert records the
//! generation it reverts from and does nothing when a later apply moved it,
//! so a preview never undoes a newer choice.
//!
//! The revert survives the CLI dying: the previewing apply spawns a
//! detached child (its own session, stdio to null) that sleeps out the
//! delay and reverts through the same [`apply_with`] transaction under the
//! same lock. No resident daemon, no watcher, no work between swaps.

use std::path::{Path, PathBuf};
use std::time::Duration;

use scoot_look::grammar::is_name;
use scoot_look::state::{self, PREVIEW_FILE};

use super::apply::{ApplyOptions, PREVIEW_SUPERSEDED, apply_with};
use super::reload::{BarReload, CompositorReload};
use super::sync::{read_nix_claims, read_stylix_targets};
use scoot_look::catalog::Catalog;

/// How many times the detached reverter waits out a concurrent swap's
/// lock past each attempt's own wait before giving up loudly: twelve
/// five-second waits ride out a swap whose apps hang their bounded
/// reloads, while anything else (a refusal, a corrupt record) returns at
/// once. Nothing is held between attempts.
pub const REVERT_RETRIES: u32 = 12;
/// The wait between a reverter's lock-contention retries.
pub const REVERT_RETRY_DELAY: Duration = Duration::from_secs(5);

/// Which way `cycle_target` steps through the catalog.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Next,
    Prev,
}

/// The catalog neighbor of `current` in `step`'s direction, wrapping at
/// either end. `current` names the active look; when it is missing or no
/// longer in the catalog, `Next` starts at the first entry and `Prev` at
/// the last. `None` only when the catalog is empty.
pub fn cycle_target(catalog: &Catalog, current: Option<&str>, step: Step) -> Option<String> {
    ordered_candidates(catalog, current, step)
        .into_iter()
        .next()
}

/// Every catalog entry in cycle order starting with the neighbor in
/// `step`'s direction, wrapping at either end: the sequence `run_cycle`
/// tries, skipping past looks that refuse to apply so a missing font (or
/// any other refusal) never wedges `next`/`prev` on one press. `current`
/// itself is excluded (cycling always moves); when it is missing or no
/// longer in the catalog, `Next` starts at the first entry and `Prev` at
/// the last. Empty when the catalog is empty; a one-entry catalog
/// returns its only look.
pub fn ordered_candidates(catalog: &Catalog, current: Option<&str>, step: Step) -> Vec<String> {
    let n = catalog.entries.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![catalog.entries[0].name.clone()];
    }
    let Some(at) = current.and_then(|name| catalog.entries.iter().position(|e| e.name == name))
    else {
        return match step {
            Step::Next => catalog.entries.iter().map(|e| e.name.clone()).collect(),
            Step::Prev => catalog
                .entries
                .iter()
                .rev()
                .map(|e| e.name.clone())
                .collect(),
        };
    };
    let mut out = Vec::with_capacity(n - 1);
    for offset in 1..n {
        let index = match step {
            Step::Next => (at + offset) % n,
            Step::Prev => (at + n - offset % n) % n,
        };
        out.push(catalog.entries[index].name.clone());
    }
    out
}

/// One catalog entry, picked at random (`/dev/urandom`, modulo the
/// catalog length), never the active look: with more than one entry the
/// draw runs over every other look, so a second press always moves. `None`
/// only when the catalog is empty. A one-entry catalog returns its only
/// look.
pub fn random_target(catalog: &Catalog, current: Option<&str>) -> Option<String> {
    if catalog.entries.is_empty() {
        return None;
    }
    if catalog.entries.len() == 1 {
        return Some(catalog.entries[0].name.clone());
    }
    match current.and_then(|name| catalog.entries.iter().position(|entry| entry.name == name)) {
        // Draw in `0..n-1` and skip over the active entry: uniform over
        // every other look.
        Some(at) => {
            let draw = random_index(catalog.entries.len() - 1);
            let index = if draw >= at { draw + 1 } else { draw };
            Some(catalog.entries[index].name.clone())
        }
        None => Some(
            catalog.entries[random_index(catalog.entries.len())]
                .name
                .clone(),
        ),
    }
}

/// A random index in `0..n` (`n > 0`): eight bytes from the OS, reduced
/// modulo `n`. Falls back to a time-and-pid mix when the OS gives nothing
/// (a closed `/dev/urandom` on a strange box): still a pick, never a panic.
fn random_index(n: usize) -> usize {
    debug_assert!(n > 0);
    if let Ok(bytes) = capped_random(8)
        && bytes.len() == 8
    {
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes);
        return (u64::from_ne_bytes(word) % n as u64) as usize;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|age| age.subsec_nanos() as u64 ^ age.as_secs())
        .unwrap_or(0x9e3779b9);
    let mixed = nanos ^ (std::process::id() as u64).wrapping_mul(0x9e3779b97f4a7c15);
    (mixed % n as u64) as usize
}

/// At most eight bytes from `/dev/urandom`, short reads tolerated. `Err`
/// when the device cannot be opened or read at all.
fn capped_random(n: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let handle = std::fs::File::open("/dev/urandom")?;
    let mut bytes = Vec::new();
    handle.take(n as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A pending timed preview: what to revert to, and the generation the
/// previewing apply wrote. The reverter reverts only while the live
/// generation still equals `from_generation`; any later apply moved it and
/// the revert does nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// The look to restore, or `None` when the previewing apply was the
    /// first choice (reverting clears the layer).
    pub revert_to: Option<String>,
    /// The look whose wallpaper `revert_to` wore (`None`: its own), so the
    /// revert puts back the wallpaper as well as the look.
    pub revert_wallpaper: Option<String>,
    /// The generation the previewing apply wrote.
    pub from_generation: u64,
}

/// What reading the preview file found.
#[derive(Debug, PartialEq)]
pub enum PreviewRead {
    Present(Preview),
    Missing,
    Corrupt(String),
}

/// The preview file's JSON shape: `{"revert-to": NAME|null,
/// "from-generation": N, "id": HEX}`, plus `"revert-wallpaper": NAME` when
/// the look to restore wore another look's wallpaper. The id is fresh per
/// write (see [`preview_nonce`]).
fn preview_json(preview: &Preview) -> String {
    let revert_to = match &preview.revert_to {
        Some(name) => format!("\"{name}\""),
        None => "null".to_owned(),
    };
    let wallpaper = match &preview.revert_wallpaper {
        Some(name) => format!(",\"revert-wallpaper\":\"{name}\""),
        None => String::new(),
    };
    format!(
        "{{\"revert-to\":{revert_to}{wallpaper},\"from-generation\":{},\"id\":\"{}\"}}",
        preview.from_generation,
        preview_nonce()
    )
}

/// A fresh id for one preview file: sixteen hex digits from the OS (a
/// time-and-pid mix when it gives nothing). Every preview file gets its
/// own, so a failed-revert report names exactly the preview it failed,
/// never a later one at the same generation (generations restart at 1
/// once the record is gone).
fn preview_nonce() -> String {
    let word = match capped_random(8) {
        Ok(bytes) if bytes.len() == 8 => {
            let mut word = [0u8; 8];
            word.copy_from_slice(&bytes);
            u64::from_ne_bytes(word)
        }
        _ => {
            let age = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            (age.as_nanos() as u64) ^ (std::process::id() as u64).wrapping_mul(0x9e3779b97f4a7c15)
        }
    };
    format!("{word:016x}")
}

/// The id of the pending preview file, when it is well formed, carries
/// `from_generation` and has an id (files written before ids existed have
/// none). Read without the lock: a report keyed on it can only name the
/// preview this reverter was armed for, or none.
fn pending_preview_id(dir: &Path, from_generation: u64) -> Option<String> {
    let text = state::read_capped(&dir.join(PREVIEW_FILE)).ok()?;
    let preview = parse_preview(&text).ok()?;
    if preview.from_generation != from_generation {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let id = value.get("id")?.as_str()?;
    (!id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| id.to_owned())
}

/// Records a pending preview, atomically (temp file, sync, rename) under
/// the caller's lock. `revert_to` is a catalog name validated by the
/// grammar before it is stored, never a path.
pub fn write_preview(dir: &Path, preview: &Preview) -> Result<(), String> {
    for name in [&preview.revert_to, &preview.revert_wallpaper]
        .into_iter()
        .flatten()
    {
        if !is_name(name) {
            return Err(format!(
                "refusing to record a preview of `{name}`: not a look name"
            ));
        }
    }
    state::write_atomic(dir, PREVIEW_FILE, preview_json(preview).as_bytes())
}

/// Reads the preview file: capped, no-follow, regular-file only, like the
/// record. A missing file means no preview is pending (`--keep` says so,
/// the reverter exits quiet).
pub fn read_preview(dir: &Path) -> PreviewRead {
    let text = match state::read_capped(&dir.join(PREVIEW_FILE)) {
        Ok(text) => text,
        Err(error) if std::io::ErrorKind::NotFound == error.kind() => {
            return PreviewRead::Missing;
        }
        Err(error) => return PreviewRead::Corrupt(format!("{PREVIEW_FILE}: {error}")),
    };
    match parse_preview(&text) {
        Ok(preview) => PreviewRead::Present(preview),
        Err(reason) => PreviewRead::Corrupt(reason),
    }
}

fn parse_preview(text: &str) -> Result<Preview, String> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|error| format!("{PREVIEW_FILE}: invalid JSON: {error}"))?;
    let from_generation = value
        .get("from-generation")
        .and_then(|generation| generation.as_u64())
        .ok_or_else(|| format!("{PREVIEW_FILE}: missing `from-generation`"))?;
    let revert_to = match value.get("revert-to") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(name)) => {
            if !is_name(name) {
                return Err(format!(
                    "{PREVIEW_FILE}: `revert-to` must match [a-z0-9-]{{1,32}}, not `{name}`"
                ));
            }
            Some(name.clone())
        }
        Some(_) => {
            return Err(format!(
                "{PREVIEW_FILE}: `revert-to` must be a look name or null"
            ));
        }
    };
    let revert_wallpaper = match value.get("revert-wallpaper") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(name)) if is_name(name) => Some(name.clone()),
        Some(_) => {
            return Err(format!(
                "{PREVIEW_FILE}: `revert-wallpaper` must be a look name or null"
            ));
        }
    };
    Ok(Preview {
        revert_to,
        revert_wallpaper,
        from_generation,
    })
}

/// Forgets a pending preview. Missing is fine (a `--keep` after the revert
/// already ran, or after a plain apply cleared it).
pub fn clear_preview(dir: &Path) {
    std::fs::remove_file(dir.join(PREVIEW_FILE)).ok();
}

/// What the detached reverter did.
#[derive(Debug, PartialEq)]
pub enum RevertOutcome {
    /// Back on the previous look (or the layer cleared, when the
    /// previewing apply was the first choice).
    Reverted { name: Option<String> },
    /// A later apply moved the generation (or `--keep` cleared the file):
    /// the preview stays out of its way.
    Superseded,
    /// No preview file at all.
    NothingPending,
}

/// Reverts a timed preview through the same transaction an apply uses,
/// under the same lock — but only while the live generation still equals
/// `from_generation`. Anything else (a later apply moved it, `--keep`
/// cleared it, no file) reverts nothing.
///
/// Never holds the state lock across the revert itself: [`apply_with`]
/// takes it, so holding one here would deadlock the reverter against
/// itself. The preview file is removed only when it still carries this
/// preview's generation, so a newer preview's file is never cleared.
#[allow(clippy::too_many_arguments)]
pub fn revert_if_current(
    from_generation: u64,
    catalog: &Catalog,
    cache: &Path,
    state_dir: &Path,
    config: Option<&Path>,
    compositor: &mut dyn CompositorReload,
    bars: &[&dyn BarReload],
    checks: &dyn super::apply::Checks,
    dconf: &dyn super::toolkit::Dconf,
    leaves: &dyn super::leaves::Leaves,
    lock_wait: Duration,
) -> Result<RevertOutcome, String> {
    // Like an apply: the state dir must exist before the lock is taken.
    // (The previewing apply created it; this only hardens a reverter
    // racing a deleted state.)
    std::fs::create_dir_all(state_dir)
        .map_err(|error| format!("cannot use state dir {}: {error}", state_dir.display()))?;
    {
        let _lock = state::acquire_lock(state_dir, lock_wait)
            .map_err(|error| format!("cannot lock the state dir: {error}"))?;
        match read_preview(state_dir) {
            PreviewRead::Missing => return Ok(RevertOutcome::NothingPending),
            PreviewRead::Corrupt(reason) => {
                clear_preview(state_dir);
                return Err(format!(
                    "the pending preview is corrupt ({reason}): dropped"
                ));
            }
            PreviewRead::Present(preview) if preview.from_generation != from_generation => {
                // A newer preview replaced this one's file: its own
                // reverter owns that file now.
                return Ok(RevertOutcome::Superseded);
            }
            PreviewRead::Present(_) => {}
        }
        match state::read_record(state_dir) {
            state::RecordRead::Present(record) if record.generation != from_generation => {
                clear_preview(state_dir);
                return Ok(RevertOutcome::Superseded);
            }
            state::RecordRead::Present(_) => {}
            // No recorded choice (a concurrent unapply, or the state
            // cleared under the preview): nothing holds the preview, so
            // the file is dead.
            state::RecordRead::Missing => {
                clear_preview(state_dir);
                return Ok(RevertOutcome::Superseded);
            }
            state::RecordRead::Corrupt(reason) => {
                return Err(format!(
                    "cannot revert the preview: the recorded choice is corrupt ({reason})"
                ));
            }
        }
        // The lock drops here, before the revert takes its own.
    }
    let preview = match read_preview(state_dir) {
        PreviewRead::Present(preview) => preview,
        // Cleared between the check and the revert (`--keep` won the
        // race): staying out of its way is the correct revert.
        PreviewRead::Missing => return Ok(RevertOutcome::Superseded),
        PreviewRead::Corrupt(reason) => {
            return Err(format!(
                "the pending preview is corrupt ({reason}): dropped"
            ));
        }
    };
    if preview.from_generation != from_generation {
        // Replaced between the check and the revert: a newer preview owns
        // the file now. Touch nothing; its own reverter owns it.
        return Ok(RevertOutcome::Superseded);
    }
    let outcome = match &preview.revert_to {
        Some(name) => {
            let options = ApplyOptions {
                lock_wait,
                no_toolkit: false,
                trust: false,
                no_helix: false,
                no_btop: false,
                no_leaves: false,
                from_compositor: false,
                preview: false,
                // Atomic with the revert itself: a newer apply between
                // the pre-check above and this swap refuses here instead
                // of undoing that newer choice.
                only_if_generation: Some(from_generation),
                // The wallpaper the restored look wore, exactly: a
                // preview of the same look with another wallpaper must
                // not keep the previewed one.
                wallpaper: match &preview.revert_wallpaper {
                    Some(from) => super::apply::WallpaperChoice::Look(from.clone()),
                    None => super::apply::WallpaperChoice::Own,
                },
                nix_claims: read_nix_claims(),
                stylix_targets: read_stylix_targets(),
            };
            match apply_with(
                name, &options, catalog, cache, state_dir, config, compositor, bars, checks, dconf,
                leaves,
            ) {
                Ok(_) => RevertOutcome::Reverted {
                    name: Some(name.clone()),
                },
                Err(failure) if failure.message.starts_with(PREVIEW_SUPERSEDED) => {
                    forget_if_same(state_dir, &preview, lock_wait);
                    return Ok(RevertOutcome::Superseded);
                }
                Err(failure) => {
                    return Err(format!("{REVERT_FAILED_PREFIX}{failure}"));
                }
            }
        }
        None => match unapply(
            state_dir,
            compositor,
            bars,
            lock_wait,
            Some(from_generation),
            dconf,
        )? {
            true => RevertOutcome::Reverted { name: None },
            false => RevertOutcome::Superseded,
        },
    };
    forget_if_same(state_dir, &preview, lock_wait);
    Ok(outcome)
}

/// Whether a revert failure is a busy state-dir lock (a swap running
/// now): worth retrying, unlike a refusal or a corrupt record, which a
/// retry would only repeat. Matches [`scoot_look::state::LOCK_CONTENDED`].
pub fn is_lock_contention(message: &str) -> bool {
    message.contains(scoot_look::state::LOCK_CONTENDED)
}

/// Reverts a timed preview, retrying while a concurrent swap holds the
/// state-dir lock: each attempt re-runs [`revert_if_current`]'s guards, so
/// a newer choice that lands mid-wait stands the revert down instead of
/// being undone. Only lock contention retries (up to `retries` waits of
/// `retry_delay` past each attempt's own `lock_wait`); anything else —
/// a refusal, a corrupt record, a failed revert — returns at once, since a
/// retry could only repeat it (or, after a rolled-back revert, re-apply).
#[allow(clippy::too_many_arguments)]
pub fn revert_with_retry(
    from_generation: u64,
    catalog: &Catalog,
    cache: &Path,
    state_dir: &Path,
    config: Option<&Path>,
    compositor: &mut dyn CompositorReload,
    bars: &[&dyn BarReload],
    checks: &dyn super::apply::Checks,
    dconf: &dyn super::toolkit::Dconf,
    leaves: &dyn super::leaves::Leaves,
    lock_wait: Duration,
    retries: u32,
    retry_delay: Duration,
) -> Result<RevertOutcome, String> {
    let mut waits = 0;
    loop {
        match revert_if_current(
            from_generation,
            catalog,
            cache,
            state_dir,
            config,
            compositor,
            bars,
            checks,
            dconf,
            leaves,
            lock_wait,
        ) {
            Err(message) if is_lock_contention(&message) && waits < retries => {
                waits += 1;
                std::thread::sleep(retry_delay);
            }
            outcome => return outcome,
        }
    }
}

/// The failed-revert report inside a state dir: the id of the preview file
/// a detached reverter could not revert, and why. Written only by a
/// reverter that failed (its stdio is null, so this and a notification are
/// the only ways the failure reaches the user); `scoot look current`
/// reports it while that same preview file is still pending, and `--keep`
/// removes it.
pub const REVERT_FAILED_FILE: &str = "look-preview-failed.json";

/// The longest failure message the report keeps, like a notification body.
const REVERT_FAILED_MAX: usize = 400;

/// How [`revert_if_current`] opens a failed swap's message; stripped from
/// the report, whose own wording already says so.
const REVERT_FAILED_PREFIX: &str = "the preview could not revert: ";

/// The detached reverter's whole job: [`revert_with_retry`], then, when it
/// fails for any reason (a refusal, a corrupt record, a lock that never
/// freed), a report the user can see. The failure is written to
/// [`REVERT_FAILED_FILE`] for `scoot look current` and posted once through
/// `notify` (the same best-effort desktop notification a look swap with no
/// terminal posts). Both are best-effort: neither can turn the failure
/// into something else, and the error is still returned. A revert that
/// lands or stands down reports nothing.
#[allow(clippy::too_many_arguments)]
pub fn revert_or_report(
    from_generation: u64,
    catalog: &Catalog,
    cache: &Path,
    state_dir: &Path,
    config: Option<&Path>,
    compositor: &mut dyn CompositorReload,
    bars: &[&dyn BarReload],
    checks: &dyn super::apply::Checks,
    dconf: &dyn super::toolkit::Dconf,
    leaves: &dyn super::leaves::Leaves,
    lock_wait: Duration,
    retries: u32,
    retry_delay: Duration,
    notify: &dyn Fn(&str, &str),
) -> Result<RevertOutcome, String> {
    // The preview this reverter was armed for, named before the revert
    // can drop or replace its file.
    let preview_id = pending_preview_id(state_dir, from_generation);
    let outcome = revert_with_retry(
        from_generation,
        catalog,
        cache,
        state_dir,
        config,
        compositor,
        bars,
        checks,
        dconf,
        leaves,
        lock_wait,
        retries,
        retry_delay,
    );
    if let Err(message) = &outcome {
        let message = super::truncate(failure_reason(message), REVERT_FAILED_MAX);
        // Only a report that names its preview can be shown, so without
        // an id (a corrupt or old-format file) the notification is all.
        if let Some(id) = &preview_id {
            let report = serde_json::json!({
                "preview-id": id,
                "message": message,
            });
            state::write_atomic(state_dir, REVERT_FAILED_FILE, report.to_string().as_bytes()).ok();
        }
        let still_pending =
            preview_id.is_some() && pending_preview_id(state_dir, from_generation) == preview_id;
        let next = match state::read_record(state_dir) {
            // `--keep` keeps only a preview whose generation is still
            // live: a refused revert that rolled back wrote a newer one.
            state::RecordRead::Present(record)
                if still_pending && record.generation == from_generation =>
            {
                format!(
                    "{} stays: `scoot look apply --keep` keeps it, or apply another look",
                    record.name
                )
            }
            // The preview file is gone (dropped as corrupt), or the
            // revert rolled back past it: nothing is left to keep.
            state::RecordRead::Present(record) => {
                format!("{} stays until another look is applied", record.name)
            }
            // A preview made over no look reverts by clearing the record:
            // the clear itself landed, only some apps kept the old layer.
            state::RecordRead::Missing => {
                "no look is recorded now: apply one to set it everywhere".to_owned()
            }
            state::RecordRead::Corrupt(_) => "apply a look to replace it".to_owned(),
        };
        notify(
            "look: the preview did not revert",
            &format!("{message}. {next}"),
        );
    }
    outcome
}

/// A revert failure without the wording that says it was a revert: the
/// notification's summary and `current`'s note already say so.
fn failure_reason(message: &str) -> &str {
    [REVERT_FAILED_PREFIX, "cannot revert the preview: "]
        .iter()
        .find_map(|prefix| message.strip_prefix(prefix))
        .unwrap_or(message)
}

/// Forgets a failed-revert report. Missing is fine.
pub fn clear_revert_failure(dir: &Path) {
    std::fs::remove_file(dir.join(REVERT_FAILED_FILE)).ok();
}

/// The note `scoot look current` shows for a failed revert: only while
/// the very preview that failed is still pending. The report names its
/// preview file by that file's id, and every preview file gets a fresh
/// one; `--keep` and every plain apply remove the file. So nothing that
/// settles or replaces the preview (a later apply, a newer preview at a
/// generation restarted from 1, a `--keep` racing the report's write) can
/// show an old failure. `live_generation` must match the preview's too.
/// A missing, unreadable or malformed report is no note (never an error:
/// the report only ever adds information). Control characters are dropped
/// so the note prints as one plain line.
pub fn revert_failure_note(dir: &Path, live_generation: u64) -> Option<String> {
    let text = state::read_capped(&dir.join(REVERT_FAILED_FILE)).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let id = value.get("preview-id")?.as_str()?;
    if pending_preview_id(dir, live_generation).as_deref() != Some(id) {
        return None;
    }
    let message: String = value
        .get("message")?
        .as_str()?
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    Some(format!(
        "the timed preview did not revert: {}",
        super::truncate(&message, REVERT_FAILED_MAX)
    ))
}

/// Forgets the preview file, but only when it still carries this preview:
/// a newer preview armed during the revert owns its own file.
fn forget_if_same(state_dir: &Path, preview: &Preview, lock_wait: Duration) {
    if state::acquire_lock(state_dir, lock_wait).is_ok()
        && read_preview(state_dir) == PreviewRead::Present(preview.clone())
    {
        clear_preview(state_dir);
    }
}

/// Clears the look layer: the record and the link go away and every running
/// app reloads scoped to the look, landing without a layer. Startup with no
/// record runs the same way, so this is converge, not invention. The
/// preview's owned toolkit keys are restored first (through
/// [`toolkit_off`], best-effort like the reloads: with no record left,
/// the next apply would otherwise adopt the preview's values as the
/// user's own baseline); toolkit files stay (marked ones converge on the
/// next apply, unmarked ones were never touched). Refusals are best-effort
/// here (there is no newer choice to roll toward): they are reported, and
/// the choice stays cleared.
///
/// `expect_generation` guards the clear the way [`ApplyOptions`]'s guard
/// does the reverting swap: when the live generation moved past it, the
/// choice belongs to a newer apply and nothing is cleared (`Ok(false)`).
/// `Ok(true)` cleared it.
pub fn unapply(
    state_dir: &Path,
    compositor: &mut dyn CompositorReload,
    bars: &[&dyn BarReload],
    lock_wait: Duration,
    expect_generation: Option<u64>,
    dconf: &dyn super::toolkit::Dconf,
) -> Result<bool, String> {
    let _lock = state::acquire_lock(state_dir, lock_wait)
        .map_err(|error| format!("cannot lock the state dir: {error}"))?;
    if let Some(want) = expect_generation {
        let live = match state::read_record(state_dir) {
            state::RecordRead::Present(record) => Some(record.generation),
            state::RecordRead::Missing => None,
            state::RecordRead::Corrupt(reason) => {
                return Err(format!(
                    "cannot revert the preview: the recorded choice is corrupt ({reason})"
                ));
            }
        };
        if live != Some(want) {
            return Ok(false);
        }
    }
    // Best-effort, before the record (and its ownership maps) goes away:
    // without this the preview's keys survive with no record, and the
    // next apply adopts them as user values. The restore's notes have no
    // channel on the detached path (stdio is null), so they are dropped;
    // reload refusals below stay errors because they mean apps visibly
    // kept the old layer.
    if let state::RecordRead::Present(mut record) = state::read_record(state_dir) {
        let _ = super::toolkit::toolkit_off(state_dir, &mut record, dconf);
    }
    std::fs::remove_file(state_dir.join(state::RECORD_FILE)).ok();
    std::fs::remove_file(state_dir.join(state::LINK_NAME)).ok();
    let mut refusals = Vec::new();
    let mut fade = None;
    match compositor.reload_look() {
        Ok(reloaded) => fade = reloaded.fade,
        Err(super::reload::ReloadError::NotRunning(_)) => {}
        Err(super::reload::ReloadError::Refused(message))
        | Err(super::reload::ReloadError::Unanswered(message)) => {
            refusals.push(format!("compositor: {message}"));
        }
    }
    for bar in bars {
        match bar.reload_look(fade.as_ref()) {
            Ok(_) | Err(super::reload::ReloadError::NotRunning(_)) => {}
            Err(super::reload::ReloadError::Refused(message))
            | Err(super::reload::ReloadError::Unanswered(message)) => {
                refusals.push(format!("bar {}: {message}", bar.display()));
            }
        }
    }
    if refusals.is_empty() {
        Ok(true)
    } else {
        Err(format!(
            "the choice cleared but some apps kept the old layer: {}",
            refusals.join("; ")
        ))
    }
}

/// Keeps a timed preview: forgets the pending revert, staying on the
/// current look. Refuses when no preview is pending, or when a later apply
/// already superseded it (the file is dead then, and is cleared).
pub fn keep_preview(state_dir: &Path, lock_wait: Duration) -> Result<String, String> {
    // Like an apply: the state dir must exist before the lock is taken,
    // and an unwritable one refuses loudly rather than misreporting.
    std::fs::create_dir_all(state_dir)
        .map_err(|error| format!("cannot use state dir {}: {error}", state_dir.display()))?;
    let _lock = state::acquire_lock(state_dir, lock_wait)
        .map_err(|error| format!("cannot lock the state dir: {error}"))?;
    let preview = match read_preview(state_dir) {
        PreviewRead::Missing => {
            return Err("no timed preview is pending".to_owned());
        }
        PreviewRead::Corrupt(reason) => {
            clear_preview(state_dir);
            return Err(format!(
                "the pending preview is corrupt ({reason}): dropped"
            ));
        }
        PreviewRead::Present(preview) => preview,
    };
    let record = match state::read_record(state_dir) {
        state::RecordRead::Present(record) => record,
        state::RecordRead::Missing => {
            clear_preview(state_dir);
            return Err("no timed preview is pending".to_owned());
        }
        state::RecordRead::Corrupt(reason) => {
            return Err(format!("the recorded choice is corrupt: {reason}"));
        }
    };
    if record.generation != preview.from_generation {
        clear_preview(state_dir);
        return Err(format!(
            "no timed preview is pending: {} moved past it",
            record.name
        ));
    }
    clear_preview(state_dir);
    // Keeping the preview answers a failed revert: the look stays on
    // purpose now, so `current` stops reporting the failure.
    clear_revert_failure(state_dir);
    Ok(record.name)
}

/// The detached reverter's argv: the same binary re-invoked with the hidden
/// `_preview-revert` verb, the state dir pinned (absolute) and the socket
/// when the previewing apply named one explicitly.
pub fn reverter_argv(
    exe: &Path,
    state_dir: &Path,
    socket: Option<&Path>,
    from_generation: u64,
    after_secs: u64,
) -> (PathBuf, Vec<String>) {
    let mut args = vec![
        "look".to_owned(),
        "--state".to_owned(),
        state_dir.display().to_string(),
    ];
    if let Some(socket) = socket {
        args.push("--socket".to_owned());
        args.push(socket.display().to_string());
    }
    args.push("_preview-revert".to_owned());
    args.push("--from".to_owned());
    args.push(from_generation.to_string());
    args.push("--after".to_owned());
    args.push(after_secs.to_string());
    (exe.to_owned(), args)
}

/// Spawns the detached reverter: its own session (a terminal closing on
/// the previewing CLI sends no HUP to it), stdio to null, no wait. The
/// parent exits immediately; the child sleeps out the delay, then reverts
/// only while the generation still matches.
pub fn spawn_reverter(exe: &Path, args: &[String]) -> Result<(), String> {
    let mut command = std::process::Command::new(exe);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // A new session: surviving the terminal closing is the point of
        // the detached child (the design's "`--for` revert ... survives
        // the terminal closing").
        //
        // SAFETY: `pre_exec` runs after `fork`, before `exec`. The closure
        // does nothing but the async-signal-safe `setsid` syscall (no
        // allocation, no locks), which is exactly what `pre_exec` allows.
        unsafe {
            command.pre_exec(|| {
                rustix::process::setsid()
                    .map(|_| ())
                    .map_err(std::io::Error::from)
            });
        }
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("cannot start the preview reverter: {error}"))
}

#[cfg(test)]
mod tests;
