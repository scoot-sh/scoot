---
title: "Native auth clock, message line, busy and failure shake"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Native auth clock, message line, busy and failure shake

Filed 2026-12-01 from [scootui-input-components](scootui-input-components.md),
at the end of the session that built the lab auth kit (#1048) and the secret
buffer (#1040). Serves **daily-drive**: [scoot-lock-and-greeter](scoot-lock-and-greeter.md),
`scootlock` and [scootgreet](scootgreet.md) compose these widgets.

## What

- `Clock`: the big clock and the date kicker (full foreground), tabular
  digits, the hand-placed colon (two drawn dots sized to the stroke),
  12/24 h from `LC_TIME`, a minute tick only, damage the clock rect.
- `MessageLine`: info, error and lockout kinds, untrusted text through
  `scootui::bound_text` (`LOCK_MESSAGE` two lines, greeter messages
  512 bytes with at most 4, `PROMPT` 192/48). The countdown ticks once a
  minute, then once a second in the last minute. For a typed username,
  the lockout countdown comes only from the greeter's own uniform backoff
  (brief §1.5).
- The failure shake and busy timing driven from an app's frame loop
  (`shake_offset` and the spinner already exist in `entry/field.rs`), with
  no wakeups once settled.
Lab gaps: `auth-clock`, `auth-message-line`.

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
