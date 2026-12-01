---
title: "Native auth buttons, icon buttons and the focus chain"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Native auth buttons, icon buttons and the focus chain

Filed 2026-12-01 from [scootui-input-components](scootui-input-components.md),
at the end of the session that built the lab auth kit (#1048) and the secret
buffer (#1040). Serves **daily-drive**: [scoot-lock-and-greeter](scoot-lock-and-greeter.md),
`scootlock` and [scootgreet](scootgreet.md) compose these widgets.

## What

Native `Button` (primary, quiet, danger; rest, hover, pressed,
focus-visible, disabled, busy with a spinner that stops at
`BUSY_STOP_MS`) and `IconButton` (40 px), all 40 px capsules, primary as
the accent washed over the frosted surface (as the notification card's
buttons). The focus ring (2 px accent at a 2 px offset plus a 1 px
background outline), and wiring `entry::FocusChain` for keyboard-only
navigation (Tab, Shift+Tab, arrows, Enter, Escape) across field, picker,
session chip and power row. Lab gaps: `auth-button`, `auth-icon-button`,
`auth-focus-ring`, `auth-access-settings` (reduced motion, high contrast,
text scale).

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
