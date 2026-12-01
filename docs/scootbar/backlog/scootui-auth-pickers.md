---
title: "Native avatar, user picker and session picker"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Native avatar, user picker and session picker

Filed 2026-12-01 from [scootui-input-components](scootui-input-components.md),
at the end of the session that built the lab auth kit (#1048) and the secret
buffer (#1040). Serves **daily-drive**: [scoot-lock-and-greeter](scoot-lock-and-greeter.md),
`scootlock` and [scootgreet](scootgreet.md) compose these widgets.

## What

- `Avatar`: a picture (decoded once) or initials on a per-user hue from the
  lab's curated set of ten (no olive band), with initials ≥4.5:1. The
  curated list must move into a shared place (likely `scoot-look`'s
  `app_color` or a sibling) so the lab and native read one table.
- `UserPicker`: typed-name-only by default, a configured list opt-in; the
  chosen user as the lock screen's avatar + name row, others in a frosted
  menu on demand; raw login as identity (`OTHER_USER` sentinel); the
  duplicate-name check through `nameKey` semantics (default-ignorables
  removed, fillers and U+2800 as space), showing logins on a collision.
- `SessionPicker`: a 40 px capsule in the greeter's bottom-right group,
  opening upward; one popup at a time.
- Builds on `entry::Selector` and `entry::List`.
Lab gaps: `auth-avatar`, `auth-user-picker`, `auth-session-picker`.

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
