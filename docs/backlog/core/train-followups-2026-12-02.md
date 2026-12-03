---
title: "Follow-ups from the 2026-12-02 merge train: held password dots, glow-fade bench, chip lettering, scootlock idle-test flake"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Follow-ups from the 2026-12-02 merge train

Filed 2026-12-02. Non-blocking findings from the re-reviews of #1049,
#1055 and #1061. Serves **daily-drive** (lock screen, look apply).

## The gap and what to do

1. **Held dots while a password is checked (#1061 review).**
   `crates/scootui/src/entry/field.rs` `FieldPainter::paint` takes the dot
   count only from a live `PasswordEntry`, and `MaskState` can't be built
   outside the crate. A lock screen that wipes the entry at Enter (scootlock
   does, `lock/app.rs`) would draw the placeholder beside the spinner in
   "Checking" instead of the dots the lab shows. Add `held:
   Option<MaskState>` to `FieldView`, taken with `MaskState::of` just before
   `clear()`, and move scootlock onto `FieldPainter` so its `typed_chars()`
   goes. Do this before any locker or greeter adopts `FieldPainter`.
2. **Layout chip lettering (#1061 review).** The lab uppercases with
   `toUpperCase()` and tracks 0.04em (`lab/src/scene/auth/LayoutChip.vue`);
   native uses ASCII uppercase with no tracking (`field.rs`). Match them or
   name it in `lab/src/fidelity.ts`.
3. **Glow-fade cost at its worst case (#1055 review).** `glow.rs` `repaint`
   redraws `4 × (full_reach + radius)²` pixels per fade frame; the bench
   (`chrome_fade_frame_cost`) covers radius 12 only and predates the
   rebase. Add a row at `MAX_GLOW_RADIUS` and scale 2 and record the numbers.
4. **scootlock `a_locked_idle_locker_does_not_wake` flakes (#1049 review).**
   `crates/scootlock/tests/lock.rs:356-377` allows at most 2 voluntary
   context switches in 3 s after a fixed 500 ms settle. It failed once in 11
   local `cargo test` runs, and on main at `6bd8e6d9` (CI run, scootlock job,
   `lock.rs:372`), turning `ci-ok` red; the next commit's run passed. Wait
   for the frame callbacks to settle instead of sleeping. Until then a red
   scootlock job on this test is this flake, not a regression.

## Not in this ticket

The scootlock items already in
[scootlock-follow-ups](../../scootbar/backlog/scootlock-follow-ups.md)
(locked-buffer fold, weights) and the #1063 items in
[frosted-backdrops](./frosted-backdrops.md).
