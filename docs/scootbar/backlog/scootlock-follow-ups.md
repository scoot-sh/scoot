---
title: "scootlock follow-ups: shared auth kit, ready signal, spec gaps"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# scootlock follow-ups: shared auth kit, ready signal, spec gaps

Filed 2026-12-01 by the scootlock session. Serves **daily-drive**: scootlock
(#1049) is the themed lock screen; these close the gaps it shipped with.
State at filing: #1041 (lab mocks, spec `dev/design/scootlock.md`) merged;
#1049 (`crates/scootlock`, branch `claude/scoot-lock-screen-client-onx93v`)
and #1065 (Nix `desktop.idle.lock.daemon = "scootlock"`, branch
`claude/scoot-lock-screen-client-onx93v-nix`) were reviewed clean (code and
security, review comments on the PRs) and waiting on CI. Check whether they
merged before starting.

**Held at the 2026-12-01 deadline, do this first.** #1049's CI went green
(27/27) at `4ce6074e`, but #1040 (`abcb562c`) then changed
`scootui::entry::PasswordEntry` into an owning, `SecretBuf`-backed type, and
scootlock no longer compiles against main (37 errors). #1049 was therefore not
merged. The rebase onto main (CI filters unioned with #1030's `lab_gl`) and
the start of the adaptation are on branch
`claude/scoot-lock-screen-client-onx93v-rebase`. At `e6ca61ab` it compiles against
#1040 (the field is `PasswordEntry` over `SecretBuf::locked`, paste refused,
`set_disabled` while checking) and `nextest -p scootlock` passes 116/116;
it has had **no review yet**. Open decisions there: (a) `SecretBuf::locked`
falls back to the heap with only a warning, where scootlock used to refuse to
start without its locked page — decide whether to refuse (one check in
`lock/mod.rs`; a security reviewer should weigh in); (b) the auth worker's copy
still lives in scootlock's own `sys/mem.rs` page, not a `SecretBuf`. Finish adopting `SecretBuf`
(item 1's buffer swap becomes part of this), re-run `scoot-reviewer` and a
security review on the diff (secret handling changed), force-push to #1049's
branch and merge on green CI; then rebase #1065 (drop #1049's commits) and
merge it.

## The gap

1. **Shared auth kit.** The scootui input-components work (#1040
   `SecretBuf` + `PasswordEntry::key()`/`set_disabled()`, #1048 lab auth kit,
   the design source of truth) landed or is landing after scootlock. scootlock
   keeps its own mlocked buffer behind one module (`crates/scootlock/src/secret*`)
   and its own field. Adopt both. #1048's review settled numbers that differ
   from #1041: date kicker in full foreground (80 % measured 3.8–4.2:1);
   clock glow alpha 51 dark / 28 light of 255; the backdrop gap id is
   `auth-backdrop` (drop `lock-backdrop`); the sanitizer is `boundText`
   (`lab/src/scene/auth/text.ts`) plus `scootui::bound_text` (drop
   `cleanMessage`); lockout at 0 s reads "You can try again now."; message
   row two lines (already so). Apply them in the lab and in scootlock in one
   PR (Lab == native).
2. **Ready signal.** scootlock stays in the foreground and has no ready
   signal, so the Nix `scoot-locker` wrapper polls `scoot msg locked`
   (true at *accept*, up to `LOCK_VBLANK_TIMEOUT` 1 s before the blank frame
   is shown) for 5 s / 30 s (`--before-sleep`). Add a ready fd or fork after
   the protocol's `locked` event plus one presented frame per output, and
   make the wrapper wait on it. Also give "never locked" and "stopped while
   locked" distinct exit codes (security review L7).
3. **Spec gaps** (`dev/design/scootlock.md`, `lab/src/fidelity.ts`
   `gap:scootlock`, which should turn native for what has shipped):
   text side is hard-coded left (needs look keys `[apps.scootlock] text-side`
   and `fonts.display` in scoot-look plus the scene `composition` rule:
   frostline and sumi put text over their subject today); no `--output NAME`;
   avatar fill is the look accent, not `app_color(username)`; clock weight 300
   and kicker 600 need `load_weighted` generalized on InterVariable; no
   spinner / failed shake / reduced motion; AccountsService picture not read.
4. **Untested paths:** output hotplug (headless scoot cannot add an output at
   runtime: add an IPC/test hook or a nested test); the missing
   `ext_session_lock_manager_v1` refusal.
5. **Memory:** a full-frame scene plus two SHM buffers per output (~24 MB at
   1080p, ~100 MB at 4K); the spec budgets one persistent buffer.

## Not in this ticket

Making scootlock the default (`scootlock-default-locker`); the compositor
`lock` action and idle-lock config (`core/lock-action-and-idle-lock`).
