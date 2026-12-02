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

**Secret store, decided at the #1049 rebase (2026-12-02).** scootlock stays on
its own `sys/mem.rs` page (mlocked, `MADV_DONTDUMP`, `MADV_WIPEONFORK`), handed
to the field as `PasswordEntry<&'static mut [u8]>`; it refuses to start when
the page cannot be mapped, which is stronger than `SecretBuf::locked`'s heap
fallback. The auth worker's copy lives in the same kind of page. Left to do:
fold `sys/mem.rs` onto `scootbg_mem::LockedRegion` (one implementation of the
mlock/wipe logic, keeping the refuse-to-start check), and draw the dots from
the field's own paint (#1061) instead of `typed_chars()` in `lock/app.rs`.
Also open from the #1049 security review: the idle-wakeup test
(`tests/lock.rs`, `a_locked_idle_locker_does_not_wake`) flaked once in 11
`cargo test` runs (wait for frame callbacks instead of a fixed 500 ms settle);
the kicker, initials, layout chip and name still use 700 where the lab uses
600/500 (#1045 weights make this closable).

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
