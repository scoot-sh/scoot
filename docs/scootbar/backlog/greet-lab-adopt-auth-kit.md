---
title: "Greeter lab mock: adopt the auth kit (#1048) numbers and shared boundText"
status: "open"
area: "scootbar"
priority: "medium"
blocked: "PR #1048 (scootui auth kit) merged"
---

# Greeter lab mock: adopt the auth kit (#1048) numbers and shared boundText

Filed 2026-12-01 at the scootui components session's request, after #1038 merged. Serves
**daily-drive**: the greeter and the lock screen must read as one design ("the default is the
product"), and the auth kit in #1048 is the design source of truth for both.

## The gap

The greeter mock (`lab/src/greet.ts`, `lab/src/scene/greet/`, from #1038) predates the auth kit
and differs from it:

- the clock glow is 26/15 (out of 255, dark/light); the kit settled 51/28, because 26 was
  invisible over afterglow; its bloom radius is 0.9 × the clock's width, the kit's 1.3 ×;
- the text buttons (the confirm rows) are 36 px tall (`lab/src/tokens/greet.ts`); the kit's
  `BUTTON_HEIGHT` is 40 px, in the field's height family;
- the date kicker is dimmed; the kit draws it in full foreground;
- at 0 s the lockout line disappears; the kit reads "You can try again now.";
- the greeter keeps its own `boundText` copy; the kit has one shared sanitizer,
  `lab/src/scene/auth/text.ts` (`boundText(s, {maxBytes, maxLines, ellipsis})`), with a native
  twin `scootui::bound_text`, pinned by `lab/tests/fixtures/bound-text.json` (PROMPT bound 192
  bytes / 48 chars);
- typed vs picked must be decided by how the user was chosen, never by the list's size;
- the user picker's identity is the raw login, with `OTHER_USER = "\0other"`.

## What to do

Rebase on #1048 and adopt each item above. Delete the greeter's `boundText` and use the shared
one with the greeter's limits (4 messages, 512 bytes, names 128 bytes), keeping the greeter's
tests or moving them to the shared fixture. Swap the placeholder widgets for the kit's
components where they exist, and drop the matching "pending scootui component" lines from
`gap:greeter` in `lab/src/fidelity.ts`. Keep the uniform lockout rule: for a typed username the
countdown comes only from the greeter's backoff, never from pam_faillock's text. Retake the
afterglow and linen screenshots (idle, failed, lockout) and post them beside the lock screen's.

## Keyboard focus (decided 2026-12-04, #1091)

scootgreet is keyboard-driven, so the greeter's focus ring is design, not a lab aid. The session
chip and each power button draw a 2 px outline in their own ink, 2 px outside, only when a key
moves focus there (the pointer draws none); the password field keeps its ring and accent glow.
This is item (9) of `gap:greeter` in `lab/src/fidelity.ts`. When the kit's components replace
the placeholders, keep this ring (or the kit's own, where it draws one) and keep
`lab/scripts/a11y-check.cjs`'s greeter walk passing; the native greeter (`greet-ui`) copies it.

## Not in this ticket

The native greeter (`greet-ui`).
