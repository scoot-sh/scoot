---
title: "Native power actions with inline confirm"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Native power actions with inline confirm

Filed 2026-12-01 from [scootui-input-components](scootui-input-components.md),
at the end of the session that built the lab auth kit (#1048) and the secret
buffer (#1040). Serves **daily-drive**: [scoot-lock-and-greeter](scoot-lock-and-greeter.md),
`scootlock` and [scootgreet](scootgreet.md) compose these widgets.

## What

`PowerActions`: Suspend with no confirm; Restart and Shut down with an
inline confirm capsule ("Shut down now?", Cancel focused, a tinted
action), reverting after 10 s, no countdown. The widget emits an action;
the app performs it (logind `Can*` gating lives in
[greet-power](greet-power.md)). Use "Restart", not "Reboot", and change
scootbar's power menu label in the same PR so the desktop uses one word.
Lab gap: `auth-power-actions`.

## How

- Lab == native: the design source is the lab auth kit
  (`lab/src/scene/auth/*.vue`, tokens in `lab/src/tokens/auth.ts`, native
  twin `crates/scootui/src/surface/auth.rs`, brief
  `dev/research/input-components-2026-12/ux-brief.md`). Remove each
  `auth-*` gap in `lab/src/fidelity.ts` as native covers it, in the same PR.
- Follow the pattern #1061 set in `crates/scootui/src/entry/field.rs`: a
  pure state enum, paint into the caller's canvas from the tokens and the
  look, damage rects tested by painting real changes at fractional scales,
  0 allocations per paint (pinned with `count_allocations`), a redacted
  `Debug` for anything derived from a secret, goldens, and native preview
  PNGs posted beside the lab's.
- Reviews: scoot-reviewer plus, for anything touching auth text or
  secrets, a dedicated security pass; both posted as PR comments before
  merge.
