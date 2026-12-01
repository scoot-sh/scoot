---
title: "Land the native password field (#1061) and finish its fidelity gaps"
status: "open"
area: "scootbar"
priority: "high"
blocked: "scootui-auth-kit-land"
---

# Land the native password field (#1061) and finish its fidelity gaps

Filed 2026-12-01 from [scootui-input-components](scootui-input-components.md),
at the end of the session that built the lab auth kit (#1048) and the secret
buffer (#1040). Serves **daily-drive**: [scoot-lock-and-greeter](scoot-lock-and-greeter.md),
`scootlock` and [scootgreet](scootgreet.md) compose these widgets.

## Done

PR #1061 (branch `claude/scootui-password-paint`, last head `7a736de8`) is
reviewed clean by scoot-reviewer and by a security pass, both posted on the
PR: `entry/field.rs` (`PasswordFieldState`, paint, `shake_offset`,
`MaskState`-based damage, caret at `caret_chars()`), `field_glyph.rs`
(⇪, padlock, failure glyph, spinner arc), the Caps Lock indicator and layout
chip (their gaps removed), and `auth-password-field` narrowed. It is stacked
on #1040 (merged) and #1048 (the lab auth kit, see
[scootui-auth-kit-land](scootui-auth-kit-land.md)), so it missed the
2026-12-01 deadline on CI time alone.

## Next

1. Once #1048 is on main: rebase #1061 onto main, check that its own diff
   (`git diff <merge-base> HEAD -- crates/scootui/src/entry lab/`) matches
   the reviewed `0a47d504`+`7a736de8`, re-run `soft-egl cargo nextest run
   -p scootui --all-features`, clippy, fmt and the lab checks, and wait
   for green CI. Then merge. If the diff changed, re-review it.
2. Then close what `auth-password-field` still lists: the state
   transitions (native switches at once), the bold chip label, the echoed
   visible prompt with its `prompt` label, the "Caps Lock is on" line and
   the layout hint under the field.
3. Optional: a slot-only spinner repaint (today a spinner frame repaints the
   whole field, ≈0.8 ms at 2x for ≤10 s).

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
