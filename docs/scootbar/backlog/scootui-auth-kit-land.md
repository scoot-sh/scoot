---
title: "Land the lab auth kit (#1048) after #1038 and #1039"
status: "open"
area: "scootbar"
priority: "high"
blocked: null
---

# Land the lab auth kit (#1048) after #1038 and #1039

Filed 2026-12-01 from [scootui-input-components](scootui-input-components.md).
Serves **daily-drive**: it is the design source every native auth widget and
both screens ([scoot-lock-and-greeter](scoot-lock-and-greeter.md),
[scootgreet](scootgreet.md)) build on.

## Done

PR #1048 (branch `claude/scootui-auth-kit`, head `31ca406f`) is reviewed
clean: scoot-reviewer "merge" after three rounds and a security pass "clean",
both posted as PR comments. CI was **25/25 green** on `31ca406f`. It adds:

- the lab auth kit (`lab/src/scene/auth/*.vue`) and its Auth kit showcase,
  with agent hooks (`lab.setAuthKit`, `lab.authKitReport`,
  `lab.setReducedMotion`) and a lab reduced-motion switch;
- `boundText` with its native twin `scootui::bound_text`, pinned by the
  shared fixture `lab/tests/fixtures/bound-text.json`;
- native token twins in `crates/scootui/src/surface/auth.rs`;
- an `auth-*` fidelity gap for every component not yet native;
- the settled design numbers in the PR body, which #1038 and #1041 adopt.

It did not merge on 2026-12-01: by the time CI finished, #1038 (greeter
mocks) and #1039 (bar shapes) had merged, and the rebase conflicts in
`lab/README.md`, `lab/src/fidelity.ts`, `lab/src/scene/Desktop.vue` and
`lab/src/state.ts`.

## Next

1. Rebase onto main. Keep #1038's greeter surface and hooks next to the
   authkit surface. Check that `Surface` lists each name once, that fidelity
   ids stay unique, and that `drawnGaps` covers lock, greeter and the
   `auth-*` ids.
2. Re-run the lab checks (typecheck, `vitest run` three times, build,
   `look-leaves.py --check`, parity) and `soft-egl cargo nextest run -p
   scootui`. Ask the reviewer for a short check of the conflict resolution,
   post it, wait for green CI, then merge.
3. Then [greet-lab-adopt-auth-kit](greet-lab-adopt-auth-kit.md) and the
   scootlock adoption entry swap their copies for the kit (`boundText`,
   numbers, `auth-backdrop`), and
   [scootui-auth-native-field](scootui-auth-native-field.md) lands #1061.
